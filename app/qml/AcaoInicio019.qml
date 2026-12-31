import QtQuick
import QtQuick.Controls.Basic
import rustinho

// O que se aciona numa pílula do Início: a pílula inteira (abre a função) ou a estrelinha dela (fixa e solta).
Item {
    id: a
    property var item: ({})
    property bool estrela: false
    property bool bloqueadaPonteiro: false
    property rect areaVisivel: Qt.rect(0,0,Tema.largura,Tema.altura)
    property ArrastoLista arrasto
    property Item focoAtual
    property Item ultimo
    property int teclasRepetidasVistas: 0
    property bool espaco: false
    property bool armado: false
    property bool preso: false
    property bool chegou: false
    property real deslocamento: 0
    property real rolagemY: 0
    signal pedido()
    signal longo()
    signal inicio(point ponto)
    // O foco chegou aqui. Quando a rolagem esconde e mostra a ação, o foco
    // que ela já tinha apenas volta, e a grade não deve sair do lugar.
    signal focado()
    signal tab(var evento)
    // Setas, Início e Fim: quem sabe para onde ir é a grade.
    signal seta(var evento)
    // O que o leitor de tela diz depois do nome, e a dica do mouse (frase fixa, sem dado da loja).
    property string descricao: ""
    property string dica: ""
    property alias comMouse: passa.hovered
    readonly property bool apertada: armado && preso
    readonly property bool marcada: estrela && item.fixo === true
    readonly property bool dentro: {
        const r = Qt.rect(areaVisivel.x,areaVisivel.y-rolagemY,areaVisivel.width,areaVisivel.height)
        const p = a.mapToItem(null,0,0)
        return isFinite(x+y+deslocamento) && width>0 && height>0
            && Math.max(p.x,r.x,0)<Math.min(p.x+width,r.x+r.width,Tema.largura)
            && Math.max(p.y,r.y,0)<Math.min(p.y+height,r.y+r.height,Tema.altura)
    }
    enabled: visible && dentro
    readonly property bool pode: enabled && visible && dentro
    activeFocusOnTab: pode
    objectName: (estrela ? "estrela_" : "pilula_")+item.id
    Accessible.role: estrela ? Accessible.CheckBox : Accessible.Button
    Accessible.name: !estrela ? "Abrir "+item.titulo : marcada ? "Soltar "+item.titulo : "Fixar "+item.titulo+" no começo da tela"
    Accessible.description: descricao
    Accessible.checkable: estrela
    Accessible.checked: marcada
    Accessible.focusable: pode
    Accessible.onPressAction: agir()
    Accessible.onToggleAction: agir()

    function agir() { if (pode) pedido() }
    function cancelar() { armado=false; espaco=false }
    onItemChanged: { armado=false; espaco=false }
    onPodeChanged: if (!pode) cancelar()
    onBloqueadaPonteiroChanged: if (bloqueadaPonteiro) armado=false
    onFocoAtualChanged: if (focoAtual && focoAtual.activeFocusOnTab && focoAtual.enabled) ultimo=focoAtual
    onFocusChanged: {
        chegou=focus
        if (focus && !pode) {
            focus=false
            const volta=ultimo
            Qt.callLater(function(){
                if (volta && volta.enabled && volta.visible && !a.focoAtual?.activeFocusOnTab)
                    volta.forceActiveFocus()
            })
        }
    }
    onActiveFocusChanged: {
        if (!activeFocus) cancelar()
        else if (chegou) {
            chegou=false
            // O ponteiro já alcançou a parte visível. Revelar a pílula inteira
            // agora deslocaria a grade sob o dedo antes de ele soltar.
            if (!preso) focado()
        }
    }
    Keys.onPressed: e => {
        if (e.key===Qt.Key_Tab || e.key===Qt.Key_Backtab) { tab(e); return }
        if ([Qt.Key_Left,Qt.Key_Right,Qt.Key_Up,Qt.Key_Down,Qt.Key_Home,Qt.Key_End].includes(e.key)) { seta(e); return }
        if (![Qt.Key_Return,Qt.Key_Enter,Qt.Key_Space].includes(e.key)) return
        e.accepted=true
        if (e.isAutoRepeat) ++teclasRepetidasVistas
        if (preso || !pode) return
        if (e.key===Qt.Key_Space) { if (!e.isAutoRepeat) espaco=true }
        else if (!e.isAutoRepeat) agir()
    }
    Keys.onReleased: e => {
        if (![Qt.Key_Return,Qt.Key_Enter,Qt.Key_Space].includes(e.key)) return
        e.accepted=true
        if (e.isAutoRepeat) ++teclasRepetidasVistas
        if (e.key===Qt.Key_Space && espaco && !e.isAutoRepeat) {
            espaco=false
            agir()
        }
    }
    function noRecorte(x,y) {
        const p=mapToItem(null,x,y), r=areaVisivel
        const topo=r.y-rolagemY
        return p.x>=Math.max(0,r.x) && p.y>=Math.max(0,topo)
            && p.x<Math.min(Tema.largura,r.x+r.width)
            && p.y<Math.min(Tema.altura,topo+r.height)
    }
    HoverHandler {
        id: passa
        cursorShape: Qt.PointingHandCursor
    }
    ToolTip.visible: comMouse && dica!=="" && !preso && !Tema.celular
    ToolTip.delay: 600
    ToolTip.text: dica
    MouseArea {
        PointHandler { onGrabChanged: (t, p) => a.arrasto?.observar(t, p) }
        anchors.fill: a
        pressAndHoldInterval: 600
        onPressed: e => {
            // O observador de arrasto faz a área receber também outros botões.
            // Só o primário pode armar uma ação, inclusive na estrela.
            if (e.button!==Qt.LeftButton) {
                e.accepted=a.preso
                return
            }
            a.preso=true
            a.espaco=false
            a.armado=a.pode && !a.bloqueadaPonteiro && a.noRecorte(e.x,e.y)
            if (a.armado) {
                a.forceActiveFocus(Qt.MouseFocusReason)
                a.inicio(a.mapToItem(null,e.x,e.y))
            }
        }
        onCanceled: { a.preso=false; a.armado=false }
        onPressAndHold: e => {
            if (e.button===Qt.LeftButton && a.armado && !a.estrela && containsMouse && a.noRecorte(mouseX,mouseY)) {
                a.armado=false
                a.longo()
            }
        }
        onReleased: e => {
            if (e.button!==Qt.LeftButton) return
            const ok=a.armado && a.contains(Qt.point(e.x,e.y)) && a.noRecorte(e.x,e.y)
            a.preso=false
            a.armado=false
            if (ok) a.agir()
        }
    }
    Rectangle {
        z: 5
        anchors.fill: a
        anchors.margins: -2
        radius: height/2
        color: "transparent"
        visible: a.activeFocus
        border.width: 2
        border.color: Tema.foco
    }
}
