import QtQuick
import QtQuick.Layouts
import rustinho

// Pergunta de confirmação (ex.: "Descartar alterações?"). Como em
// comoficará.png (V-4, 0.9.18): a seta no canto (a do Painel) desiste, igual
// ao Esc; o botão faz a ação. Não há mais o "Cancelar" que só fechava.
Painel {
    id: dialogo
    // 016 T061: o título é o do Painel (no topo, à direita da seta).
    property string mensagem: ""
    property string textoConfirmar: "Confirmar"
    property string tipoConfirmar: "principal"
    property var aoConfirmar: null
    // R8 (D-AUD-8, decisão do proprietário de 25/11/2026): nas perguntas de perigo (e onde a tela pedir), o botão
    // de confirmar não abre com o foco, então o Enter (às vezes o do leitor de código de barras) não confirma. O Tab
    // chega até ele, e o clique continua valendo.
    property bool enterConfirma: true
    // T081 F2 (dono, 09/12): na janelinha de descartar, um segundo caminho que guarda nos Rascunhos ("Anotar").
    // Vazio, o botão não aparece; toda pergunta nova começa sem ele.
    property string textoOutro: ""
    property var aoOutro: null
    // Revisão 36, m4: o que fazer quando a pessoa desiste (Esc ou a seta), sem tocar em nenhum botão. Toda pergunta
    // nova começa sem ele; os botões o apagam antes de fechar.
    property var aoDesistir: null

    onClosed: {
        // Se outra pergunta já abriu por cima (um botão que pergunta de novo), não é desistência.
        if (dialogo.visible)
            return
        const funcao = dialogo.aoDesistir
        dialogo.aoDesistir = null
        if (funcao)
            funcao()
    }

    width: Math.min(480, Tema.largura - 24)

    contentItem: ColumnLayout {
        spacing: 16
        Text {
            text: dialogo.mensagem
            textFormat: Text.PlainText
            visible: text !== ""
            color: Tema.tinta
            font.family: Tema.serifa
            font.pixelSize: 16
            wrapMode: Text.WordWrap
            lineHeight: 1.15
            Layout.fillWidth: true
        }
        RowLayout {
            spacing: 10
            Layout.alignment: Qt.AlignRight
            Layout.topMargin: 6
            Botao {
                id: outro
                objectName: "dialogoOutro"
                text: dialogo.textoOutro
                tipo: "principal"
                visible: dialogo.textoOutro !== ""
                onClicked: {
                    const funcao = dialogo.aoOutro
                    dialogo.aoDesistir = null
                    dialogo.close()
                    if (funcao)
                        funcao()
                }
            }
            Botao {
                id: confirmar
                text: dialogo.textoConfirmar
                tipo: dialogo.tipoConfirmar
                onClicked: {
                    const funcao = dialogo.aoConfirmar
                    dialogo.aoDesistir = null
                    dialogo.close()
                    if (funcao)
                        funcao()
                }
            }
        }
    }

    onOpened: {
        if (dialogo.textoOutro !== "")
            outro.forceActiveFocus()
        else if (dialogo.enterConfirma)
            confirmar.forceActiveFocus()
        else
            dialogo.contentItem.forceActiveFocus()
    }

    function perguntar(titulo, mensagem, textoBotao, funcao, tipo, enterConfirma) {
        prepararPergunta(titulo, mensagem, textoBotao, funcao, tipo, enterConfirma)
        dialogo.open()
    }

    function prepararPergunta(titulo, mensagem, textoBotao, funcao, tipo, enterConfirma) {
        dialogo.titulo = titulo
        dialogo.mensagem = mensagem
        dialogo.textoConfirmar = textoBotao
        dialogo.aoConfirmar = funcao
        dialogo.tipoConfirmar = tipo || "principal"
        dialogo.enterConfirma = enterConfirma !== undefined ? !!enterConfirma : dialogo.tipoConfirmar !== "perigo"
        dialogo.textoOutro = ""
        dialogo.aoOutro = null
        dialogo.aoDesistir = null
    }

    // T081 F2: a pergunta de descartar com o "Anotar" ao lado. O Descartar (perigo) não abre com o foco; o Anotar,
    // que não perde nada, abre — o Enter anota.
    function perguntarComAnotar(titulo, mensagem, aoDescartar, aoAnotar) {
        prepararPergunta(titulo, mensagem, "Descartar", aoDescartar, "perigo", false)
        dialogo.textoOutro = "Anotar"
        dialogo.aoOutro = aoAnotar
        dialogo.open()
    }
}
