import QtQuick
import QtQuick.Layouts
import QtQuick.Templates as T

// As linhas de uma página que rola, quando podem ser muitas (as palavras aprendidas, os rascunhos, as parcelas de um
// pagamento). Faz o mesmo que um Repeater dentro de um ColumnLayout, mas só cria os blocos de linhas perto do que está à
// vista; dos outros, guarda o lugar. Até um bloco (20 linhas), está tudo criado, como no Repeater. O Tab passa por todas, e a
// página rola até a linha do cursor.
// Uso: no lugar do Repeater, `LinhasDaPagina { modelo: [...]; delegate: ...; Layout.fillWidth: true }`. No delegate, `index` é
// o da linha no bloco (par ou ímpar, dá no mesmo); o da lista toda é `parent.primeira + index`.
Column {
    id: lista
    visible: modelo.length > 0
    Layout.preferredWidth: 1
    property var modelo: []
    property Component delegate: null
    property int porBloco: 20
    // Quanto fica pronto antes e depois do que está à vista.
    property real folga: 400
    // A área que rola: a primeira por fora desta lista.
    readonly property Flickable rolagem: _subir(lista, i => i instanceof Flickable)
    // De um item para fora, o primeiro que é o que se procura, ou null.
    function _subir(item, achar) {
        return !item || achar(item) ? item : _subir(item.parent, achar)
    }
    function subir(item, achar) { return _subir(item, achar) }
    // A altura de uma linha ainda não vista: a média das do primeiro bloco, que está sempre criado.
    readonly property real _estimativa: {
        const b = blocos.count > 0 ? blocos.itemAt(0) : null
        return b && b.conteudo > 0 ? (b.conteudo + spacing) / b.quantas : 40
    }
    property bool _vendo: false

    function _topo() { return mapToItem(rolagem.contentItem, 0, 0).y }
    // Liga os blocos perto do que está à vista e desliga os outros.
    function _ver() {
        if (_vendo || !rolagem || blocos.count < 2)
            return
        _vendo = true
        const cima = rolagem.contentY - folga, baixo = rolagem.contentY + rolagem.height + folga
        // Pela conta das alturas: os blocos que acabaram de nascer ainda não estão no lugar.
        let y = _topo()
        for (let i = 0; i < blocos.count; ++i) {
            const b = blocos.itemAt(i)
            if (!b)
                break
            // O bloco em que está o cursor do teclado fica, mesmo longe: sem ele, o cursor se perderia.
            if (i > 0)
                b.ligado = (y + b.height > cima && y < baixo) || cursor.bloco === b
            y += b.height + spacing
        }
        _vendo = false
    }
    function _verDepois() { Qt.callLater(_ver) }
    // O Tab chegou a um bloco que não existia: ele nasce, e o cursor passa ao primeiro botão dele (ao último, no Shift+Tab). Se
    // ele não tem nenhum, ao do bloco seguinte, ou ao que vem depois da lista.
    function _entrar(b, volta) {
        let alvo = null
        for (let i = 0; b && i < blocos.count; ++i) {
            b.ligado = true
            // Com a altura de verdade, os blocos seguintes mudam de lugar.
            forceLayout()
            alvo = volta ? b.fim.nextItemInFocusChain(false) : b.comeco.nextItemInFocusChain(true)
            b = alvo && alvo.noLugarDe && alvo.noLugarDe.daLista === lista ? alvo.noLugarDe : null
        }
        if (alvo)
            alvo.forceActiveFocus(volta ? Qt.BacktabFocusReason : Qt.TabFocusReason)
        _verDepois()
    }
    onRolagemChanged: _verDepois()
    onHeightChanged: _verDepois()
    Component.onCompleted: _verDepois()
    Connections {
        target: lista.rolagem
        function onContentYChanged() { lista._ver() }
        function onHeightChanged() { lista._verDepois() }
        function onContentHeightChanged() { lista._verDepois() }
    }

    SeguirFoco {
        id: cursor
        rolagem: lista.rolagem
        area: lista
        readonly property Item bloco: lista._subir(noCursor, i => i.daLista === lista)
        onBlocoChanged: lista._verDepois()
    }

    Repeater {
        id: blocos
        model: Math.ceil(lista.modelo.length / lista.porBloco)
        onCountChanged: lista._verDepois()
        delegate: Item {
            id: bloco
            readonly property Item daLista: lista
            required property int index
            readonly property int primeira: index * lista.porBloco
            readonly property int quantas: Math.min(lista.porBloco, lista.modelo.length - primeira)
            property bool ligado: index === 0
            readonly property real conteudo: linhas.item ? linhas.item.implicitHeight : 0
            // A altura de quando esteve criado; antes disso, a estimativa.
            property real _medida: 0
            property real _antes: 0
            onConteudoChanged: if (conteudo > 0) _medida = conteudo
            width: lista.width
            height: _medida > 0 ? _medida : Math.max(0, quantas * lista._estimativa - lista.spacing)
            // O bloco acima do que está à vista que muda de altura não empurra o que a pessoa está vendo.
            onHeightChanged: {
                const f = lista.rolagem, mudou = height - _antes, eraAcima = f && _antes > 0 && lista._topo() + y + _antes <= f.contentY
                _antes = height
                if (eraAcima)
                    f.contentY += mudou
            }
            readonly property Item comeco: vazio
            readonly property Item fim: depois
            // No lugar das linhas que não existem, quem recebe o Tab. Um Control, porque só ele diz se foi Tab ou Shift+Tab.
            T.Control {
                id: vazio
                readonly property Item noLugarDe: bloco
                readonly property bool soDePassagem: true
                visible: !bloco.ligado
                focusPolicy: Qt.TabFocus
                onActiveFocusChanged: if (activeFocus) lista._entrar(bloco, focusReason === Qt.BacktabFocusReason)
            }
            Loader {
                id: linhas
                width: parent.width
                active: bloco.ligado
                sourceComponent: ColumnLayout {
                    readonly property int primeira: bloco.primeira
                    spacing: lista.spacing
                    Repeater {
                        model: lista.modelo.slice(bloco.primeira, bloco.primeira + lista.porBloco)
                        delegate: lista.delegate
                    }
                }
            }
            Item { id: depois }
        }
    }
}
