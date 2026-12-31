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
// embaixo), o estado do trabalho ("Rascunho retomado"; "Guardado às" e "Não salvo" só onde não há o abismo) e os botões
// (016 T080: o olho, só com o ícone, é um deles; não há mais canto). O estado e os botões ficam à direita, na faixa do título; na janela fina, ou quando tudo não
// cabe lado a lado, os botões descem para baixo do título (só depois disso o título quebra linha). O estado nunca desce:
// fica à vista, no alto, à direita (024, T069). O título nunca é cortado com "…": quebra linha.
GridLayout {
    id: topo

    property string sobretitulo: ""
    property string nomeDoSobretitulo: "sobretituloDoTopo"
    readonly property real _alturaSobre: topo.sobretitulo !== "" ? sobre.height + 2 : 0
    property string titulo: ""
    property string subtitulo: ""
    // A tela ou a janelinha diz se tem a seta; no celular ela nunca aparece (pedido do dono, 18/11/2026).
    property bool comSeta: true
    readonly property bool mostraSeta: comSeta && !Tema.celular
    property real tamanhoTitulo: Tema.baixo ? 30 : Tema.estreito ? 34 : 44
    property real tamanhoSubtitulo: Tema.letra.subtitulo.pixelSize
    // 48 nas telas; quem monta janelinha pede a de 40 (Tema.medida.setaJanelinha).
    property alias tamanhoSeta: seta.tamanho
    // Quanto a seta desce do alto do topo (nas telas, a descida de sempre da seta; nas janelinhas, 0).
    property real descidaSeta: seta.descida
    // O que a tela põe à direita (a propriedade padrão) e o que vai embaixo do título (ex.: o vale-troca da venda). O
    // texto que declara `readonly property bool estadoDoTopo: true` é o estado do trabalho e vai para o lugar dele; o
    // resto são os botões.
    default property alias acoes: chegada.data
    property alias complemento: complementoDoTitulo.data
    signal voltar()

    columns: 4
    // Na janela baixa, um degrau menor (01 §4): a lista embaixo precisa de cada linha.
    rowSpacing: Tema.baixo ? Tema.e1 : 10
    // O espaço entre as colunas vai como margem, só quando a coluna tem algo (D-T061-visivel): o columnSpacing do
    // GridLayout ficaria também ao lado das colunas vazias.
    columnSpacing: 0
    property real espaco: Tema.fino ? 10 : 14

    // A altura da primeira linha do título e o centro da faixa (o da seta, quando ela está lá).
    readonly property real _linha: tituloDoTopo.text === "" ? 0
                                   : tituloDoTopo.contentHeight / Math.max(1, tituloDoTopo.lineCount)
    readonly property real _centroDaSeta: mostraSeta ? descidaSeta + seta.height / 2 : _linha / 2
    // Se a linha do título for mais alta que a faixa da seta, tudo desce um pouco (a seta junto, para o título não
    // subir para fora do topo).
    readonly property real _ajuste: Math.max(0, _linha / 2 + _alturaSobre - _centroDaSeta)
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
    readonly property bool _temEstado: estadoDoTrabalho.implicitWidth > 0
    // R5.3/R5.4: os botões descem na janela fina ou quando o título (numa linha), o estado e eles não cabem lado a lado.
    readonly property bool acoesEmbaixo: _temAcoes && (Tema.fino
        || (mostraSeta ? seta.width + espaco : 0) + medidaDoTitulo.advanceWidth + espaco
           + (_temEstado ? estadoDoTrabalho.implicitWidth + espaco : 0) + linhaAcoes.implicitLargura > topo.width)
    // Numa linha só; na janela fina, um embaixo do outro, no que o título deixa livre ou, com um título comprido, em até 30%
    // da largura, sem partir ao meio a primeira palavra dele.
    readonly property real _livreNaLinha: topo.width - (mostraSeta ? seta.width + espaco : 0) - espaco - 2
    readonly property real _larguraDoEstado: !Tema.fino ? topo.width
        : Math.max(90, Math.min(_livreNaLinha - Math.ceil(primeiraPalavra.advanceWidth),
                                Math.max(topo.width * 0.3, _livreNaLinha - Math.ceil(medidaDoTitulo.advanceWidth))))
    // Na janela fina, o estado divide a largura só com as linhas do título que estão ao lado dele: as outras, e o que vem
    // embaixo, passam por baixo dele e vão até a borda.
    readonly property real _sobDoEstado: Tema.fino && _temEstado ? estadoDoTrabalho.width + espaco : 0
    // Do centro da faixa até onde o estado acaba, com esta altura de linha do título (a conta do `_centro`, sem depender
    // do título já arrumado: é ele que está sendo arrumado).
    function _peDoEstado(linha) {
        const centro = Math.max(mostraSeta ? descidaSeta + seta.height / 2 : 0, linha / 2 + _alturaSobre)
        return estadoDoTrabalho.implicitHeight - Math.min(centro, estadoDoTrabalho.implicitHeight / 2)
    }
    // Ao lado do estado, as linhas do título são mais curtas. O sinal só fica ligado enquanto o estado está ali: com ele
    // ligado, o Qt mede a linha sem arredondar, e o topo de todas as telas ficaria 1 px mais alto.
    function _encurtarLinha(linha) {
        if (linha.y < linha.height / 2 + _peDoEstado(linha.height))
            linha.width = Math.max(1, tituloDoTopo.width - _sobDoEstado)
    }
    on_SobDoEstadoChanged: {
        tituloDoTopo.lineLaidOut.disconnect(_encurtarLinha)
        if (_sobDoEstado > 0)
            tituloDoTopo.lineLaidOut.connect(_encurtarLinha)
        tituloDoTopo.forceLayout()
    }
    readonly property real _descidaSobOEstado: _sobDoEstado === 0 ? 0
        : Math.max(0, Math.max(0, _centro - estadoDoTrabalho.implicitHeight / 2) + estadoDoTrabalho.implicitHeight
                      - Math.max(0, _centro - _linha / 2) - tituloDoTopo.contentHeight)

    function _distribuir() {
        for (const c of Array.from(chegada.children)) {
            if (c.estadoDoTopo !== true) {
                linhaAcoes.children.push(c)
                continue
            }
            estadoDoTrabalho.children.push(c)
            c.wrapMode = Text.WordWrap
            c.horizontalAlignment = Text.AlignRight
            c.Layout.alignment = Qt.AlignVCenter | Qt.AlignRight
            c.Layout.rightMargin = 0
            c.Layout.maximumWidth = Qt.binding(() => topo._larguraDoEstado)
        }
    }
    Component.onCompleted: _distribuir()
    // Por onde entra o que a tela põe no topo, antes de ir para o lugar. Não entram pela linha dos botões: no Qt 6.12, um
    // rótulo que saía dela ainda escondido não era mais desenhado quando aparecia.
    Item { id: chegada; visible: false }

    // Na janela fina, as ações embaixo ficam ao lado da seta, na coluna do título, quando cabem ali numa linha; se não,
    // começam na borda, por baixo dela.
    readonly property bool _acoesAoLadoDaSeta: acoesEmbaixo && Tema.fino && mostraSeta
        && linhaAcoes.implicitLargura <= topo.width - seta.width - espaco

    TextMetrics {
        id: medidaDoTitulo
        font: maiorPalavra.font
        text: topo.titulo
    }
    // Na janela fina, o título diminui um pouco se assim cabe numa linha, ou para não partir uma palavra ao meio.
    readonly property int _tamanhoDoTitulo: {
        if (!Tema.fino)
            return tamanhoTitulo
        const aoLado = _livreNaLinha + espaco - _sobDoEstado
        const cabe = (largura, lugar) => Math.floor(tamanhoTitulo * Math.min(1, lugar / Math.max(1, Math.ceil(largura))))
        const inteiro = cabe(medidaDoTitulo.advanceWidth, aoLado)
        // Com o estado da altura de uma linha do título, só a primeira palavra precisa caber ao lado dele.
        const embaixo = estadoDoTrabalho.implicitHeight <= tamanhoTitulo ? _livreNaLinha + espaco : aoLado
        return inteiro >= tamanhoTitulo * 0.88 ? inteiro
             : Math.max(24, Math.min(cabe(primeiraPalavra.advanceWidth, aoLado), cabe(maiorPalavra.advanceWidth, embaixo)))
    }
    TextMetrics {
        id: maiorPalavra
        font.family: tituloDoTopo.font.family
        font.weight: tituloDoTopo.font.weight
        font.pixelSize: topo.tamanhoTitulo
        text: topo.titulo.split(" ").reduce((a, b) => b.length > a.length ? b : a, "")
    }
    TextMetrics {
        id: primeiraPalavra
        font: maiorPalavra.font
        text: topo.titulo.split(" ")[0]
    }

    Seta {
        id: seta
        visible: topo.mostraSeta
        Layout.row: 0
        Layout.rowSpan: topo._acoesAoLadoDaSeta ? 2 : 1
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
        visible: topo.titulo !== "" || topo.sobretitulo !== "" || topo.subtitulo !== "" || complementoDoTitulo.children.length > 0
        Layout.row: 0
        Layout.column: 1
        Layout.fillWidth: true
        Layout.preferredWidth: 0
        Layout.minimumWidth: 0
        Layout.alignment: Qt.AlignTop
        Layout.leftMargin: topo.mostraSeta ? topo.espaco : 0
        Layout.topMargin: Math.max(0, topo._centro - topo._linha / 2 - topo._alturaSobre)
        Rotulo {
            id: sobre
            objectName: topo.nomeDoSobretitulo
            visible: topo.sobretitulo !== ""
            text: topo.sobretitulo
            color: Tema.azulEscuroNo(palette.window)
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            Layout.bottomMargin: 2
            wrapMode: Text.WrapAtWordBoundaryOrAnywhere
            elide: Text.ElideNone
        }
        Titulo {
            id: tituloDoTopo
            // 016 T060: os testes acham o título do topo por este nome (linha TITULO: do despejo).
            objectName: "tituloDoTopo"
            text: topo.titulo
            visible: text !== ""
            font.pixelSize: topo._tamanhoDoTitulo
            // R5.3: nunca "…"; o título quebra linha ao lado da seta (até no meio da palavra, se ela não couber).
            elide: Text.ElideNone
            wrapMode: Text.WrapAtWordBoundaryOrAnywhere
            Layout.fillWidth: true
            Layout.rightMargin: -topo._sobDoEstado
        }
        Nota {
            text: topo.subtitulo
            visible: text !== ""
            font.pixelSize: topo.tamanhoSubtitulo
            lineHeight: 1
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
            Layout.topMargin: topo._descidaSobOEstado
            Layout.rightMargin: -topo._sobDoEstado
        }
        Flow {
            id: complementoDoTitulo
            spacing: 8
            Layout.fillWidth: true
            Layout.topMargin: topo._temComplemento ? 4 + (topo.subtitulo === "" ? topo._descidaSobOEstado : 0) : 0
            Layout.rightMargin: -topo._sobDoEstado
        }
    }

    GridLayout {
        id: estadoDoTrabalho
        objectName: "estadoDoTrabalho"
        onImplicitHeightChanged: tituloDoTopo.forceLayout()
        columns: Tema.fino ? 1 : Math.max(1, children.length)
        columnSpacing: 14
        rowSpacing: 2
        Layout.row: 0
        Layout.column: 2
        Layout.alignment: Qt.AlignTop | Qt.AlignRight
        Layout.leftMargin: topo._temEstado ? topo.espaco : 0
        Layout.topMargin: Math.max(0, topo._centro - implicitHeight / 2)
        Layout.minimumWidth: implicitWidth
        // Vazia, a coluna dele não toma nada do título.
        Layout.maximumWidth: implicitWidth
    }

    Flow {
        id: linhaAcoes
        // 016 T-63: os testes acham os botões do topo por este nome (linha GEO: do despejo).
        objectName: "acoesDoTopo"
        spacing: 10
        // Embaixo, na própria coluna do título (alinhados com o começo dele, à direita da seta); na janela fina, quando não
        // cabem ali, desde a borda: mais botões na mesma linha e mais tela para a lista (024, T069). 016 T077 (achado da
        // bateria dev1d, janela de 480×340): atravessando as colunas com fillWidth, eles faziam crescer a coluna
        // vazia entre o título e o olho, o título ficava espremido em ~115 px e o topo tomava quase a janela toda.
        Layout.row: topo.acoesEmbaixo ? 1 : 0
        Layout.column: topo.acoesEmbaixo ? 1 : 3
        Layout.leftMargin: !topo.acoesEmbaixo ? (topo._temAcoes ? topo.espaco : 0) : !topo.mostraSeta ? 0 : Tema.fino && !topo._acoesAoLadoDaSeta ? -seta.width : topo.espaco
        Layout.rightMargin: topo.acoesEmbaixo && topo._temEstado ? -estadoDoTrabalho.width - topo.espaco : 0
        Layout.alignment: topo.acoesEmbaixo ? Qt.AlignTop | Qt.AlignLeft : Qt.AlignTop | Qt.AlignRight
        Layout.topMargin: topo.acoesEmbaixo ? 0 : Math.max(0, topo._centro - height / 2)
        Layout.fillWidth: topo.acoesEmbaixo
        Layout.preferredWidth: topo.acoesEmbaixo ? 0 : implicitLargura
        Layout.minimumWidth: topo.acoesEmbaixo ? 0 : implicitLargura
        // Flow não calcula a própria largura: soma a dos botões.
        readonly property real implicitLargura: topo._larguraVisivel(linhaAcoes, spacing)
    }
}
