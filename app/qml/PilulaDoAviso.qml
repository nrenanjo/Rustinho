import QtQuick
import rustinho

// Um aviso dentro do abismo: a frase e, quando há o que fazer, um botão ou dois. Sem ícone nenhum (dono, 29/12/2026). O
// botão resolve ou leva; um clique no resto dispensa. Arrastar rola a lista e nunca dispensa. Não pega o foco: quem está
// digitando continua. O erro se distingue pela cor do anel e do brilho e, no leitor de tela, pelo "Atenção:".
Rectangle {
    id: pilula
    objectName: "pilulaDoAviso"

    required property int chave
    required property string texto
    required property string tipo
    required property string botao
    // O segundo botão, quando há: "Agora não", "Desfazer", "Ver".
    required property string outro
    // Fora da fila: dura enquanto durar o motivo dela, e o clique não a tira (veja o Abismo).
    property bool presa: false
    // De que tela é (o nome dela) e a tela de agora: fora da dela, o aviso que fica diz de onde veio.
    required property string lugar
    required property int vezes
    required property bool saindo
    property string lugarDeAgora: ""
    // Parada, sem o abismo se mexendo: só então o mouse em cima dela conta como leitura.
    property bool parada: true

    signal dispensada()
    signal acionada(bool segundo)
    signal apagou()

    readonly property bool erro: tipo === "erro"
    readonly property bool passa: tipo !== "erro" && tipo !== "acao" && botao === "" && !presa
    readonly property string frase: (passa || lugar === "" || lugar === lugarDeAgora ? "" : lugar + " · ") + Tema.sigiloTexto(texto)
    // A pessoa pôs o mouse em cima para ler. O mouse que já estava ali quando o abismo abriu não conta: o aviso não sairia.
    readonly property bool lendo: passaPorCima.hovered && passaPorCima.mexeu

    // Os botões vão para uma segunda linha na janela estreita ou quando, ao lado, espremeriam a frase.
    readonly property bool empilhada: botao !== "" && (Tema.estreito
                                                       || Math.min(880, Tema.largura - 80) - folga - entre - ladoDosBotoes - folgaDoBotao < 260)
    // O respiro da frase: maior que o recuo da curva do canto na altura da letra. Do lado do botão, o respiro é o mesmo que
    // ele tem em cima e embaixo, e os dois cantos redondos ficam um dentro do outro.
    readonly property real folga: Tema.estreito ? 22 : 28
    readonly property real folgaDoBotao: Math.round((60 - acao.altura) / 2)
    readonly property real entre: 20
    readonly property real ladoDosBotoes: botao === "" ? 0 : acao.implicitWidth + (outro !== "" ? outra.implicitWidth + botoes.spacing : 0)
    readonly property real sobra: botao === "" || empilhada ? 2 * folga : folga + entre + ladoDosBotoes + folgaDoBotao
    // A largura que ela pediria numa linha só. Quem usa dá a largura a todas (a maior, até onde couber).
    readonly property real larguraNatural: Math.ceil(medida.implicitWidth) + sobra

    implicitHeight: Math.max(60, miolo.height + 26)
    height: implicitHeight
    radius: Math.min(30, height / 2)
    // O anel é esta peça, de uma cor só; o miolo, com o degradê, vai noutra por cima. Numa peça só, por processador, o
    // encontro do degradê com a borda era suavizado contra o preto e deixava pontinhos escuros na curva.
    readonly property real anel: 2
    color: erro ? Tema.paletaNoturna.erro : Qt.tint(Tema.acaoViva, Qt.rgba(1, 1, 1, 0.45))
    // Os botões e as letras tiram daqui a cor de trás.
    palette.window: Tema.cartao

    Accessible.role: Accessible.AlertMessage
    Accessible.name: (erro ? "Atenção: " : tipo === "ok" ? "Pronto: " : "Para saber: ") + frase
    Accessible.onPressAction: dispensada()

    // O brilho em volta, na cor do tema, sobre o preto.
    Repeater {
        model: 3
        Rectangle {
            required property int index
            z: -1
            anchors.fill: parent
            anchors.margins: -(index + 1) * 2
            radius: pilula.radius + (index + 1) * 2
            color: "transparent"
            border.width: 2
            border.color: Qt.alpha(pilula.erro ? Tema.paletaNoturna.erro : Tema.acaoViva, [0.42, 0.22, 0.1][index])
        }
    }
    Rectangle {
        objectName: "mioloDaPilula"
        anchors.fill: parent
        anchors.margins: pilula.anel
        radius: pilula.radius - pilula.anel
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: Tema.cartao }
            GradientStop { position: 1; color: Tema.janelinhaFim }
        }
    }
    // O mesmo aviso outra vez: a borda acende um instante, para a pessoa ver que ele respondeu de novo.
    Rectangle {
        id: clarao
        anchors.fill: parent
        radius: pilula.radius
        color: Tema.acaoViva
        opacity: 0
        SequentialAnimation {
            id: piscar
            NumberAnimation { target: clarao; property: "opacity"; to: 0.28; duration: Tema.duracaoEsmaecer(90) }
            NumberAnimation { target: clarao; property: "opacity"; to: 0; duration: Tema.duracaoEsmaecer(260) }
        }
    }
    onVezesChanged: piscar.restart()

    Text { id: medida; visible: false; text: pilula.frase; font: fraseDoAviso.font; textFormat: Text.PlainText }

    // Embaixo do botão: o clique nele é dele, e no resto dispensa.
    MouseArea {
        anchors.fill: parent
        enabled: !pilula.saindo
        property point desde
        onPressed: mouse => desde = Qt.point(mouse.x, mouse.y)
        onClicked: mouse => {
            if (Math.abs(mouse.x - desde.x) + Math.abs(mouse.y - desde.y) <= Application.styleHints.startDragDistance)
                pilula.dispensada()
        }
    }

    Item {
        id: miolo
        anchors.verticalCenter: parent.verticalCenter
        width: pilula.width
        height: pilula.empilhada ? fraseDoAviso.implicitHeight + 8 + botoes.height
                                 : Math.max(fraseDoAviso.implicitHeight, pilula.botao !== "" ? acao.altura : 0)
        Text {
            id: fraseDoAviso
            objectName: "fraseDoAviso"
            x: pilula.folga
            y: pilula.empilhada ? 0 : Math.round((miolo.height - implicitHeight) / 2)
            width: Math.max(40, pilula.width - pilula.sobra)
            text: pilula.frase
            // O que vem do núcleo aparece literal. Nada é cortado: o texto comprido quebra em linhas.
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: Tema.tinta
            font.family: Tema.serifa
            font.italic: true
            font.pixelSize: Tema.estreito ? 16 : 17
            Accessible.ignored: true
        }
        // O principal fica sempre na ponta, no mesmo lugar em todas as pílulas. Sem espaço, o segundo desce.
        Flow {
            id: botoes
            visible: pilula.botao !== ""
            layoutDirection: Qt.RightToLeft
            spacing: 6
            width: pilula.empilhada ? pilula.width - 2 * pilula.folga : pilula.ladoDosBotoes
            x: pilula.width - width - (pilula.empilhada ? pilula.folga : pilula.folgaDoBotao)
            y: pilula.empilhada ? fraseDoAviso.implicitHeight + 8 : Math.round((miolo.height - height) / 2)
            Botao {
                id: acao
                objectName: "botaoDoAviso"
                visible: pilula.botao !== ""
                enabled: !pilula.saindo
                pequeno: true
                text: pilula.botao
                focusPolicy: Qt.NoFocus
                Accessible.name: text + ": " + pilula.frase
                onClicked: pilula.acionada(false)
            }
            Botao {
                id: outra
                objectName: "segundoBotaoDoAviso"
                visible: pilula.outro !== ""
                enabled: !pilula.saindo
                pequeno: true
                tipo: "secundario"
                text: pilula.outro
                focusPolicy: Qt.NoFocus
                Accessible.name: text + ": " + pilula.frase
                onClicked: pilula.acionada(true)
            }
        }
    }

    HoverHandler {
        id: passaPorCima
        cursorShape: pilula.presa ? Qt.ArrowCursor : Qt.PointingHandCursor
        property bool mexeu: false
        property real _x: -1
        property real _y: -1
        onHoveredChanged: {
            mexeu = false
            _x = -1
        }
        onPointChanged: {
            if (!hovered || !pilula.parada) {
                _x = -1
                return
            }
            // O lugar na janela, e não na pílula: quando é a lista que anda, o mouse não se mexeu.
            const p = point.scenePosition
            if (_x >= 0 && Math.abs(p.x - _x) + Math.abs(p.y - _y) > 3)
                mexeu = true
            if (_x < 0) {
                _x = p.x
                _y = p.y
            }
        }
    }
    opacity: 0
    Component.onCompleted: chegar.start()
    NumberAnimation { id: chegar; target: pilula; property: "opacity"; to: 1; duration: Tema.duracaoEsmaecer(180) }
    onSaindoChanged: {
        if (!saindo)
            return
        chegar.stop()
        despedir.start()
    }
    SequentialAnimation {
        id: despedir
        NumberAnimation { target: pilula; property: "opacity"; to: 0; duration: Tema.duracaoEsmaecer(130) }
        ScriptAction { script: pilula.apagou() }
    }
}
