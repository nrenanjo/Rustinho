import QtQuick
import QtQuick.Controls.Basic
import rustinho

// Botão do Rustinho, em pílula (024, 01 §7.1). Tipos: principal (o degradê do tema), secundario (claro), discreto (sem
// fundo), perigo e perigoSuave (desfaz ou tira; nunca nasce com o foco).
Button {
    id: botao
    property string tipo: "principal"
    // 34 de altura, para dentro de linha e de cartão. O lugar de clicar continua com 40.
    property bool pequeno: false
    property string atalho: ""
    property string icone: ""
    // Depois do texto: a seta de quem segue adiante ("Revisar e cadastrar").
    property string iconeNoFim: ""
    property real tamanhoIcone: pequeno ? 16 : 18
    // Por que está desabilitado ("Escolha um cliente primeiro."): aparece na dica, só enquanto ele estiver assim. O nome não
    // pode ser `motivo`: dentro de uma lista, ele taparia o `id: motivo` das telas (o "Estornar" não abriria a pergunta).
    property string motivoDesabilitado: ""
    // A altura do desenho do botão (o fundo). A área de clicar tem pelo menos 40 (Tema.medida.alvo) e, no celular,
    // 48 × 48 dp (A15; Tema.toqueMinimo): o desenho fica no meio dela (as margens de dentro, insets).
    property real altura: pequeno ? Tema.medida.botaoPequeno : Tema.medida.botao
    // A largura do desenho, quando quem usa fixa uma (-1 = a do conteúdo).
    property real largura: -1
    readonly property real larguraDesenho: largura >= 0 ? largura : implicitContentWidth + leftPadding + rightPadding

    implicitWidth: Math.max(larguraDesenho, Tema.medida.alvo, Tema.toqueMinimo)
    implicitHeight: Math.max(altura, Tema.medida.alvo, Tema.toqueMinimo)
    leftInset: (implicitWidth - larguraDesenho) / 2
    rightInset: leftInset
    topInset: (implicitHeight - altura) / 2
    bottomInset: topInset
    leftPadding: tipo === "discreto" ? 10 : pequeno ? 14 : 18
    rightPadding: tipo === "discreto" ? 12 : pequeno ? 14 : 18
    font.family: Tema.texto
    font.pixelSize: pequeno ? 14 : 15
    font.weight: Font.DemiBold
    focusPolicy: Qt.StrongFocus
    Accessible.description: enabled ? "" : motivoDesabilitado

    readonly property bool cheio: tipo === "principal" || tipo === "perigo"
    readonly property color superficie: palette.window
    readonly property color superficieDoTexto: Tema.superficie(background.color, superficie)
    readonly property color corTexto: Tema.tintaNo(superficieDoTexto,
        tipo === "secundario" ? Tema.acao : tipo === "perigoSuave" ? Tema.selo.perigo.texto
        : tipo === "discreto" ? undefined : Tema.sobreAcao)

    contentItem: Item {
        id: miolo
        opacity: botao.enabled ? 1 : Tema.opacidadeDesabilitado
        readonly property bool comAtalho: botao.atalho !== "" && !Tema.celular && !Tema.estreito
        readonly property real antes: botao.icone !== "" ? desenho.width + linha.spacing : 0
        readonly property real depois: (comAtalho ? tecla.implicitWidth + linha.spacing : 0)
                                       + (botao.iconeNoFim !== "" ? desenhoNoFim.width + linha.spacing : 0)
        implicitWidth: botao.text !== "" ? antes + rotulo.implicitWidth + depois : Math.max(0, antes + depois - linha.spacing)
        implicitHeight: linha.implicitHeight
        Row {
            id: linha
            anchors.centerIn: parent
            spacing: 8
            Icone {
                id: desenho
                visible: botao.icone !== ""
                nome: botao.icone
                cor: botao.corTexto
                tamanho: botao.tamanhoIcone
                anchors.verticalCenter: parent.verticalCenter
            }
            Text {
                id: rotulo
                visible: botao.text !== ""
                text: botao.text
                textFormat: Text.PlainText
                font: botao.font
                color: botao.corTexto
                // Num lugar mais estreito que o texto, corta com "…" em vez de passar por cima do vizinho.
                width: Math.min(implicitWidth, Math.max(0, miolo.width - miolo.antes - miolo.depois))
                elide: Text.ElideRight
                anchors.verticalCenter: parent.verticalCenter
            }
            Icone {
                id: desenhoNoFim
                visible: botao.iconeNoFim !== ""
                nome: botao.iconeNoFim
                cor: botao.corTexto
                tamanho: botao.tamanhoIcone
                anchors.verticalCenter: parent.verticalCenter
            }
            Text {
                id: tecla
                visible: miolo.comAtalho
                text: botao.atalho
                textFormat: Text.PlainText
                font.family: Tema.texto
                font.pixelSize: 13
                // Mais apagado que o nome: no claro, pela cor; no cheio, onde outra cor não daria para ler, pelo traço fino.
                color: botao.cheio ? botao.corTexto : Tema.tintaSuaveNo(botao.superficieDoTexto)
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }

    background: Rectangle {
        id: fundo
        radius: height / 2
        opacity: botao.enabled ? 1 : Tema.opacidadeDesabilitado
        readonly property bool baixo: botao.enabled && botao.down
        readonly property bool sobre: botao.enabled && botao.hovered
        color: {
            switch (botao.tipo) {
            case "principal": return Qt.tint(Tema.acaoInicio, Qt.alpha(Tema.acaoFim, 0.5))
            case "perigo": return Tema.erro
            case "perigoSuave": return Tema.selo.perigo.fundo
            case "secundario": return baixo ? Tema.circulo : sobre ? Tema.secundarioSobre : Tema.secundario
            default: return baixo ? Tema.sombraNo(0.13, botao.superficie) : sobre ? Tema.sombraNo(0.07, botao.superficie) : "transparent"
            }
        }
        border.width: 0

        Sombra {
            visible: botao.tipo !== "discreto"
            jeito: Tema.sombraLeve
        }
        // Um píxel para dentro: sem placa de vídeo, a curva do degradê sai serrilhada, e a do fundo, lisa.
        Rectangle {
            visible: botao.tipo === "principal" && botao.enabled
            anchors.fill: parent
            anchors.margins: 1
            radius: height / 2
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: Tema.acaoInicio }
                GradientStop { position: 1; color: Tema.acaoFim }
            }
        }
        // Com o mouse em cima e apertado, um tom de cada vez, sempre para o lado que deixa o texto mais legível.
        Rectangle {
            objectName: "tomDoBotao"
            anchors.fill: parent
            radius: height / 2
            visible: (fundo.baixo || fundo.sobre) && (botao.cheio || botao.tipo === "perigoSuave")
            color: botao.tipo === "perigoSuave" ? Qt.alpha(Tema.selo.perigo.texto, fundo.baixo ? 0.14 : 0.07)
                 : Qt.alpha(Tema.escuro ? "#FFFFFF" : Tema.tinta, fundo.baixo ? 0.2 : 0.1)
        }
        // O anel de foco, por fora: sobre a cor cheia do botão ele quase não se veria.
        Rectangle {
            objectName: "anelDoBotao"
            anchors.fill: parent
            anchors.margins: -3
            radius: height / 2
            color: "transparent"
            visible: botao.visualFocus
            border.width: 2
            border.color: Tema.paletas.contraste(Tema.foco, botao.superficie) >= 3 ? Tema.foco : Tema.tintaNo(botao.superficie)
        }
    }

    // Enter também aperta o botão (no Qt, só a barra de espaço apertava). Tecla presa vale uma vez só, e a volta do Enter
    // não chega ao Qt, que em alguns ambientes apertaria de novo.
    Keys.onPressed: e => {
        const enter = e.key === Qt.Key_Return || e.key === Qt.Key_Enter
        if (!enter && e.key !== Qt.Key_Space)
            return
        e.accepted = enter || e.isAutoRepeat
        if (enter && !e.isAutoRepeat)
            botao.clicked()
    }
    Keys.onReleased: e => {
        e.accepted = e.key === Qt.Key_Return || e.key === Qt.Key_Enter || (e.key === Qt.Key_Space && e.isAutoRepeat)
    }

    HoverHandler { id: passa; cursorShape: botao.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }

    // O motivo pode levar um dado da loja: texto puro, porque a dica do Qt lê marcas como "<b>".
    Loader {
        active: !botao.enabled && botao.motivoDesabilitado !== "" && passa.hovered && !Tema.celular
        sourceComponent: ToolTip {
            id: dicaDoMotivo
            objectName: "motivoDoBotao"
            visible: true
            delay: 600
            text: botao.motivoDesabilitado
            contentItem: Text {
                text: dicaDoMotivo.text
                textFormat: Text.PlainText
                font: dicaDoMotivo.font
                color: dicaDoMotivo.palette.toolTipText
                wrapMode: Text.Wrap
            }
        }
    }

    // Decisão 2c do proprietário (18/11/2026, bug YVZ4): o botão apertado diz à
    // janela onde estava e em que linha de lista (Main, registrarToqueNoBotao).
    // Se a lista mudar debaixo do ponteiro depois da operação gravada, os botões
    // não aceitam o clique por 0,4 s (descartandoCliqueNaLista): um 2º clique
    // no mesmo ponto não cai na linha que subiu. Só os botões: a rolagem por
    // gesto e o resto continuam.
    onPressed: {
        ServicosDaTela.anotarToqueNoBotao()
        ServicosDaTela.registrarToqueNoBotao(botao)
    }
    // Ligada no bloqueio e também enquanto a janela ainda confere se a lista
    // mudou (numa máquina lenta, o toque pode chegar antes da conferência).
    MouseArea {
        anchors.fill: parent
        z: 1000
        enabled: ServicosDaTela.descartandoCliqueNaLista === true
                 || ServicosDaTela.conferindoLinhaDoToque === true
        acceptedButtons: Qt.AllButtons
        // No bloqueio, segura o clique (o pressionar e o soltar) e não faz nada
        // com ele. Com a conferência esperando, confere na hora: se a lista
        // mudou, segura; senão, o toque passa para o botão (accepted = false).
        onPressed: (mouse) => {
            // S2-R1 da conferência Sonnet: começa deixando passar; só segura
            // com o bloqueio ou com a lista mudada. Um erro não engole o toque.
            mouse.accepted = false
            try {
                mouse.accepted = ServicosDaTela.descartandoCliqueNaLista === true
                    || ServicosDaTela.conferirToqueAgora() === true
            } catch (e) {
                mouse.accepted = false
            }
            // Segurado: o toque também conta para a premissa dos testes (o que
            // passa é anotado no onPressed do botão).
            if (mouse.accepted)
                ServicosDaTela.anotarToqueNoBotao()
        }
    }
}
