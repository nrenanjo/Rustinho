import QtQuick

Item {
    anchors.fill: parent
    // A ficha apagada é desabilitada. Observe no contentItem habilitado,
    // com a área de toque limitada ao texto, mesmo após uma mudança de layout.
    property Item limite
    containmentMask: limite ? mascara : null
    QtObject {
        id: mascara
        function contains(p: point): bool {
            return !!limite && limite.visible && limite.contains(limite.mapFromItem(parent, p))
        }
    }
    z: 1
    PointHandler { id: pressao }
    TravaRolagem {
        ancestrais: true
        origem: pressao.active && parent.visible && parent.enabled ? parent : null
    }
}
