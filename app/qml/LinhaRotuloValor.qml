import QtQuick
import rustinho

// Rótulo à esquerda e valor à direita, sem fio (024, 01 §7.2): 48 de altura; cresce quando o texto não cabe numa linha.
Item {
    id: linha
    property string rotulo: ""
    property string valor: ""
    // Dinheiro, custo, documento: com o olho fechado, sai coberto, na tela e no leitor de tela.
    property bool sensivel: false
    // Um total ou o que a pessoa mais procura.
    property bool forte: false
    property color corDoValor: Tema.tintaNo(palette.window)
    readonly property string mostrado: sensivel ? Tema.valor(valor) : valor

    implicitWidth: nome.implicitWidth + 16 + quanto.implicitWidth
    implicitHeight: Math.max(Tema.medida.rotuloValor, nome.height + 12, quanto.height + 12)
    Accessible.role: Accessible.StaticText
    Accessible.name: rotulo + ": " + mostrado

    // Quando os dois não cabem lado a lado, o valor fica com até 60% e o resto é do rótulo.
    readonly property bool _cabe: Math.ceil(nome.implicitWidth) + 16 + Math.ceil(quanto.implicitWidth) <= width
    Text {
        id: nome
        objectName: "rotuloDaLinha"
        anchors.verticalCenter: parent.verticalCenter
        width: linha._cabe ? Math.ceil(implicitWidth) : Math.max(0, linha.width - quanto.width - 16)
        text: linha.rotulo
        textFormat: Text.PlainText
        color: Tema.tintaSuaveNo(palette.window)
        font: Tema.letra.corpo
        wrapMode: Text.Wrap
        Accessible.ignored: true
    }
    Text {
        id: quanto
        objectName: "valorDaLinha"
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        width: linha._cabe ? Math.ceil(implicitWidth) : Math.min(Math.ceil(implicitWidth), linha.width * 0.6)
        text: linha.mostrado
        textFormat: Text.PlainText
        color: linha.corDoValor
        font.family: Tema.texto
        font.pixelSize: linha.forte ? Tema.letra.tituloCartao.pixelSize : Tema.letra.corpo.pixelSize
        font.weight: Font.DemiBold
        horizontalAlignment: Text.AlignRight
        wrapMode: Text.Wrap
        Accessible.ignored: true
    }
}
