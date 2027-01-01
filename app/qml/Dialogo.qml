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
    property string origemDaMensagem: ""
    property string textoConfirmar: "Confirmar"
    property string tipoConfirmar: "principal"
    property var aoConfirmar: null
    // "perigo" (desfaz ou tira) aparece sempre no tom suave (024 T071; 01 §7.1).
    readonly property bool perguntaDePerigo: tipoConfirmar === "perigo" || tipoConfirmar === "perigoSuave"
    // R8 (D-AUD-8, decisão do proprietário de 25/11/2026): nas perguntas de perigo (e onde a tela pedir), o botão
    // de confirmar não abre com o foco, então o Enter (às vezes o do leitor de código de barras) não confirma: ele nasce
    // na seta, que não perde nada (024, 05 §8). O Tab chega ao botão, e o clique continua valendo.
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

    contentItem: ColumnLayout {
        spacing: 22
        Keys.onUpPressed: miolo.andar(-48)
        Keys.onDownPressed: miolo.andar(48)
        MioloDaJanelinha {
            id: miolo
            visible: dialogo.mensagem !== ""
            Text {
                text: Tema.sigiloTexto(dialogo.mensagem, dialogo.origemDaMensagem)
                textFormat: Text.PlainText
                color: Tema.tintaNo(palette.window)
                font: Tema.letra.corpo
                wrapMode: Text.Wrap
                lineHeight: 1.15
                Layout.fillWidth: true
            }
        }
        // O principal fica por último, no canto; se os dois não couberem lado a lado, ele fica em cima.
        Flow {
            id: acoes
            spacing: 10
            layoutDirection: Qt.RightToLeft
            Layout.fillWidth: true
            Botao {
                id: outro
                objectName: "dialogoOutro"
                text: dialogo.textoOutro
                tipo: "principal"
                visible: dialogo.textoOutro !== ""
                width: Math.min(implicitWidth, parent.width)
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
                tipo: dialogo.perguntaDePerigo ? "perigoSuave" : dialogo.tipoConfirmar
                width: Math.min(implicitWidth, parent.width)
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

    // Cada pergunta nova escolhe o foco outra vez, também a que chega com a janelinha já aberta (o onOpened não volta): o
    // foco da pergunta que saiu não pode ficar no botão, ou o Enter confirmaria uma de perigo.
    onOpened: {
        // Sem animação, o primeiro clique pode chegar antes do próximo quadro.
        acoes.forceLayout()
        dialogo.escolherFoco()
    }
    // Com outra janelinha por cima (a senha do gerente), o foco é dela: o desta espera ele voltar.
    property bool focoEspera: false
    onActiveFocusChanged: if (dialogo.focoEspera && dialogo.activeFocus) dialogo.refazerFoco()
    function refazerFoco() {
        dialogo.focoEspera = dialogo.visible && !dialogo.activeFocus
        if (dialogo.visible && !dialogo.focoEspera)
            dialogo.escolherFoco()
    }
    function escolherFoco() {
        dialogo.focoEspera = false
        miolo.contentY = 0
        if (dialogo.textoOutro !== "")
            outro.forceActiveFocus()
        else if (dialogo.enterConfirma && !dialogo.perguntaDePerigo)
            confirmar.forceActiveFocus()
        else
            dialogo.focarNaSeta()
    }

    function perguntar(titulo, mensagem, textoBotao, funcao, tipo, enterConfirma) {
        prepararPergunta(titulo, mensagem, textoBotao, funcao, tipo, enterConfirma)
        mostrarPergunta()
    }

    // Uma troca com o painel aberto não dispara onOpened outra vez.
    // Posicionar os botões depois de preencher os dois textos, antes do primeiro clique.
    function mostrarPergunta() {
        dialogo.open()
        if (dialogo.opened)
            acoes.forceLayout()
    }

    // Uma pergunta nova toma o lugar desta ainda aberta (o fim de uma operação que pergunta algo). `anterior` é a
    // resposta da que sai: quem não pode perdê-la fica sabendo (Main.qml, a pergunta de fechar).
    signal perguntaTrocada(var anterior)

    function prepararPergunta(titulo, mensagem, textoBotao, funcao, tipo, enterConfirma) {
        if (dialogo.opened) {
            dialogo.perguntaTrocada(dialogo.aoConfirmar)
            // Quem chama ainda completa a pergunta (o "Manter", o "Anotar"): até lá, o foco fica fora dos botões.
            confirmar.focus = outro.focus = false
            Qt.callLater(dialogo.refazerFoco)
        }
        // Pergunta nova, sem nada feito nela (aberta, ela não passa de novo pelo onOpened do Painel).
        dialogo.feitoNela = false
        dialogo.titulo = titulo
        dialogo.origemDaMensagem = Tema.grupoDeValores
        dialogo.mensagem = mensagem
        dialogo.textoConfirmar = textoBotao
        dialogo.aoConfirmar = funcao
        dialogo.tipoConfirmar = tipo || "principal"
        dialogo.enterConfirma = enterConfirma !== undefined ? !!enterConfirma : !dialogo.perguntaDePerigo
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
        mostrarPergunta()
    }
}
