import QtQuick
import QtQuick.Layouts
import rustinho

// Cartão com título; o que for colocado dentro dele fica empilhado (ColumnLayout).
SuperficieCartao {
    id: faixa
    property string titulo: ""
    property string subtitulo: ""
    property alias rotuloDoTitulo: rotuloTitulo
    property alias notaDoSubtitulo: notaSubtitulo
    property color corTitulo: Tema.tintaNo(faixa.color)
    property int preenchimento: Tema.estreito ? 16 : Tema.e6
    property alias espacamento: coluna.spacing
    property bool recortarConteudo: false
    default property alias conteudo: coluna.data
    property alias botaoDoTitulo: lugarDoBotao.data
    readonly property real _larguraDoTitulo: coluna.width - (lugarDoBotao.visible && topo.columns === 2 ? lugarDoBotao.implicitWidth + topo.columnSpacing : 0)

    // VIS-C8-01 (dev3.3): no estreito, o título e o subtítulo só dividem a
    // linha quando cabem inteiros nela; senão o subtítulo vai para baixo do
    // título, e cada um fica com a largura toda. Antes, os dois disputavam a
    // linha: o título em maiúsculas espaçadas ficava com meia largura, e uma
    // palavra mais larga que essa metade era desenhada por cima do subtítulo
    // ("DIFERENÇAS ENTRE CAIXAS" × "1 para ver" no celular). No computador,
    // igual a antes: uma linha, o subtítulo cortado com "…" se não couber.
    readonly property bool cabeNaLinha: !Tema.estreito || subtitulo === ""
                                        || medidaTitulo.advanceWidth + cabecalho.columnSpacing
                                           + medidaSubtitulo.advanceWidth + 2 <= _larguraDoTitulo

    implicitHeight: coluna.implicitHeight + preenchimento * 2
    implicitWidth: coluna.implicitWidth + preenchimento * 2

    // A largura natural (numa linha só) de cada texto, com a fonte dele.
    TextMetrics { id: medidaTitulo; font: rotuloTitulo.font; text: faixa.titulo }
    TextMetrics { id: medidaSubtitulo; font: notaSubtitulo.font; text: faixa.subtitulo }

    ColumnLayout {
        id: coluna
        clip: faixa.recortarConteudo
        height: faixa.recortarConteudo ? Math.min(implicitHeight, Math.max(0, faixa.height - y)) : implicitHeight
        x: faixa.preenchimento
        y: faixa.preenchimento
        width: faixa.width - faixa.preenchimento * 2
        spacing: 14

        GridLayout {
            id: topo
            // T042: por cima da barra de pesquisa logo abaixo: o halo dela passa atrás, não por cima.
            z: 1
            visible: faixa.titulo !== ""
            columns: lugarDoBotao.visible && medidaTitulo.advanceWidth + lugarDoBotao.implicitWidth + columnSpacing > coluna.width ? 1 : 2
            columnSpacing: 12
            rowSpacing: Tema.e2
            Layout.fillWidth: true
            GridLayout {
                id: cabecalho
                columns: faixa.cabeNaLinha ? 2 : 1
                columnSpacing: 12
                rowSpacing: 4
                Layout.fillWidth: true
                Rotulo {
                    id: rotuloTitulo
                    text: faixa.titulo
                    color: faixa.corTitulo
                    // O título do cartão (024, 01 §3), e não o rótulo pequeno em maiúsculas.
                    font.family: Tema.letra.tituloCartao.family
                    font.pixelSize: Tema.letra.tituloCartao.pixelSize
                    font.weight: Tema.letra.tituloCartao.weight
                    font.letterSpacing: Tema.letra.tituloCartao.letterSpacing
                    font.capitalization: Tema.letra.tituloCartao.capitalization
                    // H21 (7.2): no celular, o título comprido quebra a linha em
                    // vez de alargar a faixa além da tela (no computador, igual a
                    // antes). VIS-C8-01: quebra também dentro de uma palavra que,
                    // sozinha, não cabe na largura (Text.Wrap), em vez de passar
                    // dela por cima de outro texto.
                    wrapMode: Tema.estreito ? Text.Wrap : Text.NoWrap
                    // Na mesma linha, a largura natural; sozinho, a largura toda.
                    Layout.fillWidth: Tema.estreito && !faixa.cabeNaLinha
                    Layout.maximumWidth: faixa._larguraDoTitulo
                }
                Nota {
                    id: notaSubtitulo
                    visible: faixa.subtitulo !== ""
                    text: faixa.subtitulo
                    font.pixelSize: 14
                    wrapMode: Tema.estreito ? Text.WordWrap : Text.NoWrap
                    elide: Tema.estreito ? Text.ElideNone : Text.ElideRight
                    Layout.fillWidth: true
                }
            }
            // O botão do cartão divide a linha com o título: nenhuma linha é gasta só com um botão (dono, 30/12/2026).
            Row {
                id: lugarDoBotao
                visible: children.length > 0
                spacing: Tema.e2
                Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
            }
        }
    }
}
