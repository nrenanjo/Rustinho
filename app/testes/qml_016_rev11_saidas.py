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
    signal consultado(string canal, int pedido, string resposta)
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
        if (comando === "lembranca_ler")
            return JSON.stringify({ok:true, dados:{de:"ana",estado:null}})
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
    visible: true
    property var retratoAtual: ({})
    readonly property var estadoV: ({ carrinho: [{ quantidade: "2" }] })
%POLITICA_COPIAS%

    // ---- a janela (Main.qml) ----
    Item {
        id: janela
        property var janelinhasAbertas: []
        property var estado: ({ usuario: { gerente: false }, primeiraVez: false })
        property var copiasDeTrabalho: typeof politicaCopias === "undefined" ? null : politicaCopias
        property var confirmacoes: []
        property var trocas: []
        property var entradas: []
        function entrou(dados) { entradas.push({ n: arguments.length, dados: dados }) }
        property var avisoDeNuvem: null
        function confirmarComOutro(titulo, mensagem, botao, salvar, outro, escolher, desistir) {
            avisoDeNuvem = { outro, desistir }
        }
        property int voltas: 0
        property var destinos: []
        property var fichaConferida: null
        function reavaliarValidacaoProgressiva(ficha) { fichaConferida = ficha }
        property var consultas: []
        property bool liberaAba: false
        property bool consultaBackup: false
        function podeGerente(acao, consulta, semRenovar) {
            return acao === "configuracoes" || (acao === "comissao" && liberaAba)
                   || (acao === "backup" && consulta && consultaBackup)
        }
        function comGerente(acao, depois, desistiu) {
            consultas.push(acao)
            if (podeGerente(acao)) depois()
            else if (desistiu) desistiu()
        }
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
        property bool temJanelinhaAberta: false
        property var orientacoes: []
        property var aoVoltarDaGuia: null
        function guiar(campo, motivo, depois) {
            orientacoes.push(campo)
            aoVoltarDaGuia = depois
            return true
        }
        property var guiasConcluidas: []
        function concluirGuia(satisfeito) { guiasConcluidas.push(satisfeito) }
        function limparBuscaAntes(daSeta) { return false }
        function confirmarComManter(titulo, mensagem, textoBotao, funcao, tipo, textoManter) {
            confirmar(titulo, mensagem, textoBotao, funcao, tipo)
            confirmacoes[confirmacoes.length - 1].textoManter = textoManter
        }
        function trocarPara(nome) { trocas.push(nome) }
        function voltar() { voltas += 1 }
        function abrir(nome, props) { trocas.push(nome); destinos.push([nome, props]) }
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
    QtObject {
        id: espera
        property bool visible: false
        property bool running: false
        function stop() { running = false }
    }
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
    // Sem o abismo servindo, o avisar() do Main usa o cartão.
    property bool abismoServe: false
    QtObject { id: filaDoAbismo; property int total: 0 }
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

    // C7. Os trechos reais não podem contar com a janela do contexto do teste.
    RascunhoDaTela { id: semJanela; temOQueGuardar: function() { return false } }
    RascunhoDaTela { id: abertura; tipo: "janelinha"; alvo: () => "caixa_abrir" }
    TelaAvulsa { id: avulsa; rascunho: semJanela }

    EntradaAvulsa { id: acessoAvulso }
    function test_c5_entrada() {
        janela.entradas = []
        acessoAvulso.ultimaLembranca = {}
        acessoAvulso.entrar()
        verify(acessoAvulso.pedidoAperto > 0)
        Sistema.terminou(acessoAvulso.pedidoAperto, JSON.stringify({ok:true, dados:{usuario:"teste"}}))
        compare(janela.entradas,[{n:1, dados:{usuario:"teste"}}])
        compare(acessoAvulso.ultimaLembranca,null)
    }
    function test_c5_cadastro() {
        janela.entradas = []
        const dados = {usuario:"teste", codigoPendente:true}
        acessoAvulso.ultimaLembranca = {}
        acessoAvulso.depoisDeComecar({ok:true, dados:dados})
        compare(janela.entradas,[{n:1, dados:dados}])
        compare(acessoAvulso.ultimaLembranca,null)
    }
    function test_c5_juntar() {
        acessoAvulso.procurando = true
        acessoAvulso.desistir()
        verify(!acessoAvulso.procurando)
        compare(Sistema.chamados("sync_desistir_juntar"),1)
        compare(janela.trocas,["TelaBoasVindas"])
    }
    function test_c5_usuarios() {
        acessoAvulso.aoEsc(true)
        compare(janela.voltas,1)
    }
    function test_c5_codigo() {
        acessoAvulso.dados = "teste"
        acessoAvulso.salvar("pasta",false,{situacao:"nuvem"})
        compare(acessoAvulso.dados,"teste")
        compare(janela.avisoDeNuvem.outro,"Escolher outro lugar")
        janela.avisoDeNuvem.desistir()
        compare(acessoAvulso.dados,"")
        acessoAvulso.dados = "teste"
        acessoAvulso.salvar("pasta",false,{situacao:"salvo"})
        compare(acessoAvulso.dados,"")
        verify(aviso.todos.some(x=>x.includes("Imagem salva")))
    }

    StackView {
        id: pilhaConfig
        initialItem: ConfigAvulsa { id: configuracoes }
    }
    Component { id: porCima; Item {} }
    function test_c16_saida() {
        pilhaConfig.push(porCima, {}, StackView.Immediate)
        try {
            configuracoes.sairSemGerente()
            compare(janela.voltas,0)
        } finally {
            pilhaConfig.pop(StackView.Immediate)
        }
        configuracoes.sairSemGerente()
        compare(janela.voltas,1)
    }
    function test_c16_ficha() {
        configuracoes.marcarAlterado()
        compare(janela.fichaConferida,configuracoes)
    }
    function test_c16_mudancas_do_gerente() {
        const antes = janela.estado
        try {
            Sistema.gerente = "p4_mudancas_restantes"
            janela.estado = {usuario:{gerente:false}}
            configuracoes.carregarMudancas()
            compare(Sistema.chamados(Sistema.gerente),0)
            janela.estado = {usuario:{gerente:true}}
            configuracoes.carregarMudancas()
            compare(Sistema.chamados(Sistema.gerente),1)
        } finally {
            janela.estado = antes
        }
    }
    function test_c16_aba() {
        janela.consultas = []
        let recusas = 0
        const entrar = () => configuracoes.escolherSecao("comissao", () => recusas++)
        entrar()
        compare(recusas,1)
        compare(configuracoes.secao,"loja")
        verify(!configuracoes.verComissao)
        janela.liberaAba = true
        try {
            entrar()
            compare(janela.consultas,["comissao","comissao"])
            compare(configuracoes.secao,"comissao")
            verify(configuracoes.verComissao)
        } finally {
            janela.liberaAba = false
        }
    }
    // Dono, 29/12/2026: quem não é gerente troca entre as abas de todos; as outras não abrem nem pedem a senha.
    function test_c16_aba_sem_gerente() {
        const antes = [configuracoes.secao, configuracoes.verComissao]
        janela.consultas = []
        configuracoes.semGerente = true
        try {
            configuracoes.verComissao = false
            configuracoes.secao = "impressao"
            for (const id of ["comissao", "loja", "backup"]) {
                configuracoes.escolherSecao(id)
                compare(configuracoes.secao, "impressao")
            }
            configuracoes.escolherSecao("laya")
            compare(configuracoes.secao, "laya")
            verify(!configuracoes.verComissao)
            compare(janela.consultas, [])
        } finally {
            configuracoes.semGerente = false;
            [configuracoes.secao, configuracoes.verComissao] = antes
        }
    }
    function test_c16_avisar() {
        configuracoes.dizerErro(false,false,"Confira o campo")
        verify(aviso.todos.some(x=>x.includes("Confira o campo")))
    }
    function test_c16_convites() {
        Sistema.gerente = "p4_convites"
        configuracoes.verConvites()
        compare(pedirGerente.comando,"p4_convites")
        verify(!!pedirGerente.dados.chaveOperacao)
    }
    function test_c16_convite_demorado() {
        configuracoes.usarConvite()
        const d = Sistema.dadosDe("demorado:p4_aprovar_este_caixa")
        compare(d.length,1)
        compare(d[0].convite,"teste")
        compare(d[0].enderecos,"local")
        Sistema.terminou(Sistema.pedidos, '{"ok":false,"campo":"enderecos","erro":"Confira o endereço"}')
        tryCompare(configuracoes.enderecoDaLoja,"erro","Confira o endereço")
        compare(configuracoes.conviteRecebido.texto,"teste")
    }
    function test_c15_agora() {
        Sistema.gerente = "backup_agora"
        avulsa.agora()
        compare(pedirGerente.comando,"backup_agora")
        verify(!!pedirGerente.dados.chaveOperacao)
    }
    function test_c15_desligar() {
        Sistema.gerente = "backup_desligar_drive"
        avulsa.desligar()
        compare(Sistema.chamados("backup_desligar_drive"),0)
        compare(janela.confirmacoes.length,1)
        janela.confirmacoes[0].funcao()
        compare(pedirGerente.comando,"backup_desligar_drive")
    }
    function test_c15_restaurar_data() {
        return [{tag:"aceita",aceita:true},{tag:"recusada",aceita:false}]
    }
    function test_c15_restaurar(d) {
        const copia = {quando:"ontem",caminho:"copia-teste",nuvem:false}
        verify(avulsa.visible)
        janela.consultaBackup = false
        avulsa.perguntarRestaurar(copia)
        compare(janela.confirmacoes.length,0)
        janela.consultaBackup = true
        avulsa.conferencias = [{revisao:"anterior", origem:"copia"}]
        avulsa.gerentesDoReparo = ["anterior"]
        avulsa.conflitoNota = { revisao:"anterior" }
        avulsa.perguntarRestaurar(copia)
        compare(avulsa.pedirSenhaDe,null)
        compare(janela.confirmacoes.length,1)
        janela.confirmacoes[0].funcao()
        compare(avulsa.pedirSenhaDe,copia)
        compare(avulsa.conferencias.length,0)
        compare(avulsa.gerentesDoReparo.length,0)
        compare(avulsa.conflitoNota,null)
        janela.consultaBackup = false
        compare(Sistema.dadosDe("demorado:backup_restaurar").length,0)
        janela.trocas = []
        avulsa.restaurar(copia,"simulada")
        tryVerify(()=>Sistema.dadosDe("demorado:backup_restaurar").length===1)
        const dados = Sistema.dadosDe("demorado:backup_restaurar")[0]
        compare(dados.arquivo,"copia-teste")
        compare(dados.nuvem,false)
        compare(dados.senha,"simulada")
        if (!d.aceita) {
            Sistema.terminou(Sistema.pedidos, '{"ok":false,"campo":"senha","erro":"Senha recusada"}')
            tryVerify(()=>!avulsa.restaurando && avulsa.senhaOutra.erro==="Senha recusada")
            compare(avulsa.pedirSenhaDe,copia)
            compare(janela.trocas,[])
            avulsa.pedirSenhaDe = null
            return
        }
        Sistema.terminou(Sistema.pedidos, '{"ok":true,"dados":{"conferido":true}}')
        tryVerify(()=>janela.trocas.includes("TelaEntrar"))
        compare(avulsa.pedirSenhaDe,null)
        verify(!avulsa.restaurando)
    }
    function test_c14_ordens() {
        avulsa.busca.texto = "manter"
        try {
            avulsa.voltarOrdens(true)
            compare(janela.voltas, 1)
            compare(avulsa.busca.texto,"manter")
        } finally {
            avulsa.busca.texto = ""
        }
    }
    function test_c14_bloqueio() {
        janela.orientacoes = []
        avulsa.resolverBloqueioDoRascunho()
        compare(janela.orientacoes, ["requisito:caixas"])
        compare(avulsa.saida.aberta,false)
        compare(avulsa.saida.bloqueio,"Conferir")
        janela.aoVoltarDaGuia(false)
        verify(!avulsa.saida.aberta)
        compare(avulsa.saida.bloqueio,"Conferir")
        avulsa.saida.open()
        avulsa.resolverBloqueioDoRascunho()
        verify(!avulsa.saida.aberta)
        janela.aoVoltarDaGuia(true)
        verify(avulsa.saida.aberta)
        compare(avulsa.saida.bloqueio,"")
    }
    function test_c13_painel() {
        avulsa.voltarPainel()
        compare(janela.voltas, 1)
    }
    function test_c13_resumo() {
        janela.destinos = []
        avulsa.abrirResumo("compras", {periodo:"mes"}, "TelaCompras")
        compare(janela.destinos, [["TelaCompras", {periodo:"mes"}]])
    }
    function test_c13_erro_data() {
        return [{tag:"dre", comando:"dre_apurar", metodo:"carregarDre"},
                {tag:"indicadores", comando:"dre_indicadores", metodo:"carregarIndicadores"}]
    }
    function test_c13_erro(dado) {
        Sistema.gerente = dado.comando
        if (dado.tag === "indicadores")
            avulsa.r = {itens: [{nome:"anterior"}]}
        avulsa[dado.metodo]()
        verify(aviso.todos.some(x => x.includes("Peça ao gerente.")))
        if (dado.tag === "indicadores")
            compare(avulsa.r, null)
    }
    function test_c13_classificacao() {
        Sistema.gerente = "dre_classificacao_salvar"
        avulsa.salvarClassificacao()
        compare(pedirGerente.comando, "dre_classificacao_salvar")
        const chave = pedirGerente.dados.chaveOperacao
        verify(!!chave)
        compare(pedirGerente.dados, {categorias:[{id:"c",grupo:"g"}],confirmar:true,chaveOperacao:chave})
    }
    function test_c13_meta() {
        Sistema.gerente = "dre_meta_salvar"
        const pedir = () => avulsa.salvarMeta("mes","vendas","v","1,00",null)
        ServicosDaTela.desregistrar(janela)
        try {
            pedir()
            compare(Sistema.chamados("dre_meta_salvar"), 0)
        } finally {
            verify(ServicosDaTela.registrar(janela))
        }
        pedir()
        compare(pedirGerente.comando, "dre_meta_salvar")
        const chave = pedirGerente.dados.chaveOperacao
        verify(!!chave)
        compare(pedirGerente.dados, {periodo:"mes",indicador:"vendas",vendedorId:"v",valor:"1,00",chaveOperacao:chave})
    }
    function test_c12_financeiro() {
        avulsa.voltarFinanceiro(true)
        compare(janela.voltas, 1)
    }
    function test_c12_pagamentos() {
        Sistema.gerente = "painel_pagamentos"
        avulsa.carregarPagamentos()
        verify(aviso.todos.some(x => x.includes("Peça ao gerente.")))
    }
    function test_c12_cheque() {
        avulsa.desfazer({id:"cheque",numero:"1",situacao:"repassado"})
        compare(avulsa.conferencia.consultado, "cheque")
        compare(janela.confirmacoes.length, 1)
        compare(Sistema.chamados("cheque_desfazer"), 0)
        Sistema.gerente = "cheque_desfazer"
        janela.confirmacoes[0].funcao()
        compare(pedirGerente.comando, "cheque_desfazer")
        compare(pedirGerente.dados.id, "cheque")
    }
    function test_fin_v5_renomear_nao_reenvia_a_marcacao_da_lista() {
        Sistema.gerente = "categoria_salvar"
        avulsa.salvarCategoria({id:"a",nome:"Galpão",ativo:true},"Loja",true,null)
        compare(pedirGerente.comando,"categoria_salvar")
        compare(pedirGerente.dados.nomeVisto,"Galpão")
        verify(!("ativo" in pedirGerente.dados))
        compare(pedirGerente.dados.nome,"Loja")
    }
    function test_fin_v5_desativar_envia_a_nova_marcacao() {
        Sistema.gerente = "categoria_salvar"
        avulsa.salvarCategoria({id:"a",nome:"Galpão",ativo:true},"Galpão",false,null)
        compare(pedirGerente.dados.nomeVisto,"Galpão")
        compare(pedirGerente.dados.ativo,false)
    }
    function test_c12_cadastro_data() {
        return [{tag:"conta", metodo:"salvarConta", comando:"conta_loja_salvar"},
                {tag:"categoria", metodo:"salvarCategoria", comando:"categoria_salvar"},
                {tag:"comissao", metodo:"salvarComissao", comando:"comissao_fechar"}]
    }
    function test_c12_cadastro(dado) {
        Sistema.gerente = dado.comando
        const pedir = () => dado.metodo === "salvarCategoria"
            ? avulsa.salvarCategoria(null, "Teste", true, null) : avulsa[dado.metodo]()
        ServicosDaTela.desregistrar(janela)
        try {
            pedir()
            compare(Sistema.chamados(dado.comando), 0)
        } finally {
            verify(ServicosDaTela.registrar(janela))
        }
        pedir()
        compare(pedirGerente.comando, dado.comando)
        compare(Sistema.chamados(dado.comando), 1)
        if (dado.metodo === "salvarComissao") {
            compare(pedirGerente.dados.usuarioId, "vendedor")
            compare(pedirGerente.dados.conferido.comissao, "9,00")
        }
    }

    function test_c11_orcamento() {
        janela.destinos = []
        avulsa.abrir(-1)
        avulsa.abrir(0)
        compare(janela.destinos, [["TelaVenda", {vendaId:"orcamento"}]])
    }
    function test_c11_venda() {
        Sistema.gerente = "venda_abrir"
        avulsa.carregar()
        compare(janela.voltas, 1)
        verify(aviso.todos.some(x => x.includes("Peça ao gerente.")))
    }
    function test_c11_troca() {
        avulsa.voltarTroca(false)
        compare(janela.voltas, 1)
    }
    function test_c11_caixa_fechado_data() {
        return [{tag:"venda", metodo:"abrirReceber"}, {tag:"divida", metodo:"abrirPagamento"}]
    }
    function test_c11_caixa_fechado(dado) {
        janela.orientacoes = []
        janela.temJanelinhaAberta = true
        try {
            avulsa[dado.metodo]()
            compare(janela.orientacoes, [])
        } finally {
            janela.temJanelinhaAberta = false
        }
        avulsa[dado.metodo]()
        compare(janela.orientacoes, ["requisito:caixa.aberto"])
    }

    function test_c7_caixa() {
        avulsa.aoEsc(true)
        compare(janela.voltas, 1)
        avulsa.guia = ({ requisito: "caixa.aberto" })
        janela.guiaAtiva = true
        avulsa.aoEsc(false)
        compare(janela.guiasConcluidas, [false])
        compare(janela.voltas, 1)
    }
    function test_c7_etiq() {
        janela.destinos = []
        avulsa.verDuplicatas("P1", "")
        avulsa.abrirPeca("p")
        compare(janela.destinos, [["TelaDuplicatas", {alvo:"codigo:|P1|"}], ["TelaPeca", {produtoId:"p"}]])
    }
    function test_c7_devolucao() {
        Sistema.gerente = "devolucao_calcular"
        avulsa.recalcular()
        verify(aviso.todos.some(x => x.includes("Peça ao gerente.")))
    }
    function test_c7_xml() {
        avulsa.sairDoAssistente()
        compare(janela.voltas, 1)
    }
    function test_c7_rascunho() {
        semJanela.sair("", "")
        compare(janela.voltas, 1)
        ServicosDaTela.desregistrar(janela)
        try {
            semJanela.sair("", "")
            avulsa.abrirPeca("p")
            avulsa.sairDoAssistente()
            compare(janela.voltas, 1)
        } finally {
            verify(ServicosDaTela.registrar(janela))
        }
    }

    // ---- a tela (TelaCaixa e TelaReceber) ----
    Item {
        id: tela
        property var janela: null
        property alias trabalhoDesativadoId: registroReceber.trabalhoDesativadoId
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
        property bool comDestino: false
        property var r: ({sessao:{id:"sessao-atual"}})
        QtObject { id: vista; property bool lida: true }
        property alias rascunhoId: registroReceber.rascunhoId
        property string origemTrabalhoId: ""
        property alias rascunhoStatus: registroReceber.rascunhoStatus
        property alias rascunhoFalhou: registroReceber.rascunhoFalhou
        property var anotacao: null
        property alias registro: registroReceber
        RascunhoDaTela.Registro {
            id: registroReceber
            tipo: "receber"
            alvoId: tela.clienteId || lancar.cliente || ""
            retrato: () => tela.coletarRetrato()
        }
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
        property string sessaoDaContagem: ""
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
        property var calc: ({chequesDevolvidos: []})
        property var chequesEscolhidos: null
        property string vendaId: "v1"
        property var escolha: ({ "i1": { quantidade: "1", defeito: false } })
        property string destino: "dinheiro"
        property string resto: ""
        property string trabalhoDesativadoId: ""
        property string erro: ""
        property var feita: null
        property string chaveDevolucao: "k-dev"
        function recalcular() {
            calc = { chequesDevolvidos: [], partes: [{destino:"pix",nome:"Pix",valor:"60,00"}] }
        }
%FUNCOES_DEVOLUCAO%
    }
    QtObject { id: motivo; property string texto: "Defeito"; function focar() {} }
    QtObject { id: pronto; property int aberturas: 0; function open() { aberturas += 1 } }
    // TelaReceber
    QtObject {
        id: pagar
        property bool opened: false
        property string baseDesconto: ""
        property bool conferirPorcentagem: false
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
        property var fimDaGuia: null
        function largarGuia() {}
        function encerrarValidacaoProgressiva() {}
        function fecharJanelinhas() {}
        property var janelinhasAbertas: []

        QtObject {
            id: movimentoTeste
            function cancelar(tudo) {}
        }
        QtObject {
            id: guiaTeste
            function encerrar(imediato) {}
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
        property alias rascunhoId: registroVenda.rascunhoId
        property alias trabalhoDesativadoId: registroVenda.trabalhoDesativadoId
        property string inicioGerente: ""
        property string rascunhoResumo: ""
        property alias rascunhoStatus: registroVenda.rascunhoStatus
        property bool mudancaPendente: false
        property alias rascunhoFalhou: registroVenda.rascunhoFalhou
        property alias registro: registroVenda
        RascunhoDaTela.Registro {
            id: registroVenda
            tipo: "venda"
            alvoId: venda.osCarregada || venda.encomendaCarregada || venda.orcamentoCarregado || ""
            retrato: () => venda.coletarRetrato()
            rascunhoId: "v"
        }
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
        verify(ServicosDaTela.registrar(janela))
        tela.janela = janela
    }
    function cleanupTestCase() { ServicosDaTela.desregistrar(janela) }

    function init() {
        avulsa.salvando = false
        avulsa.edicoes = ({})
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

    Component { id: buscasR8; BuscasDaTela { nomeDaTela: "busca/TelaOrdens" } }
    function test_r8_sair_data() { return [{tag:"sair"}, {tag:"backup_ao_fechar"}] }
    function test_r8_sair(d) {
        const original = janela.estado
        janela.estado = {usuario:{id:"ana"}}
        const visita = buscasR8.createObject(caso)
        try {
            visita.iniciar()
            pilha.itens = [telaQueFalha]
            janela.fecharComBackup()
            compare(janela.confirmacoes.length, 1)
            verify(visita.lida)
            Api.chamar("backup_agora")
            verify(visita.lida)
            Api.chamar(d.tag)
            verify(!visita.lida, "uma saída já aceita não pode regravar a busca")
            compare(ServicosDaTela.visitasDeBusca(visita.nomeDaTela,"ana").length, 0)
        } finally {
            visita.sair(true)
            visita.destroy()
            janela.estado = original
        }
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
        telaDev.calc = { chequesDevolvidos: [], partes: [
            { destino: "crediario", nome: "Crediário", valor: "50,00" },
            { destino: "dinheiro", nome: "Dinheiro", valor: "10,00" }
        ] }
        telaDev.trabalhoDesativadoId = "trab-d"
        telaDev.devolver(false)
        compare(Sistema.dadosDe("devolucao_gravar")[0].partesConferidas, telaDev.calc.partes,
                "DIN-01: gravar a divisão que o caixa viu na tela")
        compare(Sistema.dadosDe("devolucao_gravar")[0].trabalhoId, "trab-d")
        rascunho.rascunhoId = "trab-novo"
        telaDev.devolver(false)
        compare(Sistema.dadosDe("devolucao_gravar").length, 2)
        compare(Sistema.dadosDe("devolucao_gravar")[1].trabalhoId, "trab-novo",
                "3.3: depois de concluída, a devolução do desativado não volta na próxima")
    }

    function test_din01_conferir_recálculo_antes_de_gravar() {
        telaDev.destino = "pix"
        telaDev.calc = { chequesDevolvidos: [], partes: [
            {destino:"crediario",nome:"Crediário",valor:"50,00"},
            {destino:"pix",nome:"Pix",valor:"10,00"}] }
        espera.running = true
        telaDev.devolver(false)
        compare(Sistema.chamados("devolucao_gravar"), 0, "A pessoa ainda não viu a mudança do Pix")
        compare(telaDev.calc.partes[0].valor, "60,00")
        verify(telaDev.erro.length > 0)
        telaDev.devolver(false)
        compare(Sistema.chamados("devolucao_gravar"), 1)
        compare(Sistema.dadosDe("devolucao_gravar")[0].partesConferidas[0].valor, "60,00")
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
    function test_34_c_variacao_recebida_envia_o_resumo_ao_gerente_e_ao_salvar() {
        const id = "variacao-recebida"
        Sistema.abrir[id] = { resumo: { id: id, resumoSha256: "versao-recebida" } }
        verify(Api.chamar("trabalho_abrir", { id: id }).ok)
        Sistema.gerente = "produto_variacao_criar"
        let resposta = null
        janela.chamarGerente("produto_variacao_criar",
            { trabalhoId: id, id: "luva", atual: "P", nova: "M", comissao: "4" },
            r => { resposta = r }, "var-1")
        compare(pedirGerente.dados.resumoEsperado, "versao-recebida")
        Sistema.gerente = ""
        pedirGerente.sim()
        compare(Sistema.dadosDe("produto_variacao_criar")[1].resumoEsperado, "versao-recebida")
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
           ("trocarUsuario", "guardarJanelinhas", "guardarRascunhosDaPilha", "telaComRascunhoNaPilha", "temMudancaSemSalvarNaPilha",
            "fechamentoComOperacaoRodando", "fecharComBackup", "abrirBuscaLivreF11", "lerCursor", "_pertenceATela", "tentarFecharJanela", "formaErradaGerente",
            "chamarGerente", "chamarGerenteDemorado", "avisar",
            "confirmarSaidaTrabalhoDesativado", "preservarCopiaDeTrabalho")])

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
    funcoes_devolucao = "\n".join(funcao(devolucao, n, 4, 8) for n in ("entrada", "devolver", "aposDevolver"))
    # O abrirCom do pagamento (sem parâmetro); o do lançamento recebe a conta.
    m = re.search(r"^        function abrirCom\(\) \{\n.*?^        \}\n", receber, re.S | re.M)
    if not m:
        sys.exit("não achei o abrirCom do pagamento")
    abrir_com = m.group(0).rstrip("\n")
    teste = (TESTE.replace("%FUNCOES_MAIN%", funcoes_main)
             .replace("%FUNCOES_RECEBER%", funcoes_receber + "\n" + funcao(caixa, "noSingular", 4, 8, opcional=True))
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
    teste = teste.replace("%TROCAR_PARA%", funcao(main_qml, "guardarJanelinhas", 4, 8) + "\n" + trocar_para)
    xml = ler("app","qml","TelaPendenciasXml.qml")
    etiquetas = ler("app", "qml", "TelaEtiquetas.qml")
    avulsa = "\n".join(
        funcao(fonte, nome, 4, 8) for fonte, nome in (
            (caixa, "aoEsc"), (devolucao, "recalcular"), (xml, "sairDoAssistente"),
            (etiquetas, "verDuplicatas"), (etiquetas, "abrirPeca")))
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
    avulsa += "\n".join([
        funcao(ler("app", "qml", "TelaOrcamentos.qml"), "abrir", 4, 4),
        funcao(ler("app", "qml", "TelaVenda.qml"), "carregar", 4, 4),
        funcao(ler("app", "qml", "TelaTrocas.qml"), "aoEsc", 4, 4).replace("function aoEsc(", "function voltarTroca("),
        funcao(vender, "abrirReceber", 4, 4),
        funcao(receber, "abrirPagamento", 4, 4),
    ])
    for arquivo, nome, apelido, recuo in (
        ("TelaFinanceiro", "aoEsc", "voltarFinanceiro", 4),
        ("SecaoPagamentos", "carregar", "carregarPagamentos", 4),
        ("SecaoCheques", "desfazer", "desfazer", 4),
        ("SecaoContas", "salvar", "salvarConta", 8),
        ("SecaoPagar", "editar", "editar", 8),
        ("SecaoPagar", "avisoDaCategoria", "avisoDaCategoria", 8),
        ("SecaoPagar", "salvar", "salvarCategoria", 8),
        ("SecaoComissoes", "salvar", "salvarComissao", 8),
        ("TelaPainel", "aoEsc", "voltarPainel", 4),
        ("SecaoResumo", "abrir", "abrirResumo", 4),
        ("SecaoDre", "carregar", "carregarDre", 4),
        ("SecaoIndicadores", "carregar", "carregarIndicadores", 4),
        ("ClassificarCategorias", "salvar", "salvarClassificacao", 4),
        ("MetasDre", "salvar", "salvarMeta", 4),
        ("TelaOrdens", "aoEsc", "voltarOrdens", 4),
        ("TelaOrdem", "resolverBloqueioDoRascunho", "resolverBloqueioDoRascunho", 4),
        ("SecaoBackup", "agora", "agora", 4),
        ("SecaoBackup", "desligar", "desligar", 4),
        ("SecaoBackup", "perguntarRestaurar", "perguntarRestaurar", 4),
        ("SecaoBackup", "esquecerOferta", "esquecerOferta", 4),
        ("SecaoBackup", "limparConferencia", "limparConferencia", 4),
        ("SecaoBackup", "restaurar", "restaurar", 4),
    ):
        fonte = ler("app", "qml", arquivo + ".qml")
        if apelido == "salvarCategoria":
            fonte = fonte[fonte.index("        function salvar(c, nome, ativo, depois)"):]
        trecho = funcao(fonte, nome, recuo, 4)
        if apelido == "salvarConta":
            trecho = (trecho.replace("dados()", "dadosDaConta()") + "\n"
                      + funcao(fonte, "dados", 8, 4).replace("function dados(", "function dadosDaConta("))
        avulsa += "\n" + trecho.replace("function " + nome + "(", "function " + apelido + "(", 1)
    backup = ler("app", "qml", "SecaoBackup.qml")
    timer = re.search(r"^    Timer \{\n        id: esperaRestaurar\n.*?^    \}", backup, re.S | re.M)
    if not timer:
        raise RuntimeError("Faltou a espera de restauração")
    avulsa += "\n" + timer.group(0)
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
        sigilo = funcao(ler("app", "base", "Tema.qml"), "sigiloTexto", 4, 4)
        open(os.path.join(mod, "Tema.qml"), "w", encoding="utf-8").write(TEMA.rstrip()[:-1] + sigilo + "\n}\n")
        open(os.path.join(mod, "qmldir"), "w", encoding="utf-8").write(
            "module rustinho\nsingleton Sistema 1.0 Sistema.qml\nsingleton Api 1.0 Api.qml\n"
            "singleton Tema 1.0 Tema.qml\nsingleton ServicosDaTela 1.0 ServicosDaTela.qml\n")
        # O RascunhoDaTela de verdade, ao lado do teste (o QML acha os tipos da própria pasta).
        shutil.copy(os.path.join(RAIZ, "app", "qml", "RascunhoDaTela.qml"), os.path.join(pasta, "RascunhoDaTela.qml"))
        for nome in ("LembrancaDaTela.qml", "BuscasDaTela.qml"):
            shutil.copy(os.path.join(RAIZ, "app", "qml", nome), os.path.join(pasta, nome))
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
        config = ler("app", "qml", "TelaConfiguracoes.qml")
        # As abas de todos e o "sem gerente", como estão na tela.
        abas = "\n".join(re.search(r"^    " + re.escape(comeco) + r".+$", config, re.M)[0]
                         for comeco in ("readonly property var abasLivres: ", "property bool semGerente: "))
        with open(os.path.join(pasta, "EntradaAvulsa.qml"), "w", encoding="utf-8") as f:
            f.write("""import QtQuick
import rustinho
Item {
    id: tela
    readonly property var janela: null
    property int pedidoAperto: 0
    property bool opened: true
    property int escolhido: 0
    property var usuarios: [{ id: "teste" }]
    property var ultimaLembranca
    property var acesso: ({guardar: estado => tela.ultimaLembranca = estado})
    property var senha: ({texto: "teste", erro: ""})
    property bool procurando: false
    property bool mostrarFicha: false
    property string dados: ""
    property string fraseDaNuvem: "Pasta de teste"
    property string fraseSalvo: "Imagem salva"
""" + "\n".join(funcao(ler("app", "qml", arquivo + ".qml"), nome, 4, 4)
                for arquivo, nome in [("TelaEntrar", "entrar"), ("TelaBoasVindas", "depoisDeComecar"),
                                      ("TelaJuntar", "desistir"), ("TelaUsuarios", "aoEsc"),
                                      ("PrintDoCodigo", "limpar"), ("PrintDoCodigo", "salvar")]) + "\n}\n")
        with open(os.path.join(pasta, "ConfigAvulsa.qml"), "w", encoding="utf-8") as f:
            f.write("""import QtQuick
import QtQuick.Controls
import rustinho
Item {
    id: tela
    readonly property var janela: null
    readonly property var estadoLoja: ServicosDaTela.estado
    property int mudancasRestantes: -1
    function conferirAlteracao() {}
    property string secao: "loja"
    property bool completo: false
    property bool verComissao: false
    property bool verGerente: false
    property bool verSimultaneidade: false
    property bool verBackup: false
    property QtObject conviteRecebido: QtObject { property string texto: "teste"; property string erro: "" }
    property QtObject enderecoDaLoja: QtObject { property string texto: "local"; property string erro: "" }
""" + abas + "\n" + "\n".join(funcao(config, nome, 4, 4) for nome in [
                "marcarAlterado", "sairSemGerente", "carregarMudancas",
                "conferirAcesso", "escolherSecao", "dizerErro", "verConvites", "usarConvite"]) + "\n}\n")
        with open(os.path.join(pasta, "TelaAvulsa.qml"), "w", encoding="utf-8") as f:
            f.write("""import QtQuick
import QtQuick.Controls.Basic
import rustinho
Item {
    readonly property var janela: null
    id: secao
    property var b: null
    property bool estavaOcupado: false
    property bool restaurando: false
    property var pedirSenhaDe: null
    property int tentativa: 0
    property string ofertaCopia: ""
    property bool ofertaAceita: false
    property var conflitoNota: null
    property bool modoSeguro: false
    property var conferencias: []
    property var gerentesDoReparo: []
    property QtObject gerenteDoReparo: QtObject { property int indice: -1; function limparEscolha() { indice = -1 } }
    property QtObject confirmarRestauracao: QtObject {
        function perguntar(titulo, mensagem, textoBotao, funcao, tipo) {
            ServicosDaTela.confirmar(titulo, mensagem, textoBotao, funcao, tipo)
        }
    }
    property QtObject senhaOutra: QtObject {
        property string texto: ""
        property string erro: ""
        function focar() {}
    }
    property QtObject saida: QtObject {
        property bool aberta: true
        property string campoBloqueio: "requisito:caixas"
        property string bloqueio: "Conferir"
        function close() { aberta=false }
        function open() { aberta=true }
    }
    property var escolhas: ({c:"g"})
    // Neste caso há só um repasse. A seleção de dois usos é exercitada
    // com a tela completa em qml_t019_alteracoes.
    property QtObject conferencia: QtObject {
        property string consultado: ""
        function verificar(ch) { consultado = ch.id; return false }
    }
    property var confirmar: ({checked:true})
    property var filtro: ({periodo:"mes"})
    property bool falha: false
    property var d: null
    property var serie: []
    property var desp: null
    property var r: null
    property int dias: 7
    property string id_: ""
    property var cNome: ({texto:"Conta"})
    property var cTipo: ({indice:0})
    property var cInicial: ({texto:"0,00"})
    property var cAtiva: ({checked:true})
    property var cadastro: ({chave:"cadastro"})
    property var categorias: ({chaveNova:"categoria"})
    property bool salvando: false
    property var edicoes: ({})
    RascunhoDaTela {
        id: guardaCat
        acompanhando: true
        tipo: "janelinha"
        alvo: () => "categoria_salvar"
    }
    RascunhoDaTela {
        id: guardaDoPainel
        acompanhando: true
        tipo: "janelinha"
        alvo: () => "conta_loja_salvar"
    }
    // O caixa já aberto: a janelinha da abertura não acompanha nada.
    RascunhoDaTela { id: abertura; tipo: "janelinha"; alvo: () => "caixa_abrir" }
    property var fechamento: ({chave:"fechamento"})
    property var vendedor: ({usuarioId:"vendedor", vendas:1, vendido:"90,00", comissao:"9,00"})
    property bool geraConta: true
    property bool periodoConferido: true
    property string inicio: "01/01/2026"
    property string fim: "31/01/2026"
    property var dados: ({de:inicio,ate:fim})
    property var vencimento: ({texto:"10/02/2026"})
    function conferirConsulta() { return true }
    property var itens: [{id:"orcamento"}]
    property string vendaId: "inexistente"
    property var busca: ({texto:""})
    property var carrinho: [{id:"linha"}]
    property bool caixaAberto: false
    property var caixaEstado: ({aberto:false})
    property bool vendeNaGaveta: false
    property bool pagamentoEsperando: false
    function carregarCaixa() {}
    property var guia: null
    property string trabalhoDesativadoId: ""
    readonly property bool alterado: false
    property var rascunho
    property var calc: null
    property string erro: ""
    function entrada() { return {} }
    function guardarAgora() {}
""" + avulsa + "\n}\n")
        with open(os.path.join(pasta, "TelaC9Boa.qml"), "w", encoding="utf-8") as f:
            f.write("import QtQuick\nItem { property string marca: \"\" }\n")
        entrada = os.path.join(pasta, "tst_rev11.qml")
        open(entrada, "w", encoding="utf-8").write(teste)
        r = subprocess.run([runner(), "-import", pasta, "-input", entrada, *sys.argv[2:]],
                           env=dict(os.environ, QT_QPA_PLATFORM="offscreen"), capture_output=True, text=True,
                           errors="replace")
        print(r.stdout + r.stderr)
        sys.exit(r.returncode)
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    main()
