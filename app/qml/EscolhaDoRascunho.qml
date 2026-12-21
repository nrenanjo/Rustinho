import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// 016 T081 F5 (dono, 09/12): o rascunho retomado e o cadastro mudaram o mesmo campo, cada um de um jeito. Só esses
// campos aparecem aqui (o que mudou de um lado só já foi resolvido sozinho); para cada um, a pessoa escolhe entre o
// valor de agora e o anotado. "Continuar" só se acende com todos escolhidos. A seta (ou o Esc) fecha sem escolher:
// a ficha volta sem mudar nada, e o rascunho continua nos Rascunhos (nada se perde).
Painel {
    id: escolha
    objectName: "escolhaDoRascunho"
    titulo: "O cadastro mudou"
    tamanhoTitulo: Tema.estreito ? 24 : 28
    // [{ chave, rotulo, agora, anotado }] (os textos já prontos para mostrar)
    property var conflitos: []
    property var escolhas: ({})
    property var aoEscolher: null
    property var aoDesistir: null
    property bool _escolheu: false
    readonly property bool completo: {
        for (const c of conflitos)
            if (escolhas[c.chave] === undefined)
                return false
        return conflitos.length > 0
    }
    // A janelinha abre enquanto a ficha entra na pilha, e a ficha pega o foco depois: o CloseOnEscape do Qt (que só
    // vale com o foco na janelinha) perdia o Esc, que ia para a ficha e a tirava da pilha, deixando a janelinha
    // aberta sobre os Rascunhos. Com voltarUmPasso, o Esc é o atalho do Painel, que vale com o foco em qualquer lugar
    // (só quando esta é a janelinha de cima); sem passo para voltar, ele fecha como a seta.
    voltarUmPasso: function () { return false }
    width: Math.min(680, Tema.largura - 24)
    height: Math.min(implicitHeight, Tema.altura - 24)
    padding: Tema.estreito ? 16 : 20
    bottomPadding: Tema.estreito ? 14 : 18

    function mostrar(lista, aoEscolherFn, aoDesistirFn) {
        conflitos = lista
        escolhas = ({})
        aoEscolher = aoEscolherFn
        aoDesistir = aoDesistirFn
        _escolheu = false
        open()
    }
    function marcar(chave, lado) {
        const e = Object.assign({}, escolhas)
        e[chave] = lado
        escolhas = e
    }
    onClosed: {
        const fn = _escolheu ? null : aoDesistir
        aoEscolher = null
        aoDesistir = null
        if (fn)
            fn()
    }

    contentItem: ColumnLayout {
        spacing: 12

        Nota {
            text: escolha.conflitos.length === 1
                  ? "Depois do rascunho, este campo também foi mudado no cadastro. Escolha qual valor fica."
                  : "Depois do rascunho, estes campos também foram mudados no cadastro. Escolha qual valor fica em cada um."
            Layout.fillWidth: true
        }

        Flickable {
            ArrastoLista {}
            id: rolagem
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredHeight: corpo.implicitHeight
            contentHeight: corpo.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {
                policy: rolagem.contentHeight > rolagem.height + 1 ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded
            }

            ColumnLayout {
                id: corpo
                width: rolagem.width
                spacing: 10

                Repeater {
                    model: escolha.conflitos
                    delegate: Faixa {
                        id: faixaCampo
                        required property var modelData
                        readonly property string lado: escolha.escolhas[modelData.chave] || ""
                        titulo: modelData.rotulo
                        Layout.fillWidth: true
                        GridLayout {
                            columns: Tema.estreito ? 1 : 2
                            columnSpacing: 14
                            rowSpacing: 8
                            Layout.fillWidth: true
                            ColumnLayout {
                                spacing: 6
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                Layout.alignment: Qt.AlignTop
                                Nota { text: "Agora no cadastro"; font.pixelSize: 13 }
                                Text {
                                    text: faixaCampo.modelData.agora
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font.family: Tema.texto
                                    font.pixelSize: 15
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                                Botao {
                                    text: "Ficar com o de agora"
                                    tipo: faixaCampo.lado === "agora" ? "principal" : "secundario"
                                    icone: faixaCampo.lado === "agora" ? "check" : ""
                                    onClicked: escolha.marcar(faixaCampo.modelData.chave, "agora")
                                }
                            }
                            ColumnLayout {
                                spacing: 6
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                Layout.alignment: Qt.AlignTop
                                Nota { text: "Anotado no rascunho"; font.pixelSize: 13 }
                                Text {
                                    text: faixaCampo.modelData.anotado
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font.family: Tema.texto
                                    font.pixelSize: 15
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                                Botao {
                                    text: "Usar o anotado"
                                    tipo: faixaCampo.lado === "anotado" ? "principal" : "secundario"
                                    icone: faixaCampo.lado === "anotado" ? "check" : ""
                                    onClicked: escolha.marcar(faixaCampo.modelData.chave, "anotado")
                                }
                            }
                        }
                    }
                }
            }
        }

        Botao {
            text: "Continuar"
            objectName: "escolhaDoRascunhoContinuar"
            enabled: escolha.completo
            Layout.alignment: Qt.AlignRight
            onClicked: {
                const fn = escolha.aoEscolher
                const e = escolha.escolhas
                escolha._escolheu = true
                escolha.close()
                if (fn)
                    fn(e)
            }
        }
    }
}
