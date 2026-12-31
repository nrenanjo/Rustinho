import QtQuick

// O Qt 6.8 pode manter a mesma posição local enquanto a linha se move.
// Observe a cena desde a pressão, inclusive quando o mouse sai da linha.
PointHandler {
    id: gesto
    property bool arrastou: false
    // Quando a lista assume o arrasto, a linha deixa de receber o caminho do mouse. Quem o levasse embora e voltasse ao mesmo
    // lugar abriria a linha ao soltar: as listas em volta dizem se foram arrastadas.
    //
    // É uma propriedade ligada, e não um `connect` no `dragStarted`: a linha pode deixar de existir com a mão nela (a lista
    // mudou), e o próximo arrasto chamaria a que sumiu, o que no Qt 6.8 fecha o programa.
    property bool seguindo: false
    readonly property bool rolou: seguindo && _algumaRola()
    onRolouChanged: {
        if (rolou)
            arrastou = true
    }
    function _algumaRola() {
        for (let i = gesto.parent; i; i = i.parent) {
            if (i instanceof Flickable && i.dragging)
                return true
        }
        return false
    }
    onGrabChanged: (transicao, ponto) => {
        if (transicao === PointerDevice.GrabPassive) {
            arrastou = false
            seguindo = true
        } else if (transicao === PointerDevice.UngrabPassive || transicao === PointerDevice.CancelGrabPassive)
            seguindo = false
    }
    // De lado também: o Qt 6.12 já não conta como clique, e o 6.8 contava.
    function longe(p) {
        return Math.max(Math.abs(p.scenePosition.x - p.scenePressPosition.x), Math.abs(p.scenePosition.y - p.scenePressPosition.y)) > dragThreshold
    }
    onPointChanged: {
        if (active && longe(point))
            arrastou = true
    }
    function clique(p) { return !arrastou && !longe(p) }
}
