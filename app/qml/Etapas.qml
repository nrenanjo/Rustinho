import QtQuick
import QtQuick.Layouts
import rustinho

// Os passos de um caminho (ex.: Orçamento, Em serviço, Pronta, Entregue): só leitura, sem sombra nem parada do Tab (024,
// 01 §7.1 e 02e §3.1). Cada um tem um sinal além da cor: visto nos que já passaram, ponto cheio no de agora e um anel nos
// que faltam. Quando não cabem, quebram a linha.
Item {
    id: etapas
    property var modelo: []      // [{ id, nome }]
    property string atual: ""
    readonly property int indice: modelo.findIndex(m => m.id === atual)

    Layout.fillWidth: true
    implicitWidth: _soma
    implicitHeight: fluxo.implicitHeight
    readonly property real _soma: {
        let t = 0
        for (let i = 0; i < repetidor.count; i++) {
            const c = repetidor.itemAt(i)
            if (c)
                t += c.width + (i > 0 ? fluxo.spacing : 0)
        }
        return t
    }

    Flow {
        id: fluxo
        width: etapas.width
        spacing: 8

        Repeater {
            id: repetidor
            model: etapas.modelo
            delegate: Rectangle {
                id: passo
                required property var modelData
                required property int index
                readonly property bool feita: etapas.indice > index
                readonly property bool agora: etapas.indice === index
                readonly property color corTexto: agora ? Tema.tintaNo(color, Tema.acao) : feita ? Tema.selo.certo.texto
                                                                                                : Tema.tintaSuaveNo(palette.window)
                radius: height / 2
                border.width: 0
                height: Tema.medida.subaba
                width: linha.width + 24
                color: agora ? Tema.selecao : feita ? Tema.selo.certo.fundo : "transparent"
                Accessible.role: Accessible.StaticText
                Accessible.name: "Etapa " + (index + 1) + " de " + etapas.modelo.length + ": " + modelData.nome
                                 + (feita ? ", feita" : agora ? "" : ", ainda não")
                Row {
                    id: linha
                    anchors.centerIn: parent
                    spacing: 6
                    Item {
                        objectName: "sinalDaEtapa"
                        width: 14
                        height: 14
                        anchors.verticalCenter: parent.verticalCenter
                        Icone {
                            anchors.centerIn: parent
                            visible: passo.feita
                            nome: "check"
                            tamanho: 14
                            espessura: 2.4
                            cor: passo.corTexto
                        }
                        Rectangle {
                            anchors.centerIn: parent
                            visible: !passo.feita
                            width: 10
                            height: 10
                            radius: 5
                            color: passo.agora ? passo.corTexto : "transparent"
                            border.width: 1.5
                            border.color: passo.corTexto
                        }
                    }
                    Text {
                        text: passo.modelData.nome
                        textFormat: Text.PlainText
                        color: passo.corTexto
                        font: Tema.letra.rotulo
                        Accessible.ignored: true
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
            }
        }
    }
}
