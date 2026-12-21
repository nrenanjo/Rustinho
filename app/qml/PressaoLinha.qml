import QtQuick

// O Qt 6.8 pode manter a mesma posição local enquanto a linha se move.
// Observe a cena desde a pressão, inclusive quando o mouse sai da linha.
PointHandler {
    property bool arrastou: false
    onGrabChanged: (transicao, ponto) => {
        if (transicao === PointerDevice.GrabPassive)
            arrastou = false
    }
    onPointChanged: {
        if (active && Math.abs(point.scenePosition.y - point.scenePressPosition.y) > dragThreshold)
            arrastou = true
    }
    function clique(p) {
        return !arrastou && Math.abs(p.scenePosition.y - p.scenePressPosition.y) <= dragThreshold
    }
}
