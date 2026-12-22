import QtQuick
import rustinho

// A penumbra acompanha o raio da base. Só a região perto da borda
// inferior precisa de pintura, mesmo se o cartão ocupar a página.
Rectangle {
    id: superficieCartao
    property bool focoDoCartao: false
    color: Tema.cartao
    radius: Tema.raio
    border.width: 0
    palette.window: color

    Rectangle {
        id: penumbra
        z: -1
        visible: parent.height > 0
        readonly property int alcance: Tema.alturaSombraCartao
        x: -2
        y: parent.height - height + alcance
        width: parent.width + 4
        height: Math.max(20, Math.min(parent.height + alcance, 2 * radius + 10))
        radius: superficieCartao.radius + 3
        gradient: Gradient {
            GradientStop { position: 0; color: "transparent" }
            GradientStop { position: 0.4; color: Tema.sombraCartao(0.18) }
            GradientStop { position: 1 - penumbra.alcance / penumbra.height; color: Tema.sombraCartao(0.78) }
            GradientStop { position: 1 - 6 / penumbra.height; color: Tema.sombraCartao(0.39) }
            GradientStop { position: 1 - 3 / penumbra.height; color: Tema.sombraCartao(0.10) }
            GradientStop { position: 1; color: "transparent" }
        }
    }

    // Dentro da área útil, inclusive na última fileira de um Flickable.
    Rectangle {
        z: 1
        visible: superficieCartao.focoDoCartao
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 2
        width: parent.width * 0.72
        height: 3
        radius: 1
        color: Tema.tintaNo(superficieCartao.color)
    }
}
