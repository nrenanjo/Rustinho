import QtQuick
import QtQuick.Controls.Basic
import rustinho

// A lista das telas (024, 01 §7.2, §7.3 e §7.5). Quem usa dá o `model` e uma LinhaBase como `delegate`; o resto nasce junto:
// uma trave só, que segue as setas e o mouse; o arrasto com freio; a folga do fim; o Tab que entra pela linha atual, passa
// pelos botões dela e sai; e a linha atual sempre à vista quando se anda pelo teclado.
// A linha atual é o `currentIndex`. As setas chegam aqui quando o cursor está na lista; a tela que fica com o cursor na
// busca chama andarNaLista(1) e andarNaLista(-1). A própria linha recebe o Enter quando está com o foco.
// Quem digita num campo da lista (de uma linha, do cabeçalho ou do rodapé) fica com o cursor. Mas a linha que se refaz, ou que
// sai da vista sem ser a atual, leva o campo dela junto: a tela com campo na linha guarda cada letra.
// A lista corta as linhas em reta: num quadro de cantos redondos, ela para antes da curva (bottomMargin: Tema.raioCartao; em
// cima, a curva é do CabecalhoLista, ou de um topMargin igual).
ListView {
    ArrastoLista { id: arrasto }
    id: lista
    // Só para ler: nenhuma linha abre, não há trave, e as setas rolam.
    property bool soParaLer: false
    property int linhasPorPagina: 8
    // Falso onde o cursor mora numa caixa ou num campo da linha: o ponteiro que passa por outra não o tira de lá.
    property bool seguirMouse: true
    // A altura do que flutua por cima do pé da lista ("Limpar filtros"): as setas não param uma linha embaixo dele.
    property real cobertoEmbaixo: 0

    clip: true
    currentIndex: -1
    boundsBehavior: Flickable.StopAtBounds
    keyNavigationEnabled: false
    // Quem mostra a linha atual é esta lista: a do Qt rolaria também quando o mouse passa numa linha cortada.
    highlightFollowsCurrentItem: false
    ScrollBar.vertical: ScrollBar {}
    // "listaDePecas" → "fimDeListaDePecas"
    footer: FolgaDoFim { objectName: "fimDe" + lista.objectName.charAt(0).toUpperCase() + lista.objectName.slice(1) }
    Accessible.role: Accessible.List

    // Sem linha atual, o Tab para na própria lista, que escolhe a primeira à vista.
    activeFocusOnTab: count > 0 && (soParaLer || !currentItem || currentItem.recebeTrave === false)

    // ---- Andar ----
    // Quem mudou a linha: a pessoa (andando) ou, fora disso, a lista que se refez ou a tela.
    property bool _andando: false
    property bool _semRolar: false
    property string _quemEra: ""
    property double _trocouEm: 0
    // A lista se refez há menos de 0,4 s e, na linha atual, ficou outro registro (a peça apagada saiu, e a de baixo subiu):
    // a tecla de quem ia apertar de novo não abre a errada. É a mesma regra do clique (decisão 2c). A linha que acabou de ser
    // tirada só sai no quadro seguinte: por isso a lista é posta em ordem antes.
    function linhaTrocouSozinha() {
        forceLayout()
        return (_menu && _menu.acabouDeAgir) || Date.now() - _trocouEm < 400
    }
    function _quem() { return currentItem ? (_registro(currentIndex) ?? "") + " " + (currentItem.nomeDaLinha || "") : "" }
    function _anotarQuem() { if (!_acabou) _quemEra = _quem() }
    // O que fica para a volta seguinte (Qt.callLater) pode chegar depois de a lista sair com a página dela, já sem as funções.
    property bool _acabou: false
    Component.onDestruction: _acabou = true
    // O Qt dá este aviso sempre que o `model` troca, também por outro do mesmo tamanho; e ainda no meio da troca, sem linha
    // atual: aí não há o que comparar.
    onCountChanged: {
        if (currentItem && _quemEra !== "" && _quem() !== _quemEra)
            _trocouEm = Date.now()
    }

    function _por(i, semRolar) {
        const antes = [_semRolar, _andando]
        _semRolar = semRolar
        _andando = true
        _anotarCampo()
        currentIndex = i;
        [_semRolar, _andando] = antes
    }
    // Põe a trave na linha, sem rolar (o clique) ou rolando até ela.
    function irParaLinha(i, semRolar) {
        if (i >= 0 && i < count && i !== currentIndex)
            _por(i, semRolar === true)
    }
    // Anda `passo` linhas, e pula a que não abre nada (um total). Sem para onde ir, fica onde está.
    function andarNaLista(passo) {
        if (count === 0 || soParaLer)
            return
        const antes = currentIndex, sentido = passo < 0 ? -1 : 1
        const alvo = antes < 0 ? _primeiraAVista() : Math.max(0, Math.min(count - 1, antes + passo))
        // Na ponta não há para onde ir. A procura de volta é só para o alvo que não abre nada, ou para sair de um desses (a
        // lista que nasce no título de um grupo).
        if (alvo === antes && (!currentItem || currentItem.recebeTrave !== false))
            return _mostrar()
        for (const [de, vai] of [[alvo, sentido], [alvo - sentido, -sentido]]) {
            for (let i = de; i >= 0 && i < count && i !== antes; i += vai) {
                _por(i, true)
                if (currentItem && currentItem.recebeTrave !== false) {
                    _mostrar()
                    return
                }
            }
        }
        _por(antes, true)
    }
    function _primeiraAVista() { return Math.max(0, indexAt(1, contentY + 1)) }
    // Depois de gravar: a lista se refaz sem voltar ao começo e sem trocar a linha atual, que é procurada pelo registro dela
    // (id, chave ou número); apagada, fica a que tomou o lugar. `refazer` é a função da tela que troca o `model`.
    function refazerNoLugar(refazer) {
        const i = currentIndex, y = contentY - originY, quem = _registro(i), era = _quem(), trocou = _trocouEm
        refazer()
        forceLayout()
        let novo = Math.min(i, count - 1)
        if (quem !== undefined)
            for (let k = 0; k < count; ++k)
                if (_registro(k) === quem) {
                    novo = k
                    break
                }
        // A que continua no lugar não perde o cursor nem por um instante: o campo dela daria o valor por terminado.
        if (novo !== currentIndex)
            currentIndex = -1
        contentY = originY + Math.max(0, Math.min(y, contentHeight - height))
        forceLayout()
        _por(novo, true)
        _anotarQuem()
        _trocouEm = era !== "" && _quemEra !== era ? Date.now() : trocou
    }
    // Para quem põe ou tira linhas longe da vista (uma lista enorme, mostrada aos pedaços): a linha atual é a mesma, e a lista
    // não rola até ela.
    function semRolar(mudar) {
        const antes = [_semRolar, _andando]
        _semRolar = _andando = true
        mudar()
        forceLayout();
        [_semRolar, _andando] = antes
    }
    function _registro(i) {
        const r = i < 0 || i >= count || !model ? undefined : typeof model.get === "function" ? model.get(i) : model[i]
        return r && typeof r === "object" ? r.id ?? r.chave ?? r.numero : undefined
    }
    function _mostrar() {
        if (currentIndex < 0 || !currentItem)
            return
        if (ServicosDaTela.temRolagemPorIndice)
            ServicosDaTela.rolarAteIndice(lista, currentIndex, ListView.Contain)
        else
            positionViewAtIndex(currentIndex, ListView.Contain)
    }
    // O Tab chegou à linha atual, que pode ter ficado longe. O clique num botão dela não rola nada.
    function _mostrarOCursor() {
        // O foco chegou antes da tecla de página. Não desfaça a rolagem para criar folga na linha já inteira.
        if (!_acabou && currentItem && currentItem.cursorNaLinha
                && (currentItem.y < contentY || currentItem.y + currentItem.height > contentY + height - (lista.cobertoEmbaixo || 0)))
            _mostrar()
    }
    onCurrentIndexChanged: {
        if (!_semRolar)
            _mostrar()
        _devolverCursor()
    }
    property Item _noTab: null
    onCurrentItemChanged: {
        _devolverCursor()
        // Só a linha atual entra no Tab. A troca é aqui, e não numa ligação da linha: enquanto ela ainda tem o cursor, o Qt
        // recusa tirá-la do Tab, e ela ficaria nele para sempre.
        if (_noTab) {
            if (!currentItem)
                _noTab.focus = false
            _noTab.entraNoTab = false
        }
        _noTab = currentItem && currentItem.entraNoTab !== undefined ? currentItem : null
        if (_noTab)
            _noTab.entraNoTab = true
        // Quando não foi a pessoa que andou, o nome de antes ainda serve para ver se a lista trocou a linha.
        if (_andando)
            _anotarQuem()
        else
            Qt.callLater(_anotarQuem)
    }

    // ---- O mouse ----
    // A trave só segue o ponteiro que anda. A roda, o arrasto e a lista que se refaz passam linhas por baixo dele parado,
    // e aí nada muda: por isso vale a posição na janela, e a primeira depois de entrar só fica anotada.
    HoverHandler {
        id: mouse
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad | PointerDevice.Stylus
        property point ultimo
        property bool anotado: false
        onHoveredChanged: if (!hovered) anotado = false
        onPointChanged: {
            const p = point.scenePosition
            if (!hovered || (anotado && p.x === ultimo.x && p.y === ultimo.y))
                return
            const andou = anotado && !lista.moving && !arrasto.active
            ultimo = p
            anotado = true
            if (andou)
                lista._seguirMouse(p)
        }
    }
    function _seguirMouse(p) {
        const c = contentItem.mapFromItem(null, p.x, p.y), i = indexAt(c.x, c.y)
        if (soParaLer || !seguirMouse || i < 0 || i === currentIndex || _campoEmUso() || (_menu && _menu.visible))
            return
        const linha = itemAtIndex(i)
        if (linha && linha.recebeTrave !== false)
            _por(i, true)
    }

    // ---- O cursor ----
    // O campo da lista em que se digita, esteja onde estiver dentro dela: o mouse que esbarra e as setas não levam o cursor.
    function _campoEmUso() {
        const c = seguir.noCursor
        return c instanceof TextInput || c instanceof TextEdit ? c : null
    }
    function _linhaComCursor() { return Array.from(contentItem.children).find(i => i.activeFocus && i.ordemDaLinha >= 0) || null }
    // O Qt dá o cursor à linha que passa a ser a atual, e também quando ela só muda de lugar. Quem digitava continua no campo
    // dele, menos no de uma linha que deixa de ser a atual. O campo só é esquecido na volta seguinte: a janela avisa que o
    // cursor saiu antes de a lista avisar que a linha trocou.
    property Item _campo: null
    property Item _linhaDoCampo: null
    function _anotarCampo() {
        if (_acabou)
            return
        _campo = _campoEmUso()
        _linhaDoCampo = _campo ? _linhaComCursor() : null
    }
    function _devolverCursor() {
        if (_campo && activeFocus && !_campo.activeFocus && (!_linhaDoCampo || _linhaDoCampo !== _noTab))
            _campo.forceActiveFocus()
    }
    // A janelinha ou o menu que está com o cursor (também a janelinha em que esta lista mora).
    readonly property Item _comOCursor: Overlay.overlay ? Array.from(Overlay.overlay.visibleChildren).find(i => i && i.activeFocus) || null : null
    property Item _minhaJanelinha: null
    property bool _tinhaCursor: false
    property bool _saindo: false
    onActiveFocusChanged: {
        if (!activeFocus) {
            _saindo = true
            Qt.callLater(_saiu)
            return
        }
        if (_saindo)
            _recolher()
        _saindo = false
        _tinhaCursor = true
        _minhaJanelinha = _comOCursor
        if (soParaLer)
            return
        // O clique num campo ou botão já pôs o cursor numa linha; fora isso, sem linha atual, vale a primeira à vista.
        const linha = _linhaComCursor()
        if (linha && linha.recebeTrave !== false)
            irParaLinha(linha.ordemDaLinha, true)
        else if (!currentItem)
            andarNaLista(1)
        Qt.callLater(_mostrarOCursor)
    }
    // Quem volta à lista volta à linha, e não ao botão de onde saiu: o Enter não cai na lixeira. Uma janelinha aberta por esse
    // botão é diferente: ao fechar, o cursor volta ao lugar exato.
    function _saiu() {
        _saindo = false
        if (_acabou || activeFocus || (_comOCursor && _comOCursor !== _minhaJanelinha))
            return
        _tinhaCursor = false
        _recolher()
    }
    function _recolher() {
        if (currentItem && typeof currentItem.recolherCursor === "function")
            currentItem.recolherCursor()
    }
    // A janelinha ou o menu que apagou a linha fecha sem ter a quem devolver o cursor: ele vai para a linha que ficou no lugar.
    // Só se o cursor ficou sem dono, num lugar que não recebe teclas (a tela, a janela). Quem o chamou para si nesse
    // meio-tempo (a busca, um botão, uma caixa de texto) fica com ele, mesmo com a lista numa seção à parte, onde ela continua
    // com o `focus` dela. Sem o programa para contar onde está o cursor, a lista não arrisca: não o toma de ninguém.
    readonly property Item _donoDoCursor: ServicosDaTela.activeFocusItem
    on_ComOCursorChanged: Qt.callLater(_retomarCursor)
    function _retomarCursor() {
        if (_acabou || !_tinhaCursor || !focus || activeFocus || !visible || !enabled || _comOCursor !== _minhaJanelinha)
            return
        const dono = _donoDoCursor
        if (dono && !(dono.activeFocusOnTab || dono instanceof TextInput || dono instanceof TextEdit))
            forceActiveFocus()
    }
    Keys.onPressed: e => {
        if (_campoEmUso())
            return
        const passo = {[Qt.Key_Down]: 1, [Qt.Key_Up]: -1, [Qt.Key_PageDown]: linhasPorPagina, [Qt.Key_PageUp]: -linhasPorPagina,
                       [Qt.Key_End]: count, [Qt.Key_Home]: -count}[e.key]
        if (passo === undefined || e.modifiers & (Qt.ControlModifier | Qt.AltModifier))
            return
        e.accepted = true
        if (soParaLer)
            contentY = Math.max(originY, Math.min(originY + Math.max(0, contentHeight - height), contentY + passo * Tema.medida.linha))
        else
            andarNaLista(passo)
    }

    // O dedo que toca também manda pontos de mouse: enquanto alguém aperta a lista, eles não contam.
    Connections {
        target: arrasto
        function onActiveChanged() { mouse.anotado = false }
    }
    SeguirFoco {
        id: seguir
        rolagem: lista
        soNosFilhos: true
        onNoCursorChanged: {
            if (lista._campoEmUso())
                lista._anotarCampo()
            else
                Qt.callLater(lista._anotarCampo)
        }
    }

    // ---- O que se vê ----
    // Um retângulo só para a lista toda, que desliza até a linha atual.
    Rectangle {
        id: trave
        objectName: "traveDaLista"
        readonly property Item linha: lista.currentItem && lista.currentItem.recebeTrave !== false && !lista.soParaLer ? lista.currentItem : null
        parent: lista.contentItem
        z: 2
        visible: linha !== null
        width: Tema.medida.trave
        height: linha ? linha.height : 0
        y: linha ? linha.y : 0
        color: Tema.acao
        Behavior on y {
            enabled: trave.visible && !Tema.movimentoReduzido
            NumberAnimation { duration: 110; easing.type: Easing.OutCubic }
        }
    }
    // O anel do cursor: em volta da linha que o tem ou, sem linha atual, da lista. Um botão do cabeçalho ou do rodapé dela tem o
    // anel dele.
    Rectangle {
        objectName: "anelDaLista"
        readonly property bool naLinha: trave.linha !== null && trave.linha.cursorNaLinha === true
        parent: lista
        z: 3
        visible: naLinha || (lista.activeFocus && !seguir.noCursor && !(lista.currentItem && lista.currentItem.activeFocus))
        x: 2
        y: (naLinha ? trave.linha.y - lista.contentY : 0) + 2
        width: lista.width - 4
        height: (naLinha ? trave.linha.height : lista.height) - 4
        radius: 6
        color: "transparent"
        border.width: 2
        border.color: Tema.foco
    }

    // ---- O menu de ações da linha, feito só quando alguém o pede ----
    property var _menu: null
    Component {
        id: menuDaLista
        MenuDaLinha { listaDoMenu: lista }
    }
    function abrirMenuDaLinha(linha, x, y) {
        irParaLinha(linha.ordemDaLinha, true)
        if (!_menu)
            _menu = menuDaLista.createObject(lista)
        _menu.acoesDaLinha = linha.acoesDoMenu
        _menu.popup(linha, x, y)
    }
    onVisibleChanged: if (!visible && _menu) _menu.close()
}
