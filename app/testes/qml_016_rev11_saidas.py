#!/usr/bin/env python3
"""016, revisão 11 do Astra (rev016-codigo-11): as correções de tela, num teste de QML (qmltestrunner, sem janela).

Usa o `Api.qml` de verdade (app/base), o `RascunhoDaTela.qml` de verdade e as funções tiradas das próprias telas
(`Main.qml`, `TelaCaixa.qml`, `TelaDevolucao.qml` e `TelaReceber.qml`), com um núcleo simulado (`Sistema`) que anota
cada chamada. Cada caso reprova no código anterior à correção e passa com ela (salvo os marcados "guarda", que
protegem o que já funcionava):
  3.2   a falha ao guardar não prende: a troca de usuário, o fechar e o X da janela perguntam o que se perde
        ("… sem guardar"); a perda aceita segue até o fim (a janela fecha de verdade). Guarda: a pergunta que a
        própria tela já abriu (o carrinho que mudou em outro caixa) não é trocada pela pergunta geral.
        Com a perda aceita, o X não pergunta de novo "trabalho em andamento… já está guardado" sobre o que não pôde
        ser guardado (r25, S7); uma gravação ainda em curso continua perguntada. Guarda: sem perda, o rascunho
        guardado continua avisado.
  2.2.B o gerente conferindo o trabalho de um usuário desativado: sem mudança, nada a perder; com mudança, a saída
        avisa que ela não pode ser guardada (antes, dizia que estava tudo guardado).
  3.3   depois de concluir o trabalho do desativado (fechamento do caixa e devolução), a próxima operação da mesma
        tela usa o próprio rascunho, não o ID do trabalho já concluído.
  3.4   a senha do gerente autoriza o pedido completo: a versão vista do trabalho (resumoEsperado) vai já no pedido
        que o gerente autoriza, no chamarGerente e no chamarGerenteDemorado.
  2.2.A a cópia "outra versão" só é prometida se ainda existe com o mesmo preenchimento; retirada ou alterada em
        outro lugar, guarda-se outra. Guarda: a cópia igual não se repete.
  2.3.B o recebimento: desmarcar tudo com o cliente aberto continua a mesma operação (guarda o retrato, mantém o ID
        e a chave do pagamento); trocar de cliente é outra operação (o escolhido fica nos Rascunhos, ou o rascunho
        vazio sai; ID e chaves novos).

    python3 app/testes/qml_016_rev11_saidas.py <raiz do projeto>
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile

RAIZ = os.path.abspath(sys.argv[1])

SISTEMA = """pragma Singleton
import QtQuick
QtObject {
    property var registro: []
    property var abrir: ({})
    property bool conflito: true
    property bool discoCheio: false
    property string gerente: ""
    property int copias: 0
    property int pedidos: 0
    signal terminou(int pedido, string resposta)
    function limpar() { registro = []; abrir = ({}); conflito = true; gerente = ""; copias = 0 }
    function chamados(c) { return registro.filter(x => x.comando === c).length }
    function dadosDe(c) { return registro.filter(x => x.comando === c).map(x => x.dados) }
    function ocupado() { return false }
    function chamar_demorado(comando, texto) {
        registro.push({ comando: "demorado:" + comando, dados: JSON.parse(texto) })
        pedidos += 1
        return pedidos
    }
    function chamar(comando, texto) {
        const d = JSON.parse(texto)
        registro.push({ comando: comando, dados: d })
        if (gerente !== "" && comando === gerente)
            return JSON.stringify({ ok: false, erro: "Peça ao gerente.", campo: "gerente" })
        if (comando === "trabalho_guardar") {
            if (discoCheio)
                return JSON.stringify({ok:false, erro:"Não há espaço para guardar o trabalho."})
            if (d.id && conflito)
                return JSON.stringify({ ok: false, erro: "Este trabalho mudou em outro caixa.", campo: "resumoEsperado" })
            if (!d.id)
                copias += 1
            return JSON.stringify({ ok: true, dados: { id: d.id || ("copia-" + copias), resumoSha256: "r-" + copias,
                                                       guardadoHora: "10:00" } })
        }
        if (comando === "trabalho_abrir" || comando === "trabalho_gerente_abrir")
            return JSON.stringify({ ok: true, dados: abrir[d.id] === undefined ? null : abrir[d.id] })
        if (comando === "trabalho_concluir")
            return JSON.stringify({ok:true,dados:{removido:true}})
        if (comando === "caixa_fechar")
            return JSON.stringify({ ok: true, dados: { diferencaCentavos: 0, diferenca: "0,00", sessao: { id: "s1" } } })
        if (comando === "devolucao_gravar")
            return JSON.stringify({ ok: true, dados: { id: "d1" } })
        // Como o núcleo (avaliar_fechamento): a gravação em curso primeiro; depois o rascunho aberto.
        if (comando === "trabalho_fechamento_avaliar") {
            if (d.comandoAtivo)
                return JSON.stringify({ ok: true, dados: { emAndamento: true,
                    titulo: "Uma gravação importante está terminando", textoSair: "Sair mesmo assim" } })
            if (d.temRascunhoAberto)
                return JSON.stringify({ ok: true, dados: { emAndamento: true,
                    titulo: "Fechar o Rustinho com trabalho em andamento?",
                    explicacao: "O preenchimento " + (d.telaAtiva ? "da tela " + d.telaAtiva : "desta tela")
                                + " já está guardado neste caixa.",
                    textoSair: "Guardar e sair" } })
            return JSON.stringify({ ok: true, dados: { emAndamento: false } })
        }
        return JSON.stringify({ ok: true, dados: null })
    }
}
"""

TEMA = """pragma Singleton
import QtQuick
QtObject {
    property bool oculto: false
    property real largura: 1000
    property real altura: 700
    readonly property bool estreito: largura < 760 || (altura < 560 && largura < 1100)
}
"""

TESTE = """import QtQuick
import QtQuick.Controls
import QtTest
import rustinho

TestCase {
    id: caso
    name: "Rev11Saidas"
    property var retratoAtual: ({})
    readonly property var estadoV: ({ carrinho: [{ quantidade: "2" }] })
%POLITICA_COPIAS%

    // ---- a janela (Main.qml) ----
    Item {
        id: janela
        property var estado: ({ usuario: { gerente: false }, primeiraVez: false })
        property var copiasDeTrabalho: typeof politicaCopias === "undefined" ? null : politicaCopias
        property var confirmacoes: []
        property var trocas: []
        property int voltas: 0
        property bool fecharSemBackup: false
        property string erroGeral: ""
        property bool podeFechar: false
        property string comandoCriticoSimulado: ""
        property var avaliacaoFechamentoAtual: null
        property bool perdaAceitaAoFechar: false
        property var perguntaDeFechar: null
        property bool fecharDepoisDaPergunta: false
        property var fechamentos: []
        function confirmar(titulo, mensagem, textoBotao, funcao, tipo) {
            confirmacoes.push({ titulo: titulo, mensagem: mensagem, textoBotao: textoBotao, funcao: funcao, tipo: tipo })
            dialogo.visible = true
        }
        function atualizarEstado() {}
        property bool retornandoDeF11: false
        property bool guiaAtiva: false
        property var guiasConcluidas: []
        function concluirGuia(satisfeito) { guiasConcluidas.push(satisfeito) }
        function limparBuscaAntes(daSeta) { return false }
        function confirmarComManter(titulo, mensagem, textoBotao, funcao, tipo, textoManter) {
            confirmar(titulo, mensagem, textoBotao, funcao, tipo)
            confirmacoes[confirmacoes.length - 1].textoManter = textoManter
        }
        function trocarPara(nome) { trocas.push(nome) }
        function voltar() { voltas += 1 }
        function abrir(nome, props) { trocas.push(nome) }
        function rolarSuave(alvo, y) {}
        // O fechar da janela: o onClosing chama tentarFecharJanela; a janela fecha quando o evento fica aceito.
        function close() {
            const ev = { accepted: true }
            const r = tentarFecharJanela(ev)
            fechamentos.push(r === true && ev.accepted)
        }
%FUNCOES_MAIN%
    }
    QtObject { id: dialogo; property bool visible: false }
    QtObject { id: fechando; property bool visible: false }
    QtObject { id: espera; property bool visible: false }
    QtObject { id: codigoDeRecuperacao; property bool opened: false }
    QtObject { id: esperaFechar; property int inicios: 0; function start() { inicios += 1 } }
    QtObject {
        id: pilha
        property var itens: []
        property var currentItem: null
        readonly property int depth: itens.length
        function get(i, modo) { return itens[i] }
    }
    QtObject {
        id: pedirGerente
        property string comando: ""
        property var dados: null
        property var sim: null
        function paraChamada(c, d, erro, s, n) { comando = c; dados = d; sim = s }
    }
    QtObject {
        id: aviso
        property var todos: []
        function mostrar(texto, tipo) { todos.push(tipo + ": " + texto) }
    }

    // ---- telas na pilha ----
    QtObject {
        id: telaQueFalha
        property bool rascunhoFalhou: false
        property int vezes: 0
        function guardarRascunhoAgora() { vezes += 1; rascunhoFalhou = true; return false }
    }
    // Uma tela com rascunho aberto (alterada), como as Etiquetas do S7: guarda, ou falha ao guardar.
    QtObject {
        id: telaAlterada
        property bool alterado: true
        property bool falhar: true
        property bool rascunhoFalhou: false
        property string nomeNaNavegacao: "Etiquetas"
        property int vezes: 0
        function guardarRascunhoAgora() { vezes += 1; rascunhoFalhou = falhar; return !falhar }
    }
    // Como o Vender com o carrinho mudado em outro caixa: a tela abre a sua pergunta e não guarda.
    QtObject {
        id: telaComPergunta
        property bool mudancaPendente: false
        function guardarRascunhoAgora() {
            mudancaPendente = true
            janela.confirmar("Carrinho alterado", "Este carrinho mudou em outro caixa.", "Abrir versão guardada",
                             () => {}, "principal")
            return false
        }
    }
    QtObject {
        id: telaComDesativado
        readonly property bool rascunhoFalhou: rascunhoReal.falhou
        function guardarRascunhoAgora(anotar) { return rascunhoReal.guardar(anotar) }
    }
    RascunhoDaTela {
        id: rascunhoReal
        tipo: "caixa"
        retrato: function () { return caso.retratoAtual }
        temOQueGuardar: function () { return true }
    }

    // ---- a tela (TelaCaixa e TelaReceber) ----
    Item {
        id: tela
        property var janela: null
        property string trabalhoDesativadoId: ""
        property int impressos: 0
        property string inicioGerente: ""
        property var pagarDoRascunho: null
        property var lancarDoRascunho: null
        property int carregados: 0
        function imprimir(id) { impressos += 1 }
        function carregar() { carregados += 1 }
        property var conta: null
        property string clienteId: ""
        property var marcadas: []
        property bool todas: false
        property string rascunhoId: ""
        property string origemTrabalhoId: ""
        property string rascunhoStatus: ""
        property bool rascunhoFalhou: false
        property var painel: null
        property int contasCarregadas: 0
        property var clientesAbertos: []
        property string clienteInicial: ""
        property var rascunhoRecuperado: null
        property var formas: []
        function carregarConta() {
            contasCarregadas += 1
            if (clienteId !== "")
                clientesAbertos.push(clienteId)
            conta = clienteId ? { nome: clienteId, revisaoBase: "", parcelas: [] } : null
        }
        function carregarPainel() {}
        property var guia: null
        readonly property bool alterado: contado.texto.trim() !== "" || obs.texto.trim() !== ""
%SAIDAS_CAIXA%
%FUNCOES_RECEBER%
    }
    // TelaCaixa
    QtObject {
        id: fechar
        property string chave: "k-fechar"
        property int fechadas: 0
        signal closed()
        function close() { fechadas += 1; closed() }
        function open() {}
%PAINEL_CAIXA%
%EFETIVAR%
    }
    QtObject {
        id: contado
        property string texto: "50,00"
        property string erro: ""
        function focar() {}
    }
    RascunhoDaTela {
        id: contagem
        janela: tela.janela
        tipo: "caixa"
        desativadoId: tela.trabalhoDesativadoId
        titulo: function () { return "Fechamento do caixa" }
        retrato: function () {
            return { contado: contado.texto, obs: obs.texto, chave: fechar.chave }
        }
        temOQueGuardar: function () { return tela.alterado }
        chaveOperacao: function () { return fechar.chave }
    }
    QtObject { id: obs; property string texto: "" }
    QtObject {
        id: rascunho
        property string rascunhoId: ""
        property int concluidos: 0
        function concluir() { concluidos += 1; rascunhoId = "" }
    }
    // TelaDevolucao
    Item {
        id: telaDev
        property string vendaId: "v1"
        property var escolha: ({ "i1": { quantidade: "1", defeito: false } })
        property string destino: "dinheiro"
        property string resto: ""
        property string trabalhoDesativadoId: ""
        property string erro: ""
        property var feita: null
        property string chaveDevolucao: "k-dev"
%FUNCOES_DEVOLUCAO%
    }
    QtObject { id: motivo; property string texto: "Defeito"; function focar() {} }
    QtObject { id: pronto; property int aberturas: 0; function open() { aberturas += 1 } }
    // TelaReceber
    QtObject {
        id: pagar
        property bool opened: false
        // Como o Painel real: em uso aberta ou pausada pela guia (019, volta 2 da junção).
        readonly property bool emUso: opened
        property string chave: ""
        property string erro: ""
        property string avisoRascunho: ""
        property string forma: "dinheiro"
        property var calc: null
        function atualizar() {}
        function open() { opened = true }
%ABRIRCOM%
    }
    QtObject { id: lancar; property bool opened: false; readonly property bool emUso: opened; property string cliente: ""; property string clienteNome: ""; property string chave: "" }
    QtObject { id: timerRascunhoReceber; function stop() {} }
    QtObject { id: lista; property int currentIndex: -1 }
    QtObject { id: rolagemPagar; property real contentY: 0 }
    QtObject { id: chequesReceber; function limpar() {} function retrato() { return {} } function restaurar(c) {} function dados() { return {} } }
    QtObject {
        id: busca
        property string texto: ""
        function focar() {}
    }
    QtObject {
        id: valor
        property string texto: ""
        property QtObject entrada: QtObject { function selectAll() {} }
        function focar() {}
    }
    QtObject { id: juros; property string texto: "" }
    QtObject { id: desconto; property string texto: "" }
    QtObject { id: campoCliente; property string texto: "" }
    QtObject { id: descricao; property string texto: "" }
    QtObject { id: valorDivida; property string texto: "" }
    QtObject { id: parcelas; property string texto: "" }
    QtObject { id: vencimento; property string texto: "" }

    QtObject {
        id: telaQueLanca
        property int consultas: 0
        property int guardas: 0
        property bool rascunhoFalhou: false
        function temRascunhoSignificativo() {
            consultas += 1
            throw new Error("detalhe interno do teste")
        }
        function guardarRascunhoAgora() {
            guardas += 1
            return true
        }
    }

    Item {
        id: assistente

        property string loteAberto: ""
        property bool abertoNoLote: false
        property string filtroFornecedor: ""
        property var nomes: ({p:"Correia"})
        property var desmarcadas: ({})
        property var descartes: ({})
        property var ligacoes: ({})
        property var emAndamento: ({})
        property var infoNovas: ({})
        property var dic: ({p:{id:"p"}})
        property var tri: null
        property string pagina: "triagem"
        property var painelAcoes: ({opened:false})
        property var painelGrupo: ({opened:false})
        property var escolherPeca: ({opened:false})

        RascunhoDaTela {
            id: retratoXml
            tipo: "pendencias_xml"
            temOQueGuardar: function() { return true }
            retrato: function() { return {nomes:{p:"Correia"}} }
        }
%XML%
    }


    function saidaXml(pagina, seta, marca) {
        assistente.pagina = pagina
        assistente.tri = {
            contagem: {
                novas: pagina === "fim" ? 0 : 1,
                escolhas: 0,
                gerente: 0
            }
        }

        assistente.filtroFornecedor = "fornecedor"
        assistente.abertoNoLote = pagina === "lote"
        assistente.loteAberto = pagina === "lote" ? "l1" : ""

        Sistema.discoCheio = true
        retratoXml.mudou()

        const saiu = assistente.aoEsc(seta)
        retratoXml.espera.stop()

        verify(saiu && janela.voltas === 0, marca)
        compare(Sistema.chamados("trabalho_guardar"), 1)
        verify(retratoXml.falhou)
        compare(janela.confirmacoes.length, 1)
        compare(janela.confirmacoes[0].textoBotao, "Sair sem guardar")

        janela.confirmacoes[0].funcao()

        compare(janela.voltas, 1)
        compare(Sistema.chamados("trabalho_guardar"), 1)

        Sistema.discoCheio = false
        Sistema.conflito = false

        verify(assistente.aoEsc(seta))
        compare(Sistema.chamados("trabalho_guardar"), 2)
        verify(!retratoXml.falhou)
        compare(janela.voltas, 2)
        compare(janela.confirmacoes.length, 1)
    }

    function test_r15_lote() {
        saidaXml("lote", false, "R15_lote")
    }

    function test_r15_fim() {
        saidaXml("fim", false, "R15_fim")
    }

    function test_r15_seta() {
        saidaXml("triagem", true, "R15_seta")
    }


    function test_r15_n1_cache() {
        const p = janela.copiasDeTrabalho
        const d = {id:"O",tipo:"venda",estado:{chaveVenda:"kv"}}
        verify(p.preservar(d))
        Sistema.abrir["copia-1"] = {resumo:{id:"copia-1"},
            estado:{chaveVenda:"kv",origemTrabalhoId:"O",_linhagem16:{raiz:"O"}}}
        verify(p.preservar(d))
        verify(Sistema.chamados("trabalho_guardar") === 1, "R15_n1_cache")
        compare(Sistema.chamados("trabalho_abrir"),1)
        Sistema.abrir["copia-1"].estado.chaveVenda = "outra"
        verify(p.preservar(d))
        compare(Sistema.chamados("trabalho_guardar"),2)
    }

    function test_r15_n3_vazia() {
        Sistema.conflito = false
        for (const marcada of [true,false]) {
            venda.rascunhoId = "O"
            venda.rascunhoResumo = "visto"
            venda.origemTrabalhoId = "O"
            venda.exigeConferencia = marcada
            venda.conferenciaAceita = true
            venda.carrinho = []
            venda.guardarRascunhoAgora()
            compare(venda.rascunhoId,"")
            verify(!venda.conferenciaAceita)
            venda.carrinho = [{quantidade:"1"}]
            verify(venda.guardarRascunhoAgora())
            const g = Sistema.dadosDe("trabalho_guardar").pop()
            verify(g.estado.origemTrabalhoId === (marcada ? "O" : ""), "R15_n3_vazia")
            compare(g.exigeConferencia,marcada)
            compare(g.chaveOperacao === "kv",marcada)
            compare(g.estado.chaveOrcamento === "ko",marcada)
        }
        compare(Sistema.chamados("trabalho_concluir"),2)
    }

    function test_r15_n4_aviso() {
        const p = janela.copiasDeTrabalho
        const d = {id:"O",tipo:"receber",estado:{clienteId:"C"}}
        const r = {ok:false,campo:"resumoEsperado"}
        Sistema.discoCheio = true
        const t = p.tratarResposta("trabalho_guardar",d,r)
        verify(t.includes("Anote") && t.includes("Rascunhos") && !t.includes("Tente"),"R15_n4_aviso")
        Sistema.discoCheio = false
        verify(p.tratarResposta("trabalho_guardar",d,r).includes("Outra versão"))
    }

    function test_r15_n7_fim() {
        assistente.tri = {contagem:{novas:0,escolhas:0,gerente:0}}
        retratoXml.falhou = true
        retratoXml.mudou()
        assistente.guardarAgora()
        const certo = !retratoXml.falhou && !retratoXml.espera.running
        retratoXml.espera.stop()
        verify(certo,"R15_n7_fim")
        compare(Sistema.chamados("trabalho_guardar"),0)
    }

    function test_r15_n7_vazio() {
        const antes = retratoXml.temOQueGuardar
        retratoXml.temOQueGuardar = function() {return false}
        retratoXml.falhou = true
        retratoXml.guardar()
        retratoXml.temOQueGuardar = antes
        verify(!retratoXml.falhou,"R15_n7_vazio")
    }

    function test_r15_n7_local() {
        retratoXml.rascunhoId = "sumiu"
        verify(retratoXml.guardar(),"R15_n7_local")
        const g = Sistema.dadosDe("trabalho_guardar")
        compare(g.length,2)
        compare(g[1].id,"")
        compare(g[1].resumoEsperado,"")
        compare(retratoXml.rascunhoId,"copia-1")
        Sistema.abrir["copia-1"] = {resumo:{id:"copia-1"}}
        verify(!retratoXml.guardar())
        compare(Sistema.chamados("trabalho_guardar"),3)
    }

    function test_r15_pilha() {
        retratoXml.zerar()
        retratoXml.mudou()
        Sistema.gerente = "trabalho_guardar"
        pilha.itens = [assistente]

        janela.trocarUsuario()
        retratoXml.espera.stop()

        verify(janela.trocas.length === 0, "R15_pilha")
        compare(Sistema.chamados("trabalho_guardar"), 1)
        compare(Sistema.chamados("sair"), 0)
        compare(janela.confirmacoes[0].textoBotao, "Trocar sem guardar")

        Sistema.gerente = ""
        janela.trocarUsuario()

        compare(Sistema.chamados("trabalho_guardar"), 2)
        compare(Sistema.chamados("sair"), 1)
    }

    function test_r15_voltar() {
        retratoXml.zerar()
        Sistema.gerente = "trabalho_guardar"

        assistente.aoEsc(true)

        verify(janela.voltas === 0, "R15_voltar")
        compare(janela.confirmacoes[0].textoBotao, "Sair sem guardar")

        janela.confirmacoes[0].funcao()
        compare(janela.voltas, 1)
    }

    function test_r14_cache() {
        const p = janela.copiasDeTrabalho
        const id = "versao:O:123"
        const d = {id:"C", tipo:"receber", estado:{clienteId:"X"}}
        const e = {clienteId:"X", origemTrabalhoId:"C"}
        p.copias[p.canonico(["C","receber","",e])] = id
        Sistema.abrir[id] = {resumo:{id:id},estado:{clienteId:"X",origemTrabalhoId:"O"}}
        verify(p.preservar(d))
        verify(Sistema.copias === 0, "R14_cache")
        Sistema.abrir[id].estado.clienteId = "Y"
        verify(p.preservar(d))
        compare(Sistema.copias, 1)
    }

    function test_r14_gerente() {
        venda.trabalhoDesativadoId = "v"
        escolher()
        compare(janela.confirmacoes[1].textoBotao, "Descartar e abrir")
        janela.confirmacoes[1].funcao()
        verify(Sistema.chamados("trabalho_gerente_abrir") === 1, "R14_gerente")
        compare(Sistema.chamados("trabalho_abrir"), 0)
        compare(venda.q, "1")
        compare(venda.inicioGerente, JSON.stringify(venda.coletarRetrato()))
    }

    function test_r14_painel() {
        venda.trabalhoDesativadoId = "v"
        venda.inicioGerente = JSON.stringify(venda.coletarRetrato())
        pilha.itens = [venda]
        receber.opened = true
        // 019 volta 4: o pagamento alterado entra no retrato (pagamentoEmEdicao); aqui a mudança aparece no retrato.
        // A prova com o painel real está em qml_t019_alteracoes (test_v4_pagamento_f11 e test_v4_pagamento_seta).
        venda.q = "6"
        janela.trocarUsuario()
        verify(janela.trocas.length === 0, "R14_painel")
        compare(janela.confirmacoes[0].textoBotao, "Trocar sem guardar")
    }

    function test_r14_orcamento() {
        caixaOrcamento.opened = true
        escolher()
        verify(venda.q === "5", "R14_orcamento")
        compare(janela.confirmacoes[1].textoBotao, "Descartar e abrir")
        janela.confirmacoes[1].funcao()
        compare(venda.q, "1")
        verify(!caixaOrcamento.opened)
    }

    function test_r14_estado() {
        navegacao.erroGeral = "Falha ao ler estado"
        navegacao.trocarPara("TelaC9Boa", { marca: "nova" })
        verify(navegacao.erroGeral === "Falha ao ler estado", "R14_estado")
        navegacao.erroGeral = ""
    }

    function test_r13_ordem() {
        const a = {
            id: "trab-v", tipo: "venda", alvoId: "",
            estado: {
                clienteId: "c1",
                carrinho: [{ produtoId: "p1", quantidade: "2" }]
            }
        }
        const b = {
            id: "trab-v", tipo: "venda", alvoId: "",
            estado: {
                carrinho: [{ quantidade: "2", produtoId: "p1" }],
                clienteId: "c1"
            }
        }
        Api.chamar("trabalho_guardar", a)
        compare(Sistema.copias, 1)

        Sistema.abrir = ({
            "copia-1": {
                resumo: { id: "copia-1", resumoSha256: "r-1" },
                estado: {
                    origemTrabalhoId: "trab-v",
                    clienteId: "c1",
                    carrinho: [{ quantidade: "2", produtoId: "p1" }]
                }
            }
        })

        const r = Api.chamar("trabalho_guardar", b)
        compare(Sistema.copias, 1)
        compare(Sistema.chamados("trabalho_abrir"), 1)
        verify(r.erro.includes("outro rascunho"))
    }

    function test_r13_leitura() {
        caso.guardarComConflito()
        compare(Sistema.copias, 1)

        Sistema.gerente = "trabalho_abrir"
        const falha = caso.guardarComConflito()

        verify(!falha.ok)
        compare(Sistema.copias, 1)
        verify(!falha.erro.includes("foi guardada como outro rascunho"))
        verify(falha.erro.includes("conferir"))

        Sistema.gerente = ""
        Sistema.abrir = ({
            "copia-1": {
                resumo: { id: "copia-1", resumoSha256: "r-1" },
                estado: {
                    origemTrabalhoId: "trab-v",
                    carrinho: [{ quantidade: "2" }]
                }
            }
        })

        const recuperou = caso.guardarComConflito()
        compare(Sistema.copias, 1)
        compare(Sistema.chamados("trabalho_abrir"), 2)
        verify(recuperou.erro.includes("outro rascunho"))
    }
    function test_r13_api() {
        verify(typeof Api.tratarRespostaTrabalho === "function")
        const anterior = Api.tratarRespostaTrabalho
        try {
            Api.tratarRespostaTrabalho = (comando, dados, resposta) => {
                throw new Error("falha interna da recuperação")
            }

            const conflito = caso.guardarComConflito()
            verify(!conflito.ok)
            compare(conflito.campo, "resumoEsperado")
            verify(conflito.erro.includes("continua nesta tela"))
            verify(!conflito.erro.includes("falha interna"))

            const outra = Api.chamar("caixa_fechar", { valor: "50" })
            verify(outra.ok)
            compare(outra.dados.diferencaCentavos, 0)

            Sistema.conflito = false
            const guardado = Api.chamar("trabalho_guardar", {
                id: "R", tipo: "peca", estado: { nome: "Filtro" }
            })
            verify(guardado.ok)
            compare(guardado.dados.id, "R")
        } finally {
            Api.tratarRespostaTrabalho = anterior
        }
    }

    function test_r13_sessao() {
        caso.guardarComConflito()
        compare(Sistema.copias, 1)
        Sistema.abrir = ({
            "copia-1": {
                resumo: { id: "copia-1" },
                estado: {
                    origemTrabalhoId: "trab-v",
                    carrinho: [{ quantidade: "2" }]
                }
            }
        })

        Api.chamar("sair")
        caso.guardarComConflito()

        compare(Sistema.copias, 2)
        compare(Sistema.chamados("trabalho_abrir"), 0)
    }
    Item {
        id: navegacao
        width: 800
        height: 600
        property string erroGeral: ""
        property var pilhaSuspensaoF11: []
        property var origemDaFaixa: null
        function largarGuia() {}
        function encerrarValidacaoProgressiva() {}
        function fecharJanelinhas() {}

        QtObject {
            id: movimentoTeste
            function cancelar(tudo) {}
        }
        QtObject {
            id: guiaTeste
            function semDestaque(tudo) {}
            function esconder() {}
        }
        Component { id: destinoNeutro; Item { objectName: "destinoNeutro" } }
        StackView {
            id: pilhaTeste
            anchors.fill: parent
        }
%TROCAR_PARA%
    }
    function test_r13_pilha() {
        navegacao.trocarPara("TelaC9Boa", { marca: "anterior" })
        compare(pilhaTeste.depth, 1)
        compare(pilhaTeste.currentItem.marca, "anterior")
        navegacao.trocarPara("TelaC9Inexistente", {})
        verify(navegacao.erroGeral.includes("próxima tela"))
        compare(pilhaTeste.depth, 1)
        compare(pilhaTeste.currentItem.objectName, "destinoNeutro")
        verify(!pilhaTeste.enabled)
        navegacao.trocarPara("TelaC9Boa", { marca: "nova" })
        compare(pilhaTeste.currentItem.marca, "nova")
        verify(pilhaTeste.enabled)
        compare(navegacao.erroGeral, "")
    }

    function test_r13_cliente() {
        tela.trabalhoDesativadoId = "X1"
        tela.abrirCliente("X", true)
        tela.marcadas = ["px"]
        tela.abrirCliente("Y")
        compare(tela.clienteId, "X")
        compare(tela.marcadas[0], "px")
    }

    function test_r13_selecao() {
        tela.trabalhoDesativadoId = "X1"
        tela.rascunhoRecuperado = ({resumo:{id:"X1"}, estado:{clienteId:"X", marcadas:["px"]}})
        tela.aoAtivar()
        tela.marcadas = []
        tela.aoEsc(true)
        compare(janela.confirmacoes[0].textoBotao, "Descartar alterações e voltar")
        verify(tela.rascunhoFalhou)
        compare(Sistema.chamados("trabalho_guardar"), 0)
    }

    QtObject { id: timerRascunhoVenda; function stop() {} }
    QtObject { id: receber; property bool opened: false; function close() { opened = false } }
    QtObject { id: caixaOrcamento; property bool opened: false; function close() { opened = false } }
    Item {
        id: venda
        property string q: "5"
        property string rascunhoId: "v"
        property string trabalhoDesativadoId: ""
        property string inicioGerente: ""
        property string rascunhoResumo: ""
        property string rascunhoStatus: ""
        property bool mudancaPendente: false
        property bool rascunhoFalhou: false
        property bool exigeConferencia: false
        property bool conferenciaAceita: false
        property string osCarregada: ""
        property string encomendaCarregada: ""
        property string orcamentoCarregado: ""
        property string origemTrabalhoId: ""
        property string chaveOrcamento: "ko"
        property var carrinho: []
        property var calculo: null
        property string chaveVenda: "kv"
        property bool verLateral: false
        function coletarRetrato() {
            if (carrinho.length)
                return {carrinho:carrinho, origemTrabalhoId:origemTrabalhoId,
                        chaveVenda:chaveVenda, chaveOrcamento:chaveOrcamento}
            return {carrinho:[{quantidade:q}]}
        }
        function restaurarRetrato(e) { q = e.carrinho[0].quantidade }
        // 019: a TelaVender pergunta se há o que guardar; sem origem, é o carrinho com itens.
        function temRascunhoSignificativo() { return carrinho.length > 0 }
%VENDA%
    }
    function escolher() {
        Sistema.abrir = ({v:{resumo:{id:"v"},estado:{carrinho:[{quantidade:"1"}]}}})
        venda.resolverMudanca(true)
        janela.confirmacoes[0].funcao()
    }
    function test_r13_cinco() {
        escolher()
        const g = Sistema.dadosDe("trabalho_guardar")
        compare(g.length, 1)
        compare(g[0].estado.carrinho[0].quantidade, "5")
        compare(venda.q, "1")
    }
    function test_r13_falhou() {
        Sistema.gerente = "trabalho_guardar"
        escolher()
        compare(venda.q, "5")
        verify(venda.mudancaPendente)
        compare(janela.confirmacoes[1].textoBotao, "Descartar e abrir")
        compare(janela.confirmacoes[1].textoManter, "Ficar nesta tela")
        janela.confirmacoes[1].funcao()
        compare(venda.q, "1")
    }
    function test_r13_pagamento() {
        receber.opened = true
        escolher()
        verify(receber.opened)
        compare(venda.q, "5")
        compare(janela.confirmacoes[1].textoBotao, "Descartar e abrir")
    }
    function test_r13_vendedor() {
        venda.trabalhoDesativadoId = "v"
        venda.inicioGerente = JSON.stringify(venda.coletarRetrato())
        venda.q = "8"
        venda.aoEsc(true)
        compare(janela.confirmacoes[0].textoBotao, "Descartar alterações e voltar")
        verify(venda.rascunhoFalhou)
    }
    function initTestCase() {
        tela.janela = janela
        rascunhoReal.janela = janela
    }

    function init() {
        rascunhoReal.espera.stop()
        contagem.espera.stop()
        Api.confirmarEntrega(); wait(0)
        Api._pendentes = ({})
        Api.chamar("sair")
        Api._resumosTrabalho = ({})
        if (janela.copiasDeTrabalho)
            janela.copiasDeTrabalho.limpar()
        tela.inicioGerente = ""
        venda.trabalhoDesativadoId = ""
        venda.rascunhoId = "v"
        venda.origemTrabalhoId = ""
        venda.rascunhoResumo = ""
        venda.carrinho = []
        venda.exigeConferencia = false
        venda.chaveVenda = "kv"
        venda.chaveOrcamento = "ko"
        venda.q = "5"
        receber.opened = false
        caixaOrcamento.opened = false
        venda.mudancaPendente = false
        venda.rascunhoFalhou = false
        venda.inicioGerente = ""
        Sistema.discoCheio = false
        assistente.tri = null
        assistente.pagina = "triagem"
        assistente.abertoNoLote = false
        assistente.loteAberto = ""
        assistente.filtroFornecedor = ""
        retratoXml.zerar()
        Sistema.limpar()
        Tema.largura = 1000
        Tema.altura = 700
        busca.texto = ""
        tela.painel = null
        tela.clienteInicial = ""
        tela.rascunhoRecuperado = null
        tela.formas = []
        tela.contasCarregadas = 0
        tela.clientesAbertos = []
        tela.guia = null
        lista.currentIndex = -1
        janela.retornandoDeF11 = false
        janela.guiaAtiva = false
        janela.guiasConcluidas = []
        telaQueLanca.consultas = 0
        telaQueLanca.guardas = 0
        contagem.zerar()
        rascunhoReal.tipo = "caixa"
        fechar.chave = "k-fechar"
        fechar.fechadas = 0
        obs.texto = ""
        janela.confirmacoes = []; janela.trocas = []; janela.voltas = 0; janela.fechamentos = []
        janela.perdaAceitaAoFechar = false; janela.podeFechar = false; janela.comandoCriticoSimulado = ""
        dialogo.visible = false; fechando.visible = false; espera.visible = false; esperaFechar.inicios = 0
        pedirGerente.comando = ""; pedirGerente.dados = null; pedirGerente.sim = null
        aviso.todos = []
        pilha.itens = []
        telaQueFalha.rascunhoFalhou = false; telaQueFalha.vezes = 0
        telaAlterada.falhar = true; telaAlterada.rascunhoFalhou = false; telaAlterada.vezes = 0
        telaComPergunta.mudancaPendente = false
        rascunhoReal.desativadoId = ""; rascunhoReal.zerar()
        caso.retratoAtual = ({ contado: "50,00", obs: "" })
        tela.trabalhoDesativadoId = ""; tela.conta = null; tela.clienteId = ""; tela.marcadas = []; tela.todas = false
        tela.rascunhoId = ""; tela.origemTrabalhoId = ""; tela.rascunhoStatus = ""; tela.rascunhoFalhou = false
        telaDev.trabalhoDesativadoId = ""; telaDev.erro = ""; telaDev.feita = null
        rascunho.rascunhoId = ""; rascunho.concluidos = 0
        contado.texto = "50,00"; contado.erro = ""
        pagar.opened = false; pagar.chave = ""; lancar.opened = false; lancar.chave = ""; lancar.cliente = ""
    }

    // ---- Revisão 12, 2.3.B ----
    function test_c9_23b_lista_estreita_separa_clientes_e_chaves() {
        Tema.largura = 600
        Sistema.conflito = false
        tela.abrirCliente("X")
        tela.marcadas = ["px"]
        pagar.abrirCom()
        const chaveX = pagar.chave
        verify(chaveX !== "")
        verify(tela.guardarRascunhoAgora())
        const idX = tela.rascunhoId
        verify(idX !== "")

        const primeiro = Sistema.dadosDe("trabalho_guardar")[0]
        compare(primeiro.alvoId, "X")
        compare(primeiro.estado.clienteId, "X")
        compare(primeiro.estado.marcadas[0], "px")
        compare(primeiro.chaveOperacao, chaveX)

        pagar.opened = false
        lancar.chave = "lancamento-X"
        tela.origemTrabalhoId = "origem-X"
        tela.aoEsc(false)

        compare(tela.clienteId, "")
        compare(tela.conta, null)
        compare(tela.rascunhoId, "", "a lista estreita libera o ID de X")
        compare(tela.origemTrabalhoId, "")
        compare(pagar.chave, "", "a lista estreita libera a chave do pagamento de X")
        compare(lancar.chave, "")
        compare(tela.marcadas.length, 0)
        compare(janela.voltas, 0)
        compare(Sistema.chamados("trabalho_concluir"), 0)

        tela.abrirCliente("Y")
        tela.marcadas = ["py"]
        pagar.abrirCom()
        verify(pagar.chave !== "" && pagar.chave !== chaveX)
        verify(tela.guardarRascunhoAgora())
        const idY = tela.rascunhoId
        verify(idY !== "" && idY !== idX)

        const g = Sistema.dadosDe("trabalho_guardar")
        compare(g.length, 3)
        const x = g[1]
        compare(x.id, idX)
        compare(x.alvoId, "X")
        compare(x.estado.clienteId, "X")
        compare(x.estado.marcadas[0], "px")
        verify(x.anotar)
        const y = g[2]
        compare(y.id, "")
        compare(y.alvoId, "Y")
        compare(y.estado.clienteId, "Y")
        compare(y.estado.origemTrabalhoId, "")
        compare(y.estado.marcadas[0], "py")
        compare(y.chaveOperacao, pagar.chave)
        compare(Sistema.chamados("trabalho_concluir"), 0)
        compare(Sistema.chamados("trabalho_descartar"), 0)
    }

    function test_c9_23b_retomar_alvo_antigo_nao_exclui_trabalho() {
        Tema.largura = 600
        Sistema.conflito = false
        tela.clienteId = "X"
        tela.conta = ({ nome: "X" })
        tela.rascunhoId = "R"
        tela.marcadas = []

        tela.restaurarRetrato({
            clienteId: "Y",
            origemTrabalhoId: "O",
            marcadas: ["py"],
            todas: false,
            busca: ""
        })

        compare(Sistema.chamados("trabalho_concluir"), 0,
                "restaurar o retrato de Y nunca retira R")
        compare(Sistema.chamados("trabalho_descartar"), 0)
        compare(Sistema.chamados("trabalho_guardar"), 0)
        compare(tela.rascunhoId, "R")
        compare(tela.origemTrabalhoId, "O")
        compare(tela.clienteId, "Y")
        compare(tela.conta.nome, "Y")
        compare(tela.marcadas.length, 1)
        compare(tela.marcadas[0], "py")
    }

    function test_c9_23b_seta_conserva_cliente_quando_guardar_falha() {
        Tema.largura = 600
        Sistema.conflito = false
        tela.clienteId = "X"
        tela.conta = ({ nome: "X" })
        tela.rascunhoId = "R"
        tela.marcadas = ["px"]
        pagar.chave = "chave-X"
        Sistema.gerente = "trabalho_guardar"

        tela.aoEsc(true)

        compare(tela.clienteId, "X", "a falha impede a volta à lista")
        compare(tela.conta.nome, "X")
        compare(tela.rascunhoId, "R")
        compare(tela.marcadas[0], "px")
        compare(pagar.chave, "chave-X")
        compare(janela.voltas, 0)
        compare(Sistema.chamados("trabalho_guardar"), 1)
        compare(Sistema.chamados("trabalho_concluir"), 0)
        verify(tela.rascunhoFalhou)
        verify(aviso.todos.length > 0)
    }

    function test_c9_23b_ao_ativar_abre_so_o_cliente_do_retrato() {
        Tema.largura = 600
        Sistema.conflito = false
        tela.clienteInicial = "X"
        tela.rascunhoRecuperado = ({
            resumo: { id: "R", alvoId: "X" },
            estado: {
                clienteId: "Y",
                origemTrabalhoId: "O",
                marcadas: ["py"],
                todas: false,
                busca: ""
            }
        })

        tela.aoAtivar()

        compare(tela.clientesAbertos.length, 1,
                "a ativação abre somente Y, sem abrir X provisoriamente")
        compare(tela.clientesAbertos[0], "Y")
        compare(tela.contasCarregadas, 1)
        compare(tela.clienteInicial, "")
        compare(tela.rascunhoRecuperado, null)
        compare(tela.clienteId, "Y")
        compare(tela.conta.nome, "Y")
        compare(tela.rascunhoId, "R")
        compare(tela.origemTrabalhoId, "O")
        compare(tela.marcadas[0], "py")
        compare(tela.rascunhoStatus, "Rascunho retomado")
        verify(!tela.rascunhoFalhou)
        compare(Sistema.chamados("trabalho_concluir"), 0)
        compare(Sistema.chamados("trabalho_descartar"), 0)
        compare(Sistema.chamados("trabalho_guardar"), 0)

        // Outra ativação recarrega Y, sem consumir o retrato novamente.
        tela.aoAtivar()
        compare(tela.clientesAbertos.length, 2)
        compare(tela.clientesAbertos[1], "Y")
        compare(tela.rascunhoId, "R")
        compare(Sistema.chamados("trabalho_concluir"), 0)
    }

    function test_c9_23b_retirada_recusada_preserva_identidade() {
        Sistema.conflito = false
        Sistema.gerente = "trabalho_concluir"
        tela.abrirCliente("X")
        tela.rascunhoId = "R"
        tela.origemTrabalhoId = "O"
        tela.marcadas = []
        pagar.chave = "pagamento-X"
        lancar.chave = "lancamento-X"

        tela.abrirCliente("Y")

        compare(Sistema.chamados("trabalho_concluir"), 1)
        compare(tela.clienteId, "X", "a retirada recusada impede a troca")
        compare(tela.conta.nome, "X")
        compare(tela.rascunhoId, "R")
        compare(tela.origemTrabalhoId, "O")
        compare(pagar.chave, "pagamento-X")
        compare(lancar.chave, "lancamento-X")
        verify(tela.rascunhoFalhou)
        verify(aviso.todos.length > 0)

        // Na largura comum, a mesma falha também impede sair da tela.
        tela.aoEsc(false)
        compare(Sistema.chamados("trabalho_concluir"), 2)
        compare(janela.voltas, 0)
        compare(tela.rascunhoId, "R")
        compare(tela.clienteId, "X")

        // Liberada a retirada, a saída funciona.
        Sistema.gerente = ""
        tela.aoEsc(false)
        compare(Sistema.chamados("trabalho_concluir"), 3)
        compare(janela.voltas, 1)
        compare(tela.rascunhoId, "")
        compare(tela.origemTrabalhoId, "")
        compare(pagar.chave, "")
        compare(lancar.chave, "")
        verify(!tela.rascunhoFalhou)
    }

    function test_c9_23b_estreita_gerente_pede_confirmacao() {
        Tema.largura = 600
        tela.trabalhoDesativadoId = "trab-bia"
        tela.clienteId = "X"
        tela.conta = ({ nome: "X" })
        tela.rascunhoId = "trab-bia"
        tela.marcadas = ["px"]

        tela.aoEsc(true)

        compare(janela.confirmacoes.length, 1,
                "a seta não solta o trabalho do desativado na lista")
        compare(janela.confirmacoes[0].textoBotao, "Manter e voltar")
        compare(tela.clienteId, "X")
        compare(tela.rascunhoId, "trab-bia")
        compare(tela.marcadas[0], "px")
        compare(janela.voltas, 0)
        compare(Sistema.chamados("trabalho_guardar"), 0)
        compare(Sistema.chamados("trabalho_concluir"), 0)
        janela.confirmacoes[0].funcao()
        compare(janela.voltas, 1)
    }

    // ---- Revisão 12, 2.2.B ----
    function test_c9_22b_saida_imediata_distingue_retrato_do_gerente() {
        for (const tipo of ["devolucao", "etiquetas", "caixa"]) {
            janela.confirmacoes = []
            janela.voltas = 0
            dialogo.visible = false
            rascunhoReal.tipo = tipo
            rascunhoReal.desativadoId = "trabalho-bia"
            caso.retratoAtual = ({ valor: "30" })
            rascunhoReal.fixarInicioDesativado()

            rascunhoReal.sair("Descartar?", "Teste")
            compare(janela.confirmacoes.length, 1)
            compare(janela.confirmacoes[0].textoBotao, "Manter e voltar")
            verify(!rascunhoReal.falhou)

            janela.confirmacoes = []
            dialogo.visible = false
            caso.retratoAtual = ({ valor: "80" })
            rascunhoReal.mudou()
            verify(rascunhoReal.espera.running)

            // Sem wait: a saída chega antes de disparar o temporizador.
            rascunhoReal.sair("Descartar?", "Teste")

            compare(janela.confirmacoes.length, 1)
            const q = janela.confirmacoes[0]
            compare(q.textoBotao, "Descartar alterações e voltar",
                    tipo + ": a pergunta precisa dizer que a edição será perdida")
            compare(q.textoManter, "Ficar nesta tela")
            compare(q.tipo, "perigo")
            verify(q.mensagem.includes("serão perdidas"))
            verify(q.mensagem.includes("original"))
            compare(janela.voltas, 0)
            verify(!rascunhoReal.espera.running)
            verify(rascunhoReal.falhou)
            compare(caso.retratoAtual.valor, "80")
            compare(Sistema.chamados("trabalho_guardar"), 0)
            compare(Sistema.chamados("trabalho_concluir"), 0)
            compare(Sistema.chamados("trabalho_gerente_concluir"), 0)

            q.funcao()
            compare(janela.voltas, 1)
        }
    }

    function test_c9_22b_caixa_fecha_painel_e_seta_antes_de_600ms() {
        tela.trabalhoDesativadoId = "trab-bia"
        fechar.abrirCom({ contado: "30,00", obs: "", chave: "k-bia" })
        contagem.fixarInicioDesativado()

        contado.texto = "80,00"
        contagem.mudou()
        verify(contagem.espera.running)

        fechar.close()

        compare(fechar.fechadas, 1)
        verify(contagem.falhou)
        verify(!contagem.espera.running)
        verify(aviso.todos.some(x => x.includes("contagem original")),
               "o aviso aparece fora do painel fechado")
        compare(contado.texto, "80,00")
        compare(fechar.chave, "k-bia")
        compare(janela.voltas, 0)
        compare(janela.confirmacoes.length, 0)

        tela.aoEscCaixa(true)

        compare(janela.voltas, 0)
        compare(janela.confirmacoes.length, 1)
        const q = janela.confirmacoes[0]
        compare(q.textoBotao, "Descartar alterações e voltar",
                "a seta reconhece o trabalho do gerente")
        compare(q.textoManter, "Ficar nesta tela")
        compare(q.tipo, "perigo")
        verify(q.mensagem.includes("serão perdidas"))
        compare(Sistema.chamados("trabalho_guardar"), 0)
        compare(Sistema.chamados("trabalho_concluir"), 0)
        compare(Sistema.chamados("trabalho_gerente_concluir"), 0)

        // A pessoa ficou na tela e reabriu o painel.
        dialogo.visible = false
        fechar.abrirCom()
        compare(contado.texto, "80,00")
        compare(fechar.chave, "k-bia")
        compare(janela.voltas, 0)

        tela.aoEscCaixa(false)
        compare(janela.confirmacoes.length, 2)
        janela.confirmacoes[1].funcao()
        compare(janela.voltas, 1)
    }

    function test_c9_22b_caixa_reabre_vazio_com_a_mesma_chave() {
        tela.trabalhoDesativadoId = "trab-bia"
        fechar.abrirCom({ contado: "30,00", obs: "", chave: "k-bia" })
        contagem.fixarInicioDesativado()

        contado.texto = ""
        obs.texto = ""
        contagem.mudou()
        verify(!tela.alterado)
        verify(contagem.espera.running)
        fechar.close()

        verify(contagem.falhou, "apagar a contagem também altera o retrato")
        verify(!contagem.espera.running)
        fechar.abrirCom()
        compare(contado.texto, "")
        compare(obs.texto, "")
        compare(fechar.chave, "k-bia",
                "reabrir o painel vazio conserva a identidade do trabalho")

        // A pessoa desfez a alteração. O retrato voltou a ser o original.
        contado.texto = "30,00"
        contagem.mudou()
        tela.aoEscCaixa(false)
        verify(!contagem.falhou)
        verify(!contagem.espera.running)
        compare(janela.voltas, 0)
        compare(janela.confirmacoes.length, 1)
        compare(janela.confirmacoes[0].textoBotao, "Manter e voltar")
        compare(Sistema.chamados("trabalho_guardar"), 0)
        compare(Sistema.chamados("trabalho_concluir"), 0)
        compare(Sistema.chamados("trabalho_gerente_concluir"), 0)
        janela.confirmacoes[0].funcao()
        compare(janela.voltas, 1)
    }

    function test_c9_22b_caixa_proprio_pergunta_quando_guardar_falha() {
        Sistema.conflito = false
        Sistema.gerente = "trabalho_guardar"
        tela.guia = ({ requisito: "caixa.aberto" })
        janela.guiaAtiva = true
        fechar.abrirCom({ contado: "80,00", obs: "Conferir", chave: "k-caixa" })
        contagem.mudou()
        fechar.close()

        verify(contagem.falhou)
        verify(aviso.todos.some(x => x.includes("Não foi possível guardar a contagem")),
               "a falha da contagem própria também fica visível")
        compare(contado.texto, "80,00")
        compare(obs.texto, "Conferir")

        tela.aoEscCaixa(true)

        compare(Sistema.chamados("trabalho_guardar"), 2)
        compare(janela.voltas, 0)
        compare(janela.guiasConcluidas.length, 0)
        compare(janela.confirmacoes.length, 1)
        const q = janela.confirmacoes[0]
        compare(q.textoBotao, "Voltar sem guardar")
        compare(q.textoManter, "Ficar nesta tela")
        compare(q.tipo, "perigo")
        verify(q.mensagem.includes("serão perdidas"))
        compare(fechar.chave, "k-caixa")
        q.funcao()
        compare(janela.voltas, 0)
        compare(janela.guiasConcluidas.length, 1)
        compare(janela.guiasConcluidas[0], false)
    }

    // ---- Revisão 12, §4 ----
    function test_c9_excecao_de_uma_tela_nao_interrompe_fechamento() {
        telaAlterada.falhar = false
        pilha.itens = [telaAlterada, telaQueLanca]

        const ev = { accepted: true }
        let resultado = true
        let escapou = false
        try {
            resultado = janela.tentarFecharJanela(ev)
        } catch (e) {
            escapou = true
        }

        verify(!escapou, "a exceção da consulta não pode escapar do fechamento")
        verify(!resultado)
        verify(!ev.accepted)
        compare(telaQueLanca.consultas, 1)
        compare(telaAlterada.vezes, 1)
        compare(telaQueLanca.guardas, 1)
        compare(janela.confirmacoes.length, 1)
        const q = janela.confirmacoes[0]

        compare(q.textoBotao, "Fechar sem guardar")
        verify(q.mensagem.includes("conferir"))
        verify(!q.mensagem.includes("detalhe interno"))
        verify(!q.mensagem.includes("já está guardado"))
        compare(esperaFechar.inicios, 0)
        compare(Sistema.chamados("trabalho_fechamento_avaliar"), 0)

        q.funcao()

        compare(janela.confirmacoes.length, 1)
        compare(telaQueLanca.consultas, 1, "a perda aceita não repete a consulta")
        compare(telaAlterada.vezes, 1)
        compare(telaQueLanca.guardas, 1)
        compare(esperaFechar.inicios, 1)
        verify(fechando.visible)
        verify(!janela.perdaAceitaAoFechar)
        const avaliacao = Sistema.dadosDe("trabalho_fechamento_avaliar")
        compare(avaliacao.length, 1)
        verify(!avaliacao[0].temRascunhoAberto)
        compare(avaliacao[0].telaAtiva, "")
    }

    // ---- 3.2 ----
    function test_32_a_trocar_de_usuario_pergunta_o_que_se_perde() {
        pilha.itens = [telaQueFalha]
        janela.trocarUsuario()
        compare(janela.confirmacoes.length, 1, "3.2: a falha ao guardar vira uma pergunta, em vez de prender a pessoa")
        compare(janela.confirmacoes[0].titulo, "Alterações não guardadas")
        compare(janela.confirmacoes[0].textoBotao, "Trocar sem guardar")
        compare(Sistema.chamados("sair"), 0, "antes da resposta, ninguém sai")
        janela.confirmacoes[0].funcao()
        compare(Sistema.chamados("sair"), 1, "com a perda aceita, a troca acontece")
        compare(janela.trocas[0], "TelaEntrar")
        compare(telaQueFalha.vezes, 1, "a perda aceita não tenta guardar de novo")
    }
    // Abrir a busca não desfaz a tela: a pergunta não diz que o preenchimento se perde ao abri-la.
    function test_32_a_a_busca_pergunta_sem_assustar() {
        pilha.currentItem = telaQueFalha
        pilha.itens = [telaQueFalha]
        janela.abrirBuscaLivreF11()
        compare(janela.confirmacoes.length, 1)
        compare(janela.confirmacoes[0].titulo, "Alterações não guardadas")
        compare(janela.confirmacoes[0].mensagem, "Parte do preenchimento não pôde ser guardada nos Rascunhos. Ela continua nesta tela "
                + "enquanto você busca, e só se perde se o computador desligar antes.")
        compare(janela.confirmacoes[0].textoBotao, "Abrir sem guardar")
    }
    function test_32_b_fechar_pergunta_e_segue_com_a_perda_aceita() {
        pilha.itens = [telaQueFalha]
        janela.fecharComBackup()
        compare(janela.confirmacoes.length, 1, "3.2: o fechar pergunta o que se perde")
        compare(janela.confirmacoes[0].textoBotao, "Fechar sem guardar")
        verify(!fechando.visible)
        compare(esperaFechar.inicios, 0)
        janela.confirmacoes[0].funcao()
        verify(fechando.visible, "com a perda aceita, o fechamento segue")
        compare(esperaFechar.inicios, 1)
    }
    function test_32_c_o_x_da_janela_fecha_de_verdade() {
        pilha.itens = [telaQueFalha]
        const ev = { accepted: true }
        verify(!janela.tentarFecharJanela(ev))
        verify(!ev.accepted, "não fecha antes da resposta")
        compare(janela.confirmacoes.length, 1, "3.2: o X da janela pergunta o que se perde")
        compare(janela.confirmacoes[0].textoBotao, "Fechar sem guardar")
        janela.confirmacoes[0].funcao()
        compare(janela.confirmacoes.length, 1, "aceita a perda, a janela não pergunta de novo")
        verify(fechando.visible, "o fechamento seguiu até o fim")
        compare(esperaFechar.inicios, 1)
        compare(telaQueFalha.vezes, 1)
        verify(!janela.perdaAceitaAoFechar, "a perda aceita vale só para esse fechamento")
    }
    function test_32_f_perda_aceita_nao_vira_trabalho_guardado() {
        pilha.itens = [telaAlterada]
        const ev = { accepted: true }
        verify(!janela.tentarFecharJanela(ev))
        compare(janela.confirmacoes.length, 1)
        compare(janela.confirmacoes[0].textoBotao, "Fechar sem guardar")
        janela.confirmacoes[0].funcao()
        compare(janela.confirmacoes.length, 1,
                "r25 S7: aceita a perda, nenhuma pergunta diz que o preenchimento das Etiquetas está guardado")
        verify(fechando.visible, "o fechamento seguiu até o fim")
        compare(esperaFechar.inicios, 1)
        const av = Sistema.dadosDe("trabalho_fechamento_avaliar")
        compare(av.length, 1)
        verify(!av[0].temRascunhoAberto)
        compare(av[0].telaAtiva, "")
    }
    function test_32_g_guarda_perda_aceita_com_gravacao_em_curso_ainda_pergunta() {
        pilha.itens = [telaAlterada]
        janela.comandoCriticoSimulado = "venda_concluir"
        janela.tentarFecharJanela({ accepted: true })
        janela.confirmacoes[0].funcao()
        compare(janela.confirmacoes.length, 2, "a gravação em curso continua sendo perguntada")
        compare(janela.confirmacoes[1].titulo, "Uma gravação importante está terminando")
        verify(!fechando.visible)
        janela.confirmacoes[1].funcao()
        verify(fechando.visible)
        compare(janela.confirmacoes.length, 2)
    }
    function test_32_h_guarda_sem_perda_o_rascunho_guardado_continua_avisado() {
        telaAlterada.falhar = false
        pilha.itens = [telaAlterada]
        const ev = { accepted: true }
        verify(!janela.tentarFecharJanela(ev))
        compare(janela.confirmacoes.length, 1)
        compare(janela.confirmacoes[0].titulo, "Fechar o Rustinho com trabalho em andamento?")
        compare(janela.confirmacoes[0].textoBotao, "Guardar e sair")
        verify(Sistema.dadosDe("trabalho_fechamento_avaliar")[0].temRascunhoAberto)
        compare(Sistema.dadosDe("trabalho_fechamento_avaliar")[0].telaAtiva, "Etiquetas")
    }
    function test_32_d_guarda_a_pergunta_da_propria_tela_conduz() {
        pilha.itens = [telaComPergunta]
        janela.trocarUsuario()
        compare(janela.confirmacoes.length, 1, "só a pergunta da tela, sem a geral por cima")
        compare(janela.confirmacoes[0].titulo, "Carrinho alterado")
        compare(Sistema.chamados("sair"), 0)
        dialogo.visible = false   // a pessoa respondeu "Ficar nesta tela"
        janela.fecharComBackup()
        compare(janela.confirmacoes.length, 2)
        compare(janela.confirmacoes[1].titulo, "Carrinho alterado")
        verify(!fechando.visible)
    }
    function test_32_e_guarda_sem_falha_segue_direto() {
        janela.trocarUsuario()
        compare(janela.confirmacoes.length, 0)
        compare(Sistema.chamados("sair"), 1)
    }

    // ---- 2.2.B ----
    function test_22b_gerente_conferindo_o_trabalho_de_um_desativado() {
        rascunhoReal.desativadoId = "trab-d"
        if (typeof rascunhoReal.fixarInicioDesativado === "function")
            rascunhoReal.fixarInicioDesativado()
        pilha.itens = [telaComDesativado]
        verify(janela.guardarRascunhosDaPilha(), "sem mudança, não há o que perder")
        verify(!rascunhoReal.falhou)
        caso.retratoAtual = ({ contado: "80,00", obs: "" })
        verify(!janela.guardarRascunhosDaPilha(), "2.2.B: a mudança que não pode ser guardada não passa por guardada")
        verify(rascunhoReal.falhou)
        compare(rascunhoReal.status, "Alterações deste trabalho não podem ser guardadas")
        janela.trocarUsuario()
        compare(janela.confirmacoes.length, 1, "a saída avisa da perda")
        compare(Sistema.chamados("sair"), 0)
        compare(Sistema.chamados("trabalho_guardar"), 0, "o trabalho do desativado nunca é regravado")
    }

    // ---- 3.3 ----
    function test_33_a_caixa_o_proximo_fechamento_e_outro_trabalho() {
        tela.trabalhoDesativadoId = "trab-d"
        fechar.efetivar()
        compare(Sistema.dadosDe("caixa_fechar")[0].trabalhoId, "trab-d")
        rascunho.rascunhoId = "trab-novo"
        fechar.efetivar()
        compare(Sistema.dadosDe("caixa_fechar").length, 2)
        compare(Sistema.dadosDe("caixa_fechar")[1].trabalhoId, "trab-novo",
                "3.3: depois de concluído, o trabalho do desativado não volta no próximo fechamento")
    }
    function test_33_b_devolucao_a_proxima_e_outro_trabalho() {
        telaDev.trabalhoDesativadoId = "trab-d"
        telaDev.devolver(false)
        compare(Sistema.dadosDe("devolucao_gravar")[0].trabalhoId, "trab-d")
        rascunho.rascunhoId = "trab-novo"
        telaDev.devolver(false)
        compare(Sistema.dadosDe("devolucao_gravar").length, 2)
        compare(Sistema.dadosDe("devolucao_gravar")[1].trabalhoId, "trab-novo",
                "3.3: depois de concluída, a devolução do desativado não volta na próxima")
    }

    // ---- 3.4 ----
    function test_34_a_chamarGerente_leva_a_versao_vista() {
        Api.lembrarResumo({ id: "trab-peca", resumoSha256: "visto-1" }, true)
        Sistema.gerente = "produto_salvar"
        let resposta = null
        janela.chamarGerente("produto_salvar", { trabalhoId: "trab-peca", nome: "Filtro" }, r => { resposta = r }, "k-g")
        verify(pedirGerente.dados !== null, "pediu a senha do gerente")
        compare(pedirGerente.dados.resumoEsperado, "visto-1",
                "3.4: o pedido que o gerente autoriza já leva a versão vista do trabalho")
        Sistema.gerente = ""
        pedirGerente.sim()
        compare(Sistema.dadosDe("produto_salvar").length, 2)
        compare(Sistema.dadosDe("produto_salvar")[1].resumoEsperado, "visto-1")
        verify(resposta && resposta.ok)
    }
    function test_34_b_chamarGerenteDemorado_leva_a_versao_vista() {
        Api.lembrarResumo({ id: "trab-peca", resumoSha256: "visto-2" }, true)
        janela.chamarGerenteDemorado("produto_salvar", { trabalhoId: "trab-peca" }, "Espere…", r => {}, "k-d")
        const enviados = Sistema.dadosDe("demorado:produto_salvar")
        Sistema.terminou(Sistema.pedidos, '{"ok": true, "dados": null}')
        compare(enviados.length, 1)
        compare(enviados[0].resumoEsperado, "visto-2", "3.4: o pedido demorado também leva a versão vista")
    }

    // ---- 2.2.A ----
    function guardarComConflito() {
        return Api.chamar("trabalho_guardar", { id: "trab-v", tipo: "vender", alvoId: "", titulo: "Venda",
                                                estado: caso.estadoV, chaveOperacao: "" })
    }
    function test_22a_a_copia_retirada_nao_e_prometida() {
        let r = caso.guardarComConflito()
        compare(Sistema.copias, 1)
        verify(r.erro.indexOf("outro rascunho") >= 0)
        // A cópia foi retirada em outro lugar: o núcleo não a acha mais.
        r = caso.guardarComConflito()
        compare(Sistema.copias, 2, "2.2.A: a cópia retirada não é prometida; guarda-se outra")
        verify(r.erro.indexOf("outro rascunho") >= 0)
    }
    function test_22a_b_guarda_a_copia_igual_nao_se_repete() {
        caso.guardarComConflito()
        Sistema.abrir = ({ "copia-1": { resumo: { id: "copia-1", resumoSha256: "r-1" },
                                        estado: { origemTrabalhoId: "trab-v", carrinho: [{ quantidade: "2" }] } } })
        const r = caso.guardarComConflito()
        compare(Sistema.copias, 1, "a cópia que ainda existe igual não se repete")
        verify(r.erro.indexOf("outro rascunho") >= 0)
    }
    function test_22a_c_copia_alterada_em_outro_lugar() {
        caso.guardarComConflito()
        Sistema.abrir = ({ "copia-1": { resumo: { id: "copia-1", resumoSha256: "r-9" },
                                        estado: { origemTrabalhoId: "trab-v", carrinho: [{ quantidade: "5" }] } } })
        caso.guardarComConflito()
        compare(Sistema.copias, 2, "2.2.A: a cópia alterada em outro lugar não guarda esta edição; guarda-se outra")
    }

    // ---- 2.3.B ----
    function test_23b_a_desmarcar_tudo_com_o_cliente_aberto_guarda() {
        Sistema.conflito = false
        tela.clienteId = "c1"; tela.conta = ({ nome: "Cliente Um", revisaoBase: "" })
        tela.rascunhoId = "trab-r"; tela.marcadas = []
        const guardou = tela.guardarRascunhoAgora()
        compare(Sistema.chamados("trabalho_concluir"), 0, "2.3.B: desmarcar por um momento não encerra a operação")
        compare(tela.rascunhoId, "trab-r")
        verify(guardou, "o retrato vazio com o cliente aberto é guardado")
        compare(Sistema.dadosDe("trabalho_guardar")[0].id, "trab-r")
        compare(Sistema.dadosDe("trabalho_guardar")[0].estado.marcadas.length, 0)
    }
    function test_23b_b_reabrir_o_pagamento_mantem_a_chave() {
        tela.clienteId = "c1"; tela.rascunhoId = "trab-r"; pagar.chave = "k-op"
        pagar.abrirCom()
        compare(pagar.chave, "k-op", "2.3.B: o mesmo recebimento guardado conserva a chave")
        tela.rascunhoId = ""; tela.origemTrabalhoId = ""
        pagar.abrirCom()
        verify(pagar.chave !== "k-op" && pagar.chave !== "", "operação nova, chave nova")
    }
    function test_23b_c_trocar_de_cliente_sem_nada_escolhido() {
        Sistema.conflito = false
        tela.clienteId = "c1"; tela.conta = ({ nome: "Cliente Um" })
        tela.rascunhoId = "trab-r"; tela.marcadas = []; pagar.chave = "k-op"
        tela.abrirCliente("c2")
        compare(Sistema.chamados("trabalho_concluir"), 1, "2.3.B: o rascunho vazio do cliente anterior sai")
        compare(tela.rascunhoId, "", "o próximo cliente é outra operação")
        compare(pagar.chave, "")
        compare(tela.clienteId, "c2")
    }
    function test_23b_d_trocar_de_cliente_guarda_o_escolhido() {
        Sistema.conflito = false
        tela.clienteId = "c1"; tela.conta = ({ nome: "Cliente Um" })
        tela.rascunhoId = "trab-r"; tela.marcadas = ["p1"]; pagar.chave = "k-op"
        tela.abrirCliente("c2")
        const g = Sistema.dadosDe("trabalho_guardar")
        compare(g.length, 1, "2.3.B: o escolhido do cliente anterior fica nos Rascunhos")
        compare(g[0].id, "trab-r")
        compare(g[0].estado.clienteId, "c1")
        compare(g[0].estado.marcadas[0], "p1")
        compare(tela.rascunhoId, "", "o próximo cliente é outra operação")
        compare(pagar.chave, "")
        compare(tela.clienteId, "c2")
    }
}
"""


def runner():
    for c in [os.environ.get("RUSTINHO_QMLTESTRUNNER", ""), "/usr/lib/qt6/bin/qmltestrunner",
              shutil.which("qmltestrunner6") or "", shutil.which("qmltestrunner") or ""]:
        if c and os.access(c, os.X_OK):
            return c
    sys.exit("falta o qmltestrunner do Qt 6")


def ler(*partes):
    return open(os.path.join(RAIZ, *partes), encoding="utf-8").read()


def funcao(texto, nome, recuo, novo, opcional=False):
    """A função `nome` com o recuo `recuo` no arquivo, com o recuo trocado por `novo`."""
    pad = " " * recuo
    m = re.search(r"^" + pad + r"function " + nome + r"\([^)]*\) \{\n.*?^" + pad + r"\}\n", texto, re.S | re.M)
    if not m:
        if opcional:
            return ""
        sys.exit(f"não achei a função {nome}")
    return "\n".join((" " * novo + ln[recuo:]) if ln.startswith(pad) else ln for ln in m.group(0).splitlines())


def main():
    main_qml = ler("app", "qml", "Main.qml")
    caixa = ler("app", "qml", "TelaCaixa.qml")
    devolucao = ler("app", "qml", "TelaDevolucao.qml")
    receber = ler("app", "qml", "TelaReceber.qml")
    funcoes_main = "\n".join(
        [funcao(main_qml, "guardarAntesDeSair", 4, 8, opcional=True)]
        + [funcao(main_qml, n, 4, 8) for n in
           ("trocarUsuario", "guardarRascunhosDaPilha", "telaComRascunhoNaPilha", "temMudancaSemSalvarNaPilha",
            "fechamentoComOperacaoRodando", "fecharComBackup", "abrirBuscaLivreF11", "tentarFecharJanela", "formaErradaGerente",
            "chamarGerente", "chamarGerenteDemorado", "avisar",
            "confirmarSaidaTrabalhoDesativado")])

    # Em 76b9d5ac a ativação ainda é um bloco do StackView. Para a prova de antes,
    # só lhe damos um nome, conservando integralmente o corpo antigo.
    ativacao = funcao(receber, "aoAtivar", 4, 8, opcional=True)
    if ativacao:
        if not re.search(r"^    StackView\.onActivated: tela\.aoAtivar\(\)\s*$", receber, re.M):
            sys.exit("o StackView de Receber não chama aoAtivar")
    else:
        cabecalho = "    StackView.onActivated: {"
        if receber.count(cabecalho) != 1:
            sys.exit("não achei a ativação antiga de Receber")
        legado = receber.replace(cabecalho, "    function aoAtivar() {", 1)
        ativacao = funcao(legado, "aoAtivar", 4, 8)

    funcoes_receber = "\n".join(
        [funcao(receber, n, 4, 8) for n in
         ("coletarRetrato", "temRascunhoSignificativo", "guardarRascunhoAgora",
          "abrirCliente", "restaurarRetrato", "aoEsc")]
        + [funcao(receber, n, 4, 8, opcional=True) for n in
           ("encerrarRascunhoVazio", "retratoDaConferencia", "mudouNaConferencia", "preencherPagamento",
            "preencherDivida", "parcelasQueSairam", "avisoDoPagamento")]
        + [ativacao])

    efetivar = funcao(caixa, "efetivar", 8, 8)
    # A saída da tela usa a instância verdadeira de RascunhoDaTela da contagem.
    # O efetivar mantém o substituto antigo que serve aos testes 3.3.
    saidas_caixa = (funcao(caixa, "aoEsc", 4, 8)
                    .replace("function aoEsc(", "function aoEscCaixa(", 1)
                    .replace("rascunho.", "contagem."))

    # Copia também o handler antigo de uma linha ou o novo de várias linhas.
    # No harness, fechar.close() emite o sinal closed do próprio objeto.
    marca_fechar = "        id: fechar\n"
    if caixa.count(marca_fechar) != 1:
        sys.exit("não achei o painel de fechamento do Caixa")
    trecho_fechar = caixa.split(marca_fechar, 1)[1]
    inicio_closed = trecho_fechar.index("        onClosed: ")
    fim_closed = trecho_fechar.index("\n        contentItem:", inicio_closed)
    painel_caixa = (
        funcao(trecho_fechar, "abrirCom", 8, 8)
        + "\n" + trecho_fechar[inicio_closed:fim_closed]
    ).replace("rascunho.", "contagem.")
    funcoes_devolucao = "\n".join(funcao(devolucao, n, 4, 8) for n in ("entrada", "devolver"))
    # O abrirCom do pagamento (sem parâmetro); o do lançamento recebe a conta.
    m = re.search(r"^        function abrirCom\(\) \{\n.*?^        \}\n", receber, re.S | re.M)
    if not m:
        sys.exit("não achei o abrirCom do pagamento")
    abrir_com = m.group(0).rstrip("\n")
    teste = (TESTE.replace("%FUNCOES_MAIN%", funcoes_main).replace("%FUNCOES_RECEBER%", funcoes_receber)
             .replace("%EFETIVAR%", efetivar).replace("%FUNCOES_DEVOLUCAO%", funcoes_devolucao)
             .replace("%ABRIRCOM%", abrir_com)
             .replace("%SAIDAS_CAIXA%", saidas_caixa)
             .replace("%PAINEL_CAIXA%", painel_caixa))
    trocar_para = (
        funcao(main_qml, "trocarPara", 4, 8)
        .replace("pilha.", "pilhaTeste.")
        .replace("createObject(pilha,", "createObject(pilhaTeste,")
        .replace("movimento.", "movimentoTeste.")
        .replace("guia.", "guiaTeste.")
    )
    teste = teste.replace("%TROCAR_PARA%", trocar_para)
    xml = ler("app","qml","TelaPendenciasXml.qml")
    partes = re.findall(r"^    readonly property bool rascunhoFalhou: .+$",xml,re.M)
    partes += [funcao(xml,n,4,8,opcional=True) for n in
               ("guardarRascunhoAgora","sairDoAssistente")]
    partes += [funcao(xml,n,4,8) for n in ("guardarAgora","aoEsc")]
    partes.append(funcao(xml,"decisoesForaDoFiltro",4,8))
    for nome in ("contagem","restantes","trabalhoAcabou"):
        linha = re.findall(r"^    function "+nome+r"\(\) \{ .+ \}$",xml,re.M)
        if len(linha)!=1:
            raise RuntimeError(nome)
        partes.append("    "+linha[0].replace("contagem()", "contagemXml()"))
    teste = teste.replace("%XML%", "\n".join(partes).replace("rascunho.", "retratoXml."))
    vender = ler("app", "qml", "TelaVender.qml")
    prop = re.findall(r"^    readonly property bool painelSemRetrato: .+$", vender, re.M)
    teste = teste.replace("%VENDA%", ("    " + prop[0] + "\n" if prop else "") + "%VENDA%")
    teste = teste.replace("%VENDA%", "\n".join(funcao(vender,n,4,8) for n in
        ("resolverMudanca","guardarRascunhoAgora","aoEsc")))
    pasta = tempfile.mkdtemp(prefix="rustinho-rev11-qml-")
    try:
        mod = os.path.join(pasta, "rustinho")
        os.makedirs(mod)
        for nome in ("Api.qml", "ServicosDaTela.qml"):
            shutil.copy(os.path.join(RAIZ, "app", "base", nome), os.path.join(mod, nome))
        open(os.path.join(mod, "Sistema.qml"), "w", encoding="utf-8").write(SISTEMA)
        open(os.path.join(mod, "Tema.qml"), "w", encoding="utf-8").write(TEMA)
        open(os.path.join(mod, "qmldir"), "w", encoding="utf-8").write(
            "module rustinho\nsingleton Sistema 1.0 Sistema.qml\nsingleton Api 1.0 Api.qml\n"
            "singleton Tema 1.0 Tema.qml\nsingleton ServicosDaTela 1.0 ServicosDaTela.qml\n")
        # O RascunhoDaTela de verdade, ao lado do teste (o QML acha os tipos da própria pasta).
        shutil.copy(os.path.join(RAIZ, "app", "qml", "RascunhoDaTela.qml"), os.path.join(pasta, "RascunhoDaTela.qml"))
        origem_copias = os.path.join(RAIZ, "app", "qml", "CopiasDeTrabalho.qml")
        if os.path.exists(origem_copias):
            shutil.copy(origem_copias, os.path.join(pasta, "CopiasDeTrabalho.qml"))
            teste = teste.replace("%POLITICA_COPIAS%", """
    CopiasDeTrabalho {
        id: politicaCopias
        executar: (comando, dados) => Api.executarDireto(comando, dados)
        lembrar: item => Api.lembrarResumo(item, true)
        Component.onCompleted: {
            Api.tratarRespostaTrabalho = (comando, dados, resposta) =>
                politicaCopias.tratarResposta(comando, dados, resposta)
        }
    }
""")
        else:
            teste = teste.replace("%POLITICA_COPIAS%", "")
        with open(os.path.join(pasta, "TelaC9Boa.qml"), "w", encoding="utf-8") as f:
            f.write("import QtQuick\nItem { property string marca: \"\" }\n")
        entrada = os.path.join(pasta, "tst_rev11.qml")
        open(entrada, "w", encoding="utf-8").write(teste)
        r = subprocess.run([runner(), "-import", pasta, "-input", entrada],
                           env=dict(os.environ, QT_QPA_PLATFORM="offscreen"), capture_output=True, text=True,
                           errors="replace")
        print(r.stdout + r.stderr)
        sys.exit(r.returncode)
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    main()
