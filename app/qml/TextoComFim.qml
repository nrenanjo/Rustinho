import QtQuick

// Um texto que termina num dado que não pode sumir: "Dívida do caderninho antigo da oficina…  ·  2/14". Quando falta largura,
// ele ocupa até as linhas que tem (maximumLineCount) e, se ainda não couber, quem encurta é o começo: o fim aparece sempre,
// inteiro. É um texto só, para quem lê a tela e para o leitor de tela. A largura vem de quem o contém.
Text {
    id: texto
    textFormat: Text.PlainText
    property string comeco: ""
    property string fim: ""
    // O ponto fica junto da palavra de antes: nenhuma linha começa com ele.
    property string separador: "\u00a0\u00a0·  "
    wrapMode: Text.NoWrap

    // Cabe nas linhas? Quem responde é o próprio Qt: escrito no rascunho, com a mesma letra e a mesma largura, em quantas linhas
    // ficou? Assim vale para qualquer texto, também com palavras maiores que a linha.
    function _cabe(t, largura) {
        if (wrapMode === Text.NoWrap)
            return medida.advanceWidth(t) <= largura
        rascunho.width = largura
        rascunho.text = t
        rascunho.forceLayout()
        return _conta.linhas <= maximumLineCount
    }
    // Um objeto, e não uma propriedade: escrever nele não refaz o texto que está sendo montado.
    readonly property var _conta: ({ linhas: 1 })
    property bool _pronto: false
    function _montar(largura) {
        const resto = fim === "" ? "" : separador + fim
        if (!_pronto || largura <= 0 || _cabe(comeco + resto, largura))
            return comeco + resto
        let de = 0, ate = comeco.length
        while (de < ate) {
            const meio = Math.ceil((de + ate) / 2)
            if (_cabe(_cortado(meio) + resto, largura))
                de = meio
            else
                ate = meio - 1
        }
        return de === 0 && fim !== "" ? fim : _cortado(de) + resto
    }
    // Sem espaço nem meia letra (as que valem por duas) antes das reticências.
    function _cortado(n) { return comeco.slice(0, n).replace(/[\s·,;-]*[\ud800-\udbff]?$/, "") + "…" }

    text: {
        void medida.font // medir de novo quando a letra muda
        void rascunho.font
        void rascunho.wrapMode
        return _montar(width - leftPadding - rightPadding)
    }
    elide: Text.ElideRight

    FontMetrics {
        id: medida
        font: texto.font
    }
    Text {
        id: rascunho
        visible: false
        textFormat: Text.PlainText
        font: texto.font
        wrapMode: texto.wrapMode
        onLineLaidOut: linha => texto._conta.linhas = linha.number + 1
        Component.onCompleted: texto._pronto = true
    }
}
