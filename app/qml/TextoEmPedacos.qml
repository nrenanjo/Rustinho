import QtQuick

// A linha de detalhes de uma linha de lista, em pedaços separados por um ponto: "vence 10/12/2026 · pago R$ 150,00 de
// R$ 1.250,00 · 13 dias de atraso". Quando falta largura, quebra a linha em vez de cortar, e só entre palavras: nunca no
// meio de uma data ou de um valor em dinheiro, nem entre o número e o que ele conta ("13 dias"). A palavra que anuncia a
// data ou o valor ("vence", "de") fica junto dele, a não ser que, juntos, não caibam numa linha: aí ela fica no fim de uma
// linha, e a data inteira começa a outra. O ponto fica no fim do pedaço de antes. O que passar das linhas que cabem termina
// em reticências. A largura vem de quem o contém (Layout.fillWidth ou width), e é nela que a linha quebra.
Text {
    id: texto
    textFormat: Text.PlainText
    // Os pedaços, na ordem; os vazios não entram.
    property var pedacos: []
    property string separador: "\u00a0\u00a0·  "

    // Troca por espaços que não quebram os que ficam entre o "R$" e o valor, antes de um número ou de um "R$", e entre um
    // número inteiro e a palavra seguinte. "10/12/2026 (13 dias" quebra antes do parêntese; "150,00 de", antes do "de".
    function inteiro(x) {
        return String(x).replace(/R\$ /g, "R$\u00a0").replace(/ (?=\d|R\$)/g, "\u00a0").replace(/(^|[\s(])(\d+) /g, "$1$2\u00a0")
    }
    // A palavra (o que fica entre dois espaços que quebram) mais larga que a linha seria partida ao meio pelo Qt: ela solta
    // a palavra de antes do número ou do valor, e o "R$" continua junto do valor.
    function caber(palavra, largura) {
        return largura <= 0 || medida.advanceWidth(palavra) <= largura ? palavra
               : palavra.replace(/(R\$)?\u00a0(?=\d|R\$)/g, (junto, real) => real ? junto : " ")
    }

    // Montado por função, e não por um vínculo com a largura: na linha que acabou de nascer, ainda sem a largura do layout, a do
    // texto é a dele mesmo, e o vínculo dependeria do que ele muda (o texto ficava com a conta da largura de antes). O texto
    // novo é conferido de novo com a largura que ficou, até três vezes.
    property bool trocando: false
    function montar() {
        for (let i = 0; i < 3 && !trocando; ++i) {
            const largura = width - leftPadding - rightPadding
            const novo = pedacos.filter(x => !!x).map(inteiro).join(separador).split(" ").map(p => caber(p, largura)).join(" ")
            if (novo === text)
                return
            trocando = true
            text = novo
            trocando = false
        }
    }
    onPedacosChanged: montar()
    onSeparadorChanged: montar()
    onWidthChanged: montar()
    onLeftPaddingChanged: montar()
    onRightPaddingChanged: montar()
    elide: Text.ElideRight
    wrapMode: Text.Wrap

    FontMetrics {
        id: medida
        font: texto.font
        onFontChanged: texto.montar() // medir de novo quando a letra muda
    }
}
