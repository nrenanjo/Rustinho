import QtQuick
import QtQuick.Layouts
import rustinho

// Um carro em que a peça serve: montadora, modelo, motor e anos.
ColumnLayout {
    id: linha
    property bool participa: visible
    property bool marcada: false
    property bool editando: false
    signal mais()
    signal andar(int passo)
    readonly property bool vazia: !montadora && !modelo && !motor && !anoInicio && !anoFim
    required property int index
    required property string montadora
    required property string modelo
    required property string motor
    required property string anoInicio
    required property string anoFim
    property var sugestoesMontadora: []
    property var sugestoesModelo: []

    signal mudou(string campo, string valor)
    signal remover()

    spacing: 0

    function campo(nome) {
        const campos = { montadora: campoMontadora, modelo: campoModelo, motor: campoMotor, anoInicio: campoAnoInicio, anoFim: campoAnoFim, observacao: campoModelo }
        return campos[nome] || null
    }

    function selecionar() {
        if (editando) focar()
        else leitura.forceActiveFocus(Qt.TabFocusReason)
    }

    function focar() {
        editando = true
        campoMontadora.focarSempre()
    }

    LinhaBase {
        id: leitura
        visible: !linha.editando
        fundoDaLinha: linha.marcada ? Tema.selecao : linha.index % 2 ? Tema.zebra : Tema.cartao
        ordemDaLinha: linha.index
        nomeDaLinha: [linha.montadora, linha.modelo, linha.motor, linha.anoInicio, linha.anoFim].filter(x => !!x).join(" ") || "Aplicação"
        Layout.fillWidth: true
        entraNoTab: true
        onAbriuLinha: linha.focar()
        Keys.onDownPressed: linha.andar(1)
        Keys.onUpPressed: linha.andar(-1)
        Repeater {
            model: Tema.estreito ? [leitura.nomeDaLinha] : [linha.montadora, linha.modelo, linha.motor, linha.anoInicio, linha.anoFim]
            delegate: Text {
                required property int index
                required property string modelData
                text: modelData
                textFormat: Text.PlainText
                font: Tema.letra.corpo
                color: leitura.corDoNome
                wrapMode: Text.Wrap
                Layout.preferredWidth: index >= 3 ? Tema.medida.linhaDupla : 0
                Layout.fillWidth: index < 3
            }
        }
        Item { visible: !Tema.estreito; Layout.preferredWidth: Tema.medida.alvo }
    }
    Linha {
        id: edicao
        visible: linha.editando
        colunasEstreito: 2
        Layout.fillWidth: true
        Layout.margins: Tema.e2
        spacing: Tema.e2
        Keys.onEscapePressed: {
            if (linha.vazia) linha.remover()
            else {
                linha.editando = false
                leitura.forceActiveFocus(Qt.TabFocusReason)
            }
        }
        Campo {
            id: campoMontadora
            participa: linha.participa
            corretor: "produto_salvar"
            valorEnviado: d => d.aplicacoes[linha.index].montadora
            dica: "Montadora"
            maximo: 40
            sugestoes: linha.sugestoesMontadora
            Layout.fillWidth: true
            onEditado: linha.mudou("montadora", texto)
        }
        Campo {
            id: campoModelo
            participa: linha.participa
            corretor: "produto_salvar"
            valorEnviado: d => d.aplicacoes[linha.index].modelo
            dica: "Modelo (ex.: Gol G5)"
            maximo: 40
            sugestoes: linha.sugestoesModelo
            Layout.fillWidth: true
            onEditado: linha.mudou("modelo", texto)
        }
        Campo {
            id: campoMotor
            participa: linha.participa
            corretor: "produto_salvar"
            valorEnviado: d => d.aplicacoes[linha.index].motor
            dica: "Motor"
            maximo: 30
            Layout.fillWidth: true
            onEditado: linha.mudou("motor", texto)
        }
        Campo {
            id: campoAnoInicio
            dica: "De"
            maximo: 4
            numerico: true
            Layout.preferredWidth: Tema.medida.linhaDupla
            onEditado: linha.mudou("anoInicio", texto)
        }
        Campo {
            id: campoAnoFim
            dica: "Até"
            maximo: 4
            numerico: true
            Layout.preferredWidth: Tema.medida.linhaDupla
            onEditado: linha.mudou("anoFim", texto)
            onConfirmado: linha.mais()
        }
        Botao {
            property bool manterLargura: true
            tipo: "discreto"
            icone: "lixeira"
            largura: Tema.medida.alvo
            Accessible.name: "Tirar aplicação"
            leftPadding: 0
            rightPadding: 0
            Layout.alignment: Qt.AlignTop
            onClicked: linha.remover()
        }

    }

    Component.onCompleted: {
        campoMontadora.texto = montadora
        campoModelo.texto = modelo
        campoMotor.texto = motor
        campoAnoInicio.texto = anoInicio
        campoAnoFim.texto = anoFim
    }
}
