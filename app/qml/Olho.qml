import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Shapes
import rustinho

// Pílula do olho: mostra ou esconde CPF/CNPJ, custo, lucro, comissões e
// saldos em todas as telas de uma vez.
// 016 T080 (pedido do dono, 09/12): só o ícone, sem texto, junto dos botões
// da tela. O ícone mostra o estado de agora: pílula escura com o olho
// (egípcio) riscado = valores ocultos; pílula clara com o olho aberto =
// valores à mostra. Com o cadeado, só uma parte está à vista. O relógio
// avisa que a autorização vai vencer. Ambos ficam dentro da pílula.
// 024 (01 §2.5 e §7.1): 88 × 44, com Tab, Espaço e Enter. As cores são do Tema (Tema.olho): no Dely, as da imagem que o
// dono enviou; no Cerejeira, as do tema. De dia e de noite, as mesmas.
Item {
    id: olho
    // Os testes acham o olho por este nome (linha GEO: do despejo).
    objectName: "olho"
    implicitHeight: Math.max(44, Tema.toqueMinimo)
    implicitWidth: 88

    // O que o despejo dos testes e o leitor de tela leem (sem texto à vista):
    // o que o clique faz.
    readonly property string nomeAcessivel: Tema.oculto ? "Mostrar valores" : "Esconder valores"
    readonly property var cores: Tema.oculto ? Tema.olho.fechado : Tema.olho.aberto
    readonly property bool avisando: !Tema.oculto && !Tema.protegidos && Tema.avisoOlho

    function trocar() { Tema.trocarOlho() }

    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: nomeAcessivel
    Accessible.description: Tema.olhoParcial ? "Alguns dados continuam cobertos."
                            : avisando ? "Em instantes, alguns dados voltarão a ficar cobertos." : ""
    Accessible.focusable: true
    Accessible.onPressAction: trocar()
    // Tecla presa vale uma vez só: o valor não fica piscando à vista de quem está no balcão.
    Keys.onPressed: e => {
        if (![Qt.Key_Space, Qt.Key_Return, Qt.Key_Enter].includes(e.key))
            return
        e.accepted = true
        if (!e.isAutoRepeat)
            trocar()
    }

    Rectangle {
        id: pilula
        objectName: "pilulaDoOlho"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        height: 44
        radius: height / 2
        // O fio em volta: a cor cheia por baixo e o degradê um píxel para dentro. Sem placa de vídeo, um contorno por cima
        // do degradê sai pontilhado.
        color: olho.cores.fio
        readonly property var degrade: sobre.hovered ? [olho.cores.sobreAlto, olho.cores.sobreMeio, olho.cores.sobreBaixo]
                                                     : [olho.cores.alto, olho.cores.meio, olho.cores.baixo]
        Rectangle {
            anchors.fill: parent
            anchors.margins: 1
            radius: height / 2
            gradient: Gradient {
                GradientStop { position: 0.0; color: pilula.degrade[0] }
                GradientStop { position: 0.55; color: pilula.degrade[1] }
                GradientStop { position: 1.0; color: pilula.degrade[2] }
            }
        }
        Rectangle {
            objectName: "anelDoOlho"
            anchors.fill: parent
            anchors.margins: -4
            radius: height / 2
            color: "transparent"
            visible: olho.activeFocus
            border.width: 2
            border.color: Tema.paletas.contraste(Tema.foco, olho.palette.window) >= 3 ? Tema.foco : Tema.tintaNo(olho.palette.window)
        }
    }

    // O halo claro atrás do olho aberto (como na imagem).
    // 016 T080 (revisão 12, E1): no desenho por processador ("software"), o
    // Shape do Qt não respeita o recorte de quem o contém (a mesma família da
    // T078): dentro de uma lista rolada, o halo aparecia fora dela. Nesse
    // desenho, o mesmo halo sai num Canvas, que vira imagem e é recortado.
    readonly property bool porProcessador: GraphicsInfo.api === GraphicsInfo.Software
    readonly property color _luz: Tema.olho.aberto.luz
    on_LuzChanged: haloPorProcessador.requestPaint()
    Canvas {
        id: haloPorProcessador
        anchors.centerIn: parent
        width: 52; height: 39
        visible: !Tema.oculto && !Tema.olhoParcial && olho.porProcessador
        enabled: false
        onVisibleChanged: if (visible) requestPaint()
        onPaint: {
            var c = getContext("2d")
            c.reset()
            if (!visible)
                return
            // O mesmo que o ShapePath: a elipse 52×39, com o degradê redondo de raio 23,4 no meio.
            var g = c.createRadialGradient(26, 19.5, 0, 26, 19.5, 23.4)
            g.addColorStop(0.0, olho._luz)
            g.addColorStop(0.6, Qt.alpha(olho._luz, 0.5))
            g.addColorStop(1.0, Qt.alpha(olho._luz, 0))
            c.fillStyle = g
            c.beginPath()
            c.ellipse(0, 0, 52, 39)
            c.fill()
        }
    }
    Shape {
        anchors.centerIn: parent
        width: 52; height: 39
        visible: !Tema.oculto && !Tema.olhoParcial && !olho.porProcessador
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: -1
            fillGradient: RadialGradient {
                centerX: 26; centerY: 19.5; centerRadius: 23.4
                focalX: 26; focalY: 19.5
                GradientStop { position: 0.0; color: olho._luz }
                GradientStop { position: 0.6; color: Qt.alpha(olho._luz, 0.5) }
                GradientStop { position: 1.0; color: Qt.alpha(olho._luz, 0) }
            }
            PathAngleArc { centerX: 26; centerY: 19.5; radiusX: 26; radiusY: 19.5; startAngle: 0; sweepAngle: 360 }
        }
    }

    Icone {
        objectName: "desenhoDoOlho"
        anchors.centerIn: parent
        nome: "olho"
        tamanho: 32
        espessura: 2.2
        cor: olho.cores.desenho
    }
    // A pupila do olho aberto, onde ela tem cor própria (no Dely é a do desenho, e nada muda).
    Rectangle {
        objectName: "pupilaDoOlho"
        visible: !Tema.oculto && !Qt.colorEqual(Tema.olho.aberto.pupila, Tema.olho.aberto.desenho)
        anchors.centerIn: parent
        anchors.horizontalCenterOffset: -1.9
        anchors.verticalCenterOffset: -1.5
        width: 6.4
        height: 6.4
        radius: 3.2
        color: Tema.olho.aberto.pupila
    }

    // O risco do olho oculto: um brilho largo e, por cima, o risco claro, como na imagem.
    Icone {
        anchors.centerIn: parent
        visible: Tema.oculto
        nome: "riscoDoOlho"
        tamanho: 32
        espessura: 4.8
        cor: Tema.olho.fechado.brilhoDoRisco
    }
    Icone {
        objectName: "riscoDoOlho"
        anchors.centerIn: parent
        visible: Tema.oculto
        nome: "riscoDoOlho"
        tamanho: 32
        espessura: 2
        cor: Tema.olho.fechado.risco
    }

    Icone {
        objectName: "estadoDoOlho"
        anchors.right: parent.right
        anchors.rightMargin: 8
        anchors.verticalCenter: parent.verticalCenter
        visible: Tema.olhoParcial || olho.avisando
        nome: Tema.olhoParcial ? "cadeado" : "relogio"
        tamanho: 20
        cor: olho.cores.desenho
    }

    HoverHandler { id: sobre; cursorShape: Qt.PointingHandCursor }
    TapHandler { onTapped: olho.trocar() }

    ToolTip.visible: sobre.hovered
    ToolTip.delay: 600
    // 016 T084 (dono, 09/12): o cliente vê o balcão e não pode perceber que há custo e lucro escondidos;
    // a dica fica neutra, como o nome acessível.
    ToolTip.text: Tema.oculto ? "Mostrar valores (F12)" : "Esconder valores (F12)"
}
