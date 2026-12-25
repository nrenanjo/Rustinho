import json, os, re, runpy, subprocess as sp, sys, tempfile
from pathlib import Path

QML = r"""import QtQuick
import QtTest
import rustinho

Item {
    id: raiz
    width: 1280; height: 760
    property var modelo: Qt.createComponent("Cena.qml")
    Loader { id: carga; anchors.fill: raiz; active: false; sourceComponent: raiz.modelo }
    TestCase {
        name: "E3"
        when: windowShown
        property var c
        property var salvo
        property var w: raiz.Window.window
        function init() {
            salvo=[Tema.tema,Tema.modoMovimento,Tema.largura,Tema.altura]
            if (modelo.status!==Component.Ready) return
            c=createTemporaryObject(modelo,raiz,{width:Qt.binding(()=>raiz.width),height:Qt.binding(()=>raiz.height)})
            tamanho(1280,760)
            c.zero.forceActiveFocus()
        }
        function cleanup() {
            carga.active=false
            Tema.tema=salvo[0]; Tema.modoMovimento=salvo[1]
            Tema.largura=salvo[2]; Tema.altura=salvo[3]
        }
        function medir() {
            c.lista.forceLayout()
            N.polir(c.grade.layout)
            verify(waitForPolish(c.grade.layout))
            wait(15)
        }
        function tamanho(x,y) {
            raiz.width=w.width=Tema.largura=x
            raiz.height=w.height=Tema.altura=y
            medir()
        }
        function foto(a) {
            let v=null
            verify(a.grabToImage(r=>v=N.copiar(r)))
            tryVerify(()=>!!v)
            return v
        }
        function test_contrato() {
            if (modelo.status!==Component.Ready) {
                verify(/(AvisosInicio|ContinuarInicio|RodapeTema)019 is not a type/.test(modelo.errorString()),modelo.errorString())
                fail("AUSENTE")
            }
            verify(!!c.pe && !!c.volta && !!c.lista)
        }
        function clicar(b) {
            medir()
            verify(b.pode)
            mouseClick(b,b.width/2,b.height/2)
        }
        function abrir() {
            c.exemplo={id:"continuar",titulo:"Carrinho",resumo:"Guardado às 09:32 neste caixa"}
            medir()
            return c.volta
        }
        function test_retomar() {
            const v=abrir()
            compare(v.cabecalho.text,"Continuar de onde parou?")
            verify(v.secundario.legenda.text==="Agora não","ADIAR")
            clicar(v.secundario)
            compare(c.log,"continuaradiar","PRESERVAR")
            clicar(v.principal)
            compare(c.log,"continuaradiarcontinuarcontinuar","RETOMAR")
        }
        function test_rodape() {
            const p=c.pe, h=c.fluxo.height, tema=Tema.tema
            p.mensagem="  "
            verificarVazio()
            p.mensagem="O tema padrão agora é o Dely."
            medir()
            verify(p.visible && p.height>0 && c.fluxo.height===h-p.height,"RESERVA")
            verify(c.zero.activeFocus)
            clicar(p.principal)
            compare(c.log,"aparencia","APARENCIA")
            compare(Tema.tema,tema,"TEMA")
            p.mensagem=""
            verificarVazio()
            verify(c.zero.activeFocus,"DEVOLVER")
            tamanho(320,340)
            p.mensagem="O tema mudou. ".repeat(70)
            medir()
            verify(c.fluxo.height>=40 && p.y>=c.fluxo.y+c.fluxo.height && p.principal.pode,"LONGA")
            function verificarVazio() {
                medir()
                verify(!p.visible && p.height===0 && c.fluxo.height===h,"VAZIO")
            }
        }
        function test_lista() {
            const l=c.lista, r=l.repetidor
            const a={id:"a",categoria:"informativa",titulo:"Concluído",resolver:"Conferi"}
            const b={id:"b",categoria:"atencao",titulo:"Itens"}
            l.avisos=[a,b]
            medir()
            verify(!r.itemAt(0).recolhido && r.itemAt(1).recolhido,"UNICO")
            clicar(r.itemAt(0).secundario)
            clicar(r.itemAt(0).corpo)
            keyClick(Qt.Key_Delete)
            const alvo=r.itemAt(0).corpo
            mousePress(alvo)
            mouseRelease(alvo,5,15)
            clicar(r.itemAt(1).corpo)
            compare(c.log,"aresolveraminimizaraocultaraocultarbexpandir","PEDIDOS")
            l.avisos=[a,{id:"x",categoria:"critica",titulo:"Bloqueado"}]
            medir()
            verify(c.zero.activeFocus,"RECRIAR")
            verify(!r.itemAt(0).recolhido && !r.itemAt(1).corpo.visible,"GRAVE")
        }
        function test_simultaneos() {
            const l=c.lista, r=l.repetidor
            const p={id:"p",categoria:"informativa",persistente:true,titulo:"Recuperação",acao:"Ver código"}
            const x={id:"x",categoria:"critica",titulo:"Banco",acao:"Restaurar"}
            const y={id:"y",categoria:"critica",titulo:"Caixa",acao:"Ver caixa",minimizado:true}
            const a={id:"a",categoria:"atencao",titulo:"Pendências",acao:"Resolver"}
            l.avisos=[p,x,y]
            medir()
            compare(r.count,3)
            for (const i of [2,1,0]) {
                const v=r.itemAt(i), b=v.principal
                verify(!v.recolhido && !v.corpo.visible && b.visible && b.pode,"CRITICAS")
                compare(b.legenda.text,l.avisos[i].acao)
                clicar(b)
            }
            compare(c.log,"yabrirxabrirpabrir","ACOES")
            l.avisos=[x,a,p,y]
            medir()
            verify(!r.itemAt(1).recolhido && r.itemAt(2).recolhido,"NAO_CRITICA")
            clicar(r.itemAt(2).corpo)
            compare(c.log,"yabrirxabrirpabrirpexpandir")
            a.minimizado=true
            l.avisos=[y,a,p,x]
            medir()
            verify(r.itemAt(1).recolhido && !r.itemAt(2).recolhido,"TROCAR")
            clicar(r.itemAt(0).principal)
            c.fluxo.contentY=Math.max(0,c.fluxo.contentHeight-c.fluxo.height)
            clicar(r.itemAt(3).principal)
            compare(c.log,"yabrirxabrirpabrirpexpandiryabrirxabrir")
        }
        function test_expandir() {
            const l=c.lista, r=l.repetidor
            const p={id:"p",categoria:"informativa",persistente:true,titulo:"Recuperação",acao:"Ver código",minimizado:false}
            const a={id:"a",categoria:"atencao",titulo:"Pendências",acao:"Resolver",minimizado:true}
            l.avisos=[p,a]
            medir()
            verify(r.itemAt(0).principal.pode && r.itemAt(1).recolhido)
            clicar(r.itemAt(1).corpo)
            compare(c.log,"aexpandir")
            // minimizar_por mantém a ordem e grava 1 nas demais não críticas.
            l.avisos=[Object.assign({},p,{minimizado:true}),Object.assign({},a,{minimizado:false})]
            medir()
            const b=r.itemAt(1).principal
            verify(r.itemAt(0).recolhido && !r.itemAt(1).recolhido && b.visible && b.pode,"EXPANDIR")
            clicar(b)
            clicar(r.itemAt(0).corpo)
            compare(c.log,"aexpandiraabrirpexpandir")
            l.avisos=[p,a]
            medir()
            clicar(r.itemAt(0).principal)
            compare(c.log,"aexpandiraabrirpexpandirpabrir")
            l.avisos=[Object.assign({},p,{minimizado:true}),a]
            medir()
            verify(r.itemAt(0).recolhido && r.itemAt(1).recolhido,"FECHADAS")
        }
        function test_recuperacao() {
            c.exemplo={id:"p",categoria:"informativa",persistente:true,titulo:"Recuperação",acao:"Ver código"}
            medir()
            verify(c.lista.repetidor.itemAt(0).border.width===0,"RECUPERACAO")
        }
        function test_continuar() {
            verify(abrir().border.width===0,"CONTINUAR")
        }
        function test_sombra() {
            const v=abrir(), s=findChild(v,"sombraSuave")
            verify(!!s && s.visible,"SOMBRA")
            wait(80)
            const a=foto(c)
            s.visible=false
            wait(30)
            verify(N.diferenca(a,foto(c),c.width),"PINTURA")
        }
        function test_gestos() {
            const b=abrir().principal
            b.forceActiveFocus()
            mousePress(b)
            keyClick(Qt.Key_Space)
            mouseRelease(b,-5,5)
            compare(c.log,"","FORA")
            keyPress(Qt.Key_Space)
            mouseClick(b)
            keyRelease(Qt.Key_Space)
            compare(c.log,"continuarcontinuar","MISTO")
        }
        function test_troca() {
            const v=abrir(), b=v.principal
            for (const k of [0,1,2]) {
                b.forceActiveFocus()
                if (k===0) keyPress(Qt.Key_Space)
                else {
                    mousePress(b)
                    if (k===2) mouseMove(b,-30,10)
                }
                v.dados={id:"x"+k,titulo:"Novo "+k}
                verify(c.zero.activeFocus,"TROCA")
                if (k===0) keyRelease(Qt.Key_Space)
                else {
                    keyClick(Qt.Key_Return)
                    mouseRelease(b)
                }
                compare(c.log,"","CANCELAR")
                compare(v.rotulo.text,"Novo "+k)
                compare(b.Accessible.description.trim(),"Novo "+k)
            }
            clicar(b)
            compare(c.log,"x2continuar","ID")
            const p=c.pe
            p.mensagem="Primeiro"
            medir()
            mousePress(p.principal)
            p.mensagem="Outro"
            mouseRelease(p.principal)
            verify(c.zero.activeFocus && c.log==="x2continuar","MENSAGEM")
        }
        function test_acesso() {
            const v=abrir()
            c.grade.visible=false
            for (const b of [v.secundario,v.principal]) {
                keyClick(Qt.Key_Tab)
                compare(w.activeFocusItem,b,"TAB")
                const x=N.ax(b,-1)
                verify(x.foco && x.tipo===Accessible.Button && !x.marca && !x.fixa && x.nome===b.legenda.text,"NOME")
                const esperado=b===v.principal ? "continuarcontinuar" : "continuaradiar"
                verify(x.press)
                for (const k of [0,1]) {
                    c.log=""
                    N.ax(b,k)
                    compare(c.log,esperado,k ? "TOGGLE" : "PRESS")
                }
                for (const t of [Qt.Key_Space,Qt.Key_Return,Qt.Key_Enter]) {
                    c.log=""
                    b.repetidas=0
                    verify(N.tecla(b,t,true,false))
                    for (let i=0;i<4;i++) {
                        verify(N.tecla(b,t,false,true))
                        verify(N.tecla(b,t,true,true))
                    }
                    verify(N.tecla(b,t,false,false))
                    compare(b.repetidas,t===Qt.Key_Space ? 8 : 4)
                    console.log("REPETICAO",t)
                    compare(c.log,esperado,"TECLA")
                }
            }
        }
        function test_loader() {
            for (let i=0;i<2;i++) {
                carga.active=true
                const a=carga.item
                a.pe.retorno=c.zero
                a.pe.mensagem="Depois da atualização"
                medir()
                verify(c.zero.activeFocus,"CRIAR")
                carga.enabled=false
                N.ax(a.pe.principal,2)
                N.ax(a.pe.principal,0)
                verificar()
                carga.enabled=true
                verificar()
                carga.active=false
                function verificar() { wait(20); verify(c.zero.activeFocus && a.log==="","LOADER") }
            }
        }
        function test_recorte() {
            const v=abrir(), b=v.principal, p=b.mapToItem(null,0,0)
            v.areaVisivel=Qt.rect(0,p.y+10,1280,200)
            medir()
            mousePress(b,20,11)
            mouseRelease(b,20,9)
            compare(c.log,"","SOLTURA")
            mousePress(b,20,11)
            mouseRelease(b,20,12)
            compare(c.log,"continuarcontinuar")
        }
        function test_limites() {
            const v=abrir(), b=v.principal
            for (const [o,k,z] of [[b,"enabled",false],[v,"enabled",false],[v,"visible",false],
                    [b,"width",0],[b,"height",0],[v,"x",1300],[v,"y",800],
                    [v,"areaVisivel",Qt.rect(0,0,200,20)]]) {
                const antigo=o[k]
                b.forceActiveFocus()
                verify(b.activeFocus)
                o[k]=z
                medir()
                verify(!b.pode,"RECORTE "+k)
                verify(c.zero.activeFocus,"FOCO "+k)
                for (let j of [2,0,1]) N.ax(b,j)
                keyClick(Qt.Key_Space)
                verify(c.zero.activeFocus && c.log==="","INATIVO "+k)
                o[k]=antigo
                medir()
                verify(c.zero.activeFocus,"HERANCA")
            }
        }
        // Segurar o aviso e puxar não leva a página junto: o gesto é do aviso.
        function test_protecao() {
            tamanho(1280,420)
            const v=abrir(), f=c.fluxo
            const fim=f.contentHeight-f.height
            verify(fim>40,"CENA")
            f.contentY=fim
            medir()
            const p=v.rotulo.mapToItem(raiz,20,v.rotulo.height/2)
            mousePress(raiz,p.x,p.y)
            for (let k=1;k<=6;k++) mouseMove(raiz,p.x,p.y+12*k,15)
            const parado=f.contentY===fim
            mouseRelease(raiz,p.x,p.y+72)
            tryVerify(()=>!f.moving)
            verify(parado && f.contentY===fim,"PROTECAO "+fim+" "+f.contentY)
            mouseWheel(raiz,p.x,p.y,0,120)
            tryVerify(()=>f.contentY<fim,1000,"RODA")
        }
        function test_estreito() {
            const v=abrir()
            for (const x of [320,360,420]) {
                tamanho(x,700)
                c.fluxo.contentY=c.fluxo.contentHeight-c.fluxo.height
                medir()
                for (const t of [v.rotulo,v.nota,v.secundario.legenda,v.principal.legenda]) {
                    verify(t.paintedWidth<=t.width+1 && !t.truncated,"LARGURA")
                    const a=foto(v)
                    t.opacity=0
                    const d=foto(v)
                    t.opacity=1
                    verify(N.diferenca(a,d,v.width),"PINTADO")
                }
                verify(v.principal.mapToItem(v,0,0).y>=v.nota.mapToItem(v,0,v.nota.height).y,"SOBREPOSICAO")
                verify(v.principal.pode)
                c.fluxo.contentY=0
                medir()
                verify(!v.principal.pode,"ROLAGEM")
            }
        }
        function test_galeria_data() { return FOTOS }
        function test_galeria(d) {
            Tema.tema=d.m.replace("_reduzido","")
            Tema.modoMovimento=d.m.endsWith("_reduzido") ? "ligado" : "desligado"
            c.exemplo=d
            if (d.id==="tema") c.pe.mensagem="O tema padrão agora é o Dely."
            medir()
            const v=d.id==="continuar" ? c.volta : c.lista.repetidor.itemAt(0)
            verify(v.border.width===0 && !!findChild(v,"sombraSuave"),"ESTILO")
            verify(v.visible && v.principal.pode && v.rotulo.text===d.titulo,"CARTAO")
            verify(c.aviso.y>c.grade.y+c.grade.height && v.mapToItem(c,0,v.height).y<c.pe.y,"ABAIXO")
            verify(c.lua.status===Image.Ready && c.ramo.status===Image.Ready)
            verify(N.limpo(c) && SEM_SELETOR,"SELETOR")
            compare(Tema.movimentoReduzido,d.m==="dely_reduzido")
            compare(v.principal.legenda.text,d.acao,"BOTAO")
            const lua=d.categoria==="informativa"
            compare(v.simbolo.nome,lua ? "lua" : d.categoria ? "info" : "carrinho","ICONE")
            compare(v.rotulo.font.italic,lua,"ITALICO")
            verify(v.rotulo.mapToItem(v,v.rotulo.width,0).x<v.principal.mapToItem(v,0,0).x,"LADO")
            for (let j=0;j<15;j++) {
                const p=c.grade.repetidor.itemAt(j)
                compare(p.cheia,p.item.id==="vender","DESTAQUE")
            }
            wait(60)
            const a=foto(c), p=v.mapToItem(c,36,6)
            const cor=N.pixel(a,p.x,p.y)
            if (!d.categoria || lua) compare(cor,Tema.pergaminho,"BRANCO")
            else if (!Tema.escuro) compare(cor,d.id==="banco" ? "#ffe9ed" : "#fff1db","TOM")
            verify(Tema.paletas.contraste(v.rotulo.color,cor)>=4.5,"CONTRASTE")
            if (d.arq) verify(N.salvar(a,d.arq))
        }
    }
}
"""

def fotos(g,saida):
    for m in ("dely","dely_noite","cerejeira","cerejeira_noite","dely_reduzido"):
        for k,(n,cat,t,a) in g["CENARIOS"].items():
            tag=m+"_"+k
            yield dict(tag=tag,m=m,id=k,categoria=cat,titulo=t,acao=a,
                       resumo="Guardado às 09:32 neste caixa" if k=="continuar" else "",
                       pagina=(0 if n in (1,3) else n+237) if m.startswith("cerejeira") else n,
                       arq=str(saida/(tag+".png")) if saida else "")

def qml(cena,fontes,dados):
    codigo="\n".join([cena,*fontes])
    livre=not re.search(r"SeletorTema|CartaoTema|Tema\s*\.\s*tema\s*=(?!=)|trocarTema|definirTema",codigo)
    return QML.replace("SEM_SELETOR",json.dumps(livre)).replace("FOTOS",json.dumps(dados))

def comando(d,dados,binario,casos=()):
    pasta=d/"rustinho"
    fontes=[p.read_text() for p in pasta.glob("*Inicio019.qml")]
    fontes.extend((pasta/n).read_text() for n in ["CartaoAviso019.qml","RodapeTema019.qml"] if (pasta/n).exists())
    (d/"tst_e.qml").write_text(qml((d/"Cena.qml").read_text(),fontes,dados))
    return [binario,"-import",d,"-input",d/"tst_e.qml",*["E3::test_"+x for x in casos]]

def preparar(r,d,qmake):
    qt=dict(l.split(":",1) for l in sp.check_output([qmake,"-query"],text=True,timeout=15).splitlines())
    t=r/"app/testes"
    f=runpy.run_path(t/"qml_inicio019.py")
    g=runpy.run_path(t/"inicio019/galeria_inicio019.py")
    f["compilar"](d,(t/"inicio.cpp").read_text(),qt)
    f["montar"](r,d,g["cena_e3"](r),None,(r/"app/qml/Icone.qml").read_text())
    return qt["QT_VERSION"],g

if __name__=="__main__":
    with tempfile.TemporaryDirectory() as tmp:
        d=Path(tmp)
        v,g=preparar(Path(sys.argv[1]).resolve(),d,os.environ.get("QMAKE") or str(Path(os.environ["RUSTINHO_QMLTESTRUNNER"]).with_name("qmake")))
        os.environ.update(QT_QPA_PLATFORM="offscreen",QT_QUICK_BACKEND="software",QT_SCALE_FACTOR="1",
                          QSG_RENDER_LOOP="basic",QML_DISABLE_DISK_CACHE="1")
        sys.exit(sp.run(comando(d,list(fotos(g,None)),d/"build/inicio"),cwd=d,timeout=240).returncode)
