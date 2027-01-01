import QtQuick
import rustinho

// Uma borda do abismo: o fio na cor do tema, claro no meio e escuro nas pontas, e um brilho leve para os dois lados.
// `paraBaixo`: o preto está embaixo dela (a borda de cima). Só desenho: não recebe clique.
Item {
    id: borda
    property bool paraBaixo: true
    readonly property color viva: Tema.acaoViva
    enabled: false
    height: 0

    component Brilho: Rectangle {
        property real forca
        property bool subindo
        width: borda.width
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.alpha(borda.viva, subindo ? 0 : forca) }
            GradientStop { position: 1; color: Qt.alpha(borda.viva, subindo ? forca : 0) }
        }
    }
    // Do lado do preto, o brilho vai mais longe; do lado da tela, é só um reflexo, e o que está nela continua legível.
    Brilho { height: 14; y: borda.paraBaixo ? 2 : -16; forca: 0.38; subindo: !borda.paraBaixo }
    Brilho { height: 7; y: borda.paraBaixo ? -7 : 0; forca: 0.2; subindo: borda.paraBaixo }
    Rectangle {
        objectName: "fioDoAbismo"
        // Nunca opaco de todo: por processador, o Qt não redesenha o que está atrás do que é opaco, e a TelaRemontada
        // levaria essa linha sem pintura (preta) para o meio de uma pílula.
        opacity: 0.99
        width: parent.width
        height: 2
        // Inteiro do lado do preto: nenhuma linha da tela fica atrás dele (dono: "nada é coberto").
        y: borda.paraBaixo ? 0 : -2
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: Qt.darker(borda.viva, 1.7) }
            GradientStop { position: 0.22; color: borda.viva }
            GradientStop { position: 0.5; color: Qt.tint(borda.viva, Qt.rgba(1, 1, 1, 0.8)) }
            GradientStop { position: 0.78; color: borda.viva }
            GradientStop { position: 1; color: Qt.darker(borda.viva, 1.7) }
        }
    }
}
