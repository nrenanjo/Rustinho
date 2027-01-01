#!/usr/bin/env python3
"""016 T120 A. Rotas do Início e listas de destino. Dados fictícios, Qt real.

RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_t120_destinos.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

# Reter as consultas para o teste poder entregar uma resposta depois de outra.
API = bancada.API.replace("function consultar() {}", """
    property var fila: []
    function consultar(canal, comando, dados, depois) {
        if (comando !== "busca_universal") return
        fila.push({canal, comando, dados:JSON.parse(JSON.stringify(dados)), depois})
    }
""")

CENA = r"""
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "DestinosT120"
    when: windowShown
    visible: true
    width: 1366
    height: 900
    StackView { id: pilha; anchors.fill: parent }
    property var estado
    property var abertas
    property bool financeiro: false
    property var permissoes
    property var versaoAnterior
    property var janelinhasAbertas: []
    readonly property bool temJanelinhaAberta: janelinhasAbertas.length > 0
    function registrarJanelinha(p, aberta) {
        janelinhasAbertas = janelinhasAbertas.filter(j => j !== p).concat(aberta ? [p] : [])
    }
    function abrir(tela, props) { abertas.push({tela, props}) }
    function podeGerente(acao, consulta, semRenovar) {
        permissoes.push([acao, consulta, semRenovar])
        return acao === "financeiro" && financeiro
    }
    function ok(dados) { return {ok:true, dados} }
    function rascunho(id, titulo) {
        return {id, tipo:"venda", tipoNome:"Venda", titulo, atualizadoTexto:"01/01/2027",
                usuarioId:"operador", situacao:"aberto", emAndamento:false}
    }
    function init() {
        Tema.largura = width
        Tema.altura = height
        Tema.oculto = true
        estado = {usuario:{id:"operador", nome:"Operador", gerente:false}, geracaoBusca:"sessao-1"}
        verify(ServicosDaTela.registrar(teste))
        abertas = []
        permissoes = []
        financeiro = true
        versaoAnterior = null
        Api.fila = []
        Api.chamados = []
        Api.respostas = {
            lembranca_ler: p => Api.lerLembranca(p, estado, p.tela.startsWith("busca/") ? versaoAnterior : null),
            lembranca_guardar: p => Api.guardarLembranca(p, estado),
            permissao: p => ok({pode: p.acao === "financeiro" && financeiro}),
            trabalho_listar: () => ok({meus:[rascunho("a","Filtro R$ 45,67"), rascunho("b","Rolamento")],
                deOutroCaixa:[], deUsuariosDesativados:[], outrosAtivos:{usuariosComTrabalho:0,totalTrabalhos:0}}),
            os_listar:ok({itens:[],contagem:{abertas:0, prontas:0, atrasadas:0}}),
            os_rascunho_pode:ok({caixas:[]}),
            compras_listar:ok([]), compras_contagem:ok({aguardandoAutorizacao:0, negadas:0}),
            compras_espera:ok({arquivos:[], notas:[], recusados:[]}),
            pessoas_buscar:ok({itens:[],total:0}),
            vendas_listar:ok([]), devolucoes_listar:ok([]),
            encomendas_painel:ok({aPedir:0,pedidas:0,chegaram:0,semAviso:0,encomendas:[]}),
            receber_painel:ok({clientes:[], total:"0,00", vencido:"0,00", venceHoje:"0,00", vence7Dias:"0,00"}),
            pagar_painel:ok({parcelas:[], total:"0,00", vencido:"0,00", venceHoje:"0,00", vence7Dias:"0,00"}),
            cheques_painel:ok({emCarteira:"0,00",quantosEmCarteira:0,bonsAteHoje:"0,00",
                               proximos30Dias:"0,00",devolvidos:"0,00",cheques:[]}),
            contas_loja:ok([]), formas_pagamento:ok([]), financeiro_resumo:ok(null),
            caixa_estado:ok({aberto:false,lojaToda:false,caixa:"Teste",historico:[]})
        }
    }
    function cleanup() {
        for (const j of janelinhasAbertas)
            j.close()
        pilha.clear(StackView.Immediate)
        wait(20)
        ServicosDaTela.desregistrar(teste)
    }
    function componente(nome) {
        const c = Qt.createComponent("rustinho/" + nome + ".qml")
        compare(c.status, Component.Ready, c.errorString())
        return c
    }
    function destinos() {
        const d = createTemporaryObject(componente("DestinosBusca"), teste)
        verify(d)
        return d
    }
    function mostrar(nome, props) {
        const tela = pilha.push(componente(nome), props || {}, StackView.Immediate)
        verify(tela, "não abriu " + nome)
        assentar(tela, 40)
        return tela
    }
    function achar(item, condicao) {
        if (!item || !item.visible || item.opacity === 0) return null
        if (condicao(item)) return item
        for (const filho of item.children) {
            const r = achar(filho, condicao)
            if (r) return r
        }
        return null
    }
    function texto(tela, s) {
        return achar(tela, i => typeof i.text === "string" && i.text.includes(s))
    }
    function barra(tela) {
        const campo = achar(tela, i => i.busca === true && !!i.entrada)
        verify(campo, "T120 sem barra em " + tela)
        verify(campo.pesquisaDeTexto && !!campo.moduloCorretor)
        return campo
    }
    function semAcao() {
        const comandos = Api.chamados.map(p => p.cmd)
        verify(!comandos.some(c => /^(trabalho_(retomar|abrir|descartar|guardar)|cheque_(depositar|repassar)|devolucao_(salvar|fazer)|venda_cancelar|pagar_salvar|receber_salvar)$/.test(c)),
               comandos.join(", "))
    }

    function test_rotas_data() {
        return [
            {tag:"pecas", lista:"TelaPecas", detalhe:"TelaPeca", chave:"produtoId"},
            {tag:"oficina", lista:"TelaOrdens", detalhe:"TelaOrdem", chave:"osId", cmd:"os_listar"},
            {tag:"compras", lista:"TelaCompras", detalhe:"TelaCompra", chave:"compraId", cmd:"compras_listar"},
            {tag:"fornecedores", lista:"TelaPessoas", detalhe:"TelaPessoa", chave:"pessoaId", papel:"fornecedor", cmd:"pessoas_buscar"},
            {tag:"clientes", lista:"TelaPessoas", detalhe:"TelaPessoa", chave:"pessoaId", papel:"cliente", cmd:"pessoas_buscar"},
            {tag:"orcamentos", lista:"TelaOrcamentos", detalhe:"TelaVenda", chave:"vendaId", cmd:"vendas_listar"},
            {tag:"vendas", lista:"TelaVendas", detalhe:"TelaVenda", chave:"vendaId"},
            {tag:"encomendas", lista:"TelaEstoque", detalhe:"TelaEstoque", chave:"alvo", secao:"encomendas", cmd:"encomendas_painel"},
            {tag:"receber", lista:"TelaReceber", detalhe:"TelaReceber", chave:"clienteInicial", cmd:"receber_painel"},
            {tag:"devolucoes", lista:"TelaTrocas", detalhe:"TelaTrocas", chave:"devolucaoInicial", secao:"feitas", cmd:"devolucoes_listar"},
            {tag:"rascunhos", lista:"TelaRascunhos", detalhe:"TelaRascunhos", chave:"rascunhoInicial"},
            {tag:"pagar", lista:"TelaFinanceiro", detalhe:"TelaFinanceiro", chave:"contaInicial", secao:"pagar", cmd:"pagar_painel"},
            {tag:"cheques", lista:"TelaFinanceiro", detalhe:"TelaFinanceiro", chave:"chequeInicial", secao:"cheques", cmd:"cheques_painel"}
        ]
    }
    function test_rotas(d) {
        const navegar = destinos()
        const busca = "filtro azul"
        navegar.abrir(d.tag, busca, null)
        navegar.abrir(d.tag, busca, {id:"item-2", cancelada:true, titulo:"Título que não é o ID"})
        compare(abertas.length, 2)
        const todos = abertas[0], linha = abertas[1]
        compare(todos.tela, d.lista)
        compare(todos.props.buscaInicial, busca)
        compare(linha.tela, d.detalhe)
        compare(linha.props[d.chave], d.tag === "encomendas" ? "encomenda:item-2" : "item-2")
        for (const p of [todos.props, linha.props]) {
            if (d.papel) compare(p.papel, d.papel)
            if (d.secao) compare(p.secao, d.secao)
        }
        // As duas telas novas são exercitadas abaixo. A prova de Peças é a do Início.
        if (d.cmd) {
            versaoAnterior = {vistas:{}, textos:{"ordens/todas":"antes", "compras/":"antes",
                "clientes/":"antes", "fornecedores/":"antes", "orcamentos/":"antes",
                "encomendas/todas":"antes", "balcao/receber":"antes", "trocas/feitas":"antes",
                "pagar/todas":"antes", "cheques/todos":"antes"}}
            const t = mostrar(todos.tela, todos.props)
            tryCompare(barra(t), "texto", busca)
            const ultimo = () => Api.chamados.filter(p => p.cmd === d.cmd).pop()?.dados
            tryVerify(() => ultimo()?.texto === busca, 3000, d.cmd)
            if (d.papel) compare(ultimo().papel, d.papel)
            if (d.tag === "orcamentos") compare(ultimo().tipo, "orcamento")
            if (["oficina","pagar","encomendas"].includes(d.tag)) compare(ultimo().quais, "todas")
            if (d.tag === "cheques") compare(ultimo().quais, "todos")
        }
        semAcao()
    }
    function test_permissao_atual() {
        const navegar = destinos()
        financeiro = false
        for (const lista of ["pagar", "cheques"]) {
            navegar.abrir(lista, "filtro", null)
            navegar.abrir(lista, "filtro", {id:"alvo"})
        }
        compare(abertas.length, 0)
        compare(permissoes.length, 4)
        for (const p of permissoes) compare(p, ["financeiro",true,true])
        financeiro = true
        navegar.abrir("TelaConfiguracoes", "filtro", null)
        navegar.abrir("vendas", "filtro", {id:""})
        estado = {}
        navegar.abrir("clientes", "filtro", null)
        compare(abertas.length, 0)
        semAcao()
    }

    function esperarPedido(lista, busca) {
        const pedido = () => Api.fila.find(p => p.dados.lista === lista && p.dados.busca === busca
                                           && p.dados.oculto === Tema.oculto && p.dados.olho === Tema.geracaoOlho)
        tryVerify(() => !!pedido(), 3000, "faltou busca universal de " + lista + " por " + busca)
        const p = pedido()
        verify(!!p.canal)
        compare(p.dados.todos, true)
        return p
    }
    function responder(p, itens) {
        p.depois(ok({total:itens.length, itens}))
    }
    function test_rascunhos_filtram_e_recusam_resposta_antiga() {
        const t = mostrar("TelaRascunhos")
        const c = barra(t)
        verify(!!texto(t, "Rolamento"))
        verify(!texto(t, "45,67"), "valor exposto com o olho fechado")
        c.texto = "lento"
        const lento = esperarPedido("rascunhos", "lento")
        c.texto = "fuzivel"
        const atual = esperarPedido("rascunhos", "fuzivel")
        responder(atual, [{id:"b", titulo:"Rolamento", detalhe:"contém: FUSÍVEL 10A"}])
        tryVerify(() => !!texto(t, "FUSÍVEL 10A"))
        responder(lento, [{id:"a",titulo:"Filtro",detalhe:"contém: resposta anterior"}])
        assentar(t, 40)
        verify(!texto(t, "resposta anterior") && !texto(t, "Filtro"))
        verify(!!texto(t, "FUSÍVEL 10A"))
        c.texto = "ausente"
        responder(esperarPedido("rascunhos","ausente"), [])
        tryVerify(() => !!texto(t, "Nenhum rascunho encontrado"))
        verify(!texto(t, "Rolamento") && !texto(t, "FUSÍVEL 10A"))
        c.texto = ""
        tryVerify(() => !!texto(t, "Rolamento") && !!texto(t, "Filtro"))
        compare(abertas.length, 0)
        semAcao()
    }
    function test_rascunho_destino_nao_retoma() {
        const t = mostrar("TelaRascunhos", {buscaInicial:"filtro", rascunhoInicial:"b"})
        compare(barra(t).texto, "filtro")
        responder(esperarPedido("rascunhos","filtro"), [
            {id:"a", titulo:"Filtro", detalhe:""}, {id:"b", titulo:"Rolamento", detalhe:"contém: filtro"}])
        tryVerify(() => t.atual && t.atual.objectName === "rascunho_b")
        compare(abertas.length, 0)
        semAcao()
    }
    function test_pergunta_do_gerente_recobre_o_titulo() {
        estado = {usuario:{id:"gerente", nome:"Gerente", gerente:true}, geracaoBusca:"sessao-2"}
        const ficha = Object.assign(rascunho("antigo","Filtro R$ 71,32"), {usuarioId:"inativo", usuarioNome:"Inativo"})
        Api.respostas.trabalho_listar = ok({meus:[], deOutroCaixa:[], deUsuariosDesativados:[ficha],
                                            outrosAtivos:{usuariosComTrabalho:0,totalTrabalhos:0}})
        Tema.trocarOlho()
        compare(Tema.oculto, false)
        const t = mostrar("TelaRascunhos", {buscaInicial:"filtro"})
        responder(esperarPedido("rascunhos","filtro"), [{id:ficha.id,titulo:ficha.titulo,detalhe:"Venda"}])
        tryVerify(() => !!texto(t, "Abrir como gerente"))
        assentar(t, 40)
        mouseClick(texto(t, "Abrir como gerente"))
        tryCompare(teste, "temJanelinhaAberta", true)
        const pergunta = janelinhasAbertas[0]
        tryVerify(() => !!texto(pergunta.contentItem, ficha.titulo))
        keyClick(Qt.Key_F12)
        tryCompare(Tema, "oculto", true)
        verify(pergunta.opened)
        verify(!!texto(pergunta.contentItem, "Filtro"))
        verify(!texto(pergunta.contentItem, "71,32"), "o F12 deixou o valor no pedido de motivo")
        compare(abertas.length, 0)
        semAcao()
    }
    function proposta() {
        return {id:"o1", tipo:"orcamento", numero:12, situacao:"vendido", vendaGerada:"v1",
                cliente:"Cliente amostra", criadoEm:"2027-01-01T11:30:00", validade:"03/01/2027",
                caixa:"Caixa de teste", total:"83,21", subtotal:"83,21", desconto:"0,00", itens:1}
    }
    function propostasDoInicio() {
        Api.respostas.vendas_listar = ok([proposta()])
        destinos().abrir("orcamentos", "amostra", null)
        compare(abertas.length, 1)
        const rota = abertas.pop()
        compare(rota.tela, "TelaOrcamentos")
        const t = mostrar(rota.tela, rota.props)
        tryVerify(() => !!texto(t, "Cliente amostra"))
        return t
    }
    function test_orcamentos_ver_todos_cobre_total() {
        const t = propostasDoInicio()
        const lista = findChild(t, "listaDeOrcamentos")
        tryVerify(() => !!lista.itemAtIndex(0))
        const linha = lista.itemAtIndex(0)
        verify(!texto(linha, "83,21"), "total exposto na lista de orçamentos")
        verify(!linha.nomeDaLinha.includes("83,21"))
        Tema.trocarOlho()
        tryVerify(() => !!texto(linha, "83,21"))
        Tema.trocarOlho()
        verify(!texto(linha, "83,21") && !linha.nomeDaLinha.includes("83,21"))
        semAcao()
    }
    function test_orcamentos_ver_todos_abre_ficha_protegida() {
        const t = propostasDoInicio()
        mouseClick(texto(t, "Cliente amostra"))
        tryVerify(() => abertas.length === 1)
        compare(abertas[0].tela, "TelaVenda")
        compare(abertas[0].props.vendaId, "o1")
        compare(abertas[0].props.cobrirValores, true)
        semAcao()
    }
    function test_orcamento_convertido_mantem_protecao() {
        const item = {descricao:"Peça de teste", quantidade:"1", unidade:"PC", preco:"83,21", total:"83,21"}
        Api.respostas.venda_abrir = ok(Object.assign(proposta(), {itens:[item], pagamentos:[], parcelas:[], cheques:[]}))
        destinos().abrir("orcamentos", "amostra", {id:"o1"})
        compare(abertas.length, 1)
        const rota = abertas.pop()
        compare(rota.props.cobrirValores, true)
        const t = mostrar(rota.tela, rota.props)
        tryVerify(() => !!texto(t, "Ver a venda") && !!texto(t, "Peça de teste"))
        verify(!texto(t, "83,21"))
        mouseClick(texto(t, "Ver a venda"))
        tryVerify(() => abertas.length === 1)
        compare(abertas[0].tela, "TelaVenda")
        compare(abertas[0].props.vendaId, "v1")
        compare(abertas[0].props.cobrirValores, true)
        semAcao()
    }
    function test_vendas_somente_consulta() {
        const t = mostrar("TelaVendas", {buscaInicial:"amostra"})
        compare(barra(t).texto, "amostra")
        responder(esperarPedido("vendas","amostra"), [
            {id:"v1", titulo:"Venda concluída", detalhe:"Cliente amostra", cancelada:false},
            {id:"v2", titulo:"Venda antiga", detalhe:"Cliente amostra", cancelada:true}])
        tryVerify(() => !!texto(t,"Cancelada"))
        const primeira = texto(t,"Venda concluída"), segunda = texto(t,"Venda antiga")
        verify(!!primeira && !!segunda)
        verify(primeira.mapToItem(t,0,0).y < segunda.mapToItem(t,0,0).y)
        mouseClick(segunda)
        tryVerify(() => abertas.length === 1)
        compare(abertas[0].tela, "TelaVenda")
        compare(abertas[0].props.vendaId, "v2")
        semAcao()
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(bancada.rodar(raiz, CENA, api=API, casos=sys.argv[2:]))
