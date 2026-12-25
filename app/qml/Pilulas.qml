import QtQuick
import QtQuick.Layouts
import rustinho

// Escolha entre poucas opções, em pílulas: as abas da tela (40) e, com `pequenas`, as subabas (32) (024, 01 §7.1).
// modelo: [{ id: "abertas", nome: "Em aberto" }, ...]
// Quando não cabem numa linha, as pílulas passam para a de baixo.
// Pelo teclado, o grupo é uma parada só do Tab, na escolhida: as setas, Início e Fim só andam com o anel; quem escolhe é
// o Espaço ou o Enter. Tocar ou teclar na que já está escolhida não muda nada: o que a pessoa digitou depois dela fica.
FocusScope {
    id: pilulas
    // T042: por cima do que vem depois (em várias telas, a barra de pesquisa ao lado ou logo abaixo): o halo
    // da barra passa atrás das pílulas, não por cima.
    z: 1
    property var modelo: []
    property string atual: ""
    property bool pequenas: false
    // O que o grupo escolhe ("Período"), para o leitor de tela. Cada pílula já diz o próprio nome.
    property string nome: ""
    // Só nos prazos: o campo da tela que recebe o número digitado com o anel numa pílula. Nos outros grupos, que não dizem
    // nenhum, o número não vai para lugar nenhum: o anel fica onde está, e nenhum campo muda.
    property Item numeroPara: null
    signal escolhido(string id)
    readonly property color superficie: palette.window
    // A escolhida ou, sem nenhuma, a primeira.
    readonly property int _escolhida: Math.max(0, modelo.findIndex(m => m.id === atual))
    // Onde a pessoa está com as setas (-1: em nenhuma). Fora do grupo, não vale.
    property int _anel: -1
    // A única que recebe o Tab: onde a pessoa está ou, de fora do grupo, a escolhida.
    readonly property int parada: activeFocus && _anel >= 0 && _anel < modelo.length ? _anel : _escolhida

    // Dentro de um Layout, ocupa a largura toda (para poder quebrar a linha).
    Layout.fillWidth: true
    // Largura de tudo numa linha só (fora de um Layout).
    implicitWidth: _soma
    implicitHeight: fluxo.implicitHeight
    readonly property real _soma: {
        let t = 0
        for (let i = 0; i < repetidor.count; i++) {
            const c = repetidor.itemAt(i)
            if (c)
                t += c.width + (i > 0 ? fluxo.spacing : 0)
        }
        return Math.max(0, t - folga)
    }
    Accessible.role: Accessible.PageTabList
    Accessible.name: nome

    // O foco acompanha a parada, e não some quando a lista muda ("Vendas (3)" vira "Vendas (4)").
    function _focar() {
        const p = repetidor.itemAt(parada)
        if (activeFocus && p && !p.activeFocus)
            p.forceActiveFocus(Qt.TabFocusReason)
    }
    on_EscolhidaChanged: {
        _anel = -1
        Qt.callLater(_focar)
    }
    function _escolher(id) {
        if (id !== atual)
            escolhido(id)
    }

    function _andar(i, tecla) {
        const fim = modelo.length - 1
        const novo = tecla === Qt.Key_Home ? 0 : tecla === Qt.Key_End ? fim
                   : Math.max(0, Math.min(fim, i + (tecla === Qt.Key_Left ? -1 : 1)))
        _anel = novo
        _focar()
    }

    // O vão entre as subabas é da área de clicar de cada uma, que já é mais alta que o desenho: assim as linhas não se afastam.
    readonly property real folga: pequenas ? 8 : 0

    Flow {
        id: fluxo
        width: pilulas.width + pilulas.folga
        spacing: pilulas.pequenas ? 0 : 8
        opacity: pilulas.enabled ? 1 : Tema.opacidadeDesabilitado

        Repeater {
            id: repetidor
            model: pilulas.modelo
            onItemAdded: (i) => { if (i === pilulas.parada && pilulas.activeFocus) Qt.callLater(pilulas._focar) }
            // Cada pílula numa célula que é a área de clicar: pelo menos 40 e, no celular, 48 × 48 dp (A15). A pílula fica
            // no meio dela.
            delegate: Item {
                id: celula
                required property var modelData
                required property int index
                readonly property bool ativa: pilulas.atual === modelData.id
                readonly property real alturaDesenho: pilulas.pequenas ? Tema.medida.subaba : Tema.medida.aba
                readonly property real larguraDesenho: rotulo.implicitWidth + (pilulas.pequenas ? 26 : 36)
                height: Math.max(alturaDesenho, Tema.medida.alvo, Tema.toqueMinimo)
                width: Math.max(larguraDesenho, Tema.toqueMinimo) + pilulas.folga
                // O Qt não tira a parada de quem está com o foco: por isso ela só muda quando o foco já saiu.
                activeFocusOnTab: index === pilulas.parada || activeFocus
                onActiveFocusChanged: if (activeFocus) pilulas._anel = index
                Accessible.role: Accessible.PageTab
                Accessible.name: modelData.nome
                Accessible.selectable: true
                Accessible.selected: ativa
                Accessible.focusable: true
                Accessible.onPressAction: pilulas._escolher(modelData.id)
                Keys.onPressed: e => {
                    if (e.modifiers & ~Qt.KeypadModifier)
                        return
                    if ([Qt.Key_Left, Qt.Key_Right, Qt.Key_Home, Qt.Key_End].includes(e.key)) {
                        e.accepted = true
                        pilulas._andar(index, e.key)
                    } else if ([Qt.Key_Space, Qt.Key_Return, Qt.Key_Enter].includes(e.key)) {
                        e.accepted = true
                        if (!e.isAutoRepeat)
                            pilulas._escolher(modelData.id)
                    } else if (/^[0-9]$/.test(e.text)) {
                        e.accepted = !!pilulas.numeroPara && pilulas.numeroPara.receberNumero(e.text)
                    }
                }
                Rectangle {
                    id: pilula
                    objectName: "pilulaDaAba"
                    anchors.verticalCenter: parent.verticalCenter
                    x: (celula.width - pilulas.folga - width) / 2
                    width: celula.larguraDesenho
                    height: celula.alturaDesenho
                    radius: height / 2
                    border.width: 0
                    readonly property bool cheia: celula.ativa && !pilulas.pequenas
                    color: cheia ? Qt.tint(Tema.acaoInicio, Qt.alpha(Tema.acaoFim, 0.5)) : celula.ativa ? Tema.circulo
                         : sobre.hovered ? Tema.secundarioSobre : Tema.secundario
                    Behavior on color { ColorAnimation { duration: 120 } }
                    Sombra { jeito: Tema.sombraLeve }
                    // Um píxel para dentro: sem placa de vídeo, a curva do degradê sai serrilhada, e a do fundo, lisa.
                    Rectangle {
                        visible: pilula.cheia && pilulas.enabled
                        anchors.fill: parent
                        anchors.margins: 1
                        radius: height / 2
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop { position: 0; color: Tema.acaoInicio }
                            GradientStop { position: 1; color: Tema.acaoFim }
                        }
                    }
                    Rectangle {
                        objectName: "anelDaAba"
                        anchors.fill: parent
                        anchors.margins: -3
                        radius: height / 2
                        color: "transparent"
                        visible: celula.activeFocus
                        border.width: 2
                        border.color: Tema.paletas.contraste(Tema.foco, pilulas.superficie) >= 3 ? Tema.foco : Tema.tintaNo(pilulas.superficie)
                    }
                    Text {
                        id: rotulo
                        anchors.centerIn: parent
                        text: celula.modelData.nome
                        textFormat: Text.PlainText
                        color: pilula.cheia ? Tema.sobreAcao : celula.ativa ? Tema.acao : sobre.hovered ? Tema.tinta : Tema.tintaSuave
                        font.family: Tema.texto
                        font.weight: Font.DemiBold
                        font.pixelSize: pilulas.pequenas ? 14 : 16
                    }
                }
                HoverHandler { id: sobre; cursorShape: Qt.PointingHandCursor }
                PressaoLinha { id: pressaoLinha1 }
                TapHandler {
                    onTapped: p => { if (pressaoLinha1.clique(p)) pilulas._escolher(celula.modelData.id) }
                }
            }
        }
    }
}
