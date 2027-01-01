import QtQuick
import rustinho

// A lembrança da tela (024 T002; `02a` §1.4): a busca, a vista aberta, os filtros e as escolhas voltam como estavam,
// caladas, depois de uma queda, do F11, da guia ou de uma entrada nova. O que alguém montou (uma venda, um recebimento)
// não é lembrança: isso é o rascunho (RascunhoDaTela).
//
// A tela dá o nome dela, o retrato (só dados simples) e como aplicar o retrato, e:
// - chama `ler()` quando está pronta para receber (as listas já existem). Antes disso nada é guardado, para a tela que
//   ainda está se montando não gravar por cima;
// - chama `mudou()` a cada mudança: guarda em até 600 ms;
// - chama `agora()` no que ela já faz antes de sair (o guardarRascunhoAgora) e antes de a pessoa conectada mudar: a
//   lembrança de uma pessoa nunca vai para a outra. Ao ficar escondida, ao sair da pilha e ao fechar o Rustinho, a peça
//   guarda sozinha.
//
// `aplicar` só devolve campos e escolhas: nunca abre janelinha nem conclui nada. Senha, convite e código de recuperação
// não entram no retrato; se um dia entrarem, o núcleo os tira. Fica na raiz da tela, fora dos Layouts.
Item {
    id: lembranca
    visible: true
    width: 0
    height: 0

    // O nome do arquivo dela, sem o .qml: "TelaPecas".
    property string nomeDaTela: ""
    // Tela de antes de entrar: sem pessoa. Acaba com a operação (`esquecer()`); com alguém conectado, o núcleo a apaga.
    property bool acesso: false
    property var retrato: function () { return ({}) }
    property var aplicar: function (estado) {}
    // Se a leitura atrasou, juntar as outras buscas sem perder o que acabou de ser digitado.
    property var completar: null
    property bool repetirSeFalhar: false
    property var consultar: () => Api.chamar("lembranca_ler", { tela: nomeDaTela, acesso: acesso })
    // O campo de busca da tela (um Campo ou um campo de texto). O texto que volta vem selecionado: a primeira tecla, ou
    // o leitor de código, troca a busca inteira.
    property var campoDaBusca: null
    // A tela abriu com a própria busca, ou por um aviso: mostra o que trouxe. A lembrança fica como estava até a
    // pessoa mudar alguma coisa.
    property bool trouxe: false

    readonly property bool lida: _lida
    readonly property bool voltando: _voltando
    property bool falhou: false
    property bool avisarFalha: true
    property bool exigirConfirmacao: false
    property var _paraApagar: null

    property bool _lida: false
    property bool _voltando: false
    property bool _avisou: false
    property bool _porSelecionar: false
    // De quem era a tela quando leu: a lembrança de uma pessoa nunca vai para outra. A leitura pode ter falhado: sem
    // saber de quem é, a tela pergunta de novo antes de guardar (`_perguntar`).
    property string _de: ""
    property int _pedidoEdicao: 0
    property string _geracaoBusca: ""
    property bool _sabeDeQuem: false
    // O retrato que já está guardado (ou o de quando a tela abriu). Vazio: nada certo; o próximo vai de qualquer jeito.
    property string _ultimo: ""

    readonly property Timer _espera: RascunhoDaTela.Relogio {
        onVez: lembranca.agora()
    }

    // Devolve true quando havia uma lembrança e ela voltou para a tela.
    function ler(guardarMescla) {
        _espera.stop()
        const dados = _perguntar()
        const estado = trouxe ? null : dados.estado
        if (estado) {
            _voltando = true
            try {
                aplicar(estado)
            } catch (e) {
                console.warn("Rustinho: a lembrança da tela " + nomeDaTela + " não voltou inteira: " + e)
            }
            _voltando = false
            _porSelecionar = !!_entrada() && _entrada().text !== ""
            _selecionar()
        }
        _ultimo = dados.pendente ? "" : JSON.stringify(guardarMescla && estado ? estado : retrato())
        _paraApagar = null
        _lida = true
        if (guardarMescla && estado)
            agora()
        return !!estado
    }

    function mudou() {
        if (_lida && !_voltando)
            _espera.restart()
    }

    property var antesDeGuardar: null

    // Guarda já, se algo mudou. Devolve false só quando não deu para guardar.
    function agora() {
        _espera.stop()
        if (_lida && antesDeGuardar && antesDeGuardar())
            return true
        const guardou = !_lida || _guardar(JSON.stringify(retrato()), false)
        if (!guardou && repetirSeFalhar && _lida)
            _espera.restart()
        return guardou
    }

    // A impressão usa a folha da tela, mas só pode limpar o que estava no disco nesse instante.
    function estadoAtual() {
        const dados = _sabeDeQuem ? _consultar() : _perguntar()
        return _sabeDeQuem && dados.de === _de ? dados.estado : undefined
    }

    function limparSeIgual(estado) {
        _paraApagar = estado
        _ultimo = estado === null ? "null" : ""
        return agora()
    }

    // A lista assumiu as escolhas. Só uma limpeza de impressão pode continuar pendente.
    function cancelarGravacao() {
        _espera.stop()
        falhou = _paraApagar !== null
        return JSON.parse(_ultimo || "null")
    }

    // A operação terminou (a loja foi criada, a pessoa entrou): a lembrança sai e nada mais é guardado até o próximo ler().
    function esquecer() {
        _espera.stop()
        _lida = false
        _ultimo = ""
        const r = Api.chamar("lembranca_guardar", { tela: nomeDaTela, acesso: acesso, de: _de, estado: null })
        return !!(r && r.ok)
    }

    // Pergunta ao núcleo a lembrança desta tela e de quem ela é. Só a tela de acesso não tem pessoa.
    function _consultar() {
        const r = consultar()
        return r && r.ok && r.dados ? r.dados : {}
    }

    function _perguntar() {
        const dados = _consultar()
        _pedidoEdicao = 0
        _geracaoBusca = dados.geracaoBusca || ""
        _de = dados.de || ""
        _sabeDeQuem = acesso || _de !== ""
        return dados
    }

    // `saindo`: a tela está acabando. A pessoa conectada já pode ser outra: ninguém mais pergunta de quem é, nem avisa.
    function _guardar(texto, saindo) {
        _pedidoEdicao = 0
        if (texto === _ultimo) {
            falhou = false
            return true
        }
        if (!_sabeDeQuem && !saindo) {
            const dados = _perguntar()
            if (dados.estado && completar) {
                completar(dados.estado)
                texto = JSON.stringify(retrato())
            }
        }
        const pedido = { tela: nomeDaTela, acesso: acesso, de: _de, estado: JSON.parse(texto) }
        if (_geracaoBusca)
            pedido.geracaoBusca = _geracaoBusca
        if (pedido.estado === null && _paraApagar !== null)
            pedido.estadoEsperado = _paraApagar
        // Escolher a mesma posição de novo também cria uma versão. A chave fica só na cópia para o disco.
        if (pedido.estado && exigirConfirmacao)
            pedido.estado.versao = Api.novaChave()
        const r = _sabeDeQuem ? Api.chamar("lembranca_guardar", pedido) : null
        const confirmado = r && r.ok && r.dados && (texto === "null"
                ? r.dados.apagado === true || (_paraApagar !== null && r.dados.superada === true)
                : r.dados.guardado)
        falhou = (texto === "null" || exigirConfirmacao) ? confirmado !== true : !(r && r.ok)
        if (!falhou) {
            _ultimo = confirmado === true ? texto : ""
            _paraApagar = null
            return true
        }
        _avisarFalha(saindo)
        return false
    }

    function _avisarFalha(saindo) {
        // Uma vez só: a pessoa está procurando uma peça, não cuidando disto.
        if (!saindo && avisarFalha && !_avisou) {
            _avisou = true
            ServicosDaTela.avisar("Não deu para guardar a busca e as escolhas desta tela. Pode continuar: elas só não vão voltar sozinhas quando você abrir esta tela de novo.",
                                  "erro")
        }
    }

    function _entrada() {
        return campoDaBusca ? campoDaBusca.entrada || campoDaBusca : null
    }

    function _selecionar() {
        const e = _entrada()
        if (!_porSelecionar || !e)
            return
        e.selectAll()
        if (e.activeFocus)
            _porSelecionar = false
    }

    // O campo costuma ganhar o foco depois de a tela voltar, e o clique põe o cursor no meio do texto: a seleção é
    // refeita quando o foco chega, uma vez.
    Connections {
        target: lembranca._porSelecionar ? lembranca._entrada() : null
        function onActiveFocusChanged() {
            Qt.callLater(lembranca._selecionar)
        }
    }

    // A tela ficou escondida (o F11, a guia, outra tela por cima).
    onVisibleChanged: {
        if (!visible)
            agora()
    }

    Connections {
        target: Qt.application
        function onAboutToQuit() {
            lembranca.agora()
        }
    }

    Component.onDestruction: {
        _espera.stop()
        if (!_lida)
            return
        // A de acesso vai mesmo sem mudança: se a pessoa entrou, é nesta hora que o núcleo a apaga.
        if (acesso)
            _ultimo = ""
        _guardar(JSON.stringify(retrato()), true)
    }
}
