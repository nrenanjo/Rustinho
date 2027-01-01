import QtQuick
import QtQuick.Controls.Basic
import QtQml.Models
import rustinho

Item {
    id: faixa
    property Item destino
    property int pendencias: 0
    property int resultados: -1
    property var totais: ({})
    property bool inativas: false
    property bool manual: false
    property bool minimo: false
    property bool sem: false
    property bool recente: true
    property bool az: false
    property string bloco: "dia"
    readonly property var padrao: ["inativas", "manual", "minimo", "sem"]
    property var ordemFiltros: padrao
    property bool emBlocos: false
    readonly property var ativos: ordemFiltros.filter(c => c !== "inativas" && faixa[c])
    readonly property var grupos: emBlocos && ativos.length >= 2 ? ativos : []
    readonly property string primeiraDisponivel: {
        const botoes = {inativas: mostrar, manual: preco, minimo: baixo, sem: zero}
        return ordemFiltros.find(c => botoes[c].enabled) || ""
    }
    readonly property bool reordenados: ordemFiltros.some((c, i) => c !== padrao[i])
    readonly property bool ligados: inativas || manual || minimo || sem
    function ordem() { return faixa.az ? (faixa.recente ? faixa.bloco : "az") : "recente" }
    signal mudou(bool recontar)
    signal assistente()

    function numero(n) { return Number(n || 0).toLocaleString(Qt.locale("pt_BR"), "f", 0) }
    function limpar() {
        const recontar = inativas
        inativas = manual = minimo = sem = false
        mudou(recontar)
    }
    function escolhas() {
        return {inativas, manual, minimo, sem, recente, az, bloco, ordemFiltros, emBlocos}
    }
    function aplicarOrdem(nova) {
        if (!Array.isArray(nova) || nova.length !== padrao.length || !padrao.every(c => nova.includes(c)))
            nova = padrao
        // Mover os botões existentes preserva os contadores e o alvo do teclado.
        for (let i = 0; i < nova.length; ++i) {
            if (modeloFiltros.get(i).chave !== nova[i]) {
                let de = i + 1
                while (modeloFiltros.get(de).chave !== nova[i])
                    ++de
                modeloFiltros.move(de, i)
            }
        }
        ordemFiltros = nova
    }
    function moverFiltro(de, para) {
        const nova = ordemFiltros.slice()
        nova.splice(para, 0, nova.splice(de, 1)[0])
        aplicarOrdem(nova)
        mudou(false)
    }
    function repor(e) {
        inativas = !!e.inativas
        manual = !!e.manual
        minimo = !!e.minimo
        sem = !!e.sem
        az = !!e.az
        recente = !az || e.recente !== false
        bloco = ["dia", "entrada", "ambos"].includes(e.bloco) ? e.bloco : "dia"
        aplicarOrdem(e.ordemFiltros)
        emBlocos = !!e.emBlocos
    }
    function aceita(p) {
        return (inativas || p.ativo !== false) && (!manual || p.precoManual)
            && (!(minimo || sem) || (!p.servico && (sem && p.estoqueValor <= 0 || minimo && p.estoqueValor > 0 && p.estoqueBaixo)))
    }
    // O Laya só acrescenta uma sugestão se soubermos qual é o primeiro grupo dela.
    function grupoDaSugestao(p) {
        if (!inativas && p.ativo !== true)
            return ""
        for (const grupo of grupos) {
            if (grupo === "manual") {
                if (p.precoManual === true)
                    return grupo
                if (p.precoManual !== false)
                    return ""
            } else if (p.servico !== true) {
                if (p.servico !== false || !Number.isFinite(p.estoqueValor))
                    return ""
                if (grupo === "sem" && p.estoqueValor <= 0)
                    return grupo
                if (grupo === "minimo" && p.estoqueValor > 0) {
                    if (p.estoqueBaixo === true)
                        return grupo
                    if (p.estoqueBaixo !== false)
                        return ""
                }
            }
        }
        return ""
    }

    // Cada grupo tem uma parada no Tab. Setas só mudam o foco, Espaço aplica.
    component Filtro: Botao {
        id: filtro
        property string chave: ""
        property bool ligado: false
        property int quantidade: -1
        pequeno: true
        tamanhoIcone: 22
        tipo: ligado ? "principal" : "secundario"
        enabled: quantidade !== 0 || ligado
        Accessible.role: Accessible.CheckBox
        Accessible.checkable: true
        Accessible.checked: ligado
        focusPolicy: (daOrdem ? filtro === ultima : faixa.primeiraDisponivel === chave) ? Qt.StrongFocus : Qt.ClickFocus
        property bool daOrdem: false
        KeyNavigation.tab: !daOrdem ? ultima : seletor.visible ? seletor : modo.visible ? modo
                                 : restaurar.visible ? restaurar : faixa.destino
        Accessible.description: !enabled ? motivoDesabilitado : daOrdem ? "" : "Alt e seta para mudar de lugar"
        MoverPilula {
            id: arrasto
            enabled: !filtro.daOrdem && filtro.enabled
            chave: filtro.chave
            ordem: faixa.ordemFiltros
            onMover: (de, para) => faixa.moverFiltro(de, para)
        }
        Keys.onPressed: e => {
            if (arrasto.tecla(e))
                return
            if (e.key === Qt.Key_Down && (modo.visible || restaurar.visible)) {
                (modo.visible ? modo : restaurar).forceActiveFocus(Qt.TabFocusReason)
                e.accepted = true
                return
            }
            if (![Qt.Key_Left, Qt.Key_Right, Qt.Key_Home, Qt.Key_End].includes(e.key))
                return
            const botoes = arrasto.botoes().filter(b => b.enabled)
            const i = botoes.indexOf(filtro)
            const alvo = e.key === Qt.Key_Home ? 0 : e.key === Qt.Key_End ? botoes.length - 1 : i + (e.key === Qt.Key_Left ? -1 : 1)
            if (botoes[alvo])
                botoes[alvo].forceActiveFocus(Qt.TabFocusReason)
            e.accepted = true
        }
    }

    // A seta e o círculo têm o mesmo tamanho nas quatro fontes do sistema.
    component Estoque: Filtro {
        id: estoque
        property bool circulo: false
        contentItem: Row {
            spacing: Tema.e2
            opacity: estoque.enabled ? 1 : Tema.opacidadeDesabilitado
            Canvas {
                objectName: "sinalFiltro"
                width: 18
                height: width
                anchors.verticalCenter: parent.verticalCenter
                property color tinta: estoque.corTexto
                onTintaChanged: requestPaint()
                onPaint: {
                    const c = getContext("2d")
                    c.reset()
                    c.strokeStyle = tinta
                    c.lineWidth = 1.6
                    c.lineCap = "round"
                    c.lineJoin = "round"
                    c.beginPath()
                    if (estoque.circulo) {
                        c.arc(9,9,7.5,0,Math.PI * 2)
                    } else {
                        c.moveTo(9,1.5); c.lineTo(9,16)
                        c.moveTo(3.5,10.5); c.lineTo(9,16); c.lineTo(14.5,10.5)
                    }
                    c.stroke()
                }
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: estoque.text.slice(2)
                font: estoque.font
                color: estoque.corTexto
            }
        }
    }

    readonly property real vao: Tema.e2
    readonly property real esquerda: pendencias > 0 ? xml.width : 0
    readonly property bool juntos: esquerda + filtros.soma + ordens.soma + 4 * vao <= width
    readonly property bool lado: esquerda + filtros.soma + 2 * vao <= width
    readonly property bool seloDesce: resultados >= 0 && esquerda + selo.width + 2 * vao >
                                       (lado ? filtros.x : width)
    readonly property real alturaEsquerda: Math.max(pendencias > 0 ? xml.height : 0, selo.visible && !seloDesce ? selo.height : 0)
    implicitHeight: Math.max(ordens.y + ordens.height, selo.visible ? selo.y + selo.height : 0,
                              opcoes.visible ? opcoes.y + opcoes.height : 0)

    Item {
        id: xml
        objectName: "faixaPendenciasXml"
        visible: faixa.pendencias > 0
        readonly property string frase: faixa.pendencias === 1 ? "1 item de XML espera virar peça."
            : faixa.pendencias + " itens de XML esperam virar peça."
        width: resolver.width
        height: resolver.height
        Botao {
            id: resolver
            objectName: "botaoPendenciasXml"
            pequeno: true
            tipo: "secundario"
            leftPadding: 40
            Rectangle {
                objectName: "informacaoXml"
                x: 14
                anchors.verticalCenter: parent.verticalCenter
                width: 18
                height: width
                radius: width / 2
                border.color: resolver.corTexto
                border.width: 2
                color: "transparent"
                Text {
                    anchors.centerIn: parent
                    text: "i"
                    font: resolver.font
                    color: resolver.corTexto
                    Accessible.ignored: true
                }
            }
            text: faixa.numero(faixa.pendencias) + (faixa.pendencias === 1 ? " pendência XML" : " pendências XML")
            Accessible.description: xml.frase + " Resolver com o assistente"
            ToolTip.visible: hovered
            ToolTip.text: Tema.dicaSegura(Accessible.description)
            onClicked: faixa.assistente()
        }
    }
    Chip {
        id: selo
        x: faixa.seloDesce || !faixa.esquerda ? 0 : faixa.esquerda + faixa.vao
        y: faixa.seloDesce ? faixa.alturaEsquerda + faixa.vao : (faixa.alturaEsquerda - height) / 2
        texto: faixa.resultados < 0 ? "" : faixa.numero(faixa.resultados) + (faixa.resultados === 1 ? " resultado" : " resultados")
    }
    Flow {
        id: filtros
        readonly property real soma: mostrar.width + preco.width + baixo.width + zero.width + 3 * spacing
        spacing: faixa.vao
        width: Math.min(soma, faixa.width)
        x: faixa.width - width - (faixa.juntos ? ordens.width + 2 * spacing : 0)
        y: faixa.lado ? 0 : faixa.alturaEsquerda + spacing + (faixa.seloDesce ? selo.height + spacing : 0)
        Repeater { model: modeloFiltros }
    }
    ObjectModel {
        id: modeloFiltros
        Filtro {
            id: mostrar
            chave: "inativas"
            text: "Mostrar inativas"
            ligado: faixa.inativas
            onClicked: { faixa.inativas = !ligado; faixa.mudou(true) }
        }
        Filtro {
            id: preco
            chave: "manual"
            icone: "lapis"
            quantidade: faixa.totais.precoManual ?? -1
            text: "Preço à mão" + (quantidade >= 0 ? " · " + faixa.numero(quantidade) : "")
            ligado: faixa.manual
            motivoDesabilitado: "Nenhuma peça com preço mudado à mão."
            onClicked: { faixa.manual = !ligado; faixa.mudou(false) }
        }
        Estoque {
            id: baixo
            chave: "minimo"
            quantidade: faixa.totais.noMinimo ?? -1
            text: "↓ No mínimo" + (quantidade >= 0 ? " · " + faixa.numero(quantidade) : "")
            ligado: faixa.minimo
            motivoDesabilitado: "Nenhuma peça no mínimo."
            onClicked: { faixa.minimo = !ligado; faixa.mudou(false) }
        }
        Estoque {
            id: zero
            chave: "sem"
            circulo: true
            quantidade: faixa.totais.semEstoque ?? -1
            text: "○ Sem estoque" + (quantidade >= 0 ? " · " + faixa.numero(quantidade) : "")
            ligado: faixa.sem
            motivoDesabilitado: "Nenhuma peça sem estoque."
            onClicked: { faixa.sem = !ligado; faixa.mudou(false) }
        }
    }
    Flow {
        id: ordens
        readonly property real soma: ultima.width + alfabetica.width + spacing
        spacing: faixa.vao
        width: Math.min(soma, faixa.width)
        x: faixa.width - width
        y: faixa.juntos ? 0 : filtros.y + filtros.height + spacing
        Filtro {
            id: ultima
            daOrdem: true
            icone: "relogio"
            text: "Modificado/incluso por último"
            ligado: faixa.recente
            onClicked: {
                faixa.recente = !ligado
                if (!faixa.recente)
                    faixa.az = true
                faixa.mudou(false)
            }
        }
        Filtro {
            id: alfabetica
            daOrdem: true
            text: "A-Z"
            ligado: faixa.az
            onClicked: {
                faixa.az = !ligado
                if (!faixa.az)
                    faixa.recente = true
                faixa.mudou(false)
            }
        }
    }
    Flow {
        id: opcoes
        visible: faixa.reordenados || faixa.ativos.length >= 2 || faixa.recente && faixa.az
        spacing: faixa.vao
        width: !visible ? 0 : Math.min(faixa.width, (restaurar.visible ? restaurar.width + spacing : 0)
            + (modo.visible ? modo.width + spacing : 0) + (seletor.visible ? seletor.width + spacing : 0) - spacing)
        x: faixa.width - width
        y: Math.max(ordens.y + ordens.height, selo.visible && faixa.seloDesce ? selo.y + selo.height : 0) + spacing
        Botao {
            id: restaurar
            visible: faixa.reordenados
            text: "Ordem padrão"
            pequeno: true
            tipo: "secundario"
            onClicked: {
                faixa.aplicarOrdem(faixa.padrao)
                mostrar.forceActiveFocus(Qt.TabFocusReason)
                faixa.mudou(false)
            }
        }
        Pilulas {
            id: modo
            objectName: "modoFiltrosPecas"
            visible: faixa.ativos.length >= 2
            width: Math.min(implicitWidth, faixa.width)
            nome: "Aplicar os filtros"
            onActiveFocusChanged: if (activeFocus) _focar()
            pequenas: true
            modelo: [{id: "combinar", nome: "Combinar"}, {id: "blocos", nome: "Em blocos"}]
            atual: faixa.emBlocos ? "blocos" : "combinar"
            onEscolhido: id => { faixa.emBlocos = id === "blocos"; faixa.mudou(false) }
        }
        Pilulas {
            id: seletor
            objectName: "agrupamentoPecas"
            visible: faixa.recente && faixa.az
            width: Math.min(implicitWidth, faixa.width)
            nome: "Agrupar peças"
            onActiveFocusChanged: if (activeFocus) _focar()
            pequenas: true
            modelo: [{id: "dia", nome: "Por dia"}, {id: "entrada", nome: "Por entrada"}, {id: "ambos", nome: "Os dois"}]
            atual: faixa.bloco
            onEscolhido: id => { faixa.bloco = id; faixa.mudou(false) }
        }
    }
}
