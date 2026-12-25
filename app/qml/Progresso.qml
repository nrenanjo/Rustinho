import QtQuick
import rustinho

// A espera: uma barra de 8 com o texto do que está acontecendo (024, 01 §7.2). Nunca só um giro.
// Com medida (`valor`, de 0 a 1), a barra cheia vai até ali e só anda quando a medida muda. Sem ela, uma faixa passa de um
// lado ao outro, sem prometer quanto falta; no movimento reduzido, a faixa fica parada no meio, e quem fala é o texto.
Item {
    id: progresso
    // O que está acontecendo: "Lendo as notas…". Sempre à vista.
    property string texto: ""
    // Quanto já foi, de 0 a 1. Negativo: ainda não se sabe.
    property real valor: -1
    // O mesmo, em palavras: "3 de 12 notas".
    property string medida: ""
    readonly property bool medido: isFinite(valor) && valor >= 0
    readonly property real parte: medido ? Math.min(1, valor) : 0
    readonly property bool andando: passa.running
    readonly property string _dito: texto || "Aguarde um instante…"

    implicitWidth: 320
    implicitHeight: barra.y + barra.height
    Accessible.role: Accessible.ProgressBar
    Accessible.name: medida !== "" ? _dito + " " + medida : _dito
    Component.onCompleted: if (texto === "") console.warn("Progresso sem o texto do que está acontecendo")

    Text {
        id: frase
        objectName: "fraseDoProgresso"
        width: progresso.width - (quanto.visible ? quanto.width + Tema.e3 : 0)
        text: progresso._dito
        textFormat: Text.PlainText
        color: Tema.tintaNo(palette.window)
        font: Tema.letra.corpo
        wrapMode: Text.Wrap
        Accessible.ignored: true
    }
    Text {
        id: quanto
        objectName: "medidaDoProgresso"
        visible: text !== ""
        anchors.right: parent.right
        anchors.baseline: frase.baseline
        text: progresso.medida
        textFormat: Text.PlainText
        color: Tema.tintaSuaveNo(palette.window)
        font: Tema.letra.rotulo
        Accessible.ignored: true
    }
    Rectangle {
        id: barra
        objectName: "barraDoProgresso"
        y: Math.max(frase.height, quanto.visible ? quanto.height : 0) + Tema.e2
        width: progresso.width
        height: 8
        radius: 4
        color: Tema.trilho
        clip: true
        Rectangle {
            objectName: "cheiaDoProgresso"
            visible: progresso.medido
            width: barra.width * progresso.parte
            height: barra.height
            radius: 4
            color: Tema.acao
            Behavior on width { NumberAnimation { duration: Tema.duracaoPosicao(160) } }
        }
        Rectangle {
            id: faixa
            objectName: "faixaDoProgresso"
            visible: !progresso.medido
            readonly property real descanso: (barra.width - width) / 2
            width: barra.width * 0.32
            height: barra.height
            radius: 4
            color: Tema.acao
            x: descanso
            NumberAnimation on x {
                id: passa
                // Com a espera fora da vista, nada anda.
                running: progresso.visible && !progresso.medido && !Tema.movimentoReduzido
                loops: Animation.Infinite
                from: -faixa.width
                to: barra.width
                duration: 1300
                onRunningChanged: if (!running) faixa.x = Qt.binding(() => faixa.descanso)
            }
        }
    }
}
