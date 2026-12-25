import QtQuick

// O Qt 6.8 pode manter a mesma posição local enquanto a linha se move.
// Observe a cena desde a pressão, inclusive quando o mouse sai da linha.
PointHandler {
    property bool arrastou: false
    onGrabChanged: (transicao, ponto) => {
        if (transicao === PointerDevice.GrabPassive)
            arrastou = false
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
