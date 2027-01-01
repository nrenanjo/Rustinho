import QtQuick

// Filhos diretos de um Flow, na ordem de leitura. O toque curto fica com o botão.
DragHandler {
    id: gesto
    target: null
    acceptedButtons: Qt.LeftButton
    cursorShape: active ? Qt.ClosedHandCursor : Qt.OpenHandCursor
    required property string chave
    required property var ordem
    signal mover(int de, int para)

    function botoes() {
        return Array.from(parent.parent.children).filter(b => b.visible && !!b.clicked)
    }
    function transferir(para) {
        const de = ordem.indexOf(chave)
        if (de < 0 || para < 0 || para >= ordem.length || de === para)
            return
        const faixa = parent.parent
        mover(de, para)
        // A troca do modelo pode reconstruir todos os botões do Repeater.
        if (faixa) {
            const alvo = Array.from(faixa.children).filter(b => b.visible && !!b.clicked)[para]
            if (alvo)
                alvo.forceActiveFocus(Qt.TabFocusReason)
        }
    }
    function tecla(evento) {
        if (!enabled || evento.modifiers !== Qt.AltModifier ||
                ![Qt.Key_Left, Qt.Key_Right, Qt.Key_Up, Qt.Key_Down].includes(evento.key))
            return false
        evento.accepted = true
        const antes = evento.key === Qt.Key_Left || evento.key === Qt.Key_Up
        transferir(ordem.indexOf(chave) + (antes ? -1 : 1))
        return true
    }
    onGrabChanged: (transicao, ponto) => {
        if (transicao !== PointerDevice.UngrabExclusive || !parent || !parent.parent)
            return
        // Ignorar cancelamento e soltura fora da faixa. O ponto é da cena,
        // inclusive se a pílula de destino estiver em outra linha.
        const faixa = parent.parent
        const p = faixa.mapFromItem(null, ponto.scenePosition.x, ponto.scenePosition.y)
        const para = botoes().findIndex(b => p.x >= b.x && p.x < b.x + b.width &&
                                                  p.y >= b.y && p.y < b.y + b.height)
        transferir(para)
    }
}
