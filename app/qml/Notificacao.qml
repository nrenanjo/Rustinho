import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Notificação do Início (0.9.15; quadrado na 0.9.16). Duas apresentações:
// - expandida: faixa com o título, o problema e a consequência, o quadro de
//   detalhes (quando há) e o botão que leva ao lugar de resolver;
// - minimizada (só informativa e atenção): um quadrado com o ícone da função
//   (o mesmo da pílula) — a crítica fica sempre expandida.
// No canto superior direito, sempre, o triângulo de alerta (PNG
// transparente: preto no modo claro, branco no escuro).
//
// Um clique no corpo alterna entre expandida e minimizada (na crítica, não
// faz nada). Arrastar para a direita minimiza (não na crítica). Arrastar para
// a esquerda esconde a informativa: a notícia não volta (outro acontecimento
// aparece), e o lembrete volta depois da meia-noite. A de atenção só minimiza;
// a crítica não sai. Nada disso resolve o problema: a notificação some
// quando a condição real acaba.
Item {
    id: raiz
    property var aviso: ({})
    // A função da notificação (o ícone e a cor do quadrado).
    property string funcao: ""
    property string icone: ""
    signal abrir()
    signal minimizar(bool minimizado)
    signal esconder()
    // QT-1b: a 2ª ação ("Conferi"), que resolve a notificação para quem conferiu.
    signal resolver()

    readonly property string categoria: aviso.categoria || "informativa"
    readonly property bool critica: categoria === "critica"
    readonly property bool persistente: aviso.persistente === true
    // A crítica (e a orientação persistente da navegação guiada, NCG-2) não minimizam.
    readonly property bool identificacao: aviso.id === "xml_pendencias" && categoria === "atencao"
    readonly property bool minimizado: aviso.minimizado === true && !critica && !persistente && !identificacao
    // Lado do quadrado (minimizada).
    readonly property real lado: Tema.estreito ? 78 : 92
    // O quadrado não tem texto: nos textos da tela (testes) ele aparece pelo
    // título da notificação; a faixa já mostra o título escrito.
    readonly property string nomeAcessivel: minimizado ? (aviso.tituloLongo || aviso.titulo || "") : ""
    // Leitor de tela: sempre o título; na faixa, também o resumo. A crítica
    // não alterna com o clique: é um alerta, não um botão.
    Accessible.role: critica ? Accessible.AlertMessage : Accessible.Button
    Accessible.name: aviso.tituloLongo || aviso.titulo || ""
    Accessible.description: minimizado ? "" : (aviso.resumo || "")
    readonly property bool temAcao: (aviso.acao || "") !== ""
    readonly property bool temResolver: (aviso.resolver || "") !== ""
    property bool saindo: false

    implicitWidth: minimizado ? lado : 0
    implicitHeight: saindo ? 0 : cartao.height
    clip: saindo
    visible: !saindo || height > 0.5
    Behavior on implicitHeight {
        enabled: !raiz.persistente
        NumberAnimation { duration: Tema.duracaoPosicao(160); easing.type: Easing.OutCubic }
    }

    readonly property color fixaTitulo: Tema.tinta
    readonly property color fixaTexto: Tema.tinta
    readonly property color fixaRotulo: Tema.tintaSuave
    readonly property color fixaAtraso: Tema.vermelho
    // As sondas de opacidade durante o arrasto também leem as três posições.
    readonly property color fixaFundoInicio: cartao.color
    readonly property color fixaFundoMeio: cartao.color
    readonly property color fixaFundoFim: cartao.color
    function linha() {
        const partes = []
        // H10 (7.2): os dados vão escapados (o texto é formatado).
        if (aviso.texto)
            partes.push(Tema.escapar(aviso.texto))
        if (aviso.atraso)
            partes.push("<font color='" + String(fixaAtraso) + "'>" + Tema.escapar(aviso.atraso) + "</font>")
        return partes.join("  ·  ")
    }

    SuperficieCartao {
        id: cartao
        objectName: "cartaoNotificacao"
        width: raiz.width
        height: raiz.minimizado ? raiz.lado : conteudo.implicitHeight + 34
        radius: raiz.minimizado ? Tema.medida.raioNumero : Tema.raioCartao
        color: Tema.cartaoDestaque
        Behavior on height {
            enabled: !raiz.persistente
            NumberAnimation { duration: Tema.duracaoPosicao(140); easing.type: Easing.OutCubic }
        }

        // A pressão fica no cartão, atrás dos botões de ação.
        // O DragHandler continua recebendo o gesto para dispensar.
        MouseArea {
            anchors.fill: parent
            TapHandler {
                onTapped: {
                    if (raiz.identificacao && !raiz.persistente)
                        raiz.esconder()
                    else if (!raiz.critica && !raiz.persistente)
                        raiz.minimizar(!raiz.minimizado)
                }
            }
        }

        ProtecaoAviso {}

        // ---- Minimizada: o ícone da função, no centro do quadrado ----
        IconeFuncao {
            visible: raiz.minimizado
            anchors.centerIn: parent
            funcao: raiz.funcao
            nome: raiz.icone
        }

        // ---- Expandida ----
        ColumnLayout {
            id: conteudo
            visible: !raiz.minimizado
            x: Tema.estreito ? 16 : 22
            width: parent.width - x - (Tema.estreito ? 40 : 48)
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6

            RowLayout {
                spacing: 16
                Layout.fillWidth: true
                ColumnLayout {
                    spacing: 3
                    Layout.fillWidth: true
                    Text {
                        text: raiz.aviso.tituloLongo || raiz.aviso.titulo || ""
                        textFormat: Text.PlainText
                        color: raiz.fixaTitulo
                        font.family: Tema.texto
                        font.weight: Font.Bold
                        font.pixelSize: Tema.estreito ? 16 : 18
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    Text {
                        visible: text !== ""
                        text: raiz.categoria === "informativa" ? raiz.linha() : (raiz.aviso.descricao || "")
                        textFormat: raiz.categoria === "informativa" ? Text.StyledText : Text.PlainText
                        color: raiz.fixaTexto
                        font.family: Tema.texto
                        font.pixelSize: Tema.estreito ? 14 : 15
                        lineHeight: 1.1
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }
                BotaoCartao {
                    id: acaoLarga
                    visible: raiz.temAcao && !Tema.estreito
                    text: raiz.aviso.acao || ""
                    principal: true
                    Layout.alignment: Qt.AlignVCenter
                    onClicked: raiz.abrir()
                }
                BotaoCartao {
                    id: resolverLarga
                    visible: raiz.temResolver && !Tema.estreito
                    text: raiz.aviso.resolver || ""
                    principal: false
                    Layout.alignment: Qt.AlignVCenter
                    onClicked: raiz.resolver()
                }
            }

            // Quadro de detalhes (só na expandida e só quando há).
            Rectangle {
                visible: (raiz.aviso.detalhes || []).length > 0
                radius: 7
                color: Tema.pergaminho
                palette.window: color
                implicitHeight: grade.implicitHeight + 16
                Layout.fillWidth: true
                Layout.topMargin: 4
                GridLayout {
                    id: grade
                    x: 12
                    y: 8
                    width: parent.width - 24
                    columns: 2
                    columnSpacing: 18
                    rowSpacing: 3
                    Repeater {
                        model: (raiz.aviso.detalhes || []).length * 2
                        delegate: Text {
                            required property int index
                            readonly property var linha: raiz.aviso.detalhes[Math.floor(index / 2)]
                            text: index % 2 === 0 ? linha.rotulo + ":" : linha.valor
                            textFormat: Text.PlainText
                            color: index % 2 === 0 ? raiz.fixaRotulo : raiz.fixaTexto
                            font.family: Tema.texto
                            font.pixelSize: 14
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: index % 2 === 1
                        }
                    }
                }
            }

            RowLayout {
                visible: Tema.estreito && (raiz.temAcao || raiz.temResolver)
                spacing: 8
                Layout.topMargin: 4
                BotaoCartao {
                    id: acaoEstreita
                    visible: raiz.temAcao && Tema.estreito
                    text: raiz.aviso.acao || ""
                    principal: true
                    onClicked: raiz.abrir()
                }
                BotaoCartao {
                    id: resolverEstreita
                    visible: raiz.temResolver && Tema.estreito
                    text: raiz.aviso.resolver || ""
                    principal: false
                    onClicked: raiz.resolver()
                }
            }
        }

        Image {
            source: "qrc:/qt/qml/rustinho/icone/" + (Tema.escuro ? "alerta-branco.png" : "alerta-preto.png")
            width: 18
            height: Math.round(18 * 1222 / 1287)
            sourceSize.width: 36
            fillMode: Image.PreserveAspectFit
            smooth: true
            mipmap: true
            anchors.top: parent.top
            anchors.right: parent.right
            anchors.topMargin: raiz.minimizado ? 9 : 14
            anchors.rightMargin: raiz.minimizado ? 9 : 14
        }

        DragHandler {
            id: arrasto
            target: cartao
            // A identificação fica expandida. Arrastá-la não deve recolher outro aviso.
            enabled: !raiz.persistente && !raiz.identificacao
            yAxis.enabled: false
            onActiveChanged: {
                if (active)
                    return
                if (raiz.persistente) {
                    volta.start()
                    return
                }
                // No quadrado, o limite é pela largura da faixa de notificações
                // (não pelo próprio quadrado, pequeno demais para isso).
                const limite = Math.max(raiz.width, 400) * 0.18
                if (cartao.x > limite) {
                    // Para a direita: minimiza (não resolve nada); a crítica não.
                    volta.start()
                    if (!raiz.minimizado && !raiz.critica)
                        raiz.minimizar(true)
                } else if (cartao.x < -limite && raiz.categoria === "informativa") {
                    saida.start()
                } else if (cartao.x < -limite && raiz.categoria === "atencao") {
                    // Atenção não se esconde: só minimiza.
                    volta.start()
                    if (!raiz.minimizado)
                        raiz.minimizar(true)
                } else {
                    volta.start()
                }
            }
        }
        HoverHandler { cursorShape: raiz.persistente ? Qt.ArrowCursor : arrasto.active ? Qt.ClosedHandCursor : Qt.PointingHandCursor }
    }

    NumberAnimation {
        id: volta
        target: cartao; property: "x"; to: 0
        duration: Tema.duracaoPosicao(160); easing.type: Easing.OutCubic
    }
    SequentialAnimation {
        id: saida
        NumberAnimation {
            target: cartao; property: "x"
            to: -raiz.width
            duration: Tema.duracaoPosicao(160); easing.type: Easing.InCubic
        }
        ScriptAction { script: { raiz.saindo = true; raiz.esconder() } }
    }
}
