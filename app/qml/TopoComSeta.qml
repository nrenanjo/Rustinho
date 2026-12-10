import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// 016, item 5 (pedido do dono, DONO-4; R5.1 a R5.5): o topo comum das telas e das janelinhas com a seta de voltar.
// O título começa à DIREITA da seta, na mesma faixa: o centro da primeira linha do título fica no centro da seta.
// A seta continua no mesmo lugar e sem texto (D50: a decisão do dono é sobre o desenho da seta). No celular não há
// seta (o "voltar" do aparelho faz o mesmo) e o título começa à esquerda e no alto, como antes.
//
// Usado pelo Cabecalho (as telas), pelo Painel (as janelinhas, com titulo e subtitulo), pela TelaVender, pela
// TelaJuntar e pela espera do aperto (Main.qml). Colunas: a seta, o título (com o subtítulo e o complemento
// embaixo) e os botões (016 T080: o olho, só com o ícone, é um deles; não há mais canto). Os botões ficam à
// direita, na faixa do título; na janela fina, ou quando
// o título e os botões não cabem lado a lado, os botões descem para baixo do título (só depois disso o título
// quebra linha). O título nunca é cortado com "…": quebra linha.
GridLayout {
    id: topo

    property string titulo: ""
    property string subtitulo: ""
    // A tela ou a janelinha diz se tem a seta; no celular ela nunca aparece (pedido do dono, 18/11/2026).
    property bool comSeta: true
    readonly property bool mostraSeta: comSeta && !Tema.celular
    property real tamanhoTitulo: Tema.baixo ? 30 : Tema.estreito ? 34 : 44
    property real tamanhoSubtitulo: Tema.estreito ? 15 : 16
    // Quanto a seta desce do alto do topo (nas telas, a descida de sempre da seta; nas janelinhas, 0).
    property real descidaSeta: seta.descida
    // Os botões da tela (a propriedade padrão) e o que vai embaixo do título (ex.: o vale-troca da venda).
    default property alias acoes: linhaAcoes.data
    property alias complemento: complementoDoTitulo.data
    signal voltar()

    columns: 3
    rowSpacing: 10
    // O espaço entre as colunas vai como margem, só quando a coluna tem algo (D-T061-visivel): o columnSpacing do
    // GridLayout ficaria também ao lado das colunas vazias.
    columnSpacing: 0
    property real espaco: 14

    // A altura da primeira linha do título e o centro da faixa (o da seta, quando ela está lá).
    readonly property real _linha: tituloDoTopo.text === "" ? 0
                                   : tituloDoTopo.contentHeight / Math.max(1, tituloDoTopo.lineCount)
    readonly property real _centroDaSeta: mostraSeta ? descidaSeta + seta.height / 2 : _linha / 2
    // Se a linha do título for mais alta que a faixa da seta, tudo desce um pouco (a seta junto, para o título não
    // subir para fora do topo).
    readonly property real _ajuste: Math.max(0, _linha / 2 - _centroDaSeta)
    readonly property real _centro: _centroDaSeta + _ajuste

    function _larguraVisivel(item, espaco) {
        let t = 0
        let n = 0
        for (let i = 0; i < item.children.length; i++)
            if (item.children[i].visible) {
                t += item.children[i].width
                n++
            }
        return t + Math.max(0, n - 1) * espaco
    }
    // Os contêineres (complemento e botões) ficam SEMPRE visíveis, com largura 0 quando vazios. Achado 1 da revisão
    // de 09/12: ligar o visible do contêiner ao visible dos filhos o escondia para sempre (o filho de um pai
    // invisível também lê invisível), e os botões do topo sumiam.
    readonly property bool _temComplemento: _larguraVisivel(complementoDoTitulo, 0) > 0
    readonly property bool _temAcoes: linhaAcoes.implicitLargura > 0
    // R5.3/R5.4: os botões descem na janela fina ou quando o título (numa linha) e eles não cabem lado a lado.
    readonly property bool acoesEmbaixo: _temAcoes && (Tema.fino
        || (mostraSeta ? seta.width + espaco : 0) + medidaDoTitulo.advanceWidth + espaco
           + linhaAcoes.implicitLargura > topo.width)

    TextMetrics {
        id: medidaDoTitulo
        font: tituloDoTopo.font
        text: topo.titulo
    }

    Seta {
        id: seta
        visible: topo.mostraSeta
        Layout.row: 0
        Layout.column: 0
        Layout.alignment: Qt.AlignTop | Qt.AlignLeft
        Layout.topMargin: topo.descidaSeta + topo._ajuste
        Layout.minimumWidth: implicitWidth
        Layout.maximumWidth: implicitWidth
        onClicked: topo.voltar()
    }

    ColumnLayout {
        id: blocoDoTitulo
        spacing: 0
        visible: topo.titulo !== "" || topo.subtitulo !== "" || complementoDoTitulo.children.length > 0
        Layout.row: 0
        Layout.column: 1
        Layout.fillWidth: true
        Layout.preferredWidth: 0
        Layout.minimumWidth: 0
        Layout.alignment: Qt.AlignTop
        Layout.leftMargin: topo.mostraSeta ? topo.espaco : 0
        Layout.topMargin: Math.max(0, topo._centro - topo._linha / 2)
        Titulo {
            id: tituloDoTopo
            // 016 T060: os testes acham o título do topo por este nome (linha TITULO: do despejo).
            objectName: "tituloDoTopo"
            text: topo.titulo
            visible: text !== ""
            font.pixelSize: topo.tamanhoTitulo
            // R5.3: nunca "…"; o título quebra linha ao lado da seta (até no meio da palavra, se ela não couber).
            elide: Text.ElideNone
            wrapMode: Text.WrapAtWordBoundaryOrAnywhere
            Layout.fillWidth: true
        }
        Nota {
            text: topo.subtitulo
            visible: text !== ""
            font.pixelSize: topo.tamanhoSubtitulo
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }
        Flow {
            id: complementoDoTitulo
            spacing: 8
            Layout.fillWidth: true
            Layout.topMargin: topo._temComplemento ? 4 : 0
        }
    }

    Flow {
        id: linhaAcoes
        // 016 T-63: os testes acham os botões do topo por este nome (linha GEO: do despejo).
        objectName: "acoesDoTopo"
        spacing: 10
        // Embaixo, na própria coluna do título (alinhados com o começo dele, à direita da seta). 016 T077 (achado da
        // bateria dev1d, janela de 480×340): atravessando as colunas com fillWidth, eles faziam crescer a coluna
        // vazia entre o título e o olho, o título ficava espremido em ~115 px e o topo tomava quase a janela toda.
        Layout.row: topo.acoesEmbaixo ? 1 : 0
        Layout.column: topo.acoesEmbaixo ? 1 : 2
        Layout.columnSpan: 1
        Layout.leftMargin: topo.acoesEmbaixo ? (topo.mostraSeta ? topo.espaco : 0) : (topo._temAcoes ? topo.espaco : 0)
        Layout.alignment: topo.acoesEmbaixo ? Qt.AlignTop | Qt.AlignLeft : Qt.AlignTop | Qt.AlignRight
        Layout.topMargin: topo.acoesEmbaixo ? 0 : Math.max(0, topo._centro - height / 2)
        Layout.fillWidth: topo.acoesEmbaixo
        Layout.preferredWidth: topo.acoesEmbaixo ? 0 : implicitLargura
        Layout.minimumWidth: topo.acoesEmbaixo ? 0 : implicitLargura
        // Flow não calcula a própria largura: soma a dos botões.
        readonly property real implicitLargura: topo._larguraVisivel(linhaAcoes, spacing)
    }
}
