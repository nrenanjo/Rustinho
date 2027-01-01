pragma Singleton
import QtQuick
import rustinho

QtObject {
    property QtObject _atendente: null
    property int _geracao: 0
    // A ordem das visitas é a de entrada na pilha. A troca de pílula pode substituir o objeto da tela.
    property var _buscasAbertas: []
    function registrarBuscas(memoria, aberta) {
        const outras = _buscasAbertas.filter(b => b && b !== memoria && b.lida)
        _buscasAbertas = aberta ? outras.concat([memoria]) : outras
    }
    function visitasDeBusca(nome, pessoa) {
        return _buscasAbertas.filter(b => b && b.nomeDaTela === nome && b.donaDaBusca === pessoa)
    }

    // A última visita já saiu. Só a pessoa que saiu pode limpar a linha dela.
    property var _limpezas: []
    function idDaPessoa() {
        return estado.usuario?.id || ""
    }
    function sessaoDaBusca() {
        return estado.geracaoBusca || ""
    }

    function limparBusca(tela, de, geracao) {
        if (!de || !geracao || !tela.startsWith("busca/"))
            return false
        const pedido = { tela: tela, acesso: false, de: de, estado: null, geracaoBusca: geracao }
        const r = de === idDaPessoa() && Api.chamar("lembranca_guardar", pedido)
        const outras = _limpezas.filter(p => p.tela !== tela || p.de !== de)
        const apagou = r?.ok && (r.dados?.apagado === true || r.dados?.superada === true)
        _limpezas = apagou ? outras : outras.concat([pedido])
        return !!apagou
    }
    readonly property Timer _repetirLimpeza: Timer {
        interval: 600
        repeat: true
        running: _limpezas.some(p => p.de === idDaPessoa())
        onTriggered: {
            for (const p of _limpezas)
                if (p.de === idDaPessoa())
                    limparBusca(p.tela, p.de, p.geracaoBusca)
        }
    }

    function lerBuscas(tela, de) {
        if (!de || de !== idDaPessoa())
            return null
        const anterior = _limpezas.find(p => p.tela === tela && p.de === de)
        if (anterior && !limparBusca(tela, de, anterior.geracaoBusca))
            return null
        const r = Api.chamar("lembranca_ler", { tela: tela, acesso: false })
        return de && r?.dados?.de !== de ? null : r
    }

    // Os avisos do Início que a pessoa dispensou e que o núcleo não guarda (no modo seguro, e o da queda): [{pessoa, id, marca,
    // em}]. Só enquanto o Rustinho está aberto; o Início é recriado no meio disso.
    readonly property var avisosTirados: _avisosTirados
    property var _avisosTirados: []
    function guardarAvisosTirados(lista) {
        _avisosTirados = lista
    }

    readonly property bool disponivel: !!_atendente
    readonly property int geracao: _geracao

    // F11 permite abrir outra lista enquanto a impressora ainda responde à primeira.
    property double _pedidoDeEtiquetas: 0
    property double _opcoesDeEtiquetasSalvas: 0
    function iniciarImpressaoDeEtiquetas() {
        const ordem = ++_pedidoDeEtiquetas
        return function (guardar) {
            if (ordem <= _opcoesDeEtiquetasSalvas)
                return true
            if (!guardar())
                return false
            _opcoesDeEtiquetasSalvas = ordem
            return true
        }
    }

    function registrar(alvo) {
        if (!alvo)
            return false
        if (_atendente === alvo)
            return true
        if (_atendente)
            return false
        _geracao++
        _avisosTirados = []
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
    // O vão está abrindo, fechando ou mudando de lugar.
    readonly property bool vaoAndando: !!(_atendente && _atendente.vaoAndando)
    readonly property bool descartandoCliqueNaLista: !!(_atendente && _atendente.descartandoCliqueNaLista)
    readonly property bool conferindoLinhaDoToque: !!(_atendente && _atendente.conferindoLinhaDoToque)
    readonly property bool descartandoCliqueNoMovimento: !!(_atendente && _atendente.descartandoCliqueNoMovimento)
    readonly property bool temJanelinhaAberta: !!(_atendente && _atendente.temJanelinhaAberta)
    readonly property bool textosDaTela: !!(_atendente && _atendente.textosDaTela)
    // O abismo está em condições de abrir: os avisos saem nele, e não no cartão do alto.
    readonly property bool abismoServe: !!(_atendente && _atendente.abismoServe)
    // A fila do abismo, para quem mantém um aviso enquanto a situação dura (o Início). Só com o abismo em condições de abrir.
    readonly property var avisosDoAbismo: _atendente && _atendente.abismoServe && _atendente.avisosDoAbismo ? _atendente.avisosDoAbismo : null
    // Em que altura da janela o vão dos avisos parte a tela. Muda com o campo em uso e com a luz da guia: vem sempre daqui.
    readonly property real corteDosAvisos: _atendente && _atendente.corteParaATela > 0 ? _atendente.corteParaATela : 0
    // O vão que parte a tela, para a janelinha (Painel): o lugar dela e a altura que há nele. Sem
    // lugar (celular, janela baixa demais), ela abre no meio da janela.
    readonly property Item folhaDoVao: _atendente && _atendente.folhaDoVao ? _atendente.folhaDoVao : null
    readonly property real alturaNoVao: folhaDoVao ? _atendente.alturaNoVao : 0
    // As pílulas embaixo dela, no mesmo vão.
    readonly property real alturaDasPilulas: folhaDoVao && _atendente.alturaDasPilulas > 0 ? _atendente.alturaDasPilulas : 0
    // Até onde vai o que se abre por cima (uma lista, um menu, um balão), na janela. Com uma janelinha no vão, só ela responde, e
    // é o lugar dela: mais embaixo ficam as pílulas, que o cobririam, e a tela.
    function lugarParaAbrir(camada) {
        const f = temJanelinhaAberta ? folhaDoVao : null
        if (!f)
            return Qt.rect(0, 0, camada.width, camada.height)
        // A faixa da seta e os botões presos no pé precisam continuar livres mesmo com sugestões abertas.
        const j = janelinhasAbertas[janelinhasAbertas.length - 1]
        const faixa = j?.faixaDaSeta || 0
        const pe = j?._rolagem ? j.folgaDeFora + j.bottomPadding + j._alturaDoPe : 0
        return Qt.rect(0, f.y + faixa, f.width, Math.max(0, f.height - faixa - pe))
    }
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

    function pedirReabertura() {
        const a = _atendente
        if (a && typeof a.pedirReabertura === "function")
            return a.pedirReabertura.apply(a, arguments)
        return undefined
    }

    function abrirBuscaLivreF11() {
        const a = _atendente
        if (a && typeof a.abrirBuscaLivreF11 === "function")
            return a.abrirBuscaLivreF11.apply(a, arguments)
        return undefined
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

    function guiar(campo, motivo, aoVoltar, textoSatisfeito, fim) {
        const a = _atendente
        if (a && typeof a.guiar === "function")
            return a.guiar.apply(a, arguments)
        return false
    }

    function orientarVariacao(ativa) {
        const a = _atendente
        if (a && typeof a.orientarVariacao === "function")
            return a.orientarVariacao.apply(a, arguments)
        return undefined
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

    function acharLugarDoVao() {
        const a = _atendente
        if (a && typeof a.acharLugarDoVao === "function")
            a.acharLugarDoVao()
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

    signal codigoRenovado()
    function pedirNovoCodigo() {
        const a = _atendente
        if (a && typeof a.pedirNovoCodigo === "function")
            a.pedirNovoCodigo()
    }

    function pedirSaida(tipo) {
        const a = _atendente
        if (a && typeof a.pedirSaida === "function")
            return a.pedirSaida.apply(a, arguments)
        return undefined
    }

    // A impressão cancelada na troca de usuário não gera aviso na sessão seguinte.
    function avisarImpressao(r) {
        if (!r)
            return
        if (!r.ok)
            avisar(r.erro, "erro")
        else if (r.dados.impresso)
            avisar("Enviado para a impressora.", "ok")
    }

    function avisar(texto, tipo) {
        const a = _atendente
        if (a && typeof a.avisar === "function")
            return a.avisar.apply(a, arguments)
        return undefined
    }

    // O que o aviso daquele assunto dizia já se resolveu: ele sai do abismo.
    function retirarAviso(assunto) {
        const a = _atendente
        if (a && typeof a.retirarAviso === "function")
            return a.retirarAviso.apply(a, arguments)
        return undefined
    }

    // Antes de um aviso levar a outra tela: fecha a janelinha aberta. Falso: ela não pode sair, e a pessoa já sabe por quê.
    function janelinhasDaoLugar() {
        const a = _atendente
        if (a && typeof a.janelinhasDaoLugar === "function")
            return a.janelinhasDaoLugar.apply(a, arguments)
        return true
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

    function descartarTrabalhoDesativado(trabalhoId, descricao, depois, baixaConcluida) {
        const a = _atendente
        if (a && typeof a.descartarTrabalhoDesativado === "function")
            return a.descartarTrabalhoDesativado.apply(a, arguments)
        return undefined
    }

    function preservarCopiaDeTrabalho(dados) {
        const a = _atendente
        if (a && typeof a.preservarCopiaDeTrabalho === "function")
            return a.preservarCopiaDeTrabalho.apply(a, arguments)
        return false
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

    function confirmarComManter(titulo, mensagem, textoBotao, funcao, tipo, textoManter, aoManter) {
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

    // As sugestões são desenhadas em outra camada. Ler cada recorte para que
    // a expressão também seja recalculada ao rolar ou redimensionar a página.
    function cursorNaTela(editor) {
        const r = editor.cursorRectangle
        let x = r.x
        let y = r.y + r.height / 2
        let item = editor
        while (item) {
            const pai = item.parent
            if ((item.clip || !pai) && (x < 0 || x > item.width || y < 0 || y >= item.height))
                return false
            x += item.x
            y += item.y
            item = pai
        }
        return true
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

    // Fichas de peça e de pessoa. Sem o serviço de movimento, posicione e devolva o foco na hora.
    function rolarAteCampo(rolagem, item, aoTerminar) {
        if (!item)
            return
        if (temRolagemPorItem) {
            rolarAteItem(rolagem, item, 120, aoTerminar)
            return
        }
        const y = item.mapToItem(rolagem.contentItem, 0, 0).y
        if (y < rolagem.contentY + 20 || y + item.height > rolagem.contentY + rolagem.height - 20)
            rolagem.contentY = Math.max(0, Math.min(y - 120, rolagem.contentHeight - rolagem.height))
        if (typeof aoTerminar === "function")
            aoTerminar(false)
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

    function guiaOrientar(texto, titulo) {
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

    function encerrarValidacaoProgressiva(telaOrigem, somenteDaTela) {
        // Trocar uma seção não pode interromper a espera de outra ficha.
        if (somenteDaTela && (!telaOrigem || validacaoAtiva?.tela !== telaOrigem))
            return
        const a = _atendente
        if (a && typeof a.encerrarValidacaoProgressiva === "function")
            return a.encerrarValidacaoProgressiva.apply(a, somenteDaTela ? [telaOrigem] : arguments)
        return undefined
    }

    function buscarDoPainel() {
        if (_atendente && typeof _atendente.buscarDoPainel === "function")
            _atendente.buscarDoPainel()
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
