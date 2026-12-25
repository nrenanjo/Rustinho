import QtQuick
import rustinho

Rectangle {
    id: c
    property var dados: null
    property Item retorno
    property Item focoAtual
    property rect areaVisivel: Qt.rect(0,0,Tema.largura,Tema.altura)
    property real deslocamento: 0
    property bool recolhido: false
    property bool continuar: false
    property bool rodape: false
    signal pedido(string chave, string acao)
    property alias principal: principal
    property alias secundario: outro
    property alias corpo: corpo
    property alias rotulo: texto
    property alias simbolo: simbolo
    property alias cabecalho: titulo
    property alias nota: nota
    property var atual: null
    readonly property var a: atual || ({})
    readonly property bool grave: a.categoria==="critica"
    readonly property bool leve: a.categoria==="informativa"
    readonly property bool lua: !continuar && (leve || rodape)
    readonly property bool fixo: grave || !!a.persistente || continuar || rodape
    readonly property bool estreito: !rodape && width<560
    readonly property real margem: rodape ? 6 : continuar ? 20 : 12
    readonly property color tinta: lua || continuar ? Tema.tinta : grave ? Tema.vermelho : Tema.dourado
    function liberar() {
        for (const b of [corpo,outro,principal]) b.soltar()
    }
    onDadosChanged: {
        liberar()
        atual=dados
        leitura.contentY=0
    }
    onRecolhidoChanged: liberar()
    Component.onDestruction: liberar()
    visible: atual!==null
    implicitHeight: !atual ? 0 : (estreito && botoes.width>0 ? botoes.y+botoes.height : linha.y+linha.height)+margem
    radius: lua && !estreito ? height/2 : continuar ? 22 : 15
    color: lua || continuar ? Tema.pergaminho : Tema.escuro ?
           Qt.tint(Tema.pergaminho,Qt.alpha(tinta,0.12)) : grave ? "#ffe9ed" : "#fff1db"
    border.width: 0
    Accessible.role: grave ? Accessible.AlertMessage : Accessible.StaticText
    Accessible.name: texto.text
    ProtecaoAviso {}
    Canvas {
        objectName: "sombraSuave"
        anchors.fill: c
        anchors.margins: -10
        visible: !c.rodape
        z: -1
        enabled: false
        readonly property real raio: c.radius
        readonly property color tom: Tema.escuro ? "#66000000" : "#24281136"
        onRaioChanged: requestPaint()
        onTomChanged: requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            const ctx = getContext("2d")
            ctx.reset()
            if (width <= 20 || height <= 20) return
            ctx.beginPath()
            ctx.roundedRect(10, 10, width - 20, height - 20, raio, raio)
            ctx.shadowBlur = 7
            ctx.shadowOffsetY = 2
            ctx.shadowColor = tom
            ctx.fill()
            ctx.shadowColor = "transparent"
            ctx.globalCompositeOperation = "destination-out"
            ctx.beginPath()
            ctx.roundedRect(9.5, 9.5, width - 19, height - 19, raio + 0.5, raio + 0.5)
            ctx.fill()
        }
    }

    component Acao: Item {
        id: b
        property string comando
        property string nome
        property bool cheio: false
        property bool fundo: true
        property bool mouse: false
        property bool armado: false
        property bool espaco: false
        property int repetidas: 0
        property alias legenda: label
        readonly property bool dentro: {
            const r=c.areaVisivel
            const p=b.mapToItem(null,0,0)
            return isFinite(b.x+b.y+c.x+c.y+c.deslocamento+linha.y+botoes.x+botoes.y)
                && width>0 && height>0 && c.width>0 && c.height>0
                && Math.max(0,r.x,p.x)<Math.min(Tema.largura,r.x+r.width,p.x+width)
                && Math.max(0,r.y,p.y)<Math.min(Tema.altura,r.y+r.height,p.y+height)
        }
        enabled: visible && dentro && comando!==""
        readonly property bool pode: enabled && visible && dentro && comando!==""
        activeFocusOnTab: pode
        Accessible.role: Accessible.Button
        Accessible.name: nome
        Accessible.description: texto.text+" "+nota.text
        Accessible.focusable: pode
        Accessible.onPressAction: agir()
        Accessible.onToggleAction: agir()
        function noRecorte(x,y) {
            const p=mapToItem(null,x,y), r=c.areaVisivel
            return p.x>=Math.max(0,r.x) && p.y>=Math.max(0,r.y)
                && p.x<Math.min(Tema.largura,r.x+r.width) && p.y<Math.min(Tema.altura,r.y+r.height)
        }
        function agir() { if (pode) c.pedido(c.a.id,comando) }
        function cancelar() { armado=false; espaco=false }
        function soltar() {
            cancelar()
            if ((activeFocus || focus) && c.retorno) c.retorno.forceActiveFocus()
            focus=false
        }
        onPodeChanged: if (!pode) soltar()
        onFocusChanged: if (focus && !pode) {
            soltar()
            const volta=c.retorno
            Qt.callLater(function(){
                const alvo=c.focoAtual
                if (volta && volta.enabled && volta.visible && !alvo?.activeFocusOnTab)
                    volta.forceActiveFocus()
            })
        }
        onActiveFocusChanged: if (!activeFocus) cancelar()
        Keys.onPressed: e => {
            if (![Qt.Key_Return,Qt.Key_Enter,Qt.Key_Space].includes(e.key)) return
            e.accepted=true
            if (e.isAutoRepeat) { ++repetidas; return }
            if (mouse || !pode) return
            if (e.key===Qt.Key_Space) espaco=true
            else agir()
        }
        Keys.onReleased: e => {
            if (e.key!==Qt.Key_Space) return
            e.accepted=true
            if (e.isAutoRepeat) { ++repetidas; return }
            if (espaco) { espaco=false; agir() }
        }
        MouseArea {
            anchors.fill: b
            cursorShape: Qt.PointingHandCursor
            property real inicio
            onPressed: e => {
                inicio=e.x
                b.mouse=true
                b.espaco=false
                b.armado=b.pode
                if (b.armado) b.forceActiveFocus(Qt.MouseFocusReason)
            }
            onCanceled: { b.mouse=false; b.cancelar() }
            onReleased: e => {
                const ok=b.armado
                b.mouse=b.armado=false
                if (!ok) return
                if (b===corpo && !c.fixo && Math.abs(e.x-inicio)>0.18*width) {
                    if (e.x<inicio && c.leve) c.pedido(c.a.id,"ocultar")
                    else if (!c.recolhido) b.agir()
                }
                else if (b.contains(Qt.point(e.x,e.y)) && b.noRecorte(e.x,e.y)) b.agir()
            }
        }
        implicitWidth: Math.min(c.estreito ? c.width-2*c.margem : c.width*0.37,label.implicitWidth+32)
        implicitHeight: Math.max(40,label.implicitHeight+12)
        Rectangle {
            anchors.fill: b
            id: face
            visible: b.fundo
            radius: height/2
            border.width: b.cheio || (c.lua && !c.rodape) ? 0 : 1
            border.color: Qt.alpha(Tema.principal,0.32)
            color: b.cheio ? Tema.principal : c.lua && !c.rodape ? Tema.azul : Tema.papel
            Text {
                id: label
                anchors.centerIn: face
                width: Math.max(0,b.width-22)
                text: b.fundo ? b.nome : ""
                textFormat: Text.PlainText
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                color: b.cheio ? Tema.sobrePrincipal : Tema.principal
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: 15
            }
        }
        Rectangle {
            anchors.fill: b
            anchors.margins: -3
            color: "transparent"
            radius: b.fundo ? height/2 : 9
            border.color: Tema.foco
            border.width: 2
            visible: b.activeFocus
        }
    }
    Text {
        id: titulo
        x: c.margem; y: c.margem
        width: c.width-2*x
        visible: c.continuar
        text: "Continuar de onde parou?"
        font.family: Tema.texto
        font.weight: Font.DemiBold
        font.pixelSize: 21
        color: Tema.tinta
        wrapMode: Text.Wrap
    }
    Item {
        id: linha
        x: c.margem; y: x+(titulo.visible ? titulo.height+12 : 0)
        width: c.width-2*x-(c.estreito || !botoes.width ? 0 : botoes.width+14)
        height: Math.max(c.continuar ? 48 : 40,leitura.height,c.estreito ? 0 : botoes.height)
        Rectangle {
            id: disco
            anchors.verticalCenter: linha.verticalCenter
            width: c.continuar ? 46 : 28; height: width; radius: width/2
            color: c.continuar ? Tema.azul : "transparent"
            Icone {
                id: simbolo
                anchors.centerIn: disco
                nome: c.continuar ? "carrinho" : c.lua ? "lua" : "info"
                cor: c.lua || c.continuar ? Tema.principal : c.tinta
                tamanho: 23
            }
        }
        Flickable {
            ArrastoLista {}
            id: leitura
            x: disco.width+10
            width: Math.max(1,linha.width-x)
            anchors.verticalCenter: linha.verticalCenter
            height: c.rodape ? Math.min(52,contentHeight) : contentHeight
            contentWidth: width
            contentHeight: texto.height+(nota.text ? nota.height : 0)
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Text {
                id: texto
                width: leitura.width
                text: c.a.titulo || ""
                textFormat: Text.PlainText
                font.family: c.lua ? Tema.serifa : Tema.texto
                font.pixelSize: c.continuar ? 18 : 16
                font.italic: c.lua
                font.weight: c.continuar ? Font.DemiBold : Font.Normal
                color: c.tinta
                wrapMode: Text.Wrap
                maximumLineCount: c.recolhido ? 1 : 10000
                elide: Text.ElideRight
            }
            Text {
                id: nota
                y: texto.height
                width: leitura.width
                text: c.recolhido ? "" : c.a.resumo || ""
                textFormat: Text.PlainText
                font.family: Tema.texto
                font.pixelSize: 14
                color: Tema.tintaSuave
                wrapMode: Text.Wrap
            }
        }
        Acao {
            id: corpo
            anchors.fill: linha
            fundo: false
            visible: !c.fixo || c.recolhido
            comando: c.recolhido ? "expandir" : "minimizar"
            nome: (c.recolhido ? "Expandir " : "Recolher ")+texto.text
            Keys.onDeletePressed: e => { if (!e.isAutoRepeat && pode && c.leve && !c.fixo) c.pedido(c.a.id,"ocultar") }
        }
    }
    Item {
        id: botoes
        readonly property bool pilha: outro.visible && principal.visible && outro.width+principal.width+10>c.width-2*c.margem
        width: principal.visible ? principal.width+(outro.visible && !pilha ? outro.width+10 : 0) : outro.visible ? outro.width : 0
        height: pilha ? principal.height+10+outro.height : Math.max(principal.visible ? principal.height : 0,outro.visible ? outro.height : 0)
        x: c.width-c.margem-width
        y: c.estreito ? linha.y+linha.height+10 : linha.y+(linha.height-height)/2
        Acao {
            id: outro
            x: botoes.pilha ? botoes.width-width : 0
            nome: c.continuar ? "Agora não" : c.a.resolver || ""
            visible: !c.recolhido && nome!==""
            comando: c.continuar ? "adiar" : "resolver"
        }
        Acao {
            id: principal
            x: botoes.width-width
            y: botoes.pilha ? outro.height+10 : 0
            cheio: c.continuar
            nome: c.continuar ? "Continuar" : c.rodape ? "Aparência" : c.a.acao || ""
            visible: !c.recolhido && nome!==""
            comando: c.continuar ? "continuar" : c.rodape ? "aparencia" : "abrir"
        }
    }
}
