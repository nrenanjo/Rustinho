import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Uma peça na lista de resultados (faixas alternadas, como no livro).
LinhaBase {
    id: linha
    property var item: ({})
    property int indice: 0
    property bool atual: false

    signal abrir()

    // Código do fornecedor como identificação principal da primeira coluna (dev.3.2):
    // quando não houver código de fornecedor associado, exibe um traço ("—"), nunca o código interno.
    readonly property string codigoFornecedorExibido: (linha.item && linha.item.codigoFornecedor) ? linha.item.codigoFornecedor : "—"

    // Texto do balão de identificação (Seção 5.2):
    // Quando a busca encontra a peça por código de fornecedor, formata:
    // "Fornecedor · CÓDIGO · NOME DO FORNECEDOR"
    // Mantém os demais rótulos inalterados ("Cód. barras", "Cód. original", "Cód. antigo", "Similar").
    readonly property string textoAchou: {
        if (!linha.item || !linha.item.achou)
            return ""
        if (linha.item.achou.indexOf("Fornecedor") === 0) {
            const cod = linha.item.codigoAchado || linha.item.codigoFornecedor || ""
            const forn = linha.item.fornecedorNome || ""
            if (cod !== "" && forn !== "")
                return "Fornecedor · " + cod + " · " + forn
            if (cod !== "")
                return "Fornecedor · " + cod
        }
        return linha.item.achou
    }

    // 024 T071: o nome da peça nunca é cortado. Ele tem o lugar primeiro, e os balões só ficam ao lado quando cabem. Com
    // pouca largura (a janelinha "Qual é a peça?"), a coluna dele não chega: ele fica por cima das outras, na linha toda.
    readonly property bool nomeEmCima: compacta || (width < Tema.medida.janelinhaMaxima + Tema.medida.linha + Tema.e1
        && (textoAchou !== "" || !!item.naoGtin || nomePeca.implicitWidth > apoio.width))
    readonly property bool compacta: Tema.estreito || width < Tema.medida.janelinha + Tema.medida.linha
    readonly property string nomeCompleto: (item.nome || "") + (item.ativo === false ? "  (inativa)" : "")
    readonly property string complemento: [linha.item.marca, linha.item.codigoOriginal, linha.item.aplicacoes,
                                              linha.item.entrada].filter(x => !!x).join("  ·  ")
    readonly property string estoqueExibido: item.servico ? "serviço" : (item.estoque || "0") + " " + (item.unidade || "")
    readonly property bool zerou: !item.servico && item.estoqueValor <= 0
    readonly property bool minimo: !item.servico && !!item.estoqueBaixo && !zerou
    readonly property string revenda: item.preco ? "R$ " + item.preco : "—"

    ordemDaLinha: indice
    MarcaLaya {
        linhaDaMarca: linha
        visible: !!linha.item.sugeridaPeloLaya
    }
    nomeDaLinha: [nomeCompleto, complemento, "código do fornecedor " + codigoFornecedorExibido,
        item.sugeridaPeloLaya && textoAchou !== "Sugestão do Laya" ? "Sugestão do Laya" : "",
        textoAchou, item.naoGtin ? "Cód.não-GTIN" : "", item.local, item.servico ? "serviço" : "estoque " + estoqueExibido,
        zerou ? "sem estoque" : minimo ? "no mínimo ou abaixo" : "", item.oferta ? "oferta" : "",
        "revenda " + revenda, item.precoManual ? "preço mudado à mão" : ""].filter(x => !!x).join(", ")
    onAbriuLinha: abrir()
    implicitHeight: Math.max(Tema.medida.linha, conteudo.implicitHeight + Tema.e2)

    // As duas listas e o cabeçalho compartilham a mesma régua.
    component Colunas: QtObject {
        readonly property real codigo: Tema.medida.seta * 2
        readonly property real local: Tema.medida.botao * 2
        readonly property real estoque: Tema.medida.linha + Tema.medida.seta
        readonly property real preco: Tema.medida.linhaDupla * 2
    }
    component CabecalhoPecas: CabecalhoLista {
        readonly property Colunas medidas: Colunas {}
        visible: !Tema.estreito && width >= Tema.medida.janelinha + Tema.medida.linha
        colunasDaLista: [
            {titulo: "Cód. forn.", largura: medidas.codigo}, {titulo: "Peça e marca"},
            {titulo: "Local", largura: medidas.local}, {titulo: "Estoque", largura: medidas.estoque, direita: true},
            {titulo: "Revenda", largura: medidas.preco, direita: true}
        ]
    }
    readonly property Colunas medidas: Colunas {}

    Item {
        id: conteudo
        Layout.fillWidth: true
        readonly property real vao: linha.compacta ? Tema.e2 : Tema.medida.vaoLinha
        readonly property real alturaApoio: linha.complemento ? apoio.implicitHeight : 0
        readonly property real inicio: linha.nomeEmCima ? nomeEBaloes.height : 0
        readonly property real segunda: Math.max(codigo.height, valor.height)
        readonly property real terceira: Math.max(local.height, saldo.height)
        readonly property real miolo: Math.max(segunda, terceira, conteudo.alturaApoio + (linha.nomeEmCima ? 0 : nomeEBaloes.height))
        implicitHeight: inicio + (linha.compacta ? conteudo.alturaApoio + segunda + terceira : miolo)
        function meio(h) { return inicio + Math.round((miolo - h) / 2) }

        Text {
            id: codigo
            width: linha.compacta ? Math.max(0, valor.x - conteudo.vao) : linha.medidas.codigo
            y: linha.compacta ? apoio.y + conteudo.alturaApoio : conteudo.meio(height)
            text: linha.compacta ? "Cód. forn.: " + linha.codigoFornecedorExibido : linha.codigoFornecedorExibido
            textFormat: Text.PlainText
            color: linha.corDoTexto
            font: linha.compacta ? Tema.letra.apoio : Tema.letra.corpo
            wrapMode: linha.compacta ? Text.Wrap : Text.NoWrap
            elide: linha.compacta ? Text.ElideNone : Text.ElideRight
            ToolTip.visible: truncated && sobreCodigo.hovered
            ToolTip.text: Tema.dicaSegura(text)
            HoverHandler { id: sobreCodigo }
        }

        Item {
            id: nomeEBaloes
            readonly property real vao: Tema.e2
            readonly property real baloes: (achou.visible ? achou.implicitWidth + vao : 0)
                                           + (naoGtin.visible ? naoGtin.implicitWidth + vao : 0)
            readonly property bool embaixo: baloes > 0 && nomePeca.implicitWidth + baloes > width
            readonly property bool umSobOutro: achou.visible && naoGtin.visible && baloes - vao > width
            readonly property real baloesX: embaixo ? 0 : nomePeca.width + vao
            readonly property real baloesY: embaixo ? nomePeca.height + Tema.e1 : Math.round((height - achou.height) / 2)
            x: linha.nomeEmCima ? 0 : apoio.x
            y: linha.nomeEmCima ? 0 : conteudo.meio(height + conteudo.alturaApoio)
            width: linha.nomeEmCima ? conteudo.width : apoio.width
            implicitHeight: embaixo ? nomePeca.implicitHeight + (umSobOutro ? 2 : 1) * (Tema.medida.selo + Tema.e1)
                                     : Math.max(nomePeca.implicitHeight, baloes ? Tema.medida.selo : 0)
            Text {
                id: nomePeca
                objectName: "nomePeca"
                y: parent.embaixo ? 0 : Math.round((parent.height - height) / 2)
                width: Math.min(implicitWidth, parent.width)
                text: linha.nomeCompleto
                textFormat: Text.PlainText
                color: linha.corDoNome
                font.family: Tema.letra.lista.family
                font.weight: Tema.letra.rotulo.weight
                font.pixelSize: Tema.letra.lista.pixelSize
                wrapMode: Text.Wrap
            }
            Balao {
                id: achou
                x: parent.baloesX
                y: parent.baloesY
                larguraMaxima: parent.width
                texto: linha.textoAchou
            }
            // T087: o código de barras guardado não é GTIN.
            Balao {
                id: naoGtin
                objectName: "naoGtinLinha"
                x: parent.baloesX + (achou.visible && !parent.umSobOutro ? achou.width + parent.vao : 0)
                y: parent.baloesY + (parent.umSobOutro ? achou.height + Tema.e1 : 0)
                texto: linha.item.naoGtin ? "Cód.não-GTIN" : ""
                verde: true
            }
        }
        Text {
            id: apoio
            x: linha.compacta ? 0 : codigo.width + conteudo.vao
            y: linha.compacta ? conteudo.inicio : linha.nomeEmCima ? conteudo.meio(height) : nomeEBaloes.y + nomeEBaloes.height
            width: linha.compacta ? conteudo.width : Math.max(0, local.x - conteudo.vao - x)
            text: linha.complemento
            visible: text !== ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: linha.corDoApoio
            font: Tema.letra.apoio
        }
        Text {
            id: local
            x: linha.compacta ? 0 : saldo.x - conteudo.vao - width
            y: linha.compacta ? codigo.y + conteudo.segunda : conteudo.meio(height)
            width: linha.compacta ? Math.max(0, saldo.x - conteudo.vao) : linha.medidas.local
            text: linha.item.local || ""
            textFormat: Text.PlainText
            color: linha.corDoTexto
            font: linha.compacta ? Tema.letra.apoio : Tema.letra.corpo
            wrapMode: Text.Wrap
        }
        Item {
            id: saldo
            x: linha.compacta ? conteudo.width - width : valor.x - conteudo.vao - width
            y: linha.compacta ? local.y : conteudo.meio(height)
            width: linha.compacta ? linha.medidas.preco : linha.medidas.estoque
            implicitHeight: Math.max(numero.height, sinal.height)
            Item {
                id: sinal
                visible: linha.zerou || linha.minimo
                x: numero.x - width - Tema.e1
                y: Math.round((numero.height - height) / 2)
                width: 20
                height: width
                Rectangle {
                    objectName: "circuloZerado"
                    visible: linha.zerou
                    anchors.fill: parent
                    radius: width / 2
                    border.color: Tema.acao
                    border.width: 2
                    color: "transparent"
                }
                Canvas {
                    objectName: "trianguloMinimo"
                    visible: linha.minimo
                    anchors.fill: parent
                    onPaint: {
                        const c = getContext("2d")
                        c.reset()
                        c.fillStyle = "#ff997f"
                        c.beginPath()
                        c.moveTo(0,3); c.lineTo(20,3); c.lineTo(10,18)
                        c.fill()
                    }
                }
            }
            Text {
                id: numero
                x: parent.width - width
                width: Math.min(implicitWidth, parent.width - (sinal.visible ? sinal.width + Tema.e1 : 0))
                text: linha.estoqueExibido
                textFormat: Text.PlainText
                color: linha.corDoTexto
                font: Tema.letra.lista
                horizontalAlignment: Text.AlignRight
                wrapMode: Text.Wrap
            }
        }

        Item {
            id: valor
            // O preço alto em oferta alarga a coluna; não passa por cima do estoque.
            width: Math.max(linha.medidas.preco, preco.width + (lapis.visible ? lapis.width + Tema.e1 : 0))
            x: conteudo.width - width
            y: linha.compacta ? codigo.y : conteudo.meio(height)
            implicitHeight: acima ? oferta.height + preco.height : Math.max(preco.height, oferta.visible ? oferta.height : 0)
            readonly property real antes: lapis.visible ? lapis.x : preco.x
            readonly property bool acima: oferta.visible && oferta.width + Tema.e1 > antes
            Chip {
                id: oferta
                texto: linha.item.oferta ? "oferta" : ""
                x: (valor.acima ? valor.width : valor.antes - Tema.e1) - width
            }
            Icone {
                id: lapis
                visible: !!linha.item.precoManual
                x: preco.x - width - Tema.e1
                y: preco.y + Math.round((preco.height - height) / 2)
                nome: "lapis"
                cor: Tema.acao
                tamanho: 28
                espessura: 1.5
            }
            Text {
                id: preco
                x: valor.width - width
                y: valor.acima ? oferta.height : Math.round((valor.height - height) / 2)
                text: linha.revenda
                textFormat: Text.PlainText
                color: linha.corDoTexto
                font.family: Tema.letra.lista.family
                font.weight: Tema.letra.rotulo.weight
                font.pixelSize: Tema.letra.lista.pixelSize
                horizontalAlignment: Text.AlignRight
            }
        }
    }
}
