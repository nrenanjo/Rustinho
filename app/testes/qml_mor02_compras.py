"""Compras na janela real, com respostas sintéticas e sem abrir XML."""
from pathlib import Path
import os
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada

API = bancada.API.replace("    function esquecer(canal) {}", """
    function esquecer(canal) {}
    signal conferirConsultas()
    function gravarDemorado(cmd, d, aviso, terminar, chave) {
        const r = responder(cmd,d)
        Qt.callLater(() => terminar(r))
    }
""")
SISTEMA = bancada.SISTEMA.replace("    function fazendo()", "    signal salvou(int numero, string resposta)\n    function movimento_reduzido_sistema() { return false }\n    function fazendo()")
CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: prova
    when: windowShown
    name: "Compras016"
    property var w: null
    property var t: null
    property var fila
    property var estado
    property var salvos
    property var notas
    function ok(x) {return {ok:true,dados:JSON.parse(JSON.stringify(x))}}
    function procurar(i, fn) {
        if (!i || fn(i)) return i
        for (const f of i.children) {
            const r = procurar(f,fn)
            if (r) return r
        }
        return null
    }
    function pilha() {return procurar(w.contentItem,i => i.depth !== undefined && typeof i.pop === "function")}
    function pedidos(cmd) {return Api.chamados.filter(p => p.cmd === cmd).map(p => p.dados)}
    function init() {
        fila = {arquivos:[],notas:[],recusados:[]}
        estado = null
        salvos = []
        notas = []
        Api.chamados = []
        Tema.tema = "dely"
        Tema.oculto = false
        Api.respostas = {
            menu:ok({todos:[]}),trabalho_listar:ok([]),avisos_do_dia:ok([]),
            produtos_buscar:ok({itens:[],total:0,temMais:false}),
            permissao:ok({pode:true}),
            compras_listar:() => ok(notas),
            compras_contagem:ok({aguardandoAutorizacao:0,negadas:0}),
            compras_espera:() => ok(fila),
            compras_espera_guardar:() => ok({}),
            compras_espera_nota:d => ok(Object.assign({},fila.notas.find(n=>n.id===d.id),{itens:[],aviso:"Falta teste.xml"})),
            compras_espera_tirar:d => {
                fila.notas=fila.notas.filter(n=>!(d.notas||[]).includes(n.id))
                fila.arquivos=fila.arquivos.filter(a=>!(d.arquivos||[]).includes(a.caminho))
                if(d.recusados) fila.recusados=[]
                return ok(fila)
            },
            compra_importar:d => ok({compras:[],conflitos:[],erros:[]}),
            lembranca_ler:d => ok({de:"u1",estado:!estado ? null
                : d.tela==="TelaCompras" ? {filtro:estado.filtro,compra:estado.compra}
                : d.tela==="busca/TelaCompras" ? {textos:{["compras/"+estado.filtro]:estado.busca},vistas:{compras:estado.filtro}}
                : null}),
            lembranca_guardar:d => {
                if(d.tela==="TelaCompras") salvos.push(d.estado)
                return ok({guardado:true})
            }
        }
        const c=Qt.createComponent("rustinho/Main.qml")
        compare(c.status,Component.Ready,c.errorString())
        w=c.createObject(null)
        w.showNormal()
        w.width=1366
        w.height=768
        Api.esperaTerminou()
        w.estado={usuario:{id:"u1",nome:"Ana",gerente:true},loja:"Loja",caixa:"Um"}
        Api.respostas.estado=() => ok(Object.assign({},w.estado,{tema:"dely"}))
        verify(w.trocarPara("TelaPecas"))
        tryVerify(()=>!pilha().busy)
    }
    function cleanup() {
        tryVerify(()=>!pilha().busy)
        w.visible=false
        w.destroy()
        wait(30)
    }
    function abrir(props) {
        w.abrir("TelaCompras",props||{})
        tryVerify(()=>!pilha().busy)
        t=pilha().currentItem
        compare(t.nomeNaNavegacao,"Compras")
        tryVerify(()=>t.buscou)
    }
    // 023: a lista mora numa janelinha, que o botão da frase abre.
    // O nome da tela que abre a janelinha e, dentro dela, o botão com um destes textos.
    function naJanelinha(botao, ...textos) {
        const b=procurar(t,i=>i.objectName===botao)
        verify(!!b && b.visible,botao)
        b.clicked()
        let achado=null
        tryVerify(()=>!!(achado=procurar(w.Overlay.overlay,i=>textos.includes(i.text) && i.tipo!==undefined && i.visible)),2000,textos.join())
        return achado
    }
    function test_importar() {
        abrir()
        t.importar(["/teste/abc.xml"])
        tryCompare(pedidos("compra_importar")[0],"guardarEspera",true,500)
        passar(120)
        compare(pedidos("compra_importar").length,1)
        const ordem=Api.chamados.map(p=>p.cmd)
        compare(pedidos("compras_espera_guardar").length,1)
        verify(ordem.indexOf("compras_espera_guardar")<ordem.indexOf("compra_importar"))
    }
    function test_pec03_compra_mostra_inativa_sem_escolher_sozinha() {
        abrir()
        Api.respostas.compra_importar=d => {
            if (d.fornecedoresEscolhidos && d.fornecedoresEscolhidos.teste === "f2")
                return ok({compras:[],conflitos:[],erros:[]})
            return ok({fornecedoresConferir:[{documento:"teste", nome:"Fornecedor da nota", fichas:[
                {id:"f1",nome:"Ficha antiga",codigo:"1",ativo:false},
                {id:"f2",nome:"Ficha atual",codigo:"2",ativo:true}
            ]}]})
        }
        const item = nome => procurar(w.contentItem.Overlay.overlay, i => i.objectName===nome && i.visible)
        t.importar(["/teste/abc.xml"])
        tryVerify(()=>!!item("opcao_1"),2000)
        verify(!item("opcao_0").enabled)
        verify(item("opcao_0").text.toLowerCase().includes("inativa"))
        verify(!item("opcao_1").checked)
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!item("opcao_1"))
        compare(pedidos("compra_importar").length,1)
        compare(pedidos("compras_espera_tirar").length,0)
        t.importar(["/teste/abc.xml"])
        tryVerify(()=>!!item("opcao_1"),2000)
        passar(400)
        mouseClick(item("opcao_1"))
        tryVerify(()=>pedidos("compra_importar").length===3)
        compare(pedidos("compra_importar")[2].fornecedoresEscolhidos.teste,"f2")
        compare(pedidos("compra_importar")[2].caminhos,["/teste/abc.xml"])
    }
    function test_pec03_teclado_pula_inativas_nos_dois_sentidos_e_conclui_duas_escolhas() {
        abrir()
        const fichas = [false,true,false,true,false].map((ativa, i) =>
            ({id:"id"+i,nome:"Fornecedor de teste com nome suficiente para uma coluna",codigo:"F"+i,ativo:ativa}))
        Api.respostas.compra_importar = d => d.fornecedoresEscolhidos?.segundo
            ? ok({compras:[],conflitos:[],erros:[]})
            : ok({fornecedoresConferir:["primeiro","segundo"].map(doc =>
                ({documento:doc,nome:doc,fichas:fichas}))})
        const item = i => procurar(w.contentItem.Overlay.overlay, c => c.objectName==="opcao_"+i && c.visible)
        const focar = i => tryVerify(() => !!item(i)?.activeFocus,2000,"Foco na ficha "+i)
        t.importar(["/teste/primeiro.xml","/teste/segundo.xml"])
        focar(1)
        keyClick(Qt.Key_Down)
        focar(3)
        keyClick(Qt.Key_Up)
        focar(1)
        keyClick(Qt.Key_End)
        focar(3)
        keyClick(Qt.Key_Return)
        focar(1)
        compare(pedidos("compra_importar").length,1)
        keyClick(Qt.Key_Return)
        tryVerify(()=>pedidos("compra_importar").length===2)
        compare(pedidos("compra_importar")[1].fornecedoresEscolhidos,{primeiro:"id3",segundo:"id1"})
    }
    function test_pec03_fichas_iguais_mostram_origem_e_referencia_sem_confundir_a_escolha() {
        abrir()
        const fichas = ["aaaa12345678", "bbbb12345678", "cccc12345678"].map((id,i) => ({
            id:id, nome:"Fornecedor", codigo:"", ativo:true, municipio:"Cidade",
            caixa:i===0?"Balcão":"Oficina", criadoEm:"2026-12-10T12:00:00Z"
        }))
        Api.respostas.compra_importar = d => d.fornecedoresEscolhidos?.teste
            ? ok({compras:[],conflitos:[],erros:[]})
            : ok({fornecedoresConferir:[{documento:"teste",nome:"Fornecedor",fichas:fichas}]})
        t.importar(["/teste/iguais.xml"])
        const item = i => procurar(w.contentItem.Overlay.overlay, c => c.objectName==="opcao_"+i && c.visible)
        tryVerify(()=>!!item(2),2000)
        verify(item(0).text.includes("Balcão") && item(1).text.includes("Oficina"))
        verify(item(1).text.includes("2026") && item(2).text.includes("2026"))
        verify(item(1).text !== item(2).text)
        verify(item(1).Accessible.name !== item(2).Accessible.name)
        verify(!item(2).checked)
        passar(410)
        mouseClick(item(2))
        tryVerify(()=>pedidos("compra_importar").length===2)
        compare(pedidos("compra_importar")[1].fornecedoresEscolhidos.teste,fichas[2].id)
    }
    function test_erro_transitorio() {
        fila.recusados=["antigo.xml"]
        Api.respostas.compra_importar={ok:false,erro:"O arquivo sumiu."}
        abrir()
        t.importar(["/teste/novo.xml"])
        tryVerify(()=>String(t.errosImportacao).includes("novo.xml"))
        naJanelinha("botaoVerMotivos","Tirar da lista").clicked()
        compare(pedidos("compras_espera_tirar").length,0)
        compare(t.errosImportacao,["antigo.xml"])
    }
    function test_guardar_falhou_nao_comeca_o_lote() {
        Api.respostas.compras_espera_guardar={ok:false,erro:"Sem espaço."}
        abrir()
        t.importar(["/teste/a.xml"])
        compare(pedidos("compra_importar").length,0)
    }
    function test_sair_voltar() {
        fila.arquivos=[{caminho:"/teste/fila.xml",nome:"fila.xml",sumiu:false}]
        abrir()
        compare(t.pendentes,["/teste/fila.xml"])
        pilha().pop()
        tryVerify(()=>!pilha().busy)
        abrir()
        compare(pedidos("compras_espera_tirar").length,0)
        compare(t.pendentes,["/teste/fila.xml"])
        compare(pedidos("compra_importar").length,0)
    }
    function test_arquivos() {
        fila.arquivos=[{caminho:"/teste/existe.xml",nome:"existe.xml",sumiu:false},
                       {caminho:"/teste/sumiu.xml",nome:"sumiu.xml",sumiu:true}]
        abrir()
        compare(t.pendentes.length,1)
        compare(t.arquivosSumidos,["sumiu.xml"])
        compare(pedidos("compra_importar").length,0)
        const botao=naJanelinha("botaoVerArquivosQueEsperam","Desistir","Tirar da lista")
        verify(!!botao)
        botao.clicked()
        compare(pedidos("compras_espera_tirar")[0].arquivos.length,2)
        compare(t.pendentes.length,0)
        compare(pedidos("trabalho_concluir").length,0)
    }
    function test_nota() {
        fila.notas=[{id:"n",arquivo:"teste.xml",numero:"1",arquivos:["teste.xml"]}]
        fila.recusados=["recusado.xml"]
        abrir()
        compare(t.naoImportadas.length,1)
        compare(t.errosImportacao.length,1)
        compare(pedidos("compras_espera_nota").length,0)
        t.verNota(t.naoImportadas[0])
        compare(pedidos("compras_espera_nota")[0].id,"n")
        t.descartarNaoImportada(t.naoImportadas[0])
        compare(pedidos("compras_espera_tirar")[0].notas[0],"n")
        compare(t.errosImportacao.length,1)
        compare(t.naoImportadas.length,0)
        naJanelinha("botaoVerMotivos","Tirar da lista").clicked()
        compare(pedidos("compras_espera_tirar")[1].motivosVistos,["recusado.xml"])
    }
    function test_p1_volta_da_guia_mantem_caminhos_ausentes_ate_desistir() {
        const a = {nome:"a.xml", caminho:"/teste/a.xml", sumiu:false}
        const b = {nome:"b.xml", caminho:"/teste/b.xml", sumiu:false}
        fila.arquivos=[a,b]
        abrir()
        b.sumiu=true
        t.voltouDaGuia(true)
        compare(t.pendentes,[a.caminho])
        compare(t.arquivosDaEspera,[a.caminho,b.caminho])
        compare(t.arquivosSumidos,[b.nome])
        a.sumiu=true
        t.voltouDaGuia(true)
        compare(t.pendentes,[])
        compare(t.arquivosSumidos,[a.nome,b.nome])
        verify(!procurar(t,i=>i.objectName==="botaoImportarAgora").visible)
        compare(pedidos("compra_importar").length,0)
        naJanelinha("botaoVerArquivosQueEsperam","Desistir","Tirar da lista").clicked()
        compare(pedidos("compras_espera_tirar")[0].arquivos,[a.caminho,b.caminho])
        verify(!procurar(t,i=>i.objectName==="faixaEsperandoImportar").visible)
    }
    function test_todos_sumiram() {
        fila.arquivos=[{nome:"ausente.xml",caminho:"/teste/ausente.xml",sumiu:true}]
        abrir()
        compare(t.pendentes.length,0)
        compare(t.arquivosSumidos,["ausente.xml"])
        verify(procurar(t,i=>i.objectName==="faixaEsperandoImportar").visible)
        verify(!procurar(t,i=>i.objectName==="botaoImportarAgora").visible)
        compare(pedidos("compra_importar").length,0)
        const desistir=naJanelinha("botaoVerArquivosQueEsperam","Desistir","Tirar da lista")
        verify(!!desistir)
        desistir.clicked()
        compare(pedidos("compras_espera_tirar")[0].arquivos,["/teste/ausente.xml"])
        verify(!procurar(t,i=>i.objectName==="faixaEsperandoImportar").visible)
    }
    function test_p1_lote_misto_distingue_as_notas_recusadas_das_importadas() {
        const c={id:"n",numero:"1",arquivo:"outra.xml",arquivos:["outra.xml"],emitenteNome:"Fornecedor"}
        fila.notas=[c]
        abrir()
        Api.respostas.compra_importar=()=>ok({compras:[{id:"a"},{id:"b"}],conflitos:[c],erros:[],pecasCadastradas:1})
        t.importar(["/teste/a.xml","/teste/b.xml","/teste/outra.xml"])
        // 023: o resumo vai ao abismo, com as que entraram e a que ficou de fora; a tela guarda a que espera uma decisão.
        const f=w.avisosDoAbismo
        tryCompare(f,"texto","2 notas importadas. 1 peça nova. 1 nota é de outro CNPJ e não entrou.")
        const aviso=procurar(t,i=>i.objectName==="faixaNotasDeOutroCnpj")
        verify(aviso.visible)
        compare(aviso.frase,"1 nota é de outro CNPJ.")
        compare(t.naoImportadas.length,1)
    }
    function test_avisa_conflito_novo_so_na_importacao() {
        const c={id:"n",chave:"n",numero:"1",serie:"1",arquivo:"a.xml",arquivos:["a.xml"],emissao:"",
                 emitenteNome:"Fornecedor",emitenteDocumento:"",destinatarioNome:"Outra loja",destinatarioDocumento:"",
                 lojaDocumento:"",lojaNome:"Loja",total:"",itens:[]}
        abrir()
        Api.respostas.compra_importar=()=>{
            fila.notas=[c]
            return ok({compras:[],conflitos:[c],erros:[]})
        }
        t.importar(["/teste/a.xml"])
        tryVerify(()=>t.naoImportadas.length===1)
        tryVerify(()=>!!procurar(w.Overlay.overlay,i=>i.visible && (i.titulo==="CNPJ da nota é diferente" ||
                   String(i.text).indexOf("CNPJ da nota é diferente")>=0)),1200)
    }
    function test_falha_de_retirada_conserva_lista() {
        fila.notas=[{id:"n",arquivo:"a.xml",numero:"1",arquivos:["a.xml"]}]
        abrir()
        Api.respostas.compras_espera_tirar={ok:false,erro:"Não foi possível guardar"}
        t.descartarNaoImportada(t.naoImportadas[0])
        compare(t.naoImportadas.length,1)
        verify(!w.avisosDoAbismo.texto.includes("descartada"), "disse que descartou, e não descartou")
    }
    function test_busca() {
        estado={busca:"rolamento",filtro:"rascunho",compra:"b"}
        notas=[{id:"a",situacao:"rascunho"},{id:"b",situacao:"rascunho"}]
        abrir()
        const lista=procurar(t,i=>i.objectName==="listaDeCompras")
        compare(pedidos("compras_listar")[0].texto,"rolamento")
        compare(t.filtro,"rascunho")
        compare(lista.currentIndex,1)
        lista.currentIndex=0
        passar(850)
        compare(Object.keys(salvos[salvos.length-1]).sort().join(","),"compra,filtro")
        compare(salvos[salvos.length-1].compra,"a")
    }
    function test_filtro_do_assistente() {
        estado={busca:"rolamento",filtro:"rascunho",compra:"b"}
        abrir({filtro:"prontas"})
        compare(t.filtro,"prontas")
        compare(pedidos("compras_listar")[0].texto,"")
    }
    function test_rascunho() {
        fila.arquivos=[{caminho:"/teste/n.xml",nome:"n.xml",sumiu:false}]
        w.abrirTelaDoTrabalho({resumo:{tipo:"importacao",alvoId:"compras"},estado:{}},"")
        tryVerify(()=>!pilha().busy)
        compare(pilha().currentItem.nomeNaNavegacao,"Compras")
        compare(pedidos("compra_importar").length,0)
    }
}
"""
if __name__ == "__main__":
    raiz = Path(__file__).resolve().parents[2]
    extras = {"Sistema": SISTEMA}
    if os.environ.get("MUTAR_FILA") == "1":
        tela = (raiz / "app/qml/TelaCompras.qml").read_text()
        assert "guardarEspera: true" in tela
        extras["TelaCompras"] = tela.replace("guardarEspera: true", "guardarEspera: false")
    if os.environ.get("MUTAR_FILA") == "2":
        tela = (raiz / "app/qml/TelaCompras.qml").read_text()
        alvo = "    StackView.onActivated: {"
        assert tela.count(alvo) == 1
        extras["TelaCompras"] = tela.replace(
            alvo, "    StackView.onDeactivated: tela.tirarDaEspera({arquivos:tela.arquivosDaEspera})\n" + alvo
        )
    raise SystemExit(bancada.rodar(raiz, CENA, api=API, extras=extras, tempo=150))
