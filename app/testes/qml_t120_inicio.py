#!/usr/bin/env python3
"""T120. Busca universal com a janela real e respostas sob controle do teste."""
import json
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path.insert(0, str(AQUI))
import qml_024_inicio_novo as inicio  # noqa: E402

API = inicio.loja.API.replace("function consultar() {}", """
    property var fila: []
    function consultar(canal, comando, d, depois) {
        if (comando === "busca_universal")
            fila = fila.concat([{canal, comando, d, depois}])
    }
""")
BASE, MARCO, _ = inicio.CENA.partition("    // ---- busca ----")
assert MARCO and API != inicio.loja.API
CENA = BASE.replace('name: "InicioNovo024"', 'name: "InicioT120"') + """
    property bool livre: false
    function abrir(acesso) {
        livre = !!acesso
        Api.fila = []
        Api.respostas.produto_abrir = d => ({ok:true,dados:{
            id:d.id,nome:"Peça",tipo:"produto",codigo:"ABC-0012",unidade:"PC",ativo:true,
            codigoBarras:"",codigoOriginal:"",marca:"",categoria:"",verCustos:false,precos:[],
            estoqueInicial:"",estoqueMinimo:"",local:"",ncm:"",cest:"",csosn:"102",origem:0,
            precoAberto:false,codigoAviso:"",custo:"",tributacao:"",monofasico:false,anpCodigo:"",anpDescricao:"",
            variacao:"",variacoes:[],ofertaPreco:"",ofertaAte:"",peso:"",observacoes:"",
            descontoMaximo:"",comissao:"",aplicacoes:[],equivalentes:[],fornecedores:[]}})
        Api.respostas.permissao = d => ({ok:true, dados:{pode:d.acao !== "financeiro" || livre}})
        inicio()
        verify(t.universal !== undefined, "T120_AUSENTE")
        return t.universal
    }
    function receber(n, q, dados) {
        const v = Api.fila.filter(x => x.d.lista === n && x.d.busca === q)
        verify(v.length > 0, "FALTOU " + n + " " + q)
        v[v.length-1].depois(dados === false ? {ok:false} : {ok:true,dados:dados})
    }
    function resposta(nome) {
        return {total:8, itens:[1,2,3,4,5].map(i => ({id:"t"+i,titulo:nome+i,detalhe:"Referência"}))}
    }
    function escrever(q) {
        campo().entrada.text = q
        tryVerify(() => Api.fila.some(p => p.d.busca === q))
    }
    function test_ir_para_nome_e_volta_data() {
        return [
            {tag:"etiquetas", termo:"etiquetas", titulo:"Etiquetas", destino:"TelaEtiquetas"},
            {tag:"sangria", termo:"sangria", titulo:"Sangria", destino:"TelaCaixa"},
            {tag:"pecas", termo:"pecas", titulo:"Peças", destino:"TelaPecas"},
            {tag:"corretor", termo:"corretor configuracoes", titulo:"Corretor", destino:"TelaConfiguracoes"}
        ]
    }
    function test_ir_para_nome_e_volta(d) {
        const u=abrir(false)
        Api.respostas.etiquetas_opcoes = {ok:true,dados:{modelo:"33",inicio:1,barras:true,loja:false,
            modelos:[{id:"33",nome:"Folha com 33",detalhe:"3 por 11",colunas:3,linhas:11}]}}
        escrever(d.termo)
        for (const k of u.ligadas) receber(k,d.termo,{total:0,itens:[]})
        const atalho=()=>findChild(t,"resultado_irpara_0")
        tryVerify(()=>!!atalho() && aVista(atalho()),1500,"IR_PARA_AUSENTE")
        verify(atalho().nomeDaLinha.includes(d.titulo))
        verify(!aVista(findChild(t,"nenhumResultadoInicio")))
        if (d.tag==="sangria") {
            keyClick(Qt.Key_Down)
            tryVerify(()=>atalho().activeFocus)
            keyClick(Qt.Key_Return)
        } else if (d.tag==="etiquetas") {
            keyClick(Qt.Key_Return)
        } else {
            mouseClick(atalho())
        }
        tryVerify(()=>naTela(d.destino))
        if (d.tag==="corretor") compare(atual().secao,"corretor")
        verify(!Api.chamados.some(p=>/^(caixa_sangria|caixa_movimento|imprimir|etiquetas_imprimir|config_salvar)$/.test(p.cmd)))
        tryVerify(()=>!pilha().busy)
        keyClick(Qt.Key_Escape)
        tryVerify(()=>naTela("TelaInicio") && !pilha().busy && aVista(t))
        compare(campo().texto,d.termo)
    }
    function test_ir_para_backup_pede_permissao() {
        const u=abrir(false)
        Api.respostas.permissao = d => ({ok:true,dados:{pode:d.acao!=="backup" && d.acao!=="financeiro"}})
        escrever("backup")
        const linha=findChild(t,"resultado_irpara_0")
        verify(linha && aVista(linha),"BACKUP_AUSENTE")
        mouseClick(linha)
        tryVerify(()=>w.temJanelinhaAberta && !!w.janelinhaDoVao)
        verify(naTela("TelaInicio"))
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!w.temJanelinhaAberta)
        verify(naTela("TelaInicio"))
        compare(campo().texto,"backup")
        verify(!Api.chamados.some(p=>p.cmd==="backup_fazer"||p.cmd==="backup_restaurar"))
    }
    function test_ir_para_retorno_so_atalhos() {
        tamanho(420,480)
        const u=abrir(false)
        for (const k of u.ligadas.slice()) u.alternar(k)
        campo().entrada.text="caixa"
        const linha=()=>findChild(t,"resultado_irpara_0")
        const f=findChild(t,"gradeDoInicio").rolagem
        tryVerify(()=>!!linha() && aVista(linha()) && f.contentHeight-f.height>50)
        wait(80)
        const antes=f.contentHeight-f.height
        f.contentY=antes
        compare(u.pendentes,0)
        mouseClick(linha())
        tryVerify(()=>naTela("TelaCaixa") && !pilha().busy)
        keyClick(Qt.Key_Escape)
        tryVerify(()=>naTela("TelaInicio") && !pilha().busy && !!linha() && aVista(linha()))
        tryVerify(()=>Math.abs(f.contentY-antes)<2 && t.posicaoDeVolta<0,1600,"ROLAGEM_DOS_ATALHOS")
        compare(campo().texto,"caixa")
    }
    function test_ir_para_sem_lista_e_codigo_exato() {
        const u=abrir(false)
        for (const k of u.ligadas.slice()) u.alternar(k)
        campo().entrada.text="sangria"
        tryVerify(()=>!!findChild(t,"resultado_irpara_0"),1500,"IR_SEM_LISTAS")
        keyClick(Qt.Key_Return)
        receber("pecas","sangria",{total:1,exato:"cod",itens:[{id:"cod",titulo:"Peça"}]})
        tryVerify(()=>naTela("TelaPeca") && atual().produtoId==="cod")
    }
    function test_pilulas_filtro_sem_texto_e_pecas_desligada() {
        const u=abrir(false)
        u.alternar("pecas")
        const m=findChild(t,"lista_minimo")
        verify(!!m,"FILTRO_MINIMO")
        mouseClick(m)
        tryVerify(()=>Api.fila.length===1)
        compare(Api.fila[0].d.filtros.join(","),"minimo")
        compare(Api.fila[0].d.busca,"")
        compare(Api.fila[0].d.lista,"pecas")
        Api.fila[0].depois({ok:true,dados:resposta("Mínimo")})
        tryVerify(()=>u.blocos.length===1)
        verify(!findChild(t,"gradeDoInicio").visible)
        mouseClick(findChild(t,"lista_sem"))
        tryVerify(()=>u.filtros.length===2)
        tryVerify(()=>Api.fila.some(p=>p.d.filtros?.length===2))
        verify(!u.emBlocos)
        const op=findChild(t,"modoFiltrosInicio")
        verify(op && op.visible)
        op.escolhido("blocos")
        tryCompare(u,"emBlocos",true)
        tryVerify(()=>Api.fila.filter(p=>p.d.filtros?.length===1).length===3)
        const pedidos=Api.fila.slice(-2)
        compare(pedidos.map(p=>p.d.filtros[0]).join(","),"minimo,sem")
        for (const p of pedidos.slice().reverse()) p.depois({ok:true,dados:resposta(p.d.filtros[0])})
        compare(u.blocos.map(b=>b.lista).join(","),"minimo,sem")
        u.alternar("pecas")
        escrever("porca")
        tryVerify(()=>Api.fila.filter(p=>p.d.busca==="porca" && p.d.lista==="pecas").length===3)
        for (const p of Api.fila.filter(p=>p.d.busca==="porca" && p.d.lista==="pecas"))
            p.depois({ok:true,dados:resposta("Porca")})
        compare(u.blocos.map(b=>b.lista).join(","),"pecas,minimo,sem")
        keyClick(Qt.Key_Escape)
        tryCompare(campo(),"texto","")
        compare(u.filtros.length,0)
        verify(findChild(t,"gradeDoInicio").visible)
    }
    function test_pilulas_mover_teclado_lembrar_e_repor() {
        const u=abrir(false)
        const b=findChild(t,"lista_pecas")
        b.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Right,Qt.AltModifier)
        tryVerify(()=>u.alvos[0]==="oficina")
        tryVerify(()=>findChild(t,"lista_pecas").activeFocus)
        compare(u.alvos[1],"pecas")
        u.alternar("clientes")
        u.alternar("sem")
        const salvos=()=>pedidos("lembranca_guardar").filter(p=>p.tela==="TelaInicio/listas")
        tryVerify(()=>salvos().length>0)
        const estado=salvos().pop().estado
        compare(estado.ordem[0],"oficina")
        verify(estado.ligadas.includes("clientes"))
        compare(Object.keys(estado).sort().join(","),"ligadas,ordem")
        verify(!estado.ligadas.includes("sem"))
        const botao=findChild(t,"ordemPadraoInicio")
        verify(!!botao && botao.visible)
        mouseClick(botao)
        tryCompare(u,"ordem",u.padrao)
        verify(u.ligadas.includes("clientes"))
        u.repor(estado)
        compare(u.alvos[0],"oficina")
        compare(u.filtros.length,0)
        u.repor({ordem:["sem","sem","inventada"],ligadas:["pagar","cheques","clientes"]})
        compare(u.ordem.length,u.padrao.length)
        compare(u.ligadas.join(","),"clientes")
        u.ordemPadrao()
        compare(salvos().pop().estado.ligadas.join(","),"clientes")
    }
    function test_pilulas_arrastar_entre_linhas_sem_alternar() {
        tamanho(620,760)
        const u=abrir(false)
        const a=findChild(t,"lista_pecas")
        const destino=findChild(t,"lista_receber")
        tryVerify(()=>destino.y>a.y)
        const p=destino.mapToItem(a,destino.width/2,destino.height/2)
        mouseDrag(a,a.width/2,a.height/2,p.x-a.width/2,p.y-a.height/2,Qt.LeftButton,Qt.NoModifier,240)
        tryVerify(()=>u.alvos[0]==="oficina")
        verify(u.ligadas.includes("pecas"))
        verify(!u.ligadas.includes("receber"))
        verify(u.ordem.indexOf("pecas")>u.ordem.indexOf("clientes"))
    }
    function test_pilulas_leitor_exato_com_filtro() {
        const u=abrir(false)
        u.alternar("sem")
        escrever("9988001003")
        const consultas=()=>Api.fila.filter(p=>p.d.busca==="9988001003" && p.d.lista==="pecas")
        compare(consultas().length,1)
        compare(consultas()[0].d.filtros.join(","),"sem")
        keyClick(Qt.Key_Return)
        tryVerify(()=>consultas().length===2)
        verify(!consultas()[1].d.filtros)
        consultas()[0].depois({ok:true,dados:resposta("Sem estoque")})
        verify(naTela("TelaInicio"))
        consultas()[1].depois({ok:true,dados:{total:1,exato:"com-estoque",itens:[]}})
        tryVerify(()=>naTela("TelaPeca") && atual().produtoId==="com-estoque")
    }
    function test_pilulas_ver_todos_e_codigo() {
        const u=abrir(false)
        u.alternar("pecas")
        u.alternar("sem")
        tryVerify(()=>Api.fila.some(p=>p.d.filtros?.length))
        Api.fila[Api.fila.length-1].depois({ok:true,dados:resposta("Vazio")})
        tryVerify(()=>!!findChild(t,"verTodos_sem"))
        findChild(t,"verTodos_sem").clicked()
        tryVerify(()=>naTela("TelaPecas"))
        compare(atual().filtrosIniciais.join(","),"sem")
    }
    function test_ordem_e_sem_acesso() {
        const u = abrir(false)
        compare(u.listas.length,13)
        compare(u.ligadas.join(","),"pecas,oficina,compras,fornecedores")
        campo().entrada.text = "x"
        wait(120)
        compare(Api.fila.length,0)
        escrever("aro")
        compare(Api.fila.length,4)
        receber("compras","aro",false)
        receber("fornecedores","aro",resposta("Fornecedor"))
        receber("oficina","aro",resposta("Oficina"))
        receber("pecas","aro",resposta("Aro"))
        tryCompare(u,"pendentes",0)
        compare(u.blocos.map(b => b.lista).join(","),"pecas,oficina,fornecedores")
        compare(u.blocos[0].total,8)
        tryVerify(() => !!findChild(t,"verTodos_pecas"))
        compare(todos(t, c => (c.objectName||"").startsWith("resultado_pecas_") && aVista(c)).length,5)
        verify(!findChild(t,"gradeDoInicio").visible)
        keyClick(Qt.Key_Escape)
        tryCompare(campo(),"texto","")
        verify(findChild(t,"gradeDoInicio").visible)
    }
    function test_reutiliza_linhas_sem_manter_dados() {
        const u=abrir(false)
        escrever("rolamento")
        receber("pecas","rolamento",resposta("Antiga"))
        const anterior=findChild(t,"resultado_pecas_0")
        verify(!!anterior && aVista(anterior))
        escrever("pastilha")
        verify(!anterior || !aVista(anterior))
        verificarNova()
        function verificarNova() {
            receber("pecas","pastilha",resposta("Nova"))
            const atual=findChild(t,"resultado_pecas_0")
            verify(!!atual && aVista(atual) && atual.nomeDaLinha.includes("Nova1"))
            verify(!atual.nomeDaLinha.includes("Antiga"))
            verify(atual===anterior,"RECRIOU_LINHAS")
        }
    }
    function test_sem_resultado_e_resposta_atrasada() {
        const u = abrir(true)
        compare(u.ligadas.length,6)
        escrever("pneu")
        escrever("rolam")
        for (const k of u.ligadas) receber(k,"rolam",{total:0,itens:[]})
        receber("pecas","pneu",resposta("pneu"))
        tryVerify(() => !!findChild(t,"nenhumResultadoInicio") && aVista(findChild(t,"nenhumResultadoInicio")))
        compare(u.blocos.length,0)
        compare(campo().texto,"rolam")
    }
    function test_revogacao_apaga_blocos_e_totais() {
        const u = abrir(true)
        escrever("oficina")
        receber("pagar","oficina",resposta("Fornecedor"))
        tryVerify(() => u.blocos.some(b => b.lista === "pagar"))
        livre = false
        tryVerify(() => !u.ligadas.includes("pagar") && !u.ligadas.includes("cheques"),2000)
        receber("cheques","oficina",resposta("Cheque"))
        compare(u.blocos.length,0)
        const listas=pedidos("lembranca_guardar").filter(p=>p.tela==="TelaInicio/listas").pop()
        verify(!!listas && !listas.estado.ligadas.some(u.financeiro))
    }
    function test_aguarda_primeiro() {
        const u = abrir(false)
        escrever("roda")
        const barra = campo()
        receber("oficina","roda",resposta("Oficina"))
        keyClick(Qt.Key_Return)
        wait(60)
        verify(naTela("TelaInicio"))
        receber("pecas","roda",resposta("Roda"))
        tryVerify(() => naTela("TelaPecas"))
        compare(atual().buscaInicial,"roda")
        compare(barra.texto,"roda")
    }
    function test_pedido_financeiro_cancelado() {
        const u = abrir(false)
        escrever("rolam")
        u.alternar("pagar")
        tryVerify(() => w.temJanelinhaAberta)
        keyClick(Qt.Key_F11)
        tryVerify(() => !w.temJanelinhaAberta)
        tryVerify(() => campo().entrada.activeFocus)
        verify(!u.ligadas.includes("pagar"))
        compare(campo().texto,"rolam")
        compare(Api.fila.filter(x=>x.d.lista === "pagar").length,0)
    }
    function test_codigo_exato_com_pecas_desligadas() {
        const u = abrir(false)
        u.alternar("pecas")
        escrever("ABC-0012")
        compare(Api.fila.filter(x=>x.d.lista === "pecas").length,0)
        receber("oficina","ABC-0012",resposta("Oficina"))
        keyClick(Qt.Key_Return)
        tryVerify(() => Api.fila.some(x=>x.d.lista === "pecas"))
        receber("pecas","ABC-0012",{total:1,exato:"codigo-unico",itens:[{id:"codigo-unico",titulo:"Peça"}]})
        tryVerify(() => naTela("TelaPeca") && atual().produtoId === "codigo-unico")
        compare(atual().produtoId,"codigo-unico")
    }
    function test_enter_na_linha() {
        const u = abrir(false)
        escrever("filtro")
        receber("pecas","filtro",resposta("Filtro"))
        const linha = findChild(t,"resultado_pecas_2")
        verify(!!linha)
        linha.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => naTela("TelaPeca") && atual().produtoId === "t3")
        compare(atual().produtoId,"t3")
    }
    function test_desligar_descarta_resposta() {
        const u = abrir(true)
        escrever("rolamento")
        u.alternar("cheques")
        receber("cheques","rolamento",resposta("Cheque"))
        compare(u.blocos.length,0)
        verify(!u.ligadas.includes("cheques"))
        keyClick(Qt.Key_Escape)
        tryVerify(() => !u.mostrando)
        receber("pecas","rolamento",resposta("Peça"))
        compare(u.blocos.length,0)
    }
    function test_enter_sem_espera_e_troca_de_codigo() {
        const u = abrir(false)
        const c = campo()
        // Um leitor envia Enter antes do fim da pausa de digitação.
        c.entrada.text = "9988001001"
        keyClick(Qt.Key_Return)
        compare(Api.fila.filter(x => x.d.lista === "pecas").length,1)
        c.entrada.text = "9988001002"
        keyClick(Qt.Key_Return)
        receber("pecas","9988001001",{total:1,exato:"anterior",itens:[{id:"anterior",titulo:"Antiga"}]})
        verify(naTela("TelaInicio"))
        receber("pecas","9988001002",{total:2,itens:[{id:"a",titulo:"Uma"},{id:"b",titulo:"Outra"}]})
        tryVerify(() => naTela("TelaPecas"))
        compare(atual().buscaInicial,"9988001002")
        compare(c.texto,"9988001002")
    }
    function test_acesso_financeiro_no_abismo() {
        tamanho(1280,560)
        const u = abrir(false)
        escrever("cliente")
        let vezes = 0
        Api.respostas.gerente_liberar = d => {
            ++vezes
            if (d.acao !== "financeiro" || vezes === 1)
                return {ok:false,erro:"Confira a senha.",campo:"senha"}
            livre = true
            return {ok:true,dados:{}}
        }
        u.alternar("cheques")
        tryVerify(() => w.temJanelinhaAberta && w.janelinhaDoVao && !w.telaPartida.movendo)
        const pedido = w.janelinhaDoVao
        compare(pedido.acao,"financeiro")
        const senha = todos(pedido.contentItem,i => i.senha === true && aVista(i))[0]
        verify(!!senha)
        senha.texto = "exemplo-invalido"
        pedido.liberar()
        tryCompare(senha,"texto","")
        verify(!u.ligadas.includes("cheques"))
        verify(w.temJanelinhaAberta)
        compare(Api.fila.filter(p=>p.d.lista==="cheques").length,0)
        senha.texto = "exemplo-aceito"
        pedido.liberar()
        tryVerify(() => !w.temJanelinhaAberta && u.ligadas.includes("cheques"))
        verify(!u.ligadas.includes("pagar"))
        compare(campo().texto,"cliente")
        tryVerify(() => Api.fila.some(p=>p.d.lista==="cheques"))
        verify(naTela("TelaInicio"))
    }
    function test_vencimento_cobre_detalhe_e_contagem_na_hora() {
        const u = abrir(true)
        Api.respostas.olho_privacidade = {ok:true,dados:{
            protegidos:["financeiro"],liberados:["financeiro"],protegido:false}}
        escrever("loja")
        receber("cheques","loja",resposta("Cheque"))
        Tema.oculto = false
        Tema.gruposProtegidos = ["financeiro"]
        Tema.gruposDaTela = ["financeiro"]
        Tema.gruposLiberados = ["financeiro"]
        Tema.protegidos = false
        tryVerify(() => Api.fila.some(p => p.d.lista === "cheques" && !p.d.oculto))
        const aberta = Api.fila.filter(p => p.d.lista === "cheques" && !p.d.oculto).pop()
        const r = {ok:true,dados:{itens:[{id:"unico",titulo:"Loja",detalhe:"Cheque 847226"}], total:1}}
        aberta.depois(r)
        tryVerify(() => !!findChild(t,"resultado_cheques_0"))
        verify(findChild(t,"resultado_cheques_0").nomeDaLinha.includes("847226"))
        Tema.cobrirProtegidos()
        compare(u.blocos.filter(b => b.lista === "cheques").length,0,"perdeu a autorização")
        const anterior=findChild(t,"resultado_cheques_0")
        verify(!anterior || (!aVista(anterior) && !anterior.nomeDaLinha.includes("847226")))
        aberta.depois(r)
        compare(u.blocos.filter(b => b.lista === "cheques").length,0,"resposta antiga")
        verify(!Tema.oculto)
        Tema.oculto = true
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else AQUI.parents[1]
    cena = CENA.replace("@FUNCOES@", json.dumps(inicio.funcoes(raiz), ensure_ascii=False))
    raise SystemExit(inicio.bancada.rodar(raiz, cena, api=API, extras={"Sistema": inicio.loja.SISTEMA}, casos=sys.argv[2:]))
