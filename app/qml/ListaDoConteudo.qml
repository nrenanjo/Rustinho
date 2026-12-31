import QtQuick
import QtQuick.Layouts
import rustinho

// O quadro com a lista de um ConteudoDoAviso: tem o tamanho das linhas e, se faltar altura, só ele rola; o texto em volta e os
// botões continuam à vista.
SuperficieCartao {
    id: quadroDoConteudo
    property alias listaDoQuadro: linhas
    property alias modeloDoQuadro: linhas.model
    property alias linhaDoQuadro: linhas.delegate
    readonly property real _beirada: 10
    readonly property real _tudo: linhas.contentHeight + 2 * _beirada
    readonly property real alturaMinima: Math.min(_tudo, Tema.medida.linhaDupla + 2 * _beirada)

    radius: 14
    Layout.fillWidth: true
    Layout.fillHeight: true
    Layout.minimumHeight: alturaMinima
    Layout.preferredHeight: _tudo
    Layout.maximumHeight: _tudo

    ListaBase {
        id: linhas
        y: quadroDoConteudo._beirada
        width: parent.width
        height: parent.height - 2 * quadroDoConteudo._beirada
        // A folga é a do próprio quadro.
        footer: null
    }
}
