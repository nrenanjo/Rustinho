"""As anotações de balcão passam pelo Main, pela lista de Rascunhos e pelo vão de verdade."""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_023_guardado as base
import qml_024_cortes as cortes
import qml_org_compras as compras

nota = compras.CENA.split("    function nota(estado)")[1].split("    function comprar(estado)")[0]
respostas = cortes.BASE.split("    function initTestCase() {")[1].split('        const c = Qt.createComponent')[0]
base.CENA = (base.CENA.split("    function test_nao_salvo_e_depois_guardado()")[0]
             + "    function nota(estado)" + nota
             + "    readonly property var lote: " + json.dumps(cortes.DADOS, ensure_ascii=False)
             + "\n    function prepararListas() { const cheio = true, ficha = fichaVazia\n" + respostas
             + "\n    }\n" + r"""
    property var copia: null
    property bool mudou: false
    property bool negar: false
    property var feitos: []
    property var gravados: []
    property var venda: null
    property var parcela: null
    property var pagamento: null
    property var cheque: null
    property var devolucao: null
    property var movimento: null
    function casosDeGuarda() {
        return [
            ["sangria","caixa_movimentar","TelaCaixa","Confirmar"],
            ["suprimento","caixa_movimentar","TelaCaixa","Confirmar"],
            ["troco","caixa_abrir","TelaCaixa","Abrir caixa"],
            ["venda","venda_cancelar","TelaVenda","Cancelar venda"],
            ["orcamento","venda_cancelar","TelaVenda","Cancelar orçamento"],
            ["compra","compra_estornar","TelaCompra","Estornar"],
            ["recebimento","recebimento_estornar","TelaReceber","Estornar"],
            ["divida","conta_cancelar","TelaReceber","Tirar"],
            ["pagamento","pagamento_estornar","TelaFinanceiro","Estornar","pagar"],
            ["conta","pagar_cancelar","TelaFinanceiro","Tirar","pagar"],
            ["nova","encomenda_criar","TelaEstoque","Anotar encomenda","encomendas"],
            ["encomenda","encomenda_cancelar","TelaEstoque","Cancelar encomenda","encomendas"],
            ["entrada","movimento_lancar","TelaFinanceiro","Lançar","contas"],
            ["saida","movimento_lancar","TelaFinanceiro","Lançar","contas"],
            ["transferencia","transferir","TelaFinanceiro","Transferir","contas"],
            ["cadastro","conta_loja_salvar","TelaFinanceiro","Salvar","contas"],
            ["editar","conta_loja_salvar","TelaFinanceiro","Salvar","contas"],
            ["correcao","pagar_alterar","TelaFinanceiro","Salvar","pagar"],
            ["lancamento","pagar_lancar","TelaFinanceiro","Lançar","pagar"],
            ["movimento","movimento_estornar","TelaFinanceiro","Estornar","contas"],
            ["repasse","cheque_repassar","TelaFinanceiro","Repassar","cheques"],
            ["cheque","cheque_devolver","TelaFinanceiro","Registrar","cheques"],
            ["troca","devolucao_desfazer","TelaTrocas","Desfazer","feitas"],
            ["ordem","os_cancelar","TelaOrdem","Cancelar OS"],
            ["apagar","os_cancelar","TelaOrdem","Apagar orçamento"]
        ].map(x=>({tag:x[0],cmd:x[1],nome:x[2],botao:x[3],secao:x[4]}))
    }
    function preparar(d) {
        comecar()
        copia = null; mudou = negar = false; feitos = []; gravados = []
        const anteriores = Api.respostas
        prepararListas()
        const r = Object.assign({}, anteriores, Api.respostas), caixa = r.caixa_estado.dados
        const orc = d.tag === "orcamento"
        venda = {id:"v",tipo:orc?"orcamento":"venda",numero:23,cliente:"João Silva",vendedor:"Ana",caixa:"Caixa 1",
                 criadoEm:"2026-12-20T15:12:00",itens:[],pagamentos:[],total:"42,00",subtotal:"42,00",troco:"0,00",
                 desconto:"0,00",nomeTabela:"Varejo",cheques:[],parcelas:[],situacao:orc?"aberto":"concluida"}
        parcela = Object.assign({},lote.parcelas[1],{pago:"0,00"})
        pagamento = {id:"p",total:"42,00",valor:"42,00",data:"20/12/2026",forma:"Dinheiro",estornado:false,juros:"0,00",desconto:"0,00",motivoEstorno:"Valor incorreto"}
        cheque = {id:"ch",numero:"142",valor:"42,00",cliente:"João",clienteId:"c",situacao:"carteira",bomPara:"20/12/2026",diasPara:2,nomeSituacao:"Repassado"}
        devolucao = {id:"d",numero:23,vendaNumero:163,itens:"Filtro",valor:"47,00",como:"dinheiro",
                       emDinheiro:"47,00",motivo:"Não serviu",usuario:"Ana",quando:"Ontem"}
        movimento = {id:"m",descricao:"Entrada manual",entrada:true,motivoEstorno:"Valor incorreto",valor:"42,00",estornavel:true,data:"20/12/2026",quando:"Hoje"}
        r.caixa_estado = () => ok((d.tag==="troco")!==mudou ? Object.assign({},caixa,{aberto:false,resumo:null}) : caixa)
        r.contas_loja = () => ok([{id:"caixa-geral",nome:"Caixa geral",saldoInicial:"0,00",saldo:"150,00",tipo:"caixa",ativo:true},
            {id:"banco",nome:"Banco Central",saldoInicial:"0,00",saldo:"10,00",tipo:"banco",ativo:true}])
        r.categorias = ok([{id:"frete",nome:"Fretes recebidos",tipo:"receita"}])
        r.devolucoes_listar = () => ok([Object.assign({},devolucao,{cancelada:mudou})])
        r.pagar_previa = ok([])
        r.conta_loja_extrato = () => ok({linhas:[Object.assign({},movimento,{estornavel:!mudou,estornado:mudou})]})
        r.cheques_painel = () => ok({cheques:[Object.assign({},cheque,{situacao:mudou?"repassado":"carteira"})],
            situacao:mudou?"repassado":"carteira",usos:[],emCarteira:"42,00",bonsAteHoje:"42,00",proximos30Dias:"0,00",devolvidos:"0,00",quantosEmCarteira:1})
        r.os_abrir = () => ok(Object.assign(nucleo.chamar("os_abrir",{id:"o"}).dados,
            {situacao:mudou?"cancelada":d.tag==="apagar"?"orcamento":"aprovada",caixa:"Caixa 1",atualizadoEm:"v1"}))
        r.venda_abrir = () => ok(Object.assign({},venda,mudou?{situacao:"cancelada"}:{}))
        r.compra_abrir = () => ok(nota(mudou?"estornada":"lancada"))
        const cliente = r.receber_cliente().dados
        r.receber_cliente = () => ok(Object.assign({},cliente,{parcelas:mudou?[]:[parcela],
            recebimentos:[Object.assign({},lote.recebimentos[0],{estornado:mudou,estornavel:!mudou})]}))
        r.pagar_ficha = () => ok({parcela:Object.assign({},lote.pagar[1],mudou && d.tag==="conta"?{situacao:"cancelada"}:mudou && d.tag==="correcao"?{valor:"80,00"}:{}),
            motivoCancelamento:mudou && d.tag==="conta"?"Em dobro":"", pagamentos:d.tag==="conta"?[]:[Object.assign({},pagamento,{estornado:mudou})]})
        const painel = r.encomendas_painel().dados
        r.encomendas_painel = () => ok(Object.assign({},painel,{encomendas:mudou?[]:[lote.encomendas[1]]}))
        const lista = r.trabalho_listar.dados
        r.trabalho_listar = () => ok(Object.assign({},lista,{meus:copia?[copia.resumo]:[]}))
        r.trabalho_abrir = p => ok(p.id==="r1"?copia:null)
        r.trabalho_guardar = p => {
            if (p.tipo !== "janelinha") return ok({id:"outro"})
            gravados.push(JSON.parse(JSON.stringify(p)))
            copia = {resumo:Object.assign(resumo_("r1",p.tipo,p.alvoId),{tipoNome:"Anotação",titulo:p.titulo,situacao:"aberto"}),
                     estado:JSON.parse(JSON.stringify(p.estado))}
            return ok(copia.resumo)
        }
        r.trabalho_descartar = r.trabalho_concluir = p => { if (p.id==="r1") copia=null; return ok({}) }
        r[d.cmd] = p => {
            if (negar) return {ok:false,campo:"gerente",erro:"Peça a autorização do gerente."}
            feitos.push(p)
            if (p.trabalhoId==="r1") copia=null
            if (d.tag==="correcao") return r.pagar_ficha()
            if (d.tag==="lancamento") return ok(["conta1"])
            if (d.cmd==="conta_loja_salvar") return ok("banco")
            return ok(d.nome==="TelaVenda"?Object.assign({},venda,{situacao:"cancelada"}):d.tag==="compra"?nota("estornada"):null)
        }
        Api.respostas = r
    }
    function topo() { return w.janelinhasAbertas.slice(-1)[0] }
    function acionar(raiz, nome) {
        const b = todos(raiz,i=>i.text===nome && typeof i.clicked==="function" && i.visible && i.enabled)[0]
        verify(!!b,"Faltou o botão " + nome)
        b.clicked()
    }
    function iniciar(d) {
        preparar(d)
        const props = d.secao ? {secao:d.secao} : d.nome==="TelaVenda"?{vendaId:"v"}:d.tag==="compra"?{compraId:"k1"}:
                      d.nome==="TelaReceber"?{clienteInicial:"c0"}:d.nome==="TelaOrdem"?{osId:"o"}:{}
        ir(d.nome, props)
        const s = todos(tela,i=>i.item && i.source!==undefined && String(i.source).includes("Secao"))[0]?.item
        switch (d.tag) {
        case "sangria": case "suprimento": acionar(tela,d.tag==="sangria"?"Sangria":"Suprimento"); break
        case "troco": return
        case "venda": case "orcamento": tela.cancelar(); break
        case "compra": tela.estornar(); break
        case "recebimento": tela.estornarPagamento(lote.recebimentos[0]); break
        case "divida": tela.tirarDivida(parcela); break
        case "pagamento": case "conta": case "correcao":
            s.abrirConta("g1"); passar(150); acionar(topo().contentItem,d.tag==="correcao"?"Corrigir":d.botao); break
        case "nova": s.nova(); break
        case "encomenda": s.cancelar(lote.encomendas[1]); break
        case "entrada": acionar(s,"Entrada"); break
        case "saida": acionar(s,"Saída"); break
        case "transferencia": acionar(s,"Transferir"); break
        case "cadastro": s.novaConta(); break
        case "editar": acionar(s,"Editar"); break
        case "lancamento": s.lancar(); break
        case "movimento": acionar(s,"Estornar"); break
        case "repasse": s.repassar(cheque); break
        case "cheque": s.linhaEscolhida="ch"; passar(80); acionar(s,"Devolvido"); break
        case "troca": tela.desfazer(devolucao); break
        default: acionar(tela,d.botao)
        }
        tryVerify(()=>!!topo()?.opened)
    }
    function raizDaEdicao(d) { return d.tag==="troco"?tela:topo()?.contentItem }
    function preencher(d, conferir) {
        const dados = d.tag==="troco"?{"Troco na gaveta":"42,50"}:
            d.tag==="nova"?{"Cliente":"Joao Silva","Celular (para o WhatsApp)":"15999991111","Peça":"Filtro de oleo","Quantidade":"3","Observação":"Ligar cedo"}:
            d.cmd==="caixa_movimentar"?{"Valor":"42,50","Motivo":"Troco do balcao"}:
            d.cmd==="movimento_lancar"?{"Do que é":"Frete das pecas","Valor":"32,00"}:
            d.cmd==="transferir"?{"Valor":"22,00","Observação (opcional)":"Deposito no banco"}:
            d.cmd==="conta_loja_salvar"?{"Nome":"Cofre do balcao","Saldo no começo":"50,00"}:
            d.cmd==="pagar_alterar"?{"Do que é":"Energia da loja","Observações":"Conferir na segunda"}:
            d.cmd==="pagar_lancar"?{"Do que é":"Aluguel da loja","Valor total":"420,00","Parcelas":"2"}:
            d.tag==="repasse"?{"Para quem":"Oficina da Serra"}:{"Motivo":"Pedido em dobro"}
        if (d.tag==="entrada") {
            const c=todos(raizDaEdicao(d),i=>i.rotulo==="Categoria" && i.indice!==undefined)[0]
            if (!conferir) c.indice=1
            compare(c.indice,1)
        }
        for (const k of Object.keys(dados)) {
            const c = todos(raizDaEdicao(d),i=>i.rotulo===k && i.texto!==undefined && i.visible)[0]
            verify(!!c,"Faltou " + k)
            if (!conferir) {
                c.focar()
                tryVerify(()=>w.activeFocusItem && w.activeFocusItem.selectAll!==undefined)
                w.activeFocusItem.selectAll()
                for (const letra of dados[k]) keyClick(letra)
            }
            compare(c.texto,dados[k],k)
        }
    }
    function voltarDaLista(d) {
        ir("TelaRascunhos")
        acionar(tela,"Continuar")
        tryVerify(()=>!pilha().busy && String(pilha().currentItem).includes(d.nome))
        tela=pilha().currentItem
        if (d.tag!=="troco" && !mudou) tryVerify(()=>!!topo()?.opened)
        passar(160)
    }
    function test_volta_data() { return casosDeGuarda() }
    function test_volta(d) {
        iniciar(d)
        pausar()
        compare(gravados.length,0,"vazia")
        preencher(d,false)
        pausar()
        verify(!!copia,"perdeu a digitação")
        const guardada = JSON.parse(JSON.stringify(copia))
        compare(copia.resumo.alvoId,d.cmd)
        verify(!JSON.stringify(copia).toLowerCase().includes("senha"))
        verify(!!gravados[0].chaveOperacao)
        // A tela antiga desaparece sem a pergunta de saída. Só o que chegou ao núcleo pode voltar.
        if (topo()) topo().close()
        voltarDaLista(d)
        for (const z of [[1366,768],[400,800]]) {
            tamanho(z[0],z[1]); passar(250)
            preencher(d,true)
            foto(d.tag+"_"+z.join("x"))
            if (z[0]===400 && (d.tag==="nova" || d.tag==="lancamento" || d.tag==="correcao")) {
                const ultimo = d.tag==="nova" ? "Observação" : d.tag==="correcao" ? "Observações" : "Parcelas"
                const c=todos(raizDaEdicao(d),i=>i.rotulo===ultimo && i.focar && i.visible)[0]
                c.focar()
                passar(600)
                foto(d.tag+"_400x800_fim")
                if (d.tag==="lancamento") {
                    const area=findChild(raizDaEdicao(d),"rolagemDoLancamento")
                    verify(c.mapToItem(area,0,c.height).y<=area.height+1,"Parcelas cortadas")
                }
            }
        }
        tamanho(1366,768); passar(200)
        compare(feitos.length,0)
        negar=true
        acionar(raizDaEdicao(d),d.botao)
        compare(feitos.length,0)
        verify(!!copia)
        if (d.tag==="correcao") {
            // Corrigir pede a senha mesmo a quem já é gerente.
            tryVerify(()=>topo()?.titulo==="Senha do gerente" && topo().opened)
            keyClick(Qt.Key_Escape)
            tryVerify(()=>topo()?.titulo==="Corrigir a conta" && topo().opened)
            preencher(d,true)
        }
        negar=false
        acionar(raizDaEdicao(d),d.botao)
        compare(feitos.length,1)
        compare(feitos[0].trabalhoId,"r1")
        compare(feitos[0].chaveOperacao,guardada.estado.chave)
        compare(copia,null)
        passar(250)
        copia=guardada
        mudou=true
        fila.esvaziar()
        if (["nova","entrada","saida","transferencia","cadastro","editar","lancamento"].includes(d.tag)) {
            ir("TelaRascunhos")
            copia.resumo.jaConcluida=true
            w.retomarTrabalho(copia.resumo)
            tryVerify(()=>!!topo()?.opened)
        } else {
            voltarDaLista(d)
            verify(!topo()?.guardaDoPainel,"ofereceu repetir")
            verify(frases().length>0,"faltou explicar a mudança")
        }
        passar(450)
        foto(d.tag+"_mudou")
        compare(feitos.length,1)
    }
    function test_saida_data() { return casosDeGuarda() }
    function test_saida(d) {
        iniciar(d)
        preencher(d,false)
        keyClick(Qt.Key_Escape)
        tryVerify(()=>topo()?.textoOutro==="Anotar" && topo().opened,2000,"Esc deve oferecer Anotar")
        acionar(topo().contentItem,"Anotar")
        tryVerify(()=>!!copia && gravados.some(x=>x.anotar))
        passar(250)
        voltarDaLista(d)
        preencher(d,true)
        if (d.tag==="troco") tela.aoEsc(true)
        else topo().retornar()
        tryVerify(()=>topo()?.textoOutro==="Anotar" && topo().opened,2000,"Seta deve oferecer Anotar")
        acionar(topo().contentItem,"Descartar")
        tryVerify(()=>!copia)
        compare(feitos.length,0)
    }
    function test_permissao_data() {
        return casosDeGuarda().filter(d=>d.nome==="TelaFinanceiro" || ["venda","orcamento","compra","divida","recebimento","troca"].includes(d.tag))
    }
    function test_permissao(d) {
        iniciar(d)
        preencher(d,false)
        pausar()
        verify(!!copia)
        w.fecharJanelinhas()
        ir("TelaRascunhos")
        const antes=w.estado
        try {
            w.estado=Object.assign({},antes,{usuario:Object.assign({},antes.usuario,{gerente:false})})
            Api.respostas.permissao=()=>ok({pode:false})
            acionar(tela,"Continuar")
            if (d.nome!=="TelaFinanceiro") {
                tryVerify(()=>!!topo()?.guardaDoPainel && topo().opened)
                passar(250)
                negar=true
                acionar(topo().contentItem,d.botao)
            }
            tryVerify(()=>topo()?.titulo==="Senha do gerente" && topo().opened)
            keyClick("7")
            keyClick("8")
            keyClick("9")
            verify(todos(topo().contentItem,i=>i.texto==="789").length>0)
            pausar()
            verify(!JSON.stringify(gravados).includes("789"))
            compare(feitos.length,0)
            verify(!!copia)
            keyClick(Qt.Key_Escape)
            passar(250)
        } finally {
            w.fecharJanelinhas()
            w.estado=antes
        }
    }
    function test_atalho_antes_da_pausa_data() { return casosDeGuarda().slice(0,3) }
    function test_atalho_antes_da_pausa(d) {
        iniciar(d)
        preencher(d,false)
        w.trocarPara("TelaInicio",{})
        verify(!!copia,d.tag+" ao trocar de tela antes da pausa")
        compare(copia.estado.valor,"42,50")
        compare(feitos.length,0)
    }
    function test_outro_turno() {
        const d=casosDeGuarda()[2]
        iniciar(d)
        preencher(d,false)
        const estado=Api.chamar("caixa_estado",{}).dados
        Api.respostas.caixa_estado=ok(Object.assign({},estado,{historico:[{id:"outra"}]}))
        tela.carregar()
        pausar()
        compare(copia.estado.valor,"42,50")
        compare(copia.estado.fechamento,estado.historico?.[0]?.id || "")
        compare(campo("Troco na gaveta").texto,"")
        compare(feitos.length,0)
    }
    function test_sem_espaco() {
        const d = casosDeGuarda()[0]
        iniciar(d)
        preencher(d,false)
        Api.respostas.trabalho_guardar=()=>({ok:false,erro:"Sem espaço."})
        verify(!w.janelinhasDaoLugar())
        preencher(d,true)
        acionar(raizDaEdicao(d),d.botao)
        compare(feitos.length,0)
        verify(topo().guardaDoPainel.falhou)
        w.fecharJanelinhas()
    }
    function test_f11_data() { return casosDeGuarda() }
    function test_f11(d) {
        iniciar(d)
        preencher(d,false)
        keyClick(Qt.Key_F11)
        tryVerify(()=>String(pilha().currentItem).includes("TelaPecas") && !topo(),3000,"F11 não abriu a busca")
        verify(!!copia,"F11 não guardou")
        compare(copia.resumo.alvoId,d.cmd)
        compare(feitos.length,0)
    }
}
""")
base.SISTEMA = base.SISTEMA.replace("signal aberto", "signal salvou(int pedido, string resposta)\n    signal aberto")

if __name__ == "__main__":
    sys.exit(base.main())
