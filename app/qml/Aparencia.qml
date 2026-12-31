import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

ColumnLayout {
    id: seletor
    signal falhou(string mensagem)
    // O ArrastoLista da página: quem arrasta com o dedo em cima de um tema rola, sem escolher.
    property var arrasto: null

    function escolher(tema) {
        if (Tema.tema === tema)
            return
        const r = Api.chamar("aparencia_salvar", { tema: tema })
        if (r.ok && r.dados)
            Tema.tema = r.dados.tema
        else
            falhou(r.erro || "Não foi possível salvar o tema.")
    }

    GridLayout {
        id: opcoes
        columns: width < Tema.medida.janelinhaLista ? 2 : 4
        rowSpacing: Tema.medida.entreCartoes
        columnSpacing: Tema.medida.entreCartoes
        Layout.fillWidth: true
        Repeater {
            model: [{ tema: "dely", nome: "Dely" },
                    { tema: "dely_noite", nome: "Dely noite" },
                    { tema: "cerejeira", nome: "Cerejeira" },
                    { tema: "cerejeira_noite", nome: "Cerejeira noite" }]
            id: temas
            delegate: AbstractButton {
                PointHandler { onGrabChanged: (t, p) => seletor.arrasto?.observar(t, p) }
                id: opcao
                required property var modelData
                required property int index
                readonly property var cores: Tema.paletas.modos[modelData.tema.replace("_", "-")]
                readonly property bool escolhido: Tema.modo === modelData.tema
                text: modelData.nome
                objectName: "tema_" + modelData.tema
                Accessible.role: Accessible.RadioButton
                Accessible.name: text
                Accessible.checked: escolhido
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                Layout.fillHeight: true
                padding: Tema.e3
                focusPolicy: Qt.StrongFocus
                onClicked: seletor.escolher(modelData.tema)
                Keys.onReturnPressed: click()
                Keys.onEnterPressed: click()
                KeyNavigation.left: temas.itemAt(index - 1)
                KeyNavigation.right: temas.itemAt(index + 1)
                KeyNavigation.up: temas.itemAt(index - opcoes.columns)
                KeyNavigation.down: temas.itemAt(index + opcoes.columns)
                background: SuperficieCartao {
                    deEscolha: true
                    focoDoCartao: opcao.visualFocus
                    color: opcao.escolhido ? Tema.selecao : opcao.hovered ? Tema.zebra : Tema.cartao
                    radius: Tema.medida.raioCampo
                }
                contentItem: ColumnLayout {
                    spacing: Tema.e2
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: Tema.medida.linhaDupla
                        radius: Tema.medida.raioCampo
                        color: opcao.cores.fundo
                        GridLayout {
                            anchors.fill: parent
                            anchors.margins: Tema.e2
                            columns: 2
                            rowSpacing: Tema.e1
                            columnSpacing: Tema.e1
                            Repeater {
                                model: 6
                                Rectangle {
                                    required property int index
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    color: index === 0 ? opcao.cores.acao : opcao.cores.cartao
                                    radius: Tema.e2
                                }
                            }
                        }
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Tema.e1
                        Image {
                            source: "qrc:/qt/qml/rustinho/icone/" + (opcao.index < 2 ? "planeta.png" : "rustinho-grande.png")
                            Layout.preferredWidth: Tema.e5
                            Layout.preferredHeight: Tema.e5
                            fillMode: Image.PreserveAspectFit
                        }
                        Text {
                            textFormat: Text.PlainText
                            text: opcao.text
                            font: Tema.letra.rotulo
                            color: Tema.tinta
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                        }
                        Icone {
                            visible: opcao.escolhido
                            nome: "check"
                            tamanho: Tema.e4
                            cor: Tema.acao
                        }
                    }
                }
            }
        }
    }
}
