import QtQuick
import rustinho

// Uma função do Início (024, 02a §2.1): cápsula sem contorno, com o ícone num círculo, o nome e, à direita, a estrelinha
// que a fixa no começo da tela. "Vender / Receber" é a de destaque (`cheia`), igual nos quatro modos.
AcaoInicio019 {
    id: p
    implicitHeight: Tema.medida.pilulaInicio
    property bool cheia: false
    property alias botao: b
    property alias titulo: nome
    property alias detalhe: nota
    property alias desenho: sinal
    property alias superficie: fundo
    property alias circulo: disco
    // Quem diz se ainda há vaga é o núcleo (nucleo/src/servico/menu.rs); sem vaga, a estrelinha some das outras.
    readonly property bool mostra: item.fixo === true || item.podeFixar !== false
    readonly property color claro: Tema.paletaDiurna.sobreAcao
    signal abrirPedido(string id)
    signal fixarPedido(string id)
    // A que ainda não ficou pronta também responde: quem recebe o pedido diz que ela chega numa próxima versão.
    onPedido: abrirPedido(item.id)
    onLongo: if (mostra) fixarPedido(item.id)
    dica: b.comMouse ? "" : item.descricao || ""
    descricao: [item.disponivel === false ? "em breve" : item.detalhe || "", item.fixo === true ? "fixada" : "", item.descricao || ""]
               .filter(t => t !== "").join(". ")
    Rectangle {
        id: fundo
        z: -1
        anchors.fill: p
        radius: height/2
        border.width: 0
        color: p.cheia ? Qt.tint(Tema.paletaDiurna.acaoInicio, Qt.alpha(Tema.paletaDiurna.acaoFim, 0.5)) : Tema.cartao
        palette.window: color
        Sombra { jeito: Tema.sombraLeve }
        // Um píxel para dentro: sem placa de vídeo, a curva do degradê sai serrilhada, e a do fundo, lisa.
        Rectangle {
            visible: p.cheia
            anchors.fill: fundo
            anchors.margins: 1
            radius: height/2
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: Tema.paletaDiurna.acaoInicio }
                GradientStop { position: 1; color: Tema.paletaDiurna.acaoFim }
            }
        }
        // Com o mouse em cima e apertada, um tom abaixo de cada vez.
        Rectangle {
            objectName: "tomDaPilula"
            anchors.fill: fundo
            radius: height/2
            visible: p.comMouse || p.apertada
            color: p.cheia ? Qt.alpha(Tema.paletaDiurna.tintaEscura, p.apertada ? 0.2 : 0.1)
                           : p.apertada ? Tema.destaqueFim : Tema.destaqueInicio
        }
        IconeCirculo {
            id: disco
            x: 11
            anchors.verticalCenter: fundo.verticalCenter
            tamanho: 46
            tamanhoIcone: 22
            nome: p.item.icone || ""
            cor: p.cheia ? p.claro : Tema.acao
            corDoCirculo: p.cheia ? Qt.alpha(p.claro, 0.2) : Tema.circulo
        }
        Column {
            x: 69
            width: Math.max(0,p.width-111)
            anchors.verticalCenter: fundo.verticalCenter
            Text {
                id: nome
                width: Math.max(0,p.width-111)
                text: p.item.titulo || ""
                textFormat: Text.PlainText
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: p.width<250 ? 14 : 16
                color: p.cheia ? p.claro : p.item.disponivel === false ? Tema.tintaSuave : Tema.tinta
                wrapMode: Text.Wrap
                maximumLineCount: 2
                elide: Text.ElideRight
            }
            Text {
                id: nota
                visible: text.length>0
                text: p.item.disponivel===false ? "em breve" : p.item.detalhe || ""
                textFormat: Text.PlainText
                font.family: Tema.texto
                font.pixelSize: 14
                font.italic: true
                color: p.cheia ? p.claro : Tema.tintaSuave
            }
        }
    }
    // A estrelinha acabou de sumir daqui: por um instante, um segundo clique no mesmo ponto não abre a função.
    Timer { id: sumiu; interval: 400 }
    MouseArea {
        PointHandler { onGrabChanged: (t, e) => p.arrasto?.observar(t, e) }
        x: b.x; y: b.y; width: 40; height: 40
        enabled: b.visible ? b.width<=0 || b.height<=0 : sumiu.running
    }
    AcaoInicio019 {
        id: b
        estrela: true
        item: p.item
        // O desenho tem 12; o lugar de clicar, 40. O centro fica a 22 da borda.
        x: p.width-42; y: (p.height-40)/2; width: 40; height: 40
        visible: p.mostra
        onVisibleChanged: if (!visible && p.visible) sumiu.restart()
        dica: marcada ? "Soltar" : "Fixar no começo da tela"
        deslocamento: p.deslocamento+p.x+p.y
        rolagemY: p.rolagemY
        areaVisivel: p.areaVisivel
        focoAtual: p.focoAtual
        arrasto: p.arrasto
        bloqueadaPonteiro: p.bloqueadaPonteiro
        onInicio: ponto => p.inicio(ponto)
        onPedido: p.fixarPedido(item.id)
        onTab: evento => p.tab(evento)
        onSeta: evento => p.seta(evento)
        Rectangle {
            anchors.centerIn: b
            width: 28; height: 28; radius: 14
            visible: b.comMouse
            color: p.cheia ? Qt.alpha(p.claro, 0.2) : Tema.circulo
        }
        Icone {
            id: sinal
            anchors.centerIn: b
            nome: b.marcada ? "estrelinhaCheia" : "estrelinha"
            tamanho: 12
            cor: p.cheia ? p.claro : Tema.estrela
        }
    }
}
