import QtQuick
import QtQuick.Layouts
import rustinho

// Num quadro curto a rolagem é a da página. Listas grandes mantêm só as linhas à vista.
ListaBase {
    id: lista
    property bool dinheiro: true
    property bool sensivel: false
    property bool numerar: false
    property bool pecas: false
    property bool pagamentos: false
    signal abrir(var registro)
    footer: null
    visible: count > 0
    Layout.fillWidth: true
    implicitHeight: Math.min(contentHeight, Tema.medida.linhaDupla * 8)
    interactive: contentHeight > height
    delegate: LinhaRanking {
        required property int index
        required property var modelData
        indice: index
        item: {
            if (!lista.pagamentos)
                return modelData
            const formas = { "Crédito": "Cartão de crédito", "Débito": "Cartão de débito" }
            return Object.assign({}, modelData, {nome: formas[modelData.nome] || modelData.nome})
        }
        // Um item avulso da venda tem nome, mas não tem ficha de peça.
        recebeTrave: !lista.soParaLer && (!lista.pecas || (!!item.produtoId && !item.produtoId.startsWith("avulso:")))
        dinheiro: lista.dinheiro
        sensivel: lista.sensivel
        posicao: lista.numerar ? index + 1 : 0
        onAbrir: lista.abrir(modelData)
    }
}
