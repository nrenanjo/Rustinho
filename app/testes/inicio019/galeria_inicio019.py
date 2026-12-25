import json,re

def cena(r):
    s=(r/"nucleo/src/servico/menu.rs").read_text()
    itens=[dict(id=i,titulo=t,icone=c,disponivel=int(e)<=4)
           for i,t,c,e in re.findall(r'id: "(\w+)",\s+titulo: "([^"]+)".*?icone: "(\w+)",\s+etapa: (\d+)',s,re.S)]
    if len(itens)!=14: raise ValueError("menu")
    def url(p): return json.dumps((r/"app"/p).as_uri())
    return CENA.replace("MENU",json.dumps(itens)).replace("ARTE",url("icone/tema019-")).replace("FONTE",url("fontes/EduNSWACTCursive-Regular.ttf"))

CENA=r"""import QtQuick
import rustinho

Rectangle {
    id: c
    color: Tema.fundo
    property alias grade: g
    property alias fluxo: f
    property alias aviso: msg
    property alias zero: antes
    property alias solta: u
    property alias caixa: caixa
    property alias lua: lua
    property alias ramo: ramo
    property var itens: MENU
    property var fixas: []
    property bool aceitar: false
    property string log: ""
    property string erro: ""
    property string texto: "O código de recuperação da loja ainda não foi guardado."
    property bool isolada: false
    property int margem: width<760 ? 12 : Math.round(width*0.048)
    function menu(ids) {
        const ordem=ids.map(id=>itens.find(i=>i.id===id)).concat(itens.filter(i=>!ids.includes(i.id)))
        return ordem.map(i=>Object.assign({},i,{fixo:ids.includes(i.id),podeFixar:ids.length<4}))
    }
    function fixar(id) {
        if (fixas.includes(id)) fixas=fixas.filter(i=>i!==id)
        else if (fixas.length===4) {
            avisar("Já há 4 funções fixadas. Solte uma antes de fixar outra.")
        } else fixas=fixas.concat(id)
    }
    function avisar(s) { erro=s }
    function pedir(id) { log+="F"+id; if (aceitar) fixar(id) }
    function arte(tipo) { return ARTE+tipo+"-2x.png" }
    Image {
        id: lua
        width: Math.min(405,c.width*0.36)
        height: width*0.81
        x: c.width-width+18; y: c.height-height+(Tema.roxo ? -8 : 32)
        fillMode: Image.PreserveAspectFit
        source: c.arte(Tema.roxo ? "lua-florida" : "marca-dely")
    }
    Image {
        id: ramo
        x: c.width*0.36; width: c.width*0.41
        visible: Tema.roxo && !Tema.fino
        source: c.arte("ramo")
    }
    FontLoader { id: cursiva; source: FONTE }
    Row {
        x: c.margem; y: Tema.fino ? 28 : 22
        Text { text: "Bom dia, "; color: Tema.tinta; font.family: Tema.titulo; font.pixelSize: Tema.fino ? 32 : 48 }
        Text { text: "Renan"; color: Tema.principal; font.family: cursiva.name; font.italic: true; font.pixelSize: Tema.fino ? 33 : 50 }
    }
    Text { x: c.margem; y: 89; text: "sábado, 12 de dezembro"; font.family: Tema.serifa; font.italic: true; color: Tema.tinta; font.pixelSize: 16 }
    Text { x: c.margem; y: 116; text: "━━━━━━ ✦ ☾ ✦ ━━━━━━"; color: Tema.principal }
    Text { x: c.width-width-c.margem; y: Tema.fino ? 6 : 32; text: "CENTRAL · NOSSO CAIXA"; font.letterSpacing: 2; font.pixelSize: 11; color: Tema.tinta }
    Campo {
        id: busca
        x: c.margem; y: 154; width: c.width-2*x; altura: 54
        semAcoesTexto: true
        dica: Tema.estreito ? "Buscar peça" : "Buscar peça por código, nome, modelo ou carro (ex.: óleo 5w30, 8PK1515)"
        Component.onCompleted: {
            entrada.leftPadding=46
            entrada.rightPadding=54
            entrada.placeholderTextColor=Qt.binding(()=>Tema.buscaDica)
            entrada.color=Qt.binding(()=>Tema.buscaTexto)
            entrada.background=fundoBusca.createObject(entrada)
        }
    }
    Component {
        id: fundoBusca
        Rectangle { color: Tema.buscaFundo; radius: 27; border.color: Tema.principal; border.width: 2 }
    }
    Icone { x: busca.x+16; y: 171; nome: "busca"; cor: Tema.buscaDica }
    Text { x: busca.x+busca.width-46; y: 174; font.bold: true; text: "F11"; color: Tema.buscaDica }
    Item { id: antes; activeFocusOnTab: true }
    Flickable {
        id: f
        ArrastoLista { id: arrasto }
        visible: !c.isolada
        x: c.margem-4; y: 226; width: c.width-2*x; height: c.height-y-8
        clip: true
        contentWidth: width
        contentHeight: msg.y+msg.height+8
        boundsBehavior: Flickable.StopAtBounds
        GradeInicio019 {
            id: g
            x: 4; y: 4; width: f.width-8
            modelo: c.menu(c.fixas)
            extras: [{id:"rascunhos",titulo:"Rascunhos",icone:"rascunho",fixo:false,podeFixar:false,disponivel:true}]
            larguraDaTela: c.width
            rolagem: f
            arrasto: arrasto
            focoAtual: c.Window.activeFocusItem
            onAbrirPedido: id => c.log+="A"+id
            onFixarPedido: id => c.pedir(id)
        }
        Notificacao {
            id: msg
            x: 4; y: g.height+22; width: Math.min(680,g.width)
            aviso: ({titulo:c.texto,acao:"Ver o código",persistente:true})
        }
    }
    Text { x: c.margem; y: 206; text: c.erro; color: Tema.vermelho }
    Item {
        id: caixa
        visible: c.isolada
        width: c.width; height: c.height
        PilulaInicio019 {
            id: u
            x: 30; y: 280; width: 300
            item: c.menu([])[1]
            focoAtual: c.Window.activeFocusItem
            onAbrirPedido: id => c.log+="A"+id
            onFixarPedido: id => c.pedir(id)
        }
    }
}
"""

CENARIOS = {
    "recuperacao": (1, "informativa", "O código de recuperação da loja ainda não foi guardado.", "Ver o código"),
    "xml": (221, "atencao", "337 itens de XML esperam virar peça.", "Resolver com o assistente"),
    "banco": (222, "critica", "O banco de dados deste caixa tem um problema. O Rustinho bloqueou a gravação. Restaure uma cópia válida ou chame o suporte.", "Restaurar um backup"),
    "gerente": (223, "atencao", "Há um carrinho guardado por um usuário desativado.", "Abrir como gerente"),
    "continuar": (3, "", "Carrinho · Marina Costa", "Continuar"),
    "tema": (1, "informativa", "O código de recuperação da loja ainda não foi guardado.", "Ver o código"),
}

def cena_e3(r):
    s=cena(r)
    i=s.index("        Notificacao {")
    j=s.index("    Text { x: c.margem; y: 206",i)
    return s[:i].replace("c.height-y-8","c.height-y-pe.height-6")+"""
        Item {
            id: msg
            x: 4; y: g.height+22; width: g.width
            height: Math.max(lista.height,volta.height)
            property rect area: Qt.rect(f.x,f.y,f.width,f.height)
            AvisosInicio019 {
                id: lista
                width: Math.min(c.exemplo?.categoria==="informativa" ? 586 : 785,msg.width)
                avisos: c.exemplo?.categoria ? [c.exemplo] : []
                retorno: antes
                focoAtual: c.Window.activeFocusItem
                areaVisivel: msg.area
                deslocamento: msg.y+f.contentY
                onPedido: (id,acao)=>c.log+=id+acao
            }
            ContinuarInicio019 {
                id: volta
                width: Math.min(706,msg.width)
                dados: c.exemplo?.id==="continuar" ? c.exemplo : null
                retorno: antes
                focoAtual: c.Window.activeFocusItem
                areaVisivel: msg.area
                deslocamento: msg.y+f.contentY
                onPedido: (id,acao)=>c.log+=id+acao
            }
        }
    }
    property var exemplo: null
    property alias lista: lista
    property alias volta: volta
    property alias pe: pe
    RodapeTema019 {
        id: pe
        x: c.margem; y: c.height-height
        width: Math.min(c.width-2*x,Math.max(360,c.width*0.6))
        retorno: antes
        focoAtual: c.Window.activeFocusItem
        onAbrirAparencia: c.log+="aparencia"
    }
""" + s[j:]
