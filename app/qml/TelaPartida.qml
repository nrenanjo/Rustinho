import QtQuick
import QtQuick.Templates as T
import rustinho

// O abismo de notificações (0.9.20), etapa 1: o mecanismo que parte a tela na horizontal. A parte de cima não se mexe, a
// de baixo desce e, no meio, aparece o abismo. Nada fica coberto, repetido nem de fora.
//
// Por dentro a tela continua inteira e só fica mais baixa (o `calco`, no pé da janela, tira a altura dela), e o abismo
// ocupa o espaço que sobra no fim. Na hora de mostrar, tudo o que fica acima do corte é a própria tela; do corte para
// baixo aparecem primeiro o abismo e depois o resto dela (as contas estão em app/cpp/tela_partida.h). Com placa de vídeo
// são imagens postas na frente; por processador, a TelaRemontada troca as linhas da tela pronta. Quem rola e responde é
// sempre a tela inteira, e a EntradaPartida leva cada toque ao lugar de dentro.
//
// Fechado, não há nada na frente, a tela tem a altura de sempre e nenhum evento muda.
Item {
    id: partida

    // As partes da janela, de trás para a frente: a raiz da cena, o papel de parede (do tamanho da janela) e as telas
    // (já com o calço descontado).
    required property Window programa
    required property Item raiz
    required property Item fundo
    required property Item superficie
    required property real larguraDaJanela
    required property real alturaDaJanela
    // Onde a tela se parte e a altura do abismo. 0 fecha.
    property real corte: 0
    property real altura: 0
    // O que aparece dentro do abismo.
    default property alias conteudo: abismo.data

    // A altura do abismo neste instante, sempre em pontos inteiros da tela (também a 125% e 150%).
    readonly property real vao: Math.min(noPonto(abertura), alturaDaJanela)
    // Onde a tela está partida: nunca tão embaixo que falte lugar para o abismo.
    readonly property real corteAgora: Math.max(0, Math.min(noPonto(corte), alturaDaJanela - vao))
    readonly property bool aberto: vao > 0
    readonly property bool movendo: animacao.running || abertura !== alvo
    // N6 (decisão do proprietário, 18/11/2026): o clique dado enquanto a tela se move, e por um instante depois, não vai
    // para lugar nenhum. Aqui vale também para as janelinhas, porque elas se partem com a tela.
    readonly property bool descartando: movendo || instante.running
    readonly property alias gesto: entrada.gesto
    readonly property alias densidade: entrada.densidade

    // Vai no rodapé da janela: tira a altura do abismo de tudo o que é tela.
    readonly property Item calco: Item { implicitHeight: partida.vao }

    // O abismo não abre nem fecha com um botão ou dedo apertado: espera soltar.
    property real alvo: 0
    property real abertura: alvo
    Behavior on abertura {
        NumberAnimation {
            id: animacao
            duration: Tema.duracaoPosicao(240)
            easing.type: Easing.OutCubic
        }
    }
    function acertar() {
        if (!entrada.gesto)
            alvo = Math.max(0, altura)
    }
    onAlturaChanged: acertar()
    onVaoChanged: {
        instante.restart()
        acertarCamada()
    }
    onAlturaDaJanelaChanged: acertarCamada()
    Component.onCompleted: acertar()

    function noPonto(v) {
        return Math.round(v * densidade) / densidade
    }
    // Um pouco maior, se preciso, para a última coluna ou linha não ficar de fora.
    function cobre(v) {
        return Math.ceil(v * densidade - 0.001) / densidade
    }

    // De dentro para o que a pessoa vê (o contrário da EntradaPartida). `depois`: o ponto é o fim de um pedaço.
    function visto(y, depois) {
        if (!aberto)
            return y
        const antes = v => depois ? y <= v : y < v
        if (antes(corteAgora))
            return y
        if (antes(alturaDaJanela - vao))
            return y + vao
        return y - (alturaDaJanela - vao) + corteAgora
    }

    Timer {
        id: instante
        interval: 300
    }

    EntradaPartida {
        id: entrada
        objectName: "entradaPartida"
        alvo: partida.programa
        corte: partida.corteAgora
        vao: partida.vao
        descartar: partida.descartando
        onGestoChanged: partida.acertar()
        onRodaNoAbismo: (angulo, pontos) => partida.rodaNoAbismo(angulo.y, pontos.y)
    }
    signal rodaNoAbismo(real angulo, real pontos)

    // As janelinhas ficam na mesma altura da tela. O Qt põe a camada delas do tamanho da janela quando esta muda.
    readonly property Item camada: T.Overlay.overlay
    property bool camadaMudada: false
    function acertarCamada() {
        if (!camada || (!aberto && !camadaMudada))
            return
        camadaMudada = aberto
        const certa = alturaDaJanela - vao
        if (camada.height !== certa)
            camada.height = certa
    }
    Connections {
        target: partida.camada
        function onHeightChanged() { partida.acertarCamada() }
    }

    Item {
        id: abismo
        objectName: "abismo"
        parent: partida.raiz
        z: 2000000 // acima das janelinhas (a camada delas fica em 1000001)
        width: partida.larguraDaJanela
        height: partida.vao
        y: partida.alturaDaJanela - partida.vao
        visible: partida.aberto
        clip: true
        Rectangle {
            anchors.fill: parent
            color: "black"
        }
        // Nada atravessa o abismo: nem o clique, nem o realce de quem ficou atrás dele.
        MouseArea {
            objectName: "fundoDoAbismo"
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            hoverEnabled: true
        }
    }

    // A imagem de um pedaço da tela: `de` onde ele começa, por dentro, e `pedaco` a altura dele.
    component Tira: ShaderEffectSource {
        required property real de
        required property real pedaco
        width: partida.cobre(partida.larguraDaJanela)
        height: partida.cobre(pedaco)
        sourceRect: Qt.rect(0, de, width, height)
        // Um ponto da imagem para cada ponto da tela: sem isto, a 125% e 150% a imagem sai esticada.
        textureSize: Qt.size(Math.round(width * partida.densidade), Math.round(height * partida.densidade))
        smooth: false
        visible: sourceItem !== null && sourceItem.visible
    }
    // Uma das camadas da tela, do corte para baixo. A imagem vai até o fim da janela, e não até o fim da tela: assim ela
    // não muda de tamanho a cada quadro do movimento.
    component ParteDeBaixo: Tira {
        y: partida.corteAgora + partida.vao
        de: partida.corteAgora
        pedaco: partida.alturaDaJanela - partida.corteAgora
    }
    Component {
        id: comPlaca
        Item {
            clip: true
            Tira {
                sourceItem: abismo
                y: partida.corteAgora
                de: 0
                pedaco: partida.vao
            }
            ParteDeBaixo { sourceItem: partida.fundo }
            ParteDeBaixo { sourceItem: partida.superficie }
            ParteDeBaixo { sourceItem: partida.camada }
        }
    }
    Component {
        id: porProcessador
        Item {
            TelaRemontada {
                y: partida.corteAgora
                width: parent.width
                height: parent.height - y
                vao: partida.vao
            }
        }
    }
    Loader {
        objectName: "frenteDoAbismo"
        parent: partida.raiz
        z: 3000000
        width: partida.larguraDaJanela
        height: partida.alturaDaJanela
        active: partida.aberto
        // Só mostra: o toque chega às telas de verdade, que estão embaixo.
        enabled: false
        sourceComponent: partida.GraphicsInfo.api === GraphicsInfo.Software ? porProcessador : comPlaca
    }
}
