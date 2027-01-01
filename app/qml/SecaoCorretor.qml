import QtQuick
import QtQuick.Layouts
import rustinho

ColunasConfig {
    id: secao
    property var dados: null
    function ler() {
        const r = Api.chamar("corretor_ler")
        dados = r.ok && r.dados && typeof r.dados.ligado === "boolean" ? r.dados : null
        if (dados) {
            PreferenciasCorretor.pronta = true
            PreferenciasCorretor.ligado = dados.ligado
        } else {
            ServicosDaTela.avisar(r.erro, "erro")
        }
    }
    Component.onCompleted: ler()
    Connections {
        target: PreferenciasCorretor
        function onSessaoChanged() {
            secao.dados = null
        }
    }
    function mudar(chave, valor) {
        const pedido = {}
        pedido[chave] = valor
        const r = Api.chamar("corretor_salvar", pedido)
        if (r.ok) {
            // Desligar o último idioma desliga o corretor, e ligá-lo sem idioma liga o português: o núcleo diz.
            if (r.dados.aviso)
                ServicosDaTela.avisar(r.dados.aviso, "info")
            dados = Object.assign({}, dados, r.dados)
            PreferenciasCorretor.ligado = dados.ligado
            Api.assuntoMudou("idiomas")
        } else {
            ServicosDaTela.avisar(r.erro, "erro")
            dados = Object.assign({}, dados)
        }
    }
    function esquecer(chave) {
        const r = Api.chamar("corretor_esquecer", {chave: chave})
        if (r.ok) {
            ler()
            Api.assuntoMudou("vocabulario")
        } else {
            ServicosDaTela.avisar(r.erro, "erro")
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
        objectName: "idiomasCorretor"
        Layout.preferredWidth: 2
        Layout.alignment: Qt.AlignTop
        titulo: "Corretor"
        Escolha { chave: "ligado"; text: "Corrigir e sugerir palavras" }
        Rotulo { text: "Idiomas" }
        Escolha { chave: "ptBr"; text: "Português (Brasil)" }
        Escolha { chave: "enUs"; text: "Inglês (EUA)" }
        Nota {
            objectName: "escolhaDoCorretor"
            Layout.fillWidth: true
            text: secao.dados ? "A escolha é sua e fica salva na hora." : "As escolhas do corretor não abriram. Volte a esta parte daqui a pouco."
            wrapMode: Text.Wrap
        }
    }
    Faixa {
        Layout.fillWidth: true
        objectName: "palavrasCorretor"
        Layout.preferredWidth: 3
        Layout.alignment: Qt.AlignTop
        visible: !!secao.dados
        titulo: "Palavras que o Rustinho aprendeu com você"
        Nota {
            Layout.fillWidth: true
            visible: !!secao.dados && !secao.dados.aprendidas.length
            text: "As palavras e expressões aparecem aqui depois de usadas 2 vezes, em documentos diferentes."
            wrapMode: Text.Wrap
        }
        LinhasDaPagina {
            modelo: secao.dados ? secao.dados.aprendidas : []
            spacing: 0
            Layout.fillWidth: true
            delegate: LinhaBase {
                ordemDaLinha: (parent?.primeira || 0) + index
                nomeDaLinha: modelData.termo
                recebeTrave: false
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
                    color: linha.corDoTexto
                    font: Tema.letra.lista
                }
                Botao {
                    objectName: "esquecer" + (linha.parent ? linha.parent.primeira + linha.index : 0)
                    tipo: "discreto"
                    icone: "lixeira"
                    largura: Tema.medida.alvo
                    Accessible.name: "Esquecer " + linha.modelData.termo
                    onClicked: secao.esquecer(linha.modelData.chave)
                }
            }
        }
    }
}
