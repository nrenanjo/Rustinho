import QtQuick
import rustinho

// Selo de situação ("Vencida", "Paga", "Em aberto"): 26 de altura, sempre com a palavra (024, 01 §2.3 e §7.1).
Rectangle {
    id: chip
    property string texto: ""
    // O que ele quer dizer: "certo", "atencao", "erro" ou "neutro" ("Em aberto" é sempre neutro). As telas que ainda
    // dizem a cor em `color` e `corTexto` continuam valendo até a tarefa de cada uma.
    property string funcao: "neutro"
    property color corTexto: Tema.selo[funcao].texto
    visible: texto !== ""
    radius: height / 2
    color: Tema.selo[funcao].fundo
    implicitWidth: rotulo.implicitWidth + 20
    implicitHeight: Tema.medida.selo
    // Uma cor transparente fica sobre o campo, e não sobre a linha: o texto continua legível.
    Rectangle {
        visible: Tema.roxo && chip.color.a < 1
        anchors.fill: parent
        radius: chip.radius
        color: Tema.campo
        z: -1
    }
    Text {
        id: rotulo
        anchors.centerIn: parent
        width: Math.min(implicitWidth, Math.max(0, chip.width - 12))
        text: chip.texto
        textFormat: Text.PlainText
        color: Tema.tintaNo(Tema.superficie(chip.color, Tema.roxo ? Tema.campo : chip.palette.window), chip.corTexto)
        font: Tema.letra.selo
        horizontalAlignment: Text.AlignHCenter
        elide: Text.ElideRight
    }
}
