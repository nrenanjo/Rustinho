TESTE=r"""import QtQuick
import QtTest
import rustinho

Item {
    id: raiz
    width: 1280; height: 760
    property var modelo: Qt.createComponent("Cena.qml")
    TestCase {
        name: "E1"
        when: windowShown
        property var c
        property var anterior
        property var w: raiz.Window.window
        // As pausas do programa contam no relógio da janela, que atrasa quando o computador está ocupado. Esta espera conta
        // no mesmo relógio: a pausa que começou antes dela já acabou quando ela acaba.
        Timer { id: relogio }
        function passar(ms) {
            relogio.interval=ms
            relogio.restart()
            tryVerify(()=>!relogio.running,60000)
        }
        function init() {
            anterior=[Tema.largura,Tema.altura,Tema.tema,Tema.modoMovimento]
            if (modelo.status!==Component.Ready) return
            c=createTemporaryObject(modelo,raiz,{width:Qt.binding(()=>raiz.width),height:Qt.binding(()=>raiz.height)})
            verify(!!c)
            tamanho(1280,760)
            c.zero.forceActiveFocus()
        }
        function test_contrato() {
            if (modelo.status!==Component.Ready) {
                verify(/(Grade|Pilula)Inicio019 is not a type/.test(modelo.errorString()),modelo.errorString())
                fail("AUSENTE")
            }
            verify(!!c.grade)
        }
        function cleanup() {
            Tema.largura=anterior[0]; Tema.altura=anterior[1]
            Tema.tema=anterior[2]; Tema.modoMovimento=anterior[3]
        }
        function medir() {
            N.polir(c.grade.layout)
            verify(waitForPolish(c.grade.layout))
            wait(10)
        }
        function tamanho(x,y) {
            w.width=raiz.width=Tema.largura=x
            w.height=raiz.height=Tema.altura=y
            medir()
            compare(w.width,x); compare(w.height,y)
        }
        function p(i) { return c.grade.repetidor.itemAt(i) }
        function b(i) { return p(i).botao }
        function tab(a) { keyClick(Qt.Key_Tab); compare(w.activeFocusItem,a,"TAB") }
        function ponto(a) { medir(); return a.mapToItem(raiz,a.width/2,a.height/2) }
        function foto(a) {
            let r=null
            verify(a.grabToImage(v=>r=N.copiar(v)))
            tryVerify(()=>!!r)
            return r
        }
        function test_grade() {
            for (let [x,y,n] of [[320,700,1],[420,700,1],[700,700,1],[759,760,1],[760,760,3],[900,500,2],[1099,559,2],[1100,559,4],[900,760,3],[999,760,3],[1000,760,4],[1280,760,4]]) {
                tamanho(x,y)
                compare(c.grade.layout.objectName,"grade_inicio019_layout")
                compare(c.grade.layout.columns,n,"COL")
                for (let i=0;i<15;i++) {
                    const a=p(i), t=a.titulo
                    verify(Math.abs(a.x-(i%n)*(c.grade.width+16)/n)<2 && a.y===Math.floor(i/n)*(n<3?80:84),"POS")
                    if (x<=700) {
                        verify(t.paintedWidth<=t.width && t.lineCount<=2 && !t.truncated,"TEXTO")
                        const r=foto(a)
                        t.opacity=0
                        const s=foto(a)
                        t.opacity=1
                        verify(N.diferenca(r,s,b(i).x),"INVASAO")
                    }
                }
            }
        }
        function rotulos(n) {
            for (let i=0;i<15;i++) {
                const a=p(i), e=b(i), v=i<14 ? c.grade.modelo[i] : c.grade.extras[0]
                compare(e.visible,i<14 && (n<4 || i<n),"VIS")
                compare(a.titulo.text,v.titulo)
                for (let h of [a,e]) {
                    const z=N.ax(h,-1)
                    compare(h.objectName,(h===e?"estrela_":"pilula_")+v.id)
                    compare(z.nome,h===a?"Abrir "+v.titulo:i<n?"Soltar "+v.titulo:"Fixar "+v.titulo+" no começo da tela","NOME")
                    compare(z.tipo,h===a?Accessible.Button:Accessible.CheckBox)
                    compare(z.marca,h===e)
                    compare(z.fixa,h===e && i<n,"MARCA")
                    compare(h.Accessible.checked,z.fixa)
                    if (h.pode) {
                        c.log=""
                        N.ax(h,0)
                        compare(c.log,(h===e?"F":"A")+v.id,"ID")
                    }
                }
            }
            c.log=""
        }
        function test_menu() {
            rotulos(0)
            c.fixas=["caixa","clientes"]; medir(); rotulos(2)
            c.aceitar=true
            ponto(b(3)); mouseClick(b(3))
            medir()
            compare(p(2).item.id,"pecas","ORDEM")
            c.aceitar=false; rotulos(3)
            c.fixas=c.fixas.concat("vender"); medir(); rotulos(4)
            const a=p(4), r=foto(a)
            c.fixar(a.item.id)
            compare(c.erro,"Já há 4 funções fixadas. Solte uma antes de fixar outra.")
            verify(!p(4).item.fixo && !N.ax(b(4),-1).fixa && N.igual(r,foto(p(4))),"QUINTA")
        }
        function test_tecla_data() {
            let d=[]
            for (let i of [0,1]) for (let k of [Qt.Key_Return,Qt.Key_Enter,Qt.Key_Space])
                for (let par of [0,1]) d.push({tag:i+"-"+k+"-"+par,i:i,k:k,par:par})
            return d
        }
        function test_tecla(d) {
            tab(p(0)); if (d.i) tab(b(0))
            const a=d.i?b(0):p(0), esperado=d.i?"Fvender":"Avender"
            const enviar=(down,rep)=>verify(N.tecla(a,d.k,down,rep))
            enviar(true,false)
            let cedo=c.log
            for (let j=0;j<5;j++) {
                if (d.par) enviar(false,true)
                enviar(true,true)
            }
            const parcial=c.log
            enviar(false,false)
            compare(a.teclasRepetidasVistas,5*(1+d.par))
            console.log("REPETIDAS_OK",a.teclasRepetidasVistas)
            compare(cedo,d.k===Qt.Key_Space?"":esperado,"CEDO")
            compare(parcial,cedo,"REPETIU")
            compare(c.log,esperado,"TOTAL")
        }
        function test_botaoDoMouse_data() {
            return [{tag:"pílula",estrela:false},{tag:"estrela",estrela:true}]
        }
        function test_botaoDoMouse(d) {
            const a=d.estrela?b(1):p(1), t=ponto(a)
            let pedidos=0, longos=0
            a.pedido.connect(()=>++pedidos)
            a.longo.connect(()=>++longos)
            for (const botao of [Qt.RightButton,Qt.MiddleButton]) {
                mouseClick(raiz,t.x,t.y,botao)
                compare(c.log,"","BOTAO_SECUNDARIO")
                compare(pedidos,0)
                compare(longos,0)
            }
            N.botao(raiz,t,Qt.LeftButton,true)
            N.botao(raiz,t,Qt.RightButton,true)
            N.botao(raiz,t,Qt.RightButton,false)
            compare(c.log,"","SOLTURA_DIREITA")
            verify(a.armado,"MANTER_PRIMARIO")
            N.botao(raiz,t,Qt.LeftButton,false)
            mouseMove(raiz,1,1)
            compare(c.log,d.estrela?"Fpecas":"Apecas","SOLTURA_PRIMARIA")
            compare(pedidos,1)
            compare(longos,0)
        }
        function test_acoes() {
            for (let a of [p(1),b(1)]) {
                const z=N.ax(a,-1)
                verify(z.tab && !z.fora && !z.inativa && z.press && z.toggle,JSON.stringify(z))
                verify(N.ax(a,2).foco && w.activeFocusItem===a)
                for (let k of [0,1,2]) {
                    c.log=""
                    if (k===2) { ponto(a); mouseClick(a) }
                    else N.ax(a,k)
                    compare(c.log,a===p(1)?"Apecas":"Fpecas","ACAO")
                    verify(!N.ax(b(1),-1).fixa && !p(1).item.fixo,"ESTADO")
                }
            }
        }
        function test_ponto_data() {
            return ["duplo","return","press","mesmo","toque"].map(tag=>({tag:tag}))
        }
        function test_ponto(d) {
            const i=d.tag==="mesmo"?0:1, t=ponto(b(i))
            c.aceitar=true
            const pausa={}
            const anotar=()=>pausa[c.grade.bloqueadaPonteiro]=Date.now()
            c.grade.bloqueadaPonteiroChanged.connect(anotar)
            mouseClick(raiz,t.x,t.y)
            c.aceitar=false
            // Até o segundo gesto a janela não anda (nem medir(), nem wait()): num computador lento, a pausa de 400 ms do
            // programa acabava antes dele, e o segundo clique valia com razão.
            c.grade.layout.ensurePolished()
            N.agendados()
            compare(c.log,i?"Fpecas":"Fvender")
            compare(b(i).item.id,"vender")
            compare(w.activeFocusItem,b(0),"VOLTA")
            c.log=""
            if (d.tag==="return") keyClick(Qt.Key_Return)
            else if (d.tag==="press") N.ax(b(0),0)
            else if (d.tag==="toque") {
                const dedo=touchEvent(raiz)
                dedo.press(0,raiz,t.x,t.y).commit()
                dedo.release(0,raiz,t.x,t.y).commit()
            } else mouseClick(raiz,t.x,t.y)
            compare(c.grade.bloqueadaPonteiro,i>0,"PAUSA")
            if (!i) compare(c.log,"Fvender","MESMO")
            else if (["return","press"].includes(d.tag)) compare(c.log,"Fpecas","LIVRE")
            else {
                compare(c.log,"","DUPLO")
                passar(440); medir()
                compare(c.log,"","DUPLO_TARDE")
                verify(pausa[false]-pausa[true]>=340,"PAUSA_CURTA "+(pausa[false]-pausa[true]))
                mouseClick(raiz,t.x,t.y)
                compare(c.log,"Fvender","DEPOIS")
            }
            c.grade.bloqueadaPonteiroChanged.disconnect(anotar)
        }
        function test_atravessa() {
            const t=ponto(b(0))
            mousePress(raiz,t.x,t.y)
            c.fixas=["vender"]
            mouseRelease(raiz,t.x,t.y)
            compare(c.log,"","CRUZOU")
            c.grade.descartandoCliqueNaLista=true
            medir(); mouseClick(p(0)); mouseClick(b(0))
            compare(c.log,"","JANELA")
        }
        function test_foco() {
            tamanho(320,700)
            for (let i=0;i<14;i++) {
                tab(p(i)); tab(b(i))
                const y=p(i).mapToItem(c.fluxo,0,0).y
                verify(y>=0 && y+p(i).height<=c.fluxo.height,"ROLAR")
            }
            c.aceitar=true
            keyClick(Qt.Key_Return); medir()
            compare(w.activeFocusItem,b(0),"VOLTA")
            compare(b(0).item.id,"configuracoes")
            verify(c.fluxo.contentY<=4)
        }
        function test_some() {
            c.fixas=["vender","pecas","orcamentos"]; medir()
            const a=p(5), e=b(5)
            N.ax(e,2); verify(e.activeFocus)
            let visto=false
            e.visibleChanged.connect(function(){ if (!e.visible) visto=a.activeFocus })
            c.fixas=c.fixas.concat("caixa")
            verify(visto && e===b(5) && a.activeFocus,"ANTES")
        }
        function test_aviso() {
            N.ax(b(1),2)
            c.texto="Outra mensagem"
            medir(); compare(w.activeFocusItem,b(1),"AVISO")
            c.fixas=["caixa"]; medir()
            compare(w.activeFocusItem,b(2),"VOLTA")
            c.zero.forceActiveFocus()
            c.fixas=[]; medir(); compare(w.activeFocusItem,c.zero)
        }
        function negar(a,fora) {
            const f=w.activeFocusItem
            const z=N.ax(a,-1)
            verify(!a.activeFocusOnTab && !z.tab && z.inativa && (!fora || z.fora),"INATIVA")
            for (let k of [0,1,2]) {
                N.ax(a,k); wait(10)
                compare(c.log,"","GUARDA")
                compare(w.activeFocusItem,f,"RECUSA")
            }
        }
        function test_limites_data() {
            return ["x","y","width","height","enabled","pai","oculta","semArea","zero"].map(tag=>({tag:tag}))
        }
        function test_limites(d) {
            c.isolada=true; medir()
            const a=c.solta, e=a.botao, k=d.tag
            const t=ponto(e)
            if (k==="pai") c.caixa.enabled=false
            else if (k==="oculta") a.item=c.menu(["vender","caixa","trocas","clientes"]).find(i=>i.id==="pecas")
            else if (k==="semArea") a.areaVisivel=Qt.rect(0,0,100,50)
            else if (k==="zero") e.width=0
            else a[k]=k==="x" || k==="y" ? 1500 : k==="enabled" ? false : 0
            medir()
            if (k==="oculta") verify(!e.visible,"OCULTA")
            negar(e,k==="x" || k==="y")
            if (!["oculta","zero"].includes(k)) negar(a,k==="x" || k==="y")
            keyClick(Qt.Key_Tab)
            verify(!e.activeFocus && (!a.activeFocus || ["oculta","zero"].includes(k)))
            mouseClick(raiz,t.x,t.y)
            compare(c.log,"")
            // Sem a estrelinha, o lugar dela volta a ser da pílula depois de um instante.
            if (k==="oculta") { passar(440); mouseClick(raiz,t.x,t.y); compare(c.log,"Apecas","DEPOIS") }
        }
        function test_focoSemSalto_data() {
            return [{tag:"pílula",estrela:false},{tag:"estrela",estrela:true}]
        }
        function test_focoSemSalto(d) {
            tamanho(320,700)
            const f=c.fluxo, a=d.estrela?b(0):p(0)
            f.contentY+=p(0).mapToItem(f,0,0).y+18
            medir()
            const y=f.contentY, t=ponto(a)
            verify(a.pode && t.y>f.y && p(0).mapToItem(f,0,0).y<0,"PARTE_VISIVEL")
            mousePress(raiz,t.x,t.y)
            const foco=a.activeFocus, destino=f.contentY
            mouseRelease(raiz,t.x,t.y)
            verify(foco,"FOCO_DO_MOUSE")
            compare(destino,y,"SALTO_AO_APERTAR")
            compare(f.contentY,y,"SALTO_AO_SOLTAR")
            compare(c.log,d.estrela?"Fvender":"Avender","ACAO_NO_LUGAR")
            c.zero.forceActiveFocus()
            a.forceActiveFocus(Qt.TabFocusReason)
            medir()
            verify(a.activeFocus && f.contentY<y,"REVELAR_COM_TECLADO")
        }
        function test_parcial() {
            c.isolada=true
            const a=c.solta
            for (let h of [a,a.botao]) {
                const t=ponto(h)
                a.areaVisivel=Qt.rect(0,t.y,800,120)
                for (let dy of [-1,1]) {
                    c.log=""
                    mousePress(raiz,t.x,t.y+1)
                    verify(h.armado)
                    mouseRelease(raiz,t.x,t.y+dy)
                    compare(c.log,dy<0?"":h===a?"Apecas":"Fpecas","PARCIAL")
                }
            }
        }
        function test_janela() {
            c.isolada=true
            const a=c.solta
            a.areaVisivel=Qt.rect(-200,0,2000,2000)
            a.x=-30
            medir()
            mousePress(raiz,2,310)
            verify(a.armado)
            mouseRelease(raiz,-2,310)
            compare(c.log,"","JANELA_REAL")
        }
        function test_destino() {
            for (let externo of [false,true]) {
                c.fixas=[]
                medir()
                b(1).forceActiveFocus()
                verify(b(1).activeFocus)
                c.fixas=["caixa"]
                if (externo) c.zero.forceActiveFocus()
                medir()
                compare(b(2).item.id,"pecas")
                compare(w.activeFocusItem,externo?c.zero:b(2),"DESTINO")
            }
        }
        function test_recorte() {
            tamanho(320,700)
            const f=c.fluxo
            verify(f.clip,"CLIP")
            const y=b(0).areaVisivel.y
            f.contentY=160; medir()
            verify(b(0).areaVisivel.y>y)
            const t=ponto(b(0))
            verify(t.y>0 && t.y<f.y)
            mouseClick(raiz,t.x,t.y)
            compare(c.log,"")
            negar(b(0),false)
            // A primeira está fora da vista: o Tab para nela do mesmo jeito, e a tela rola até ela (024, 05 §13.2).
            tab(p(0))
            verify(p(0).pode && f.contentY<160,"TAB_VISTA")
            f.contentY=160; medir()
            const h=b(6).areaVisivel.height
            tamanho(320,480)
            verify(b(6).areaVisivel.height<h)
            negar(b(6),false)
            c.grade.width=0; c.grade.height=0; medir()
            negar(b(2),false)
        }
        function test_troca_data() {
            let d=[]
            for (let i of [0,1]) for (let k of ["espaco","return","mouse","misto","inverso","arrasto","fora","perda"])
                d.push({tag:i+k,i:i,k:k})
            return d
        }
        function test_troca(d) {
            c.isolada=true; medir()
            const u=c.solta, a=d.i?u.botao:u, k=d.k, tipo=d.i?"F":"A"
            tab(u); if (d.i) tab(a)
            const t=ponto(a), fora=k==="fora"?Qt.point(w.width+25,450):Qt.point(500,410)
            const mouse=["mouse","misto","arrasto","fora"].includes(k)
            const tecla=k==="return"?Qt.Key_Return:Qt.Key_Space
            if (mouse) mousePress(raiz,t.x,t.y)
            else verify(N.tecla(a,tecla,true,false))
            const inicial=k==="return"?tipo+"pecas":""
            compare(c.log,inicial)
            if (["arrasto","fora"].includes(k)) mouseMove(raiz,fora.x,fora.y)
            if (k==="perda") { c.zero.forceActiveFocus(); N.ax(a,2) }
            else if (k!=="fora") u.item=c.menu([])[3]
            if (k==="misto") keyClick(Qt.Key_Space)
            if (k==="inverso") { medir(); mouseClick(a) }
            if (mouse) {
                const s=["arrasto","fora"].includes(k)?fora:t
                mouseRelease(raiz,s.x,s.y)
            } else verify(N.tecla(a,tecla,false,false))
            compare(a,d.i?c.solta.botao:c.solta)
            compare(c.log,k==="inverso"?tipo+"caixa":inicial,"GESTO")
        }
        // O dedo ou o mouse pode chegar num salto só: a grade rola mesmo começando em cima de uma pílula.
        function test_salto_data() { return [{tag:"pilula",i:2,estrela:false},{tag:"estrela",i:2,estrela:true},{tag:"sem estrela",i:14,estrela:false}] }
        function test_salto(d) {
            tamanho(1280,420)
            const f=c.fluxo
            verify(f.contentHeight>f.height+30)
            f.contentY=d.i>4?f.contentHeight-f.height:0; medir()
            const antes=f.contentY, t=ponto(d.estrela?b(d.i):p(d.i)), dy=d.i>4?60:-60
            const x=d.tag==="sem estrela"?p(d.i).mapToItem(raiz,p(d.i).width-28,0).x:t.x
            mousePress(raiz,x,t.y)
            mouseRelease(raiz,x,t.y+dy)
            tryVerify(()=>!f.moving)
            verify(Math.abs(f.contentY-antes)>=20,"SALTO "+antes+" "+f.contentY)
            compare(c.log,"","SALTO_ABRIU")
        }
        // Rolar de volta passa pela estrela que guarda o foco: a grade não dá tranco para mostrá-la.
        function test_tranco() {
            tamanho(1280,420)
            const f=c.fluxo
            f.contentY=0; medir()
            b(2).forceActiveFocus(); medir()
            f.contentY=100; medir()
            const x=raiz.width/2-250, y=300
            mousePress(raiz,x,y)
            let antes=f.contentY, maior=0
            for (let k=1;k<=12;k++) {
                mouseMove(raiz,x,y+8*k,20)
                maior=Math.max(maior,Math.abs(f.contentY-antes)); antes=f.contentY
            }
            mouseRelease(raiz,x,y+96)
            tryVerify(()=>!f.moving)
            verify(f.contentY<=30,"ROLOU "+f.contentY)
            verify(maior<=24,"TRANCO "+maior)
        }
        function test_longo() {
            const a=p(1)
            for (let n of [0,4]) {
                if (n) c.fixas=["vender","caixa","clientes","trocas"]
                // A grade mudou debaixo do dedo: sem esperar a pausa, o segundo toque nem valia, e nada era conferido.
                passar(440); medir()
                const h=n?p(4):a, t=ponto(h), dedo=touchEvent(raiz)
                let segurou=0, quando=0
                const contar=()=>{ ++segurou; quando=Date.now() }
                h.longo.connect(contar)
                const inicio=Date.now()
                dedo.press(0,raiz,t.x,t.y).commit()
                // O segurar conta no relógio da parede. Se o computador parou na hora dele, ele chega na vez seguinte.
                wait(780); wait(20)
                compare(segurou,1,"SEGURAR")
                verify(quando-inicio>=550,"CEDO_DEMAIS "+(quando-inicio))
                dedo.release(0,raiz,t.x,t.y).commit()
                wait(30)
                h.longo.disconnect(contar)
                compare(segurou,1)
                compare(c.log,n?"":"Fpecas","LONGO")
                c.log=""
            }
        }
        function test_breve() {
            const a=p(5)
            verify(a.detalhe.visible && a.detalhe.text==="em breve")
            ponto(a); mouseClick(a); keyClick(Qt.Key_Return)
            N.ax(a,0); N.ax(a,1)
            // Também responde: quem recebe o pedido diz que ela chega numa próxima versão (02a §2.2).
            compare(c.log,("A"+a.item.id).repeat(4),"BREVE")
        }
        function modo(m) {
            Tema.tema=m.replace("_reduzido","")
            Tema.modoMovimento=m.endsWith("_reduzido")?"ligado":"desligado"
        }
        function test_cores() {
            for (let m of ["dely","dely_noite","cerejeira","cerejeira_noite","dely_reduzido"]) {
                modo(m); medir()
                for (let i of [0,1]) {
                    const a=p(i), v=foto(a)
                    for (let x of [62,135,b(i).x+20]) {
                        const fundo=N.pixel(v,x,8)
                        const estrela=x>150, cor=estrela?a.desenho.cor:a.titulo.color
                        const tinta=Tema.paletas.comporSobre(cor,fundo)
                        verify(fundo.a===1 && Tema.paletas.contraste(tinta,fundo)>=(estrela?3:4.5),"CONTRASTE "+m)
                    }
                }
                if (Tema.escuro) for (let a of [p(1),b(1)]) {
                    N.ax(a,2); medir()
                    const t=a.mapToItem(c,0,a.height/2)
                    compare(N.pixel(foto(c),t.x-1,t.y),Tema.foco,"ANEL")
                }
            }
        }
        function conferirDestaque(todas) {
            for (let i=0;i<c.grade.repetidor.count;i++) {
                const a=p(i), id=a.item.id, fixa=c.fixas.includes(id)
                compare(a.cheia,todas?fixa:id==="vender","CHEIA "+id)
                compare(a.desenho.nome,fixa?"estrelinhaCheia":"estrelinha","FIXADA "+id)
                if (fixa) verify(a.desenho.visible && a.desenho.opacity>0 && a.desenho.cor.a>0,"ESTRELINHA_CHEIA")
            }
        }
        // Refino de 19 e 20/12: cartão sem contorno, com a sombra do sistema e destacado do fundo.
        function test_refino() {
            for (let m of ["dely","dely_noite","cerejeira","cerejeira_noite","dely_reduzido"]) {
                modo(m); medir()
                for (let i of [0,1]) {
                    const a=p(i), s=a.superficie, v=foto(c), t=a.mapToItem(c,a.width/2,a.height)
                    verify(!!s && s.border.width===0,"CONTORNO "+m)
                    if (!a.cheia) compare(s.color,Tema.cartao,"CARTAO "+m)
                    verify(!Qt.colorEqual(N.pixel(v,t.x,t.y-4),N.pixel(v,t.x,t.y+11)),"FUNDO "+m)
                    verify(!Qt.colorEqual(N.pixel(v,t.x,t.y+2),N.pixel(v,t.x,t.y+11)),"SOMBRA "+m)
                }
            }
        }
        function test_destaque() {
            for (let ids of [[],["caixa","pecas"],["clientes","vender","pecas","caixa"]]) {
                c.fixas=ids
                medir()
                conferirDestaque(false)
            }
        }
        function test_semTroca() {
            for (let m of ["dely","cerejeira","dely_noite","cerejeira_noite"]) {
                modo(m)
                medir()
                let mudancas=0
                const contar=()=>++mudancas
                Tema.temaChanged.connect(contar)
                try {
                    function visitar(a) {
                        if (!a.visible || !a.enabled) return
                        if (a.width>0 && a.height>0) {
                            const t=a.mapToItem(c,a.width/2,a.height/2)
                            if (c.contains(t)) mouseClick(c,t.x,t.y)
                        }
                        for (let filho of a.children) visitar(filho)
                    }
                    visitar(c)
                    wait(20)
                    compare(mudancas,0,"TROCOU")
                } finally { Tema.temaChanged.disconnect(contar) }
            }
        }
        function test_galeria_data() { return FOTOS }
        function test_galeria(d) {
            modo(d.m); tamanho(d.x,d.y)
            if (d.n) c.fixas=["vender","pecas","caixa","clientes"].slice(0,d.n)
            c.grade.todas=d.todas
            medir()
            if (d.foco) verify(N.ax(b(1),2).foco)
            verify(N.limpo(c),"SELETOR")
            compare(c.lua.status,Image.Ready)
            compare(c.ramo.status,Image.Ready)
            verify(c.lua.source.toString().includes(Tema.roxo?"lua-florida":"marca-dely"))
            compare(c.ramo.visible,Tema.roxo && !Tema.fino)
            compare(Tema.movimentoReduzido,d.m==="dely_reduzido")
            conferirDestaque(d.todas)
            wait(60)
            if (d.arq) verify(N.salvar(foto(c),d.arq))
        }
    }
}
"""
ICONES=r"""import QtQuick
import QtTest
import rustinho
Item {
    id: r
    width: 400; height: 220
    Icone { id: novo; tamanho: 144; nome: "estrela"; cor: "#c03384" }
    IconeBase { id: base; x: 180; tamanho: 144; cor: novo.cor }
    TestCase {
        name: "Icones"
        when: windowShown
        function gravar(a) {
            let v=null
            verify(a.grabToImage(x=>v=N.copiar(x)))
            tryVerify(()=>!!v)
            return v
        }
        function test_cheio() {
            novo.nome="estrela"
            wait(80)
            compare(novo.porProcessador,SOFTWARE)
            const v=gravar(novo)
            for (let x of [68,72,76]) compare(N.pixel(v,x,72),novo.cor,"CHEIO")
        }
        function cleanup() { novo.nome="estrela" }
        function test_antigos() {
            for (let nome of ICONES) {
                base.nome=novo.nome=nome
                wait(35)
                verify(N.igual(gravar(base),gravar(novo)),"ANTIGO "+nome)
            }
        }
    }
}
"""
import json,os,shutil,subprocess as sp,sys,tempfile
from pathlib import Path

MODOS=["dely","dely_noite","cerejeira","cerejeira_noite","dely_reduzido"]

def fotos(out):
    for m in MODOS:
        for tag,x,y,n,todas,foco in [(f"{m}_{x}x{y}",x,y,0,False,False) for x,y in
                [(1280,760),(900,760),(900,500),(320,700)]]+[
                (m+"_"+k,1280,760,n,k=="a1",k=="foco_estrela") for k,n in
                ([("4fixadas",4)] if m=="dely" else [])+
                ([("a1",2),("a2",2)] if m in ("dely","cerejeira") else [])+
                ([("foco_estrela",0)] if m.endswith("_noite") else [])]:
            yield dict(tag=tag,m=m,x=x,y=y,n=n,todas=todas,foco=foco,arq=str(out/(tag+".png")) if out else "")

def compilar(d,cpp,qt):
    (d/"inicio.cpp").write_text(cpp)
    (d/"CMakeLists.txt").write_text("""cmake_minimum_required(VERSION 3.21)
project(inicio LANGUAGES CXX)
set(CMAKE_AUTOMOC ON)
set(CMAKE_CXX_STANDARD 17)
find_package(Qt6 REQUIRED COMPONENTS Quick QuickTest)
if(NOT TARGET Qt6::GuiPrivate)
    find_package(Qt6GuiPrivate REQUIRED)
endif()
add_executable(inicio inicio.cpp)
target_link_libraries(inicio PRIVATE Qt6::Quick Qt6::QuickTest Qt6::GuiPrivate)
""")
    for cmd in [["cmake","-S",".","-B","build","-DQt6_DIR="+qt["QT_INSTALL_LIBS"]+"/cmake/Qt6",
                 "-DCMAKE_PREFIX_PATH="+qt["QT_INSTALL_PREFIX"]],
                ["cmake","--build","build"]]:
        sp.run(cmd,cwd=d,check=True,timeout=150)

def montar(r,d,cena,out,base):
    m=d/"rustinho"
    m.mkdir(exist_ok=True)
    fontes={p.stem:p.read_text() for p in (r/"app/qml").glob("*.qml")}
    fontes.update({k:(r/"app/base"/(k+".qml")).read_text() for k in ["Tema","Paleta019","ServicosDaTela"]})
    fontes["Api"]="pragma Singleton\nimport QtQuick\nQtObject {}\n"
    fontes["IconeBase"]=base
    linhas=["module rustinho"]
    for k,v in fontes.items():
        (m/(k+".qml")).write_text(v.replace("qrc:/qt/qml/rustinho/",(r/"app").as_uri()+"/"))
        linhas.append(("singleton " if k in ("Tema","Api","ServicosDaTela") else "")+k+" 1.0 "+k+".qml")
    (m/"qmldir").write_text("\n".join(linhas)+"\n")
    (d/"Cena.qml").write_text(cena)
    (d/"tst_e.qml").write_text(TESTE.replace("FOTOS",json.dumps(list(fotos(out)))))
    nomes=json.loads(cena.split("property var itens: ")[1].splitlines()[0])
    for gl in (0,1):
        (d/f"tst_i{gl}.qml").write_text(ICONES.replace("SOFTWARE",str(not gl).lower()).replace("ICONES",json.dumps([i["icone"] for i in nomes])))

OLHO=r"""
import QtQuick
import QtTest
import rustinho
Item {
    width: 160; height: 100
    Olho { id: o; x: 50; y: 25 }
    TestCase {
        name: "Icones"
        when: windowShown
        function test_olho() {
            const tema=Tema.tema, salvo=Tema.oculto
            try {
                const p=findChild(o,"pilulaDoOlho")
                const i=o.children.find(v=>v.nome==="olho")
                for (let m of ["dely","dely_noite","cerejeira","cerejeira_noite"]) {
                    Tema.tema=m
                    for (let fechado of [true,false]) {
                        Tema.oculto=fechado
                        wait(25)
                        const cereja=m.startsWith("cerejeira")
                        const fundo=cereja?(fechado?"#8C1343":"#FBBFD3"):fechado?"#52217A":"#B97BE8"
                        const tinta=cereja?(fechado?"#FDCED9":"#5D0F29"):fechado?"#DAB0FC":"#4D1582"
                        verify(Qt.colorEqual(p.degrade[1],fundo),"COR_OLHO "+m)
                        verify(i.visible && Qt.colorEqual(i.cor,tinta),"TINTA_OLHO "+m)
                        verify(Tema.paletas.contraste(i.cor,p.degrade[1])>=3,"CONTRASTE_OLHO")
                        compare(findChild(o,"riscoDoOlho").visible,fechado)
                    }
                }
            } finally { Tema.tema=tema; Tema.oculto=salvo }
        }
    }
}
"""

def prova(d,v,arq="e",caso="",marca="",rep=False):
    gl=arq=="i1"
    e=dict(os.environ,QT_QPA_PLATFORM="offscreen",QT_QUICK_BACKEND="software",
           QT_SCALE_FACTOR="1",QML_DISABLE_DISK_CACHE="1",QSG_RENDER_LOOP="basic")
    cmd=[d/"build/inicio","-import",d,"-input",d/f"tst_{arq}.qml"]
    if gl:
        e.pop("QT_QUICK_BACKEND")
        e.update(QT_QPA_PLATFORM="xcb",QSG_RHI_BACKEND="opengl",LIBGL_ALWAYS_SOFTWARE="1",
                 GALLIUM_DRIVER="llvmpipe",QSG_INFO="1",MESA_SHADER_CACHE_DISABLE="true")
        cmd=["xvfb-run","-a",*cmd]
    if caso: cmd.append(("E1" if arq=="e" else "Icones")+"::test_"+caso)
    p=sp.run(cmd,cwd=d,env=e,stdout=sp.PIPE,stderr=sp.STDOUT,text=True,errors="replace",timeout=60 if marca else 240)
    s=p.stdout
    print(s,flush=True)
    with (d/("mutantes.log" if marca else "bateria.log")).open("a") as log: log.write(s)
    erros=[l for l in s.splitlines() if l.startswith("FAIL!")]
    ok=("Qt "+v in s and "0 skipped" in s and "QWARN" not in s and "QFATAL" not in s
        and (not gl or "llvmpipe" in s.lower()) and (not rep or "REPETIDAS_OK 10" in s))
    if marca:
        ok=ok and p.returncode==1 and len(erros)==1 and marca in erros[0] and "1 failed" in s
    else:
        ok=ok and p.returncode==0 and not erros and "0 failed" in s and "::test_" in s
        if arq=="e": ok=ok and s.count("REPETIDAS_OK")==12 and s.count("::test_galeria(")==27
    if not ok: raise RuntimeError(("mutante vivo ou inconclusivo",caso,marca,v))

if __name__=="__main__":
    import runpy
    r=Path(sys.argv[1]).resolve()
    t=r/"app/testes"
    q=Path(os.environ["RUSTINHO_QMLTESTRUNNER"]).with_name("qmake")
    qt=dict(l.split(":",1) for l in sp.check_output([os.environ.get("QMAKE",str(q)),"-query"],text=True).splitlines())
    with tempfile.TemporaryDirectory() as temp:
        d=Path(temp)
        compilar(d,(t/"inicio.cpp").read_text(),qt)
        montar(r,d,runpy.run_path(t/"inicio019/galeria_inicio019.py")["cena"](r),None,(r/"app/qml/Icone.qml").read_text())
        prova(d,qt["QT_VERSION"])
