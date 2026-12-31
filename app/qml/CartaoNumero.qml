import QtQuick
import QtQuick.Layouts
import rustinho

// Cartão com um número grande (totais do topo das telas).
SuperficieCartao {
    id: cartao
    property string rotulo: ""
    property string valor: ""
    property string prefixo: "R$ "
    property color cor: Tema.cartao
    property color corValor: Tema.tinta
    property string nota: ""
    property color corNota: Tema.apagado
    // A nota vai embaixo do número (para notas compridas).
    property bool notaEmbaixo: false
    readonly property alias notaInferior: textoInferior
    // No celular (cartões estreitos), a nota sempre vai embaixo; no computador, quando não cabe ao lado do rótulo (o
    // cartão de altura dada não cresce, e nele ela continua ao lado).
    readonly property bool _embaixo: notaEmbaixo || Tema.estreito
        || (nota !== "" && alturaDada === 0 && larguraDoRotulo.advanceWidth + larguraDaNota.advanceWidth + Tema.e3 > width - Tema.e4 * 2)
    TextMetrics { id: larguraDoRotulo; font: rotuloDoCartao.font; text: cartao.rotulo }
    TextMetrics { id: larguraDaNota; font: textoInferior.font; text: cartao.nota }
    // Valor escondido enquanto o olho estiver fechado.
    property bool sensivel: false

    // Em destaque, o rótulo escolhe a tinta pela cor do degradê que se vê, e não pela do cartão comum.
    color: emDestaque ? Tema.destaqueInicio : cor
    radius: Tema.medida.raioNumero
    // VIS33-08 (7.2): cresce se o rótulo quebrar em duas linhas no celular.
    // I8 (VIS-C8-02, 15/11/2026): quem quer o cartão mais alto dá a altura mínima (e não fixa o `implicitHeight`):
    // fixar impedia o cartão de crescer, e a nota passava da borda de baixo quando o rótulo quebrava.
    // B-2 da revisão do VIS2: no computador, em qualquer largura de janela, quem dá a altura (o Resumo: 96 e 86) a tem
    // FIXA, como antes do I8 (o conteúdo pede 90, e a 2ª fila do Resumo crescia 4 px); no celular, ela é só o mínimo,
    // para o cartão crescer quando o rótulo quebra (o I8).
    property real alturaDada: 0
    // No Painel a comparação do mês e a meta podem precisar de mais de uma linha.
    property bool expandir: false
    property real alturaMinima: alturaDada > 0 ? alturaDada : (Tema.estreito && nota !== "" && !notaEmbaixo ? Tema.medida.campo * 2 : Tema.medida.numero)
    readonly property real alturaPropria: !expandir && !Tema.celular && alturaDada > 0 ? alturaDada : Math.max(alturaMinima, conteudoCartao.implicitHeight + Tema.e5)
    implicitHeight: alturaPropria
    Layout.fillWidth: true
    // Todos da mesma linha ficam da altura do mais alto deles (024): um com nota embaixo não deixa os outros menores.
    // Cresce até aí e não mais: a sobra da tela é da lista de baixo. Quem dá a altura continua com a dela.
    Layout.fillHeight: true
    Layout.maximumHeight: {
        if (!parent || (!expandir && !Tema.celular && alturaDada > 0))
            return alturaPropria
        let maior = alturaPropria
        for (const c of parent.children)
            if (c.visible && c.alturaPropria > maior)
                maior = c.alturaPropria
        return maior
    }

    ColumnLayout {
        id: conteudoCartao
        anchors.fill: parent
        anchors.leftMargin: Tema.estreito ? Tema.e3 : Tema.medida.entreCartoes
        anchors.rightMargin: Tema.estreito ? Tema.e3 : Tema.medida.entreNumeros
        anchors.topMargin: Tema.e5 / 2
        anchors.bottomMargin: Tema.e5 / 2
        spacing: 0
        RowLayout {
            spacing: Tema.e2
            Layout.fillWidth: true
            // VIS33-08 (7.2): o rótulo nunca alarga o cartão: ocupa o espaço que
            // sobra e, no celular, quebra em até duas linhas, com reticências.
            Rotulo {
                id: rotuloDoCartao
                text: cartao.rotulo
                wrapMode: cartao.expandir || Tema.estreito ? Text.Wrap : Text.NoWrap
                maximumLineCount: cartao.expandir ? 2147483647 : Tema.estreito ? 2 : 1
                Layout.fillWidth: true
                Layout.preferredWidth: 1
            }
            Text {
                visible: !cartao._embaixo
                text: cartao.nota
                textFormat: Text.PlainText
                color: cartao.corNota
                font.family: Tema.serifa
                font.italic: true
                font.pixelSize: Tema.letra.apoio.pixelSize
                elide: Text.ElideRight
                Layout.maximumWidth: cartao.width * 0.6
            }
        }
        Text {
            text: cartao.expandir && !cartao.valor ? "—" : cartao.prefixo + (cartao.sensivel ? Tema.valor(cartao.valor) : cartao.valor)
            textFormat: Text.PlainText
            color: cartao.corValor
            font.family: Tema.letra.numero.family
            font.weight: Tema.letra.numero.weight
            font.pixelSize: Tema.estreito ? Tema.raioCartao : Tema.letra.numero.pixelSize
            fontSizeMode: Text.HorizontalFit
            minimumPixelSize: Tema.letra.corpo.pixelSize
            Layout.fillWidth: true
        }
        Text {
            id: textoInferior
            visible: cartao._embaixo && cartao.nota !== ""
            text: cartao.nota
            textFormat: Text.PlainText
            color: cartao.corNota
            font: Tema.letra.apoio
            wrapMode: cartao.expandir ? Text.Wrap : Text.NoWrap
            elide: cartao.expandir ? Text.ElideNone : Text.ElideRight
            Layout.fillWidth: true
        }
    }
}
