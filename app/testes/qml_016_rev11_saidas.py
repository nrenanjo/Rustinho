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
            if (d.id && conflito)
                return JSON.stringify({ ok: false, erro: "Este trabalho mudou em outro caixa.", campo: "resumoEsperado" })
            if (!d.id)
                copias += 1
            return JSON.stringify({ ok: true, dados: { id: d.id || ("copia-" + copias), resumoSha256: "r-" + copias,
                                                       guardadoHora: "10:00" } })
        }
        if (comando === "trabalho_abrir")
            return JSON.stringify({ ok: true, dados: abrir[d.id] === undefined ? null : abrir[d.id] })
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

    // ---- a janela (Main.qml) ----
    Item {
        id: janela
        property var estado: ({ usuario: { gerente: false }, primeiraVez: false })
        property var confirmacoes: []
        property var trocas: []
        property int voltas: 0
        property bool fecharSemBackup: false
        property string erroGeral: ""
        property bool podeFechar: false
        property string comandoCriticoSimulado: ""
        property var avaliacaoFechamentoAtual: null
        property bool perdaAceitaAoFechar: false
        property var fechamentos: []
        function confirmar(titulo, mensagem, textoBotao, funcao, tipo) {
            confirmacoes.push({ titulo: titulo, mensagem: mensagem, textoBotao: textoBotao, funcao: funcao, tipo: tipo })
            dialogo.visible = true
        }
        function atualizarEstado() {}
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
        function carregarConta() { contasCarregadas += 1 }
%FUNCOES_RECEBER%
    }
    // TelaCaixa
    QtObject {
        id: fechar
        property string chave: "k-fechar"
        property int fechadas: 0
        function close() { fechadas += 1 }
%EFETIVAR%
    }
    QtObject { id: contado; property string texto: "50,00"; property string erro: "" }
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
        property string chave: ""
        property string erro: ""
        property string forma: "dinheiro"
        property var calc: null
        function atualizar() {}
        function open() { opened = true }
%ABRIRCOM%
    }
    QtObject { id: lancar; property bool opened: false; property string cliente: ""; property string clienteNome: ""; property string chave: "" }
    QtObject { id: timerRascunhoReceber; function stop() {} }
    QtObject { id: lista; property int currentIndex: -1 }
    QtObject { id: rolagemPagar; property real contentY: 0 }
    QtObject { id: chequesReceber; function limpar() {} }
    QtObject { id: busca; property string texto: "" }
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

    function initTestCase() { tela.janela = janela }

    function init() {
        Api.confirmarEntrega(); wait(0)
        Api._pendentes = ({}); Api._resumosTrabalho = ({}); Api._copiasTrabalho = ({})
        Sistema.limpar()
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
            "fechamentoComOperacaoRodando", "fecharComBackup", "tentarFecharJanela", "formaErradaGerente",
            "chamarGerente", "chamarGerenteDemorado", "avisar")])
    funcoes_receber = "\n".join(
        [funcao(receber, n, 4, 8) for n in
         ("coletarRetrato", "temRascunhoSignificativo", "guardarRascunhoAgora", "abrirCliente")]
        + [funcao(receber, "encerrarRascunhoVazio", 4, 8, opcional=True)])
    efetivar = funcao(caixa, "efetivar", 8, 8)
    funcoes_devolucao = "\n".join(funcao(devolucao, n, 4, 8) for n in ("entrada", "devolver"))
    # O abrirCom do pagamento (sem parâmetro); o do lançamento recebe a conta.
    m = re.search(r"^        function abrirCom\(\) \{\n.*?^        \}\n", receber, re.S | re.M)
    if not m:
        sys.exit("não achei o abrirCom do pagamento")
    abrir_com = m.group(0).rstrip("\n")
    teste = (TESTE.replace("%FUNCOES_MAIN%", funcoes_main).replace("%FUNCOES_RECEBER%", funcoes_receber)
             .replace("%EFETIVAR%", efetivar).replace("%FUNCOES_DEVOLUCAO%", funcoes_devolucao)
             .replace("%ABRIRCOM%", abrir_com))
    pasta = tempfile.mkdtemp(prefix="rustinho-rev11-qml-")
    try:
        mod = os.path.join(pasta, "rustinho")
        os.makedirs(mod)
        shutil.copy(os.path.join(RAIZ, "app", "base", "Api.qml"), os.path.join(mod, "Api.qml"))
        open(os.path.join(mod, "Sistema.qml"), "w", encoding="utf-8").write(SISTEMA)
        open(os.path.join(mod, "Tema.qml"), "w", encoding="utf-8").write(TEMA)
        open(os.path.join(mod, "qmldir"), "w", encoding="utf-8").write(
            "module rustinho\nsingleton Sistema 1.0 Sistema.qml\nsingleton Api 1.0 Api.qml\n"
            "singleton Tema 1.0 Tema.qml\n")
        # O RascunhoDaTela de verdade, ao lado do teste (o QML acha os tipos da própria pasta).
        shutil.copy(os.path.join(RAIZ, "app", "qml", "RascunhoDaTela.qml"), os.path.join(pasta, "RascunhoDaTela.qml"))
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
