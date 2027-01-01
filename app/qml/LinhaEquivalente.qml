import QtQuick
import QtQuick.Layouts
import rustinho

// A mesma peça em outra marca: marca e código.
GridLayout {
    columns: Tema.fino ? 1 : 3
    property bool participa: visible
    id: linha
    required property int index
    required property string marca
    required property string codigo
    property var sugestoesMarca: []

    signal mudou(string campo, string valor)
    signal remover()

    rowSpacing: Tema.e2
    columnSpacing: Tema.e3

    function campo(nome) {
        return nome === "marca" ? campoMarca : campoCodigo
    }

    function focar() {
        campoMarca.focar()
    }

    Campo {
        id: campoMarca
        participa: linha.participa
        corretor: "produto_salvar"
        valorEnviado: d => d.equivalentes[linha.index].marca
        rotulo: "Marca"
        dica: "Marca (ex.: SKF)"
        maximo: 40
        sugestoes: linha.sugestoesMarca
        Layout.fillWidth: true
        onEditado: linha.mudou("marca", texto)
    }
    Campo {
        id: campoCodigo
        rotulo: "Código"
        dica: "Código nessa marca"
        maximo: 60
        Layout.fillWidth: true
        onEditado: linha.mudou("codigo", texto)
    }
    Botao {
        tipo: "discreto"
        icone: "lixeira"
        largura: Tema.medida.alvo
        Accessible.name: "Tirar equivalente"
        leftPadding: 0
        rightPadding: 0
        Layout.alignment: Qt.AlignBottom | Qt.AlignRight
        onClicked: linha.remover()
    }

    Component.onCompleted: {
        campoMarca.texto = marca
        campoCodigo.texto = codigo
    }
}
