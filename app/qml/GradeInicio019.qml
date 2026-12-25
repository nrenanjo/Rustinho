import QtQuick
import QtQuick.Layouts
import rustinho

// A grade das funções do Início (024, 02a §2.1): 4 colunas, 3 abaixo de 1000, 2 na estreita e 1 na muito fina.
// `modelo` vem do núcleo, já na ordem (as fixadas primeiro); `extras` são as pílulas que não são funções (Rascunhos).
Item {
    id: g
    property var modelo: []
    property var extras: []
    property real larguraDaTela
    property Flickable rolagem
    property ArrastoLista arrasto
    property Item focoAtual
    property int versaoFoco: 0
    onFocoAtualChanged: ++versaoFoco
    property bool todas: false
    property bool descartandoCliqueNaLista: false
    readonly property int colunas: Tema.fino ? 1 : Tema.estreito ? 2 : larguraDaTela >= 1000 ? 4 : 3
    readonly property bool bloqueadaPonteiro: espera.running || descartandoCliqueNaLista
    property alias layout: malha
    property alias repetidor: rep
    property var toque: null
    property bool pronta: false
    signal abrirPedido(string id)
    signal fixarPedido(string id)
    // Seta para cima na primeira linha: volta para o que está acima da grade.
    signal saiuPorCima()
    implicitHeight: malha.implicitHeight
    // Muda sempre que muda o lugar da grade na janela: mapToItem não avisa sozinho. Quem usa a grade soma em `lugar` o
    // que está entre ela e a área que rola.
    property real lugar: 0
    readonly property real naRolagem: g.x+g.y+lugar
    Timer { id: espera; interval: 400 }
    function mostrar(p) {
        const f=rolagem
        if (!f) return
        const y=p.mapToItem(f,0,0).y
        f.contentY+=Math.min(0,y-3)+Math.max(0,y+p.height+3-f.height)
    }
    function irPara(i) {
        const p=rep.itemAt(i)
        if (!p) return
        mostrar(p)
        if (p.pode) p.forceActiveFocus(Qt.TabFocusReason)
    }
    // Quem vem da busca com a seta para baixo entra na primeira pílula.
    function entrar() { irPara(0) }
    function andar(i,e) {
        if (e.modifiers & ~Qt.KeypadModifier) return
        const n=rep.count, c=colunas
        e.accepted=true
        if (e.key===Qt.Key_Left) irPara(i-1)
        else if (e.key===Qt.Key_Right) irPara(i+1)
        else if (e.key===Qt.Key_Home) irPara(0)
        else if (e.key===Qt.Key_End) irPara(n-1)
        else if (e.key===Qt.Key_Up) { if (i<c) saiuPorCima(); else irPara(i-c) }
        else if (Math.floor(i/c)<Math.floor((n-1)/c)) irPara(Math.min(i+c,n-1))
    }
    function navegar(i,e) {
        const d=e.key===Qt.Key_Backtab ? -1 : 1
        const p=rep.itemAt(i)
        const mesmo=p.mostra && (d===1 ? p.activeFocus : p.botao.activeFocus)
        const v=mesmo ? p : rep.itemAt(i+d)
        if (!v) return
        e.accepted=true
        mostrar(v)
        const a=(mesmo ? d===1 : d===-1 && v.mostra) ? v.botao : v
        if (a.pode) a.forceActiveFocus(Qt.TabFocusReason)
    }
    function atualizar() {
        if (!pronta) return
        const lista=modelo.concat(extras)
        let refazer=rep.count!==lista.length
        let foco="",estrela=false,agora=""
        for (let i=0;i<rep.count;++i) {
            const p=rep.itemAt(i), id=p.item.id
            const novo=lista.find(v=>v.id===id)
            if (p.activeFocus || p.botao.activeFocus) {
                foco=id
                estrela=p.botao.activeFocus && novo && (novo.fixo || novo.podeFixar!==false)
                if (!estrela) p.forceActiveFocus()
            }
            if (toque && p.contains(p.mapFromItem(null,toque.x,toque.y)))
                agora=lista[i]?.id
            if (lista[i]?.id!==id) refazer=true
            if (novo) p.item=novo
        }
        if (toque && agora!==toque.id) espera.restart()
        toque=null
        if (!refazer) return
        rep.model=lista
        const aposTroca=++versaoFoco
        if (foco) Qt.callLater(function(){
            if (g.versaoFoco!==aposTroca) return
            malha.ensurePolished()
            for (let j=0;j<rep.count;++j) {
                const v=rep.itemAt(j)
                if (v.item.id!==foco) continue
                g.mostrar(v)
                const a=estrela ? v.botao : v
                if (a.pode) a.forceActiveFocus()
            }
        })
    }
    onModeloChanged: atualizar()
    onExtrasChanged: atualizar()
    Component.onCompleted: { pronta=true; atualizar() }
    // A pílula fora da vista não recebe o Tab. Quem chega de fora entra sempre por aqui, com a grade rolada ou não: a tela
    // rola até a primeira pílula (ou até a última, com Shift+Tab), e de lá o Tab segue a ordem da grade (05 §13.2).
    readonly property bool comFoco: {
        for (let i=0;versaoFoco>=0 && i<rep.count;++i) {
            const p=rep.itemAt(i)
            if (p && (p.activeFocus || p.botao.activeFocus)) return true
        }
        return false
    }
    component Porta: Item {
        property int alvo: 0
        activeFocusOnTab: activeFocus || rep.count>0 && !g.comFoco
        onActiveFocusChanged: if (activeFocus) g.irPara(alvo)
    }
    Porta { objectName: "portaDeCima" }
    GridLayout {
        id: malha
        objectName: "grade_inicio019_layout"
        width: g.width
        columns: g.colunas
        columnSpacing: 16
        rowSpacing: 16
        Repeater {
            id: rep
            delegate: PilulaInicio019 {
                id: p
                required property var modelData
                required property int index
                item: modelData
                Layout.fillWidth: true
                Layout.preferredWidth: 100
                cheia: g.todas ? item.fixo===true : item.id==="vender"
                bloqueadaPonteiro: g.bloqueadaPonteiro
                focoAtual: g.focoAtual
                arrasto: g.arrasto
                deslocamento: g.naRolagem+(g.rolagem ? g.rolagem.contentY+g.rolagem.contentX : 0)
                rolagemY: g.rolagem ? g.rolagem.contentY : 0
                areaVisivel: {
                    const f=g.rolagem
                    // A tela desce, e a área encolhe, quando um aviso aparece no alto. O mapToItem não avisa que o lugar mudou:
                    // ler o `lugar`, que muda em cada passo da descida, refaz a conta até o último.
                    if (!f || g.width<=0 || g.height<=0 || !isFinite(g.lugar+f.x+f.y)) return Qt.rect(0,0,0,0)
                    const pos=f.mapToItem(null,0,0)
                    return Qt.rect(pos.x,pos.y+f.contentY,f.width,f.height)
                }
                onFocado: g.mostrar(p)
                Connections {
                    target: p.botao
                    function onFocado() { g.mostrar(p) }
                }
                onInicio: t => g.toque=({x:t.x,y:t.y,id:item.id})
                onTab: e => g.navegar(index,e)
                onSeta: e => g.andar(index,e)
                onAbrirPedido: id => g.abrirPedido(id)
                onFixarPedido: id => g.fixarPedido(id)
            }
        }
    }
    Porta {
        objectName: "portaDeBaixo"
        alvo: rep.count-1
    }
}
