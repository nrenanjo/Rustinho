import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Gráfico de barras em pílulas (uma cor só). Cada barra:
// { rotulo, dica, valor, parte (0 a 1), destaque, futuro }
// Passando o mouse aparece o valor (em R$, escondido pelo olho se `dinheiro`).
FocusScope {
    id: grafico
    property var barras: []
    property bool dinheiro: true
    property string unidade: ""
    property color cor: Tema.acao
    property color corDestaque: Tema.tinta
    property real alturaBarras: Tema.medida.linha * 3
    property bool mostrarValores: true
    // Mostra só 1 rótulo a cada N (para não embolar).
    property int rotuloCada: 1

    implicitHeight: alturaBarras + Tema.e6 * (mostrarValores ? 2 : 1)
    Layout.fillWidth: true

    readonly property real coluna: barras.length > 0 ? width / barras.length : width

    // I8 (VIS-C8-02, 15/11/2026): no celular, as colunas ficam estreitas (30 dias a 360 dp: uns 10 dp cada; 12 meses
    // no DRE: uns 23 dp) e os rótulos se sobrepunham ("10" × "11", "dez/25" × "jan/26"). O passo dos rótulos é o
    // `rotuloCada` ou o necessário para o maior rótulo caber com folga, o que for maior; o destacado (hoje, o mês
    // atual) sempre aparece, e os vizinhos que encostariam nele, não. Onde já cabe (no computador), nada muda.
    FontMetrics { id: medida; font: Tema.letra.selo }
    readonly property real larguraRotulo: {
        let m = 0
        for (let i = 0; i < barras.length; i++)
            m = Math.max(m, medida.advanceWidth(String(barras[i].rotulo)))
        return m
    }
    // Quantas colunas o maior rótulo ocupa (1 quando cabe na própria coluna).
    readonly property int ocupa: coluna > 0 ? Math.max(1, Math.ceil((larguraRotulo + Tema.e1) / coluna)) : 1
    readonly property int passo: Math.max(rotuloCada, ocupa)
    // B-5 da revisão do VIS2: com várias colunas destacadas (horas empatadas no pico), os vizinhos de CADA uma saem, e
    // duas destacadas que se cruzariam não aparecem juntas (fica a primeira). Onde o rótulo cabe na coluna (ocupa 1),
    // nada muda.
    readonly property var destaquesVisiveis: {
        const v = []
        for (let i = 0; i < barras.length; i++)
            if (barras[i].destaque && (v.length === 0 || i - v[v.length - 1] >= ocupa))
                v.push(i)
        return v
    }
    function mostraRotulo(i) {
        if (barras[i].destaque)
            return destaquesVisiveis.indexOf(i) >= 0
        for (let k = 0; k < destaquesVisiveis.length; k++)
            if (Math.abs(i - destaquesVisiveis[k]) < ocupa)
                return false
        return i % passo === 0
    }

    readonly property int maior: barras.findIndex(b => !b.futuro && b.parte === 1)
    readonly property int atual: barras.findIndex(b => !b.futuro && b.destaque)
    // Na DRE as barras sem registro vêm antes do primeiro mês da loja.
    // No gráfico diário, os dias futuros ficam no fim.
    readonly property int primeira: barras.findIndex(b => !b.futuro)
    readonly property int ultima: {
        for (let i = barras.length - 1; i >= 0; --i)
            if (!barras[i].futuro)
                return i
        return -1
    }
    function mover(i) {
        const alvo = colunas.itemAt(i)
        if (alvo && !alvo.modelData.futuro)
            alvo.forceActiveFocus(Qt.TabFocusReason)
    }
    function mostrarValor(i, largura) {
        if (largura + Tema.e1 <= coluna && barras.length <= 14)
            return true
        if (i !== maior && i !== atual)
            return false
        return i === atual || atual < 0 || Math.abs(atual - i) * coluna >= largura + Tema.e3
    }

    Row {
        anchors.fill: parent
        Repeater {
            id: colunas
            model: grafico.barras
            delegate: Item {
                id: col
                required property var modelData
                required property int index
                objectName: "barra" + index
                width: grafico.coluna
                height: grafico.height
                activeFocusOnTab: index === grafico.primeira
                Accessible.role: Accessible.StaticText
                Accessible.focusable: !modelData.futuro
                Accessible.ignored: modelData.futuro
                Accessible.name: modelData.futuro ? "" : ToolTip.text
                Keys.onRightPressed: grafico.mover(index + 1)
                Keys.onLeftPressed: grafico.mover(index - 1)
                Keys.onPressed: e => {
                    if (e.key === Qt.Key_Home || e.key === Qt.Key_End) {
                        e.accepted = true
                        grafico.mover(e.key === Qt.Key_Home ? grafico.primeira : grafico.ultima)
                    }
                }

                Rectangle {
                    id: trilho
                    y: grafico.mostrarValores ? Tema.e6 : 0
                    width: Math.min(grafico.coluna * 0.78, Tema.medida.linha)
                    height: grafico.alturaBarras
                    anchors.horizontalCenter: parent.horizontalCenter
                    radius: Math.min(width / 2, Tema.e2)
                    // 016: contraste do trilho vazio e da barra contra o cartão.
                    color: col.modelData.futuro ? Tema.sombra(0)
                         : col.activeFocus || sobre.hovered ? Tema.destaqueFim
                         : (Tema.escuro ? Tema.vela(0.12) : Tema.sombra(0.12))
                    Behavior on color { ColorAnimation { duration: Tema.duracaoEsmaecer(100) } }
                    Rectangle {
                        id: barra
                        visible: !col.modelData.futuro && col.modelData.parte > 0
                            && (!grafico.dinheiro || !Tema.ocultarGrupo(Tema.grupoDeValores))
                        width: parent.width
                        height: parent.height * col.modelData.parte
                        anchors.bottom: parent.bottom
                        radius: parent.radius
                        color: col.modelData.destaque ? grafico.corDestaque : grafico.cor
                        opacity: col.modelData.destaque || col.activeFocus || sobre.hovered ? 1 : 0.9
                        Behavior on height { NumberAnimation { duration: Tema.duracaoPosicao(260); easing.type: Easing.OutCubic } }
                    }
                }
                Text {
                    x: Math.max(-col.x, Math.min(grafico.width - width - col.x, (col.width - width) / 2))
                    y: trilho.y + barra.y - height - Tema.e1
                    visible: grafico.mostrarValores && barra.visible && grafico.mostrarValor(col.index, implicitWidth)
                    text: grafico.dinheiro && Tema.ocultarGrupo(Tema.grupoDeValores) ? "••" : col.modelData.curto || ""
                    textFormat: Text.PlainText
                    color: Tema.tinta
                    font: Tema.letra.selo
                    Accessible.ignored: true
                }
                Text {
                    anchors.top: trilho.bottom
                    anchors.topMargin: Tema.e1
                    x: Math.max(-col.x, Math.min(grafico.width - width - col.x, (col.width - width) / 2))
                    visible: !col.modelData.futuro && grafico.mostraRotulo(col.index)
                    text: col.modelData.rotulo
                    textFormat: Text.PlainText
                    color: col.modelData.destaque ? Tema.tinta : Tema.tintaSuave
                    font: Tema.letra.selo
                    Accessible.ignored: true
                }
                HoverHandler { id: sobre }
                ToolTip.visible: (activeFocus || sobre.hovered) && !modelData.futuro
                ToolTip.delay: 150
                ToolTip.text: (grafico.dinheiro ? "R$ " + Tema.valor(col.modelData.valor) : col.modelData.valor + grafico.unidade)
                              + "\n" + Tema.sigiloTexto(col.modelData.dica)
            }
        }
    }
}
