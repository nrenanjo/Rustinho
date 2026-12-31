import QtQuick
import QtQuick.Layouts
import rustinho

// Compras (023): as notas que ficaram de fora por serem de outro CNPJ. O clique na nota a mostra (ConflitoCnpj); descartar só
// a tira daqui. Fechar não muda nada: elas continuam esperando uma decisão.
ConteudoDoAviso {
    id: deOutroCnpj
    property var notas: []
    signal ver(var nota)
    signal descartar(var nota)

    titulo: "Notas de outro CNPJ"
    onNotasChanged: if (notas.length === 0) terminou()
    lista: quadro

    // T054: a lista não volta para o começo depois de descartar uma nota. A linha de nome comprido só sabe a altura que tem no
    // quadro seguinte: até lá, quem segura o lugar é a primeira linha que estava à vista.
    property var _ondeParou: null
    function noMesmoLugar(mudar) {
        const lista = quadro.listaDoQuadro
        const primeira = lista.indexAt(1, lista.contentY + 1), linha = lista.itemAtIndex(primeira)
        const lugar = linha ? { primeira: primeira, passou: lista.contentY - linha.y, fim: lista.atYEnd && !lista.atYBeginning } : null
        lista.refazerNoLugar(mudar)
        _ondeParou = lista.count > 0 ? lugar : null
        _voltarAoLugar()
        solta.restart()
    }
    function _voltarAoLugar() {
        if (!_ondeParou)
            return
        const lista = quadro.listaDoQuadro
        if (_ondeParou.fim) {
            lista.positionViewAtEnd()
            return
        }
        lista.positionViewAtIndex(Math.min(_ondeParou.primeira, lista.count - 1), ListView.Beginning)
        lista.contentY += _ondeParou.passou
        lista.returnToBounds()
    }
    Connections {
        target: quadro.listaDoQuadro
        property real alturaAnterior: 0
        // O aviso de descarte pode encolher a lista depois da troca do modelo. No fim, a última nota deve continuar à vista.
        function onHeightChanged() {
            const lista = quadro.listaDoQuadro
            const fim = lista.originY + lista.contentHeight
            if (lista.height < alturaAnterior && lista.contentY + alturaAnterior >= fim && lista.contentHeight > alturaAnterior)
                lista.positionViewAtEnd()
            alturaAnterior = lista.height
        }
        function onContentHeightChanged() { deOutroCnpj._voltarAoLugar() }
    }
    Timer {
        id: solta
        interval: 80
        onTriggered: deOutroCnpj._ondeParou = null
    }

    Nota {
        text: "Estas notas ficaram de fora e nada foi gravado. Clique em uma para ver. Descartar só tira da lista."
        font: Tema.letra.corpo
        Layout.fillWidth: true
    }
    ListaDoConteudo {
        id: quadro
        // Os testes leem onde a lista fica (T054-R6 da revisão).
        listaDoQuadro.objectName: "listaNaoImportadas"
        listaDoQuadro.Accessible.name: "Notas de outro CNPJ"
        modeloDoQuadro: deOutroCnpj.notas
        linhaDoQuadro: LinhaBase {
            id: nota
            required property int index
            required property var modelData
            // D-IMG-1: a mesma nota em dois arquivos aparece uma vez, com os dois nomes.
            readonly property string arquivos: modelData.arquivos && modelData.arquivos.length > 0
                                               ? modelData.arquivos.join(" · ") : modelData.arquivo || ""
            objectName: "notaDeOutroCnpj" + index
            ordemDaLinha: index
            nomeDaLinha: titulo.text + ", " + arquivos
            duasLinhas: true
            onAbriuLinha: deOutroCnpj.ver(modelData)
            ColumnLayout {
                spacing: Tema.e1
                Layout.fillWidth: true
                Text {
                    id: titulo
                    text: (nota.modelData.emitenteNome || "Fornecedor") + " — nota " + (nota.modelData.numero || "—")
                    textFormat: Text.PlainText
                    font: nota.letraDoNome
                    color: nota.corDoNome
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
                Text {
                    text: nota.arquivos
                    textFormat: Text.PlainText
                    font: Tema.letra.apoio
                    color: nota.corDoApoio
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
            }
            botoesDaLinha: Botao {
                text: "Descartar"
                tipo: "perigoSuave"
                pequeno: true
                onClicked: deOutroCnpj.descartar(nota.modelData)
            }
        }
    }
}
