pragma Singleton
import QtQuick

QtObject {
    property QtObject _atendente: null
    property int _geracao: 0

    readonly property bool disponivel: !!_atendente
    readonly property int geracao: _geracao

    function registrar(alvo) {
        if (!alvo)
            return false
        if (_atendente === alvo)
            return true
        if (_atendente)
            return false
        _geracao++
        _atendente = alvo
        return true
    }

    function desregistrar(alvo) {
        if (!alvo || _atendente !== alvo)
            return
        _geracao++
        _atendente = null
    }

    readonly property var estado: _atendente && _atendente.estado != null ? _atendente.estado : ({})
    readonly property var rascunhosDaQueda: _atendente && _atendente.rascunhosDaQueda != null ? _atendente.rascunhosDaQueda : []
    readonly property bool quedaConferida: !!(_atendente && _atendente.quedaConferida)
    readonly property var guiaAtiva: _atendente && _atendente.guiaAtiva != null ? _atendente.guiaAtiva : null
    readonly property var validacaoAtiva: _atendente && _atendente.validacaoAtiva != null ? _atendente.validacaoAtiva : null
    readonly property bool retornandoDeF11: !!(_atendente && _atendente.retornandoDeF11)
    readonly property bool movimentoAtivo: !!(_atendente && _atendente.movimentoAtivo)
    readonly property var janelinhasAbertas: _atendente && _atendente.janelinhasAbertas != null ? _atendente.janelinhasAbertas : []
    readonly property bool fechandoParaGuia: !!(_atendente && _atendente.fechandoParaGuia)
    readonly property var janelinhasFechando: _atendente && _atendente.janelinhasFechando != null ? _atendente.janelinhasFechando : []
    readonly property bool descidaAnimando: !!(_atendente && _atendente.descidaAnimando)
    readonly property bool descartandoCliqueNaLista: !!(_atendente && _atendente.descartandoCliqueNaLista)
    readonly property bool conferindoLinhaDoToque: !!(_atendente && _atendente.conferindoLinhaDoToque)
    readonly property bool descartandoCliqueNoMovimento: !!(_atendente && _atendente.descartandoCliqueNoMovimento)
    readonly property bool temJanelinhaAberta: !!(_atendente && _atendente.temJanelinhaAberta)
    readonly property bool textosDaTela: !!(_atendente && _atendente.textosDaTela)
    readonly property bool medirMovimento: !!(_atendente && _atendente.medirMovimento)
    readonly property Item activeFocusItem: _atendente && _atendente.activeFocusItem != null ? _atendente.activeFocusItem : null
    readonly property bool temRolagemPorItem:
        !!_atendente && typeof _atendente.rolarAteItem === "function"
    readonly property bool temRolagemSuave:
        !!_atendente && typeof _atendente.rolarSuave === "function"
    readonly property bool temRolagemPorIndice:
        !!_atendente && typeof _atendente.rolarAteIndice === "function"

    function atualizarEstado() {
        const a = _atendente
        if (a && typeof a.atualizarEstado === "function")
            return a.atualizarEstado.apply(a, arguments)
        return false
    }

    function limparBuscaAntes(daSeta) {
        const a = _atendente
        if (a && typeof a.limparBuscaAntes === "function")
            return a.limparBuscaAntes.apply(a, arguments)
        return false
    }

    function podeGerente(acao, consulta) {
        const a = _atendente
        if (a && typeof a.podeGerente === "function")
            return a.podeGerente.apply(a, arguments)
        return false
    }

    function mesclarRascunho(base, anotado, atual) {
        const a = _atendente
        if (a && typeof a.mesclarRascunho === "function")
            return a.mesclarRascunho.apply(a, arguments)
        return null
    }

    function guiar(campo, motivo, aoVoltar, textoSatisfeito) {
        const a = _atendente
        if (a && typeof a.guiar === "function")
            return a.guiar.apply(a, arguments)
        return false
    }

    function guiaDestacar(item, rolagem, aoChegar, acesos) {
        const a = _atendente
        if (a && typeof a.guiaDestacar === "function")
            return a.guiaDestacar.apply(a, arguments)
        return false
    }

    function concluirGuia(satisfeito) {
        const a = _atendente
        if (a && typeof a.concluirGuia === "function")
            return a.concluirGuia.apply(a, arguments)
        return false
    }

    function iniciarValidacaoProgressiva(telaOrigem, obterPendencias) {
        const a = _atendente
        if (a && typeof a.iniciarValidacaoProgressiva === "function")
            return a.iniciarValidacaoProgressiva.apply(a, arguments)
        return false
    }

    function ehReferenciaInconsistente(r) {
        const a = _atendente
        if (a && typeof a.ehReferenciaInconsistente === "function")
            return a.ehReferenciaInconsistente.apply(a, arguments)
        return false
    }

    function oferecerReferencia(r, janelinha, aoVoltar, comMotivo) {
        const a = _atendente
        if (a && typeof a.oferecerReferencia === "function")
            return a.oferecerReferencia.apply(a, arguments)
        return false
    }

    function janelinhaViva(p) {
        const a = _atendente
        if (a && typeof a.janelinhaViva === "function")
            return a.janelinhaViva.apply(a, arguments)
        return false
    }

    function janelinhaFechando(p) {
        const a = _atendente
        if (a && typeof a.janelinhaFechando === "function")
            return a.janelinhaFechando.apply(a, arguments)
        return false
    }

    function conferirToqueAgora() {
        const a = _atendente
        if (a && typeof a.conferirToqueAgora === "function")
            return a.conferirToqueAgora.apply(a, arguments)
        return false
    }

    function abrir(tela, propriedades) {
        const a = _atendente
        if (a && typeof a.abrir === "function")
            return a.abrir.apply(a, arguments)
        return undefined
    }

    function voltar() {
        const a = _atendente
        if (a && typeof a.voltar === "function")
            return a.voltar.apply(a, arguments)
        return undefined
    }

    function retornar(daSeta) {
        const a = _atendente
        if (a && typeof a.retornar === "function")
            return a.retornar.apply(a, arguments)
        return undefined
    }

    function substituir(tela, propriedades) {
        const a = _atendente
        if (a && typeof a.substituir === "function")
            return a.substituir.apply(a, arguments)
        return undefined
    }

    function trocarPara(tela, propriedades) {
        const a = _atendente
        if (a && typeof a.trocarPara === "function")
            return a.trocarPara.apply(a, arguments)
        return undefined
    }

    function abrirFuncao(item) {
        const a = _atendente
        if (a && typeof a.abrirFuncao === "function")
            return a.abrirFuncao.apply(a, arguments)
        return undefined
    }

    function entrou() {
        const a = _atendente
        if (a && typeof a.entrou === "function")
            return a.entrou.apply(a, arguments)
        return undefined
    }

    function trocarUsuario(aceitouPerda) {
        const a = _atendente
        if (a && typeof a.trocarUsuario === "function")
            return a.trocarUsuario.apply(a, arguments)
        return undefined
    }

    function pedirSaida(tipo) {
        const a = _atendente
        if (a && typeof a.pedirSaida === "function")
            return a.pedirSaida.apply(a, arguments)
        return undefined
    }

    function avisar(texto, tipo) {
        const a = _atendente
        if (a && typeof a.avisar === "function")
            return a.avisar.apply(a, arguments)
        return undefined
    }

    function avisarVersoesConcorrentes(meus) {
        const a = _atendente
        if (a && typeof a.avisarVersoesConcorrentes === "function")
            return a.avisarVersoesConcorrentes.apply(a, arguments)
        return undefined
    }

    function comGerente(acao, depois, desistiu) {
        const a = _atendente
        if (a && typeof a.comGerente === "function")
            return a.comGerente.apply(a, arguments)
        return undefined
    }

    function comGerenteVarias(acoes, oQue, depois, desistiu) {
        const a = _atendente
        if (a && typeof a.comGerenteVarias === "function")
            return a.comGerenteVarias.apply(a, arguments)
        return undefined
    }

    function chamarGerente(comando, dados, depois, chave) {
        const a = _atendente
        if (a && typeof a.chamarGerente === "function")
            return a.chamarGerente.apply(a, arguments)
        return undefined
    }

    function chamarGerenteDemorado(comando, dados, texto, depois, chave) {
        const a = _atendente
        if (a && typeof a.chamarGerenteDemorado === "function")
            return a.chamarGerenteDemorado.apply(a, arguments)
        return undefined
    }

    function confirmarSaidaTrabalhoDesativado(descricao, aoVoltar, alterado) {
        const a = _atendente
        if (a && typeof a.confirmarSaidaTrabalhoDesativado === "function")
            return a.confirmarSaidaTrabalhoDesativado.apply(a, arguments)
        return undefined
    }

    function descartarTrabalhoDesativado(trabalhoId, descricao, depois) {
        const a = _atendente
        if (a && typeof a.descartarTrabalhoDesativado === "function")
            return a.descartarTrabalhoDesativado.apply(a, arguments)
        return undefined
    }

    function retomarTrabalho(item) {
        const a = _atendente
        if (a && typeof a.retomarTrabalho === "function")
            return a.retomarTrabalho.apply(a, arguments)
        return undefined
    }

    function retomarTrabalhoDesativado(item, motivo, depois) {
        const a = _atendente
        if (a && typeof a.retomarTrabalhoDesativado === "function")
            return a.retomarTrabalhoDesativado.apply(a, arguments)
        return undefined
    }

    function escolherDoRascunho(conflitos, aoEscolher, aoDesistir) {
        const a = _atendente
        if (a && typeof a.escolherDoRascunho === "function")
            return a.escolherDoRascunho.apply(a, arguments)
        return undefined
    }

    function confirmar(titulo, mensagem, textoBotao, funcao, tipo, enterConfirma) {
        const a = _atendente
        if (a && typeof a.confirmar === "function")
            return a.confirmar.apply(a, arguments)
        return undefined
    }

    function confirmarComManter(titulo, mensagem, textoBotao, funcao, tipo, textoManter) {
        const a = _atendente
        if (a && typeof a.confirmarComManter === "function")
            return a.confirmarComManter.apply(a, arguments)
        return undefined
    }

    function confirmarComOutro(titulo, mensagem, textoBotao, funcao, textoOutro, aoOutro, aoDesistir) {
        const a = _atendente
        if (a && typeof a.confirmarComOutro === "function")
            return a.confirmarComOutro.apply(a, arguments)
        return undefined
    }

    function confirmarDescarteOuAnotar(titulo, mensagem, aoDescartar, anotar) {
        const a = _atendente
        if (a && typeof a.confirmarDescarteOuAnotar === "function")
            return a.confirmarDescarteOuAnotar.apply(a, arguments)
        return undefined
    }

    function confirmarDescarteOuAnotarNaJanelinha(titulo, mensagem, janelinha, aoDescartar, anotar, noRascunhoDaTela) {
        const a = _atendente
        if (a && typeof a.confirmarDescarteOuAnotarNaJanelinha === "function")
            return a.confirmarDescarteOuAnotarNaJanelinha.apply(a, arguments)
        return undefined
    }

    function rolarSuave(area, destinoY, opcoes) {
        const a = _atendente
        if (a && typeof a.rolarSuave === "function")
            return a.rolarSuave.apply(a, arguments)
        return undefined
    }

    function rolarAteItem(area, item, folga, aoTerminar, aoAtualizar) {
        const a = _atendente
        if (a && typeof a.rolarAteItem === "function")
            return a.rolarAteItem.apply(a, arguments)
        return undefined
    }

    function rolarAteIndice(lista, indice, modo, aoTerminar) {
        const a = _atendente
        if (a && typeof a.rolarAteIndice === "function")
            return a.rolarAteIndice.apply(a, arguments)
        return undefined
    }

    function guiaAcender(acesos) {
        const a = _atendente
        if (a && typeof a.guiaAcender === "function")
            return a.guiaAcender.apply(a, arguments)
        return undefined
    }

    function guiaIniciarRecargaLista() {
        const a = _atendente
        if (a && typeof a.guiaIniciarRecargaLista === "function")
            return a.guiaIniciarRecargaLista.apply(a, arguments)
        return undefined
    }

    function guiaAtualizarRegistro(novoItem) {
        const a = _atendente
        if (a && typeof a.guiaAtualizarRegistro === "function")
            return a.guiaAtualizarRegistro.apply(a, arguments)
        return undefined
    }

    function destacarAlvo(item, rolagem, aoChegar) {
        const a = _atendente
        if (a && typeof a.destacarAlvo === "function")
            return a.destacarAlvo.apply(a, arguments)
        return undefined
    }

    function guiaOrientar(texto) {
        const a = _atendente
        if (a && typeof a.guiaOrientar === "function")
            return a.guiaOrientar.apply(a, arguments)
        return undefined
    }

    function guiaFalhou(mensagem) {
        const a = _atendente
        if (a && typeof a.guiaFalhou === "function")
            return a.guiaFalhou.apply(a, arguments)
        return undefined
    }

    function abandonarGuia(g) {
        const a = _atendente
        if (a && typeof a.abandonarGuia === "function")
            return a.abandonarGuia.apply(a, arguments)
        return undefined
    }

    function reavaliarValidacaoProgressiva(telaOrigem, imediato) {
        const a = _atendente
        if (a && typeof a.reavaliarValidacaoProgressiva === "function")
            return a.reavaliarValidacaoProgressiva.apply(a, arguments)
        return undefined
    }

    function encerrarValidacaoProgressiva(telaOrigem) {
        const a = _atendente
        if (a && typeof a.encerrarValidacaoProgressiva === "function")
            return a.encerrarValidacaoProgressiva.apply(a, arguments)
        return undefined
    }

    function registrarJanelinha(p, aberta) {
        const a = _atendente
        if (a && typeof a.registrarJanelinha === "function")
            return a.registrarJanelinha.apply(a, arguments)
        return undefined
    }

    function marcarFechando(p, fechando) {
        const a = _atendente
        if (a && typeof a.marcarFechando === "function")
            return a.marcarFechando.apply(a, arguments)
        return undefined
    }

    function anotarToqueNoBotao() {
        const a = _atendente
        if (a && typeof a.anotarToqueNoBotao === "function")
            return a.anotarToqueNoBotao.apply(a, arguments)
        return undefined
    }

    function registrarToqueNoBotao(botao) {
        const a = _atendente
        if (a && typeof a.registrarToqueNoBotao === "function")
            return a.registrarToqueNoBotao.apply(a, arguments)
        return undefined
    }

    function lerCodigo(depois) {
        const a = _atendente
        if (a && typeof a.lerCodigo === "function")
            return a.lerCodigo.apply(a, arguments)
        return undefined
    }

    function registrarQueda(ids) {
        const a = _atendente
        if (a && typeof a.registrarQueda === "function")
            return a.registrarQueda.apply(a, arguments)
        return false
    }

    function limparAvisoQueda() {
        const a = _atendente
        if (a && typeof a.limparAvisoQueda === "function")
            return a.limparAvisoQueda.apply(a, arguments)
        return undefined
    }

    function anotarFocoAdiado(nome) {
        const a = _atendente
        if (a && typeof a.anotarFocoAdiado === "function")
            return a.anotarFocoAdiado.apply(a, arguments)
        return undefined
    }
}
