import QtQuick
import QtQuick.Layouts
import rustinho

// O modelo guarda cada letra, inclusive enquanto o carro está em edição.
ColumnLayout {
    id: linha
    required property int index
    required property string placa
    required property string descricao
    property bool editando: false

    signal mudou(string campo, string valor)
    signal editar()
    signal terminar()
    signal remover()
    spacing: 0

    function campo(nome) {
        return nome === "placa" ? campoPlaca : campoDescricao
    }

    function focar() {
        campoPlaca.focar()
    }

    LinhaBase {
        id: leitura
        visible: !linha.editando
        ordemDaLinha: linha.index
        entraNoTab: visible
        nomeDaLinha: [linha.placa, linha.descricao].filter(Boolean).join(", ") || "Carro"
        Layout.fillWidth: true
        Layout.preferredHeight: Math.max(Tema.medida.rotuloValor, carro.implicitHeight + Tema.e3)
        onAbriuLinha: linha.editar()
        HoverHandler { id: ponteiro }
        Rectangle {
            parent: leitura
            visible: leitura.activeFocus || ponteiro.hovered
            width: Tema.medida.trave
            height: leitura.height
            color: Tema.acao
        }
        Text {
            text: linha.placa || "—"
            textFormat: Text.PlainText
            color: leitura.corDoTexto
            font: Tema.letra.lista
            Layout.preferredWidth: Tema.medida.linhaDupla + Tema.e6
        }
        Text {
            id: carro
            text: linha.descricao || "Informar carro"
            textFormat: Text.PlainText
            color: leitura.corDoTexto
            font: Tema.letra.lista
            wrapMode: Text.Wrap
            Layout.fillWidth: true
            Layout.minimumWidth: 0
        }
    }

    Linha {
        visible: linha.editando
        spacing: Tema.e3
        Layout.fillWidth: true
        Campo {
            id: campoPlaca
            rotulo: "Placa"
            dica: "Placa"
            maximo: 8
            maiusculas: true
            Layout.preferredWidth: Tema.medida.linhaDupla * 2
            onEditado: linha.mudou("placa", texto)
            onConfirmado: campoDescricao.focar()
        }
        Campo {
            id: campoDescricao
            corretor: "pessoa_salvar"
            participa: linha.visible || linha.editando
            valorEnviado: d => d.veiculos[linha.index].descricao
            rotulo: "Carro"
            dica: "Carro (ex.: Gol G5 1.6 2012 prata)"
            maximo: 60
            Layout.fillWidth: true
            onEditado: linha.mudou("descricao", texto)
            onConfirmado: concluir.click()
        }
        RowLayout {
            Layout.alignment: Qt.AlignBottom
            spacing: Tema.e2
            Botao {
                id: concluir
                text: "Pronto"
                tipo: "secundario"
                onClicked: {
                    linha.terminar()
                    leitura.forceActiveFocus()
                }
            }
            Botao {
                tipo: "discreto"
                icone: "lixeira"
                Accessible.name: "Remover carro"
                largura: Tema.medida.alvo
                leftPadding: 0
                rightPadding: 0
                onClicked: linha.remover()
            }
        }
    }

    Component.onCompleted: {
        campoPlaca.texto = placa
        campoDescricao.texto = descricao
    }
}
