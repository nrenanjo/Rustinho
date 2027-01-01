import QtQuick
import rustinho

// Na margem da linha, fora das colunas e dos controles. O clique continua sendo da linha.
Image {
    required property LinhaBase linhaDaMarca
    parent: linhaDaMarca
    objectName: "marcaLaya"
    anchors.right: parent.right
    anchors.bottom: parent.bottom
    width: linhaDaMarca.folgaDaLinha
    height: width
    source: visible ? "qrc:/qt/qml/rustinho/icone/L-Laya.png" : ""
    sourceSize: Qt.size(64, 64)
    mipmap: true
    Accessible.ignored: true
}
