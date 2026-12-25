import QtQuick
import rustinho

// A sombra em volta de um cartão, de um botão claro ou de uma janelinha (024, 01 §2.4), nos quatro lados.
// É uma imagem de 9 partes por tema, esticada (identidade/gerar_sombras.py): nada é calculado a cada quadro e não há
// camada fora da tela. Fica atrás de quem a contém.
BorderImage {
    id: sombra
    // Tema.sombraCartao, Tema.sombraLeve (botão claro, pílula), Tema.sombraDestaque ou Tema.sombraJanelinha
    property var jeito: Tema.sombraCartao

    z: -1
    anchors.fill: parent
    anchors.leftMargin: -jeito.desfoque
    anchors.rightMargin: -jeito.desfoque
    anchors.topMargin: jeito.desce - jeito.desfoque
    anchors.bottomMargin: -jeito.desce - jeito.desfoque
    // Cada borda da imagem vai até onde passa do cartão mais `dentro`. Num cartão baixo ou estreito elas não cabem e a
    // imagem se partiria num degrau seco: aí cada uma para no meio, e a sombra de fora fica igual à de um cartão grande.
    readonly property int borda: jeito.desfoque + jeito.dentro
    border.left: Math.min(borda, Math.floor(width / 2))
    border.right: border.left
    border.top: Math.min(borda, Math.floor(height / 2))
    border.bottom: border.top
    opacity: jeito.forca
    source: "qrc:/qt/qml/rustinho/icone/sombra-" + jeito.nome + "-" + (Tema.escuro ? "noite" : Tema.roxo ? "cerejeira" : "dely") + ".png"
}
