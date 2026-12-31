import QtQuick
import QtQuick.Controls.Basic
import rustinho

// A luzinha do Início: há aviso que a pessoa dispensou e que ainda não se resolveu. Um ponto de luz na cor do tema, parado,
// sem número. Um clique mostra esses avisos; outro os guarda de volta. Sem nada guardado, ela não existe.
AbstractButton {
    id: luz
    // Os avisos guardados estão à mostra.
    property bool aberta: false
    implicitWidth: Tema.medida.alvo
    implicitHeight: Tema.medida.alvo
    focusPolicy: Qt.StrongFocus
    text: aberta ? "Esconder os avisos guardados" : "Ver os avisos guardados"
    Accessible.role: Accessible.Button
    Accessible.name: text
    HoverHandler { cursorShape: Qt.PointingHandCursor }

    contentItem: Item {
        // O brilho em volta do ponto: dois anéis cada vez mais fracos.
        Repeater {
            model: [{ lado: 26, forca: 0.14 }, { lado: 18, forca: 0.26 }]
            Rectangle {
                required property var modelData
                anchors.centerIn: parent
                width: modelData.lado
                height: width
                radius: width / 2
                color: Qt.alpha(Tema.acaoViva, modelData.forca * (luz.hovered || luz.aberta ? 1.8 : 1))
            }
        }
        Rectangle {
            objectName: "pontoDaLuz"
            anchors.centerIn: parent
            width: 9
            height: 9
            radius: 4.5
            color: Tema.acaoViva
        }
        Rectangle {
            anchors.centerIn: parent
            visible: luz.visualFocus
            width: 32
            height: 32
            radius: 16
            color: "transparent"
            border.width: 2
            border.color: Tema.foco
        }
    }
    background: null
    ToolTip.visible: hovered
    ToolTip.delay: 600
    ToolTip.text: Tema.dicaSegura(text)
}
