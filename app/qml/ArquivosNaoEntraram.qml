import QtQuick
import QtQuick.Layouts
import rustinho

// Compras (023): os arquivos que não entraram, cada um com o motivo inteiro, e embaixo o que entrou na mesma importação.
// Fechar não apaga nada: eles saem da tela só com o "Tirar da lista".
ConteudoDoAviso {
    id: naoEntraram
    property var motivos: []
    property string oQueEntrou: ""
    signal tirarDaLista()

    titulo: "Arquivos que não entraram"
    botoes: [{ nome: "Tirar da lista", tipo: "secundario", fica: true, fazer: () => naoEntraram.tirarDaLista() }]
    onMotivosChanged: if (motivos.length === 0) terminou()
    lista: quadro

    ListaDoConteudo {
        id: quadro
        objectName: "cartaoArquivosNaoEntraram"
        listaDoQuadro.objectName: "listaArquivosNaoEntraram"
        listaDoQuadro.soParaLer: true
        listaDoQuadro.Accessible.name: "Arquivos que não entraram"
        modeloDoQuadro: naoEntraram.motivos
        linhaDoQuadro: LinhaBase {
            id: recusa
            required property int index
            required property var modelData
            // "nota.xml: o motivo". O que não começa pelo nome de um arquivo é só o motivo.
            readonly property var partes: /^(.+?\.(?:xml|zip|rar)[^:\n]*):\s+([\s\S]+)$/i.exec(modelData) || ["", "", modelData]
            objectName: "recusaCompra" + index
            ordemDaLinha: index
            nomeDaLinha: modelData
            GridLayout {
                columns: Tema.estreito || !recusa.partes[1] ? 1 : 2
                rowSpacing: Tema.e1
                columnSpacing: Tema.medida.vaoLinha
                Layout.fillWidth: true
                Layout.topMargin: Tema.e1
                Layout.bottomMargin: Tema.e1
                Text {
                    visible: text !== ""
                    objectName: "nomeRecusaCompra" + recusa.index
                    text: recusa.partes[1]
                    textFormat: Text.PlainText
                    font: recusa.letraDoNome
                    color: recusa.corDoNome
                    Layout.preferredWidth: Tema.estreito ? -1 : quadro.width / 3
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
                Text {
                    text: recusa.partes[2]
                    textFormat: Text.PlainText
                    font: Tema.letra.corpo
                    color: recusa.partes[1] !== "" ? recusa.corDoApoio : recusa.corDoTexto
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
            }
        }
    }
    Nota {
        objectName: "oQueEntrou"
        visible: naoEntraram.oQueEntrou !== ""
        text: "O resto deu certo: " + naoEntraram.oQueEntrou
        font: Tema.letra.corpo
        Layout.fillWidth: true
    }
    Nota {
        text: naoEntraram.motivos.length === 1 ? "Confira o arquivo e importe de novo."
                                               : "Confira os arquivos e importe de novo."
        font: Tema.letra.corpo
        Layout.fillWidth: true
    }
}
