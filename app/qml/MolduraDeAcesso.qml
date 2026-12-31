import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

Item {
    id: moldura
    property string legenda
    property string explicacao
    property string chave
    property alias rolagem: rolagem
    property alias coluna: coluna
    default property alias conteudo: coluna.data

    readonly property bool estreita: Tema.estreito
    readonly property bool media: !estreita && width < Tema.medida.janelinhaSenha + Tema.medida.janelinha + Tema.medida.margem
    readonly property real folga: estreita ? Tema.e4 : Tema.medida.folgaJanelinha
    readonly property real margem: estreita ? Tema.medida.margem : Tema.raioCartao
    readonly property real largura: Math.min(width - 2 * margem, media ? Tema.medida.janelinha - 2 * Tema.e6 : Tema.medida.janelinha)
    readonly property real lateral: Math.min(Tema.medida.janelinhaSenha, width - largura - 2 * margem)

    // A lembrança é local, sem sessão. Cada tela enumera só os campos permitidos.
    function ler() {
        const r = Api.chamar("lembranca_ler", {tela: chave, acesso: true})
        return r.ok && r.dados?.estado || {}
    }
    function guardar(estado) {
        const r = Api.chamar("lembranca_guardar", {tela: chave, acesso: true, estado})
        if (!r.ok && r.erro)
            ServicosDaTela.avisar(r.erro, "erro")
    }

    Column {
        id: marca
        objectName: "marcaDoAcesso"
        width: moldura.estreita ? moldura.largura : moldura.lateral - Tema.e6
        x: moldura.estreita ? cartao.x : (moldura.width - moldura.largura - moldura.lateral) / 2
        y: moldura.estreita ? moldura.margem : (moldura.height - height) / 2
        spacing: moldura.estreita ? Tema.e1 : Tema.e3
        Image {
            anchors.horizontalCenter: parent.horizontalCenter
            width: moldura.estreita ? (Tema.baixo ? Tema.medida.seta : 2 * Tema.medida.seta)
                                    : moldura.media ? 2 * Tema.medida.linhaDupla : 4 * Tema.medida.seta
            height: width
            source: "qrc:/qt/qml/rustinho/icone/" + (Tema.roxo ? "rustinho-grande.png" : "planeta.png")
            fillMode: Image.PreserveAspectFit
            mipmap: true
        }
        Titulo {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "Rustinho"
            font.pixelSize: moldura.estreita ? Tema.letra.tituloJanelinha.pixelSize : Tema.medida.linha
        }
        Nota {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            text: moldura.legenda
            visible: !!text
            font: Tema.letra.subtitulo
            wrapMode: Text.Wrap
        }
        Nota {
            anchors.horizontalCenter: parent.horizontalCenter
            width: Math.min(parent.width, moldura.largura / 2)
            horizontalAlignment: Text.AlignHCenter
            text: moldura.explicacao
            visible: !!text && !moldura.estreita
            font: Tema.letra.apoio
        }
    }
    SuperficieCartao {
        id: cartao
        objectName: "cartaoDoAcesso"
        width: moldura.largura
        x: (moldura.width - width + (moldura.estreita ? 0 : moldura.lateral)) / 2
        // A abertura do vão tira altura no pé, sem arrastar o nome nem a senha.
        readonly property real topo: moldura.estreita ? marca.y + marca.height + Tema.e4 : moldura.margem
        readonly property real inteira: ServicosDaTela.abismoServe ? Tema.altura : moldura.height
        y: Math.max(topo, (inteira + topo - moldura.margem - rolagem.contentHeight) / 2)
        height: Math.max(0, Math.min(rolagem.contentHeight, moldura.height - y - moldura.margem))
        Flickable {
            id: rolagem
            anchors.fill: parent
            clip: true
            contentHeight: coluna.implicitHeight + 2 * moldura.folga
            boundsBehavior: Flickable.StopAtBounds
            ArrastoLista {}
            SeguirFoco { rolagem: rolagem }
            ScrollBar.vertical: ScrollBar {}
            ColumnLayout {
                id: coluna
                x: moldura.folga
                y: moldura.folga
                width: Math.max(0, rolagem.width - 2 * moldura.folga)
                spacing: moldura.estreita ? Tema.e3 : Tema.e4
            }
        }
    }
}
