import QtQuick
import QtQuick.Layouts
import rustinho

GridLayout {
    id: secao
    columns: width >= 760 ? 2 : 1
    columnSpacing: 14
    rowSpacing: 14
    property var dados: null
    property string aviso: ""
    function ler() {
        const r = Api.chamar("corretor_ler")
        dados = r.ok && r.dados && typeof r.dados.ligado === "boolean" ? r.dados : null
        if (dados) {
            PreferenciasCorretor.pronta = true
            PreferenciasCorretor.ligado = dados.ligado
        } else
            aviso = r.erro
    }
    Component.onCompleted: ler()
    Connections {
        target: PreferenciasCorretor
        function onSessaoChanged() {
            secao.dados = null
            secao.aviso = ""
        }
    }
    function mudar(chave, valor) {
        const pedido = {}
        pedido[chave] = valor
        const r = Api.chamar("corretor_salvar", pedido)
        aviso = r.ok ? (r.dados.aviso || "") : r.erro
        if (r.ok) {
            dados = Object.assign({}, dados, r.dados)
            PreferenciasCorretor.ligado = dados.ligado
            Api.assuntoMudou("idiomas")
        } else {
            dados = Object.assign({}, dados)
        }
    }
    function esquecer(chave) {
        const r = Api.chamar("corretor_esquecer", {chave: chave})
        aviso = r.ok ? "" : r.erro
        if (r.ok) {
            ler()
            Api.assuntoMudou("vocabulario")
        }
    }

    component Escolha: Marcar {
        required property string chave
        objectName: "preferencia_" + chave
        enabled: !!secao.dados
        checked: !!secao.dados && secao.dados[chave]
        Layout.fillWidth: true
        onClicked: secao.mudar(chave, checked)
    }
    Faixa {
        Layout.fillWidth: true
        Layout.preferredWidth: 36
        Layout.alignment: Qt.AlignTop
        titulo: "Corretor"
        Escolha { chave: "ligado"; text: "Corrigir e sugerir palavras" }
        Rotulo { text: "Idiomas" }
        Escolha { chave: "ptBr"; text: "Português (Brasil)" }
        Escolha { chave: "enUs"; text: "Inglês (EUA)" }
        Nota {
            readonly property bool ehAviso: true
            ProtecaoAviso { visible: secao.aviso !== "" }
            Layout.fillWidth: true
            text: secao.aviso || "A escolha é sua e fica salva na hora."
            wrapMode: Text.Wrap
        }
    }
    Faixa {
        Layout.fillWidth: true
        Layout.preferredWidth: 48
        Layout.alignment: Qt.AlignTop
        visible: !!secao.dados
        Rotulo {
            Layout.fillWidth: true
            text: "Palavras que o Rustinho aprendeu com você"
            wrapMode: Text.Wrap
        }
        Nota {
            Layout.fillWidth: true
            visible: !!secao.dados && !secao.dados.aprendidas.length
            text: "As palavras e expressões aparecem aqui depois de usadas 2 vezes, em documentos diferentes."
            wrapMode: Text.Wrap
        }
        LinhasDaPagina {
            modelo: secao.dados ? secao.dados.aprendidas : []
            spacing: parent.spacing
            Layout.fillWidth: true
            delegate: RowLayout {
                id: linha
                required property var modelData
                required property int index
                Layout.fillWidth: true
                Text {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    text: linha.modelData.termo
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: Tema.tintaNo(Tema.pergaminho)
                    font.family: Tema.texto
                    font.pixelSize: 16
                }
                Botao {
                    objectName: "esquecer" + (linha.parent ? linha.parent.primeira + linha.index : 0)
                    tipo: "discreto"
                    icone: "lixeira"
                    largura: 42
                    Accessible.name: "Esquecer " + linha.modelData.termo
                    onClicked: secao.esquecer(linha.modelData.chave)
                }
            }
        }
    }
}
