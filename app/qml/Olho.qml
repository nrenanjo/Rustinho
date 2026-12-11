import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Shapes
import rustinho

// Pílula do olho: mostra ou esconde CPF/CNPJ, custo, lucro, comissões e
// saldos em todas as telas de uma vez.
// 016 T080 (pedido do dono, 09/12): só o ícone, sem texto, junto dos botões
// da tela. O ícone mostra o estado de agora: pílula escura com o olho
// (egípcio) riscado = valores ocultos; pílula clara com o olho aberto =
// valores à mostra. As cores são as mesmas nos três temas, para o estado
// se ler igual em qualquer um. O efeito é o de sempre (clique e F12).
// A15 (0.9.18): o item é a área de toque; no celular, tem pelo menos 48 dp
// (Tema.toqueMinimo). A altura do item é a dos botões (42), com a pílula de
// 34 no meio, para ficar alinhada com eles na linha do topo.
Item {
    id: olho
    // Os testes acham o olho por este nome (linha GEO: do despejo).
    objectName: "olho"
    implicitHeight: Math.max(42, Tema.toqueMinimo)
    implicitWidth: Math.max(56, Tema.toqueMinimo)

    // O que o despejo dos testes e o leitor de tela leem (sem texto à vista):
    // o que o clique faz.
    readonly property string nomeAcessivel: Tema.oculto ? "Mostrar valores" : "Esconder valores"
    // 016 T080 (dono, 09/12 noite): as cores são exatamente as da imagem que
    // o dono enviou, medidas nela. Oculto: pílula roxa escura em degradê, borda
    // magenta, olho lilás e o risco rosa-claro com brilho magenta, de cima à
    // direita para baixo à esquerda. À mostra: pílula lilás, borda clara, um
    // halo claro atrás do olho e o olho roxo escuro.
    readonly property var _degradeOculto: sobre.hovered ? ["#8A3DAE", "#5C2786", "#542080"] : ["#7C339E", "#52217A", "#4A1974"]
    readonly property var _degradeVisto: sobre.hovered ? ["#C68BF0", "#C285EE", "#B676E6"] : ["#BF80EC", "#B97BE8", "#AE6DE1"]

    Accessible.role: Accessible.Button
    Accessible.name: nomeAcessivel
    Accessible.onPressAction: Tema.oculto = !Tema.oculto

    Rectangle {
        id: pilula
        objectName: "pilulaDoOlho"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        height: 34
        radius: height / 2
        readonly property var degrade: Tema.oculto ? olho._degradeOculto : olho._degradeVisto
        gradient: Gradient {
            GradientStop { position: 0.0; color: pilula.degrade[0] }
            GradientStop { position: 0.55; color: pilula.degrade[1] }
            GradientStop { position: 1.0; color: pilula.degrade[2] }
        }
        border.width: 1
        border.color: Tema.oculto ? "#C860EB" : "#F4D2FF"
    }

    // O halo claro atrás do olho aberto (como na imagem).
    // 016 T080 (revisão 12, E1): no desenho por processador ("software"), o
    // Shape do Qt não respeita o recorte de quem o contém (a mesma família da
    // T078): dentro de uma lista rolada, o halo aparecia fora dela. Nesse
    // desenho, o mesmo halo sai num Canvas, que vira imagem e é recortado.
    readonly property bool porProcessador: GraphicsInfo.api === GraphicsInfo.Software
    Canvas {
        id: haloPorProcessador
        anchors.centerIn: parent
        width: 40; height: 30
        visible: !Tema.oculto && olho.porProcessador
        enabled: false
        onVisibleChanged: if (visible) requestPaint()
        onPaint: {
            var c = getContext("2d")
            c.reset()
            if (!visible)
                return
            // O mesmo que o ShapePath: a elipse 40×30, com o degradê redondo de raio 18 no meio.
            var g = c.createRadialGradient(20, 15, 0, 20, 15, 18)
            g.addColorStop(0.0, "#F0C8F8")
            g.addColorStop(0.6, "rgba(224, 184, 248, 0.5)")
            g.addColorStop(1.0, "rgba(224, 184, 248, 0)")
            c.fillStyle = g
            c.beginPath()
            c.ellipse(0, 0, 40, 30)
            c.fill()
        }
    }
    Shape {
        anchors.centerIn: parent
        width: 40; height: 30
        visible: !Tema.oculto && !olho.porProcessador
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: -1
            fillGradient: RadialGradient {
                centerX: 20; centerY: 15; centerRadius: 18
                focalX: 20; focalY: 15
                GradientStop { position: 0.0; color: "#F0C8F8" }
                GradientStop { position: 0.6; color: "#80E0B8F8" }
                GradientStop { position: 1.0; color: "#00E0B8F8" }
            }
            PathAngleArc { centerX: 20; centerY: 15; radiusX: 20; radiusY: 15; startAngle: 0; sweepAngle: 360 }
        }
    }

    Icone {
        anchors.centerIn: parent
        nome: "olho"
        tamanho: 24
        espessura: 1.7
        cor: Tema.oculto ? "#DAB0FC" : "#4D1582"
    }

    // O risco do olho oculto: um brilho magenta largo e, por cima, o risco
    // rosa-claro, como na imagem.
    Icone {
        anchors.centerIn: parent
        visible: Tema.oculto
        nome: "riscoDoOlho"
        tamanho: 24
        espessura: 3.6
        cor: "#80E85EF1"
    }
    Icone {
        objectName: "riscoDoOlho"
        anchors.centerIn: parent
        visible: Tema.oculto
        nome: "riscoDoOlho"
        tamanho: 24
        espessura: 1.5
        cor: "#FECFFD"
    }

    HoverHandler { id: sobre; cursorShape: Qt.PointingHandCursor }
    TapHandler { onTapped: Tema.oculto = !Tema.oculto }

    ToolTip.visible: sobre.hovered
    ToolTip.delay: 600
    // 016 T084 (dono, 09/12): o cliente vê o balcão e não pode perceber que há custo e lucro escondidos;
    // a dica fica neutra, como o nome acessível.
    ToolTip.text: Tema.oculto ? "Mostrar valores (F12)" : "Esconder valores (F12)"
}
