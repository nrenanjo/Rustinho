import QtQuick
import rustinho

Column {
    id: lista
    property var avisos: []
    property Item retorno
    property Item focoAtual
    property rect areaVisivel
    property real deslocamento
    property alias repetidor: rep
    signal pedido(string chave, string acao)
    spacing: 8
    readonly property var aberto: avisos.find(a=>a.categoria!=="critica" && !a.minimizado)
    Repeater {
        id: rep
        model: lista.avisos
        delegate: CartaoAviso019 {
            required property var modelData
            width: lista.width
            dados: modelData
            recolhido: !grave && modelData.id!==lista.aberto?.id
            retorno: lista.retorno
            focoAtual: lista.focoAtual
            areaVisivel: lista.areaVisivel
            deslocamento: lista.deslocamento+lista.x+lista.y
            onPedido: (id,acao)=>lista.pedido(id,acao)
        }
    }
}
