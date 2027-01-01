import QtQuick
import QtQuick.Templates as T
import rustinho

// O abismo de notificações (0.9.20): o mecanismo que parte a tela na horizontal. A parte de cima não se mexe, a
// de baixo desce e, no meio, aparece o abismo. Nada fica coberto, repetido nem de fora.
//
// Por dentro a tela continua inteira e só fica mais baixa (o `calco`, no pé da janela, tira a altura dela), e o abismo
// ocupa o espaço que sobra no fim. Na hora de mostrar, tudo o que fica acima do corte é a própria tela; do corte para
// baixo aparecem primeiro o abismo e depois o resto dela (as contas estão em app/cpp/tela_partida.h). Com placa de vídeo
// são imagens postas na frente; por processador, a TelaRemontada troca as linhas da tela pronta. Quem rola e responde é
// sempre a tela inteira, e a EntradaPartida leva cada toque ao lugar de dentro.
//
// Com uma janelinha no vão (a folha), a tela em volta não responde e nem fica sabendo: não encolhe, não rola e não se
// refaz. O vão e o que há nele ficam no lugar em que se veem, e só a imagem da tela anda, por trás: o que está embaixo do
// corte desce, e o que não couber sai pelo pé. Se falta lugar embaixo da linha tocada, ela sobe até logo abaixo do cabeçalho,
// que continua onde está (`dobra`). Fechada a janelinha, a tela está exatamente como estava.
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
    // A altura que a janelinha pede, com as folgas dela; 0 sem janelinha. Ela fica em cima, e `altura`, das pílulas, embaixo.
    property real alturaDaFolha: 0
    // Com a janelinha aberta por uma linha da tela (a que acaba no corte): até onde vai o cabeçalho, que não sai do lugar, e a
    // altura que a linha pede embaixo dele. `alto` 0: não há linha a manter à vista.
    property real dobra: 0
    property real alto: 0
    // Com uma janelinha aberta, o abismo se abre no pé da janela: ela fica inteira, um pouco mais acima.
    property bool noPe: false
    // Uma espera por cima, uma janelinha saindo: nada abre, fecha nem anda até isto acabar.
    property bool esperar: false
    // O fechamento ocupa a janela inteira, mesmo que ainda haja avisos ou uma folha saindo.
    property bool coberta: false
    // As bordas na cor do tema. Só o abismo vazio dos testes fica sem elas.
    property bool comBorda: false
    // O que aparece dentro do abismo.
    default property alias conteudo: abismo.data

    // A altura do abismo neste instante, sempre em pontos inteiros da tela (também a 125% e 150%).
    readonly property real vao: coberta ? 0 : Math.min(noPonto(abertura), alturaDaJanela)
    // A imagem mantém espaço para a abertura inteira. Só o recorte acompanha
    // o movimento, sem pedir uma textura nova à placa a cada quadro.
    property real alturaDaTextura: 0
    // Onde a tela está partida: nunca tão embaixo que falte lugar para o abismo.
    readonly property real corteAgora: Math.max(0, Math.min(corteNaTela, alturaDaJanela - vao))
    // O corte contado na própria tela. Só com a linha tocada ele passa do lugar em que se vê: a tela sobe essa diferença.
    readonly property real corteNaTela: noPonto(corteMovel + Math.max(0, alturaDaJanela - vao - corteMovel) * pe)
    readonly property real sobe: comFolha && altoFirme > 0 ? Math.max(0, corteNaTela - corteAgora) : 0
    readonly property bool aberto: vao > 0
    readonly property bool movendo: animacao.running || abertura !== alvo || andandoOCorte.running || indoAoPe.running
                                    || animacaoDaFolha.running || animacaoDoCalco.running
    // Parado e do jeito que foi pedido: nada anda, nem falta andar.
    readonly property bool assentado: !movendo && alvo === Math.max(0, altura) + alturaDaFolha
                                      && (alvo === 0 || (corteFirme === corte && peFirme === noPe))
    // N6 (decisão do proprietário, 18/11/2026): o clique dado enquanto a tela se move, e por um instante depois, não vai
    // para lugar nenhum. Aqui vale também para as janelinhas, porque elas se partem com a tela.
    readonly property bool descartando: movendo || instante.running
    readonly property alias gesto: entrada.gesto
    readonly property alias densidade: entrada.densidade

    // Vai no rodapé da janela: tira a altura do abismo de tudo o que é tela. A da janelinha não entra: a tela não se refaz.
    readonly property Item calco: Item { implicitHeight: partida.comFolha && !partida.coberta ? partida.noPonto(partida.calcoMovel) : partida.vao }
    property real calcoFirme: 0
    property real calcoMovel: calcoFirme
    Behavior on calcoMovel {
        enabled: partida.comFolha && partida.folhaFirme === 0
        NumberAnimation { id: animacaoDoCalco; duration: Tema.duracaoPosicao(240); easing.type: Easing.OutCubic }
    }

    // ---- A folha: o lugar da janelinha ----
    // Verdadeiro do começo da abertura até o vão parar sem ela.
    property bool comFolha: false
    property real folhaFirme: 0
    property real folhaMovel: folhaFirme
    readonly property real folhaAgora: Math.min(noPonto(folhaMovel), vao)
    Behavior on folhaMovel {
        NumberAnimation { id: animacaoDaFolha; duration: Tema.duracaoPosicao(240); easing.type: Easing.OutCubic }
    }
    property real altoFirme: 0
    property real dobraFirme: 0
    // O pai das janelinhas: do começo do vão para baixo, com a altura inteira que elas pedem. Assim a janelinha não se mexe
    // enquanto o vão se abre: aparece. Antes disso, está fora da janela.
    readonly property Item folha: Item {
        objectName: "folhaDoVao"
        parent: partida.raiz
        width: partida.larguraDaJanela
        height: partida.alturaDaFolha
        y: partida.comFolha && !partida.coberta ? partida.corteAgora : partida.alturaDaJanela
    }
    onMovendoChanged: if (!movendo && folhaFirme === 0) comFolha = false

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
    // O corte e o lugar (normal ou no pé) também esperam. Aberto, eles deslizam; fechado, ou quando é a própria janela que
    // muda de tamanho, vão direto.
    property real corteFirme: 0
    property real corteMovel: corteFirme
    property real alturaConhecida: 0
    Behavior on corteMovel {
        enabled: partida.aberto && partida.alturaConhecida === partida.alturaDaJanela
        NumberAnimation { id: andandoOCorte; duration: Tema.duracaoPosicao(240); easing.type: Easing.OutCubic }
    }
    property bool peFirme: false
    property real pe: peFirme ? 1 : 0
    Behavior on pe {
        enabled: partida.aberto
        NumberAnimation { id: indoAoPe; duration: Tema.duracaoPosicao(240); easing.type: Easing.OutCubic }
    }
    // Sempre depois do que mudou (Qt.callLater): altura, corte e lugar mudam juntos, e a tela anda uma vez só.
    function acertar() {
        const daJanela = alturaConhecida !== alturaDaJanela
        const podeAndar = !entrada.gesto && !esperar
        // Fechando, ele fecha onde está. O corte só muda de lugar sem animar quando quem mudou foi a janela.
        const total = Math.max(0, altura) + alturaDaFolha
        if (daJanela || (podeAndar && (total > 0 || !aberto)))
            corteFirme = corte
        alturaConhecida = alturaDaJanela
        if (!podeAndar)
            return
        if (total > 0 || !aberto)
            peFirme = noPe
        if (alturaDaFolha > 0) {
            // Aberta a janelinha, a tela fica do tamanho em que está, ainda que chegue ou saia uma pílula.
            calcoFirme = comFolha ? calcoMovel : vao
            altoFirme = alto
            // Na janela baixa demais para os dois, a linha tocada fica à vista, e o cabeçalho sobe com o resto.
            dobraFirme = Math.min(corte, alturaDaJanela - total) >= dobra + alto ? dobra : 0
            comFolha = true
            folhaFirme = alturaDaFolha
        } else if (comFolha) {
            folhaFirme = 0
            calcoFirme = Math.max(0, altura)
        }
        alvo = total
        if (!movendo && folhaFirme === 0)
            comFolha = false
    }
    onAlturaDaFolhaChanged: Qt.callLater(acertar)
    onAltoChanged: Qt.callLater(acertar)
    onDobraChanged: Qt.callLater(acertar)
    onAlturaChanged: Qt.callLater(acertar)
    onCorteChanged: Qt.callLater(acertar)
    onNoPeChanged: Qt.callLater(acertar)
    onEsperarChanged: Qt.callLater(acertar)
    onCorteAgoraChanged: if (aberto) instante.restart()
    onVaoChanged: {
        alturaDaTextura = vao > 0 ? Math.min(alturaDaJanela, Math.max(alturaDaTextura, noPonto(alvo), vao)) : 0
        instante.restart()
        acertarCamada()
    }
    onAlturaDaJanelaChanged: {
        acertarCamada()
        Qt.callLater(acertar)
    }
    Component.onCompleted: acertar()

    function noPonto(v) {
        return Math.round(v * densidade) / densidade
    }
    // Um pouco maior, se preciso, para a última coluna ou linha não ficar de fora.
    function cobre(v) {
        return Math.ceil(v * densidade - 0.001) / densidade
    }

    // De dentro para o que a pessoa vê (o contrário da EntradaPartida). `depois`: o ponto é o fim de um pedaço. `daTela`: é da
    // tela, e não da janelinha nem das pílulas; com a janelinha no vão, só ela anda. O que o cabeçalho cobre volta negativo.
    function visto(y, depois, daTela) {
        if (!aberto || (comFolha && !daTela))
            return y
        const antes = v => depois ? y <= v : y < v
        if (comFolha) {
            if (antes(corteAgora + sobe))
                return sobe === 0 || antes(dobraFirme) ? y : y - sobe >= dobraFirme ? y - sobe : -1
            return y - sobe + vao
        }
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
        noLugar: partida.comFolha
        corte: partida.comFolha ? abismo.y : partida.corteAgora
        vao: partida.comFolha ? abismo.height : partida.vao
        descartar: partida.descartando
        onGestoChanged: partida.acertar()
        onApertou: (x, y) => partida.apertou(x, y)
        onTeclou: partida.teclou()
        onRodaNoAbismo: (angulo, pontos) => partida.rodaNoAbismo(angulo.y, pontos.y)
    }
    signal rodaNoAbismo(real angulo, real pontos)
    // O último gesto da pessoa, antes de a tela o receber: onde ela apertou, por dentro, ou uma tecla.
    signal apertou(real x, real y)
    signal teclou()
    // A seta do vão que só tem pílulas. A da janelinha é da própria janelinha.
    signal voltar()

    // As janelinhas ficam na mesma altura da tela. O Qt põe a camada delas do tamanho da janela quando esta muda.
    // Com uma janelinha no vão, a camada é a janela inteira, e nada em volta responde; enquanto o vão se mexe, ela acaba onde
    // acaba o lugar da janelinha, que aparece junto com ele.
    readonly property Item camada: T.Overlay.overlay
    property bool camadaMudada: false
    readonly property real fimDaCamada: !comFolha ? alturaDaJanela - vao : movendo ? corteAgora + folhaAgora : alturaDaJanela
    onFimDaCamadaChanged: acertarCamada()
    function acertarCamada() {
        if (!camada || (!aberto && !comFolha && !camadaMudada))
            return
        // `comFolha` avisa antes de `fimDaCamada` mudar: até ela ter a altura da janela de novo, ainda há o que acertar.
        camadaMudada = aberto || comFolha || fimDaCamada !== alturaDaJanela
        if (camada.height !== fimDaCamada)
            camada.height = fimDaCamada
        camada.clip = comFolha && movendo
        camada.opacity = comFolha && semPlaca ? quaseOpaco : 1
    }
    // Por processador, o Qt não redesenha o que está atrás do que é opaco, e é de lá que a TelaRemontada tira a parte de baixo
    // da tela. Com isto nada no vão conta como opaco, e nenhuma cor muda (o Qt arredonda para inteiro).
    readonly property bool semPlaca: GraphicsInfo.api === GraphicsInfo.Software
    readonly property real quaseOpaco: 0.999
    onComFolhaChanged: acertarCamada()
    Connections {
        target: partida.camada
        function onHeightChanged() { partida.acertarCamada() }
    }

    // Atrás da janelinha: o preto do vão inteiro. Sem ela, faz parte do abismo, e as tiras o levam junto.
    Rectangle {
        objectName: "pretoDoVao"
        parent: partida.raiz
        z: 1000000.4
        width: partida.larguraDaJanela
        y: partida.corteAgora
        height: partida.vao
        visible: partida.comFolha && partida.aberto
        color: "black"
        opacity: partida.semPlaca ? partida.quaseOpaco : 1
    }
    // As pílulas (e, sem janelinha, o vão inteiro).
    Item {
        id: abismo
        objectName: "abismo"
        parent: partida.raiz
        z: 2000000 // acima das janelinhas (a camada delas fica em 1000001)
        width: partida.larguraDaJanela
        height: partida.vao - (partida.comFolha ? partida.folhaAgora : 0)
        y: partida.comFolha ? partida.corteAgora + partida.folhaAgora : partida.alturaDaJanela - partida.vao
        visible: partida.aberto
        opacity: partida.comFolha && partida.semPlaca ? partida.quaseOpaco : 1
        clip: true
        Rectangle {
            anchors.fill: parent
            color: "black"
            visible: !partida.comFolha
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
        de: partida.corteAgora + partida.sobe
        pedaco: partida.alturaDaJanela - de
    }
    // Entre o cabeçalho e o corte, quando a linha tocada precisa subir. A imagem é sempre a mesma; ela só anda.
    component ParteQueSobe: Tira {
        y: -partida.sobe
        de: partida.dobraFirme
        pedaco: Math.max(1, partida.corteAgora + partida.sobe - partida.dobraFirme)
    }
    Component {
        id: comPlaca
        Item {
            visible: partida.aberto
            clip: true
            Item {
                y: partida.corteAgora
                width: parent.width
                height: partida.vao
                clip: true
                visible: !partida.comFolha
                Tira {
                    sourceItem: partida.aberto && !partida.comFolha ? abismo : null
                    de: 0
                    pedaco: partida.alturaDaTextura
                }
            }
            ParteDeBaixo { sourceItem: partida.aberto ? partida.fundo : null }
            ParteDeBaixo { sourceItem: partida.aberto ? partida.superficie : null }
            ParteDeBaixo { sourceItem: partida.aberto && !partida.comFolha ? partida.camada : null }
            Item {
                y: partida.dobraFirme
                width: parent.width
                height: Math.max(0, partida.corteAgora - y)
                clip: true
                visible: partida.sobe > 0
                ParteQueSobe { sourceItem: partida.sobe > 0 ? partida.fundo : null }
                ParteQueSobe { sourceItem: partida.sobe > 0 ? partida.superficie : null }
            }
        }
    }
    Component {
        id: porProcessador
        Item {
            TelaRemontada {
                y: partida.comFolha ? Math.min(partida.dobraFirme, partida.corteAgora) : partida.corteAgora
                width: parent.width
                height: parent.height - y
                vao: partida.vao
                noLugar: partida.comFolha
                corte: partida.corteAgora - y
                sobe: partida.sobe
            }
        }
    }
    // As bordas, por cima das tiras: uma no corte e outra onde a tela continua.
    BordaDoAbismo {
        objectName: "bordaDeCima"
        parent: partida.raiz
        z: partida.comFolha ? 1000000.6 : 3000001
        visible: partida.comBorda && partida.aberto
        width: partida.larguraDaJanela
        y: partida.corteAgora
    }
    BordaDoAbismo {
        objectName: "bordaDeBaixo"
        parent: partida.raiz
        z: partida.comFolha ? 1000000.6 : 3000001
        visible: partida.comBorda && partida.aberto
        width: partida.larguraDaJanela
        y: partida.corteAgora + partida.vao
        paraBaixo: false
    }
    Loader {
        objectName: "frenteDoAbismo"
        parent: partida.raiz
        z: partida.comFolha ? 1000000.2 : 3000000 // com a janelinha, atrás do vão
        width: partida.larguraDaJanela
        height: partida.alturaDaJanela
        // Enquanto esta TelaPartida existir, criar as tiras só na primeira
        // abertura. Fechar solta as imagens e não deixa nada sobre a tela.
        property bool tirasCriadas: false
        onLoaded: tirasCriadas = sourceComponent === comPlaca
        active: partida.aberto || tirasCriadas
        // Só mostra: o toque chega às telas de verdade, que estão embaixo.
        enabled: false
        sourceComponent: partida.GraphicsInfo.api === GraphicsInfo.Software ? porProcessador : comPlaca
    }
}
