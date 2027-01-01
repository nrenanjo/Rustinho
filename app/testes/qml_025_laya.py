#!/usr/bin/env python3
"""025. O Laya nas telas: a aba dele em Configurações, as três buscas de peças e o assistente de XML, com o Main de verdade.

- a aba aparece com e sem a senha do gerente, com os três disjuntores, e a falha ao gravar devolve a caixa ao que vale;
- a lista da busca comum aparece na hora; a ordem do Laya chega depois e só vale para o mesmo texto;
- o Enter e o clique logo depois da troca não escolhem a peça que entrou no lugar da outra;
- a peça que a pessoa já tinha marcado continua marcada; a escolha é contada ao Laya;
- num item do XML, a sugestão dele vem na frente; nas Peças novas, "É esta" liga o item à peça.

Com RUSTINHO_FOTOS=<pasta>, grava a aba e as listas.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_025_laya.py [raiz] [caso...]
"""
import os
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402
import qml_024_assistente as assistente  # noqa: E402
import qml_024_configuracoes as configuracoes  # noqa: E402

# As consultas do Laya esperam o teste entregar a resposta; as outras respondem na hora.
API = assistente.API.replace("    function consultar() {}\n", """    property var doLaya: []
    property bool segurarBusca: false
    function consultar(canal, cmd, dados, depois) {
        if (cmd.startsWith("laya_") || (segurarBusca && cmd === "produtos_buscar"))
            doLaya = doLaya.filter(c => c.canal !== canal).concat({canal: canal, cmd: cmd, dados: dados, depois: depois})
        else
            depois(responder(cmd, dados))
    }
""").replace("    function esquecer(canal) {}\n", "    function esquecer(canal) { doLaya = doLaya.filter(c => c.canal !== canal) }\n"
             ).replace('function novaChave() { return "prova" }', 'property var chaves: []\n    function novaChave() { return "prova" + chaves.push(0) }')
assert "property var doLaya" in API and "chaves.push(0)" in API and "c.canal !== canal) }" in API

CENA = (assistente.CENA[:assistente.CENA.index("    // ================================================================== Os três montes")]
        .replace('name: "Assistente024"', 'name: "Laya025"')) + "    property var n: null\n" + configuracoes.NUCLEO_CONFIG + r"""
    readonly property string fotos: FOTOS
    function foto(nome) { if (fotos !== "") { wait(120); grabImage(w.contentItem).save(fotos + "/" + nome + ".png") } }

    // ---- As buscas ----
    function resumo(id, nome) {
        return {id: id, codigo: id.toUpperCase(), nome: nome, marca: "MARCA", unidade: "UN", codigoOriginal: "", local: "", preco: "10,00", estoque: "3",
                estoqueValor: 3000, estoqueBaixo: false, ativo: true, oferta: false, servico: false, aplicacoes: "", codigoExato: false, achou: "",
                codigoAchado: "", codigoFornecedor: "", fornecedorNome: "", naoGtin: false}
    }
    readonly property var tres: [resumo("a", "Lona de freio dianteira"), resumo("b", "Lona de freio traseira"), resumo("c", "Lona de freio Scania 124")]
    readonly property var parecida: Object.assign(resumo("d", "Pastilha de freio Scania 124"), {achou: "Parecida"})
    // Tudo o que a ficha da peça lê, para ela abrir como a do núcleo.
    readonly property var fichaVazia: ({
        tipo: "produto", codigoBarras: "", categoria: "", variacao: "", ofertaPreco: "", ofertaAte: "", fiscal: {}, custo: "", descontoMaximo: "",
        acompanha: true, estadoPrecos: "", estoqueInicial: "", estoqueMinimo: "", ncm: "", cest: "", origem: 0, csosn: "", monofasico: false,
        tributacao: "", anpCodigo: "", anpDescricao: "", peso: "", comissao: "", observacoes: "", aplicacoes: [], equivalentes: [],
        codigoAviso: "", fornecedores: [],
        precos: [1, 2, 3, 4, 5].map(i => ({tabela: i, nome: "Tabela " + i, preco: i === 1 ? "10,00" : "", lucro: "", lucroSugerido: "", lucroSugeridoServico: ""}))})
    property var achadas: []
    property var lida: ({disponivel: true, buscas: true, assistente: true, seguir: true, velocidade: "boa", aprendidas: 12})
    function comBusca(l) {
        Api.segurarBusca = false
        achadas = l
        const r = Object.assign({}, Api.respostas)
        r.produtos_buscar = () => ok({itens: achadas, total: 20, lidas: achadas.length, continuar: "", temMais: false})
        r.produto_por_codigo = () => ok({id: "", repetidos: 0, opcoes: [], esperando: 0})
        r.laya_aprender = () => ok({})
        r.laya_ler = () => ok(lida)
        n = novoNucleo()
        r.config_ler = () => ok(n.config)
        r.sync_ler = () => ok(n.sync)
        r.permissao = () => ok({pode: w.estado.usuario.gerente})
        for (const p of tres.concat(parecida)) peca(p.id, Object.assign({}, fichaVazia, p, {aplicacoes: []}))
        Api.respostas = r
        Api.chamados = []
        Api.doLaya = []
    }
    function ir(qual, props, nome) {
        w.trocarPara("TelaInicio", {})
        tryVerify(() => pilha().currentItem !== null && !pilha().busy, 2000)
        w.abrir(qual, props || {})
        tryVerify(() => pilha().currentItem && !pilha().busy && String(pilha().currentItem).includes(qual), 3000)
        tela = pilha().currentItem
        wait(60)
    }
    // O campo da busca está com o cursor assim que a tela abre.
    function digitar(t) {
        const campo = w.activeFocusItem
        verify(campo && campo.text !== undefined, "o cursor não está na busca")
        campo.selectAll()
        for (const c of t) keyClick(c)
        compare(campo.text, t)
    }
    function pedido(cmd) { tryVerify(() => Api.doLaya.some(c => c.cmd === cmd), 2000, "o Laya não foi chamado"); return Api.doLaya.find(c => c.cmd === cmd) }
    function entregar(p, dados) { p.depois({ok: true, dados: dados}); wait(30) }
    function aprendeu() { return Api.chamados.filter(c => c.cmd === "laya_aprender").map(c => c.dados) }
    function lista(nome) { return todos(tela, i => i.objectName === nome)[0] }
    function nasPecas() { const l = lista("listaDePecas"); return Array.from({length: l.count}, (_, i) => l.model.get(i).id).join("") }
    function abriu() { return pilha().currentItem !== tela }
    function test_pecas_resposta_durante_digitacao() {
        comBusca(tres)
        ir("TelaPecas")
        Api.segurarBusca = true
        digitar("lona")
        const antiga = pedido("produtos_buscar")
        digitar("freio")
        antiga.depois(ok({itens: [tres[0]], total: 3, lidas: 1, temMais: false}))
        compare(nasPecas(), "abc", "a resposta atrasada não deve refazer a lista")
        verify(!Api.doLaya.some(p => p.cmd === "laya_buscar"), "não sugerir para texto ultrapassado")
        tryVerify(() => Api.doLaya.some(p => p.cmd === "produtos_buscar" && p.dados.texto === "freio"), 2000)
        entregar(pedido("produtos_buscar"), {itens: [tres[1]], total: 3, lidas: 1, temMais: false})
        compare(nasPecas(), "b")
        compare(pedido("laya_buscar").dados.texto, "freio")
    }
    function test_pecas_volta_sem_trocar_a_ordem_enquanto_rele() {
        comBusca(tres)
        ir("TelaPecas")
        digitar("lona")
        entregar(pedido("laya_buscar"), {ordem: ["c", "a", "b"], parecidas: []})
        compare(nasPecas(), "cab")
        Api.doLaya = []
        tela.buscar(true)
        compare(nasPecas(), "cab", "voltar não pode embaralhar a lista enquanto o Laya responde")
        compare(lista("listaDePecas").currentIndex, 0)
        entregar(pedido("laya_buscar"), {ordem: ["b", "a", "c"], parecidas: []})
        compare(nasPecas(), "bac")
        achadas = [Object.assign({}, tres[0], {codigoExato:true}), tres[2]]
        tela.buscar(true)
        compare(nasPecas(), "ac", "a releitura respeita o novo resultado, inclusive o código exato")
    }
    function voltarComLaya() {
        comBusca(tres)
        ir("TelaPecas")
        digitar("lona")
        entregar(pedido("laya_buscar"), {ordem: ["c","a","b"], parecidas: []})
        compare(nasPecas(), "cab")
        Api.doLaya = []
        tela.buscar(true)
        compare(nasPecas(), "cab")
        return pedido("laya_buscar")
    }
    function test_volta_desligado() {
        entregar(voltarComLaya(), {ordem: [], parecidas: [], falta: false})
        compare(nasPecas(), "abc", "sem o Laya a ordem volta a ser a comum")
        compare(lista("listaDePecas").currentIndex, 2, "mantém selecionada a peça c")
    }
    function test_volta_provisoria() {
        const p = voltarComLaya()
        Api.doLaya = []
        entregar(p, {ordem: ["a","b","c"], parecidas: [], falta:true})
        compare(nasPecas(), "cab", "a ordem provisória não deve deslocar a seleção na volta")
        entregar(pedido("laya_buscar"), {ordem: ["a","c","b"], parecidas: [], falta:false})
        compare(nasPecas(), "acb")
        compare(lista("listaDePecas").currentIndex, 1, "mantém selecionada a peça c")
    }
    function test_volta_com_ordem_comum() {
        comBusca(tres)
        ir("TelaPecas")
        digitar("lona")
        entregar(pedido("laya_buscar"), {ordem:["a","b","c"], parecidas:[]})
        Api.doLaya = []
        tela.buscar(true)
        const p = pedido("laya_buscar")
        Api.doLaya = []
        entregar(p, {ordem:["b","a","c"], parecidas:[], falta:true})
        compare(nasPecas(), "abc", "a ordem final anterior já era a comum")
        entregar(pedido("laya_buscar"), {ordem:["a","b","c"], parecidas:[], falta:false})
        compare(nasPecas(), "abc")
        compare(lista("listaDePecas").currentIndex, 0)
    }
    function test_volta_se_a_consulta_falha() {
        voltarComLaya().depois({ok:false})
        compare(nasPecas(), "abc")
        compare(lista("listaDePecas").currentIndex, 2)
    }
    function test_volta_outras_partes_data() {
        return [{tag:"a peça 150 já foi movida", carregada:true}, {tag:"a peça 150 ainda não tinha chegado", carregada:false}]
    }
    function test_volta_outras_partes(d) {
        const todas = Array.from({length:200}, (_,i) => resumo("f" + (i+1), "Lona " + (i+1)))
        comBusca(todas.slice(0,100))
        ir("TelaPecas")
        digitar("lona")
        const p = pedido("laya_buscar")
        function mais() { tela.acrescentar({itens:todas.slice(100), lidas:200, temMais:false}) }
        if (d.carregada) mais()
        entregar(p, {ordem:["f150","f1","f3"], parecidas:[]})
        if (!d.carregada) mais()
        const anterior = nasPecas()
        const l = lista("listaDePecas")
        l.currentIndex = 102
        const escolhida = l.model.get(l.currentIndex).id
        Api.doLaya = []
        achadas = todas
        tela.buscar(true)
        compare(nasPecas(), anterior, "reaplicar só o que realmente mudou antes da volta")
        entregar(pedido("laya_buscar"), {ordem:[], parecidas:[]})
        compare(l.model.get(149).id, "f150", "a peça volta para a posição exata, inclusive após a primeira parte")
        compare(nasPecas(), todas.map(p => p.id).join(""))
        compare(l.model.get(l.currentIndex).id, escolhida)
    }
    function test_pecas_arruma_e_espera_a_pessoa_ver() {
        comBusca(tres)
        ir("TelaPecas")
        digitar("lona")
        const p = pedido("laya_buscar")
        compare(p.dados.texto, "lona")
        compare(nasPecas(), "abc", "a lista da busca comum já está na tela, sem esperar")
        entregar(p, {ordem: ["c", "a", "b"], parecidas: [parecida]})
        compare(nasPecas(), "cabd")
        compare(lista("listaDePecas").currentIndex, 0)
        foto("pecas")
        keyClick(Qt.Key_Return)
        wait(50)
        verify(!abriu(), "o Enter era para a peça que estava ali antes")
        compare(aprendeu(), [])
        wait(750)
        keyClick(Qt.Key_Return)
        tryVerify(() => abriu(), 2000)
        compare(aprendeu(), [{texto: "lona", produtoId: "c"}])
    }
    function conferirMarcas(raiz, esperadas) {
        const marcas = todos(raiz, i => i.objectName === "marcaLaya" && aVista(i))
        compare(marcas.map(m => m.parent.ordemDaLinha).sort((a,b) => a-b), esperadas, "só as sugestões recebem o L")
        for (const m of marcas) {
            tryCompare(m, "status", Image.Ready)
            verify(m.source.toString().endsWith("/icone/L-Laya.png"))
            verify(m.width > 0 && m.height === m.width && m.width <= m.parent.folgaDaLinha)
            compare(m.x + m.width, m.parent.width)
            compare(m.y + m.height, m.parent.height)
        }
    }

    function test_marca_em_cada_sugestao() {
        comBusca(tres)
        ir("TelaPecas")
        digitar("lona")
        conferirMarcas(tela, [])
        const outra = Object.assign({}, parecida, {id: "e", nome: "Pastilha traseira"})
        entregar(pedido("laya_buscar"), {ordem: ["c", "b", "a"], parecidas: [parecida, outra]})
        compare(nasPecas(), "cbade")
        conferirMarcas(tela, [3,4])
        foto("marcas")
        digitar("pastilha")
        tryCompare(lista("listaDePecas"), "count", 3)
        conferirMarcas(tela, [])
    }

    // As parecidas aparecem na hora; a leitura dele vem depois e só acerta a ordem.
    function test_pecas_em_dois_tempos() {
        comBusca(tres.slice(0, 2))
        ir("TelaPecas")
        digitar("lona")
        const outra = Object.assign({}, tres[2], {achou: "Parecida"})
        const rapido = pedido("laya_buscar")
        compare(rapido.dados, {texto: "lona", inativas: false, rapido: true})
        Api.doLaya = []
        entregar(rapido, {ordem: ["b", "a", "d", "c"], parecidas: [parecida, outra], falta: true})
        compare(nasPecas(), "badc")
        const lento = pedido("laya_buscar")
        compare(lento.dados, {texto: "lona", inativas: false, rapido: false})
        Api.doLaya = []
        entregar(lento, {ordem: ["a", "b", "c", "d"], parecidas: [outra, parecida], falta: false})
        compare(nasPecas(), "abcd", "nenhuma peça repetida")
        compare(Api.doLaya.length, 0, "não pergunta uma terceira vez")
    }
    // O Enter de quem tem pressa não põe na venda uma peça que só ele achou.
    function test_vender_so_ele_achou() {
        comBusca([])
        ir("TelaVender")
        digitar("pastilha sc 124")
        entregar(pedido("laya_buscar"), {ordem: ["d"], parecidas: [parecida], falta: false})
        compare(resultados(), "d")
        wait(750)
        keyClick(Qt.Key_Return)
        wait(100)
        compare(tela.carrinho.length, 0)
        compare(resultados(), "d", "a lista continua ali para escolher")
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return)
        tryCompare(tela.carrinho, "length", 1)
        compare(tela.carrinho[0].produtoId, "d")
    }
    function test_vender_em_dois_tempos() {
        comBusca(tres.slice(0, 2))
        ir("TelaVender")
        digitar("lona")
        const outra = Object.assign({}, tres[2], {achou: "Parecida"})
        const rapido = pedido("laya_buscar")
        Api.doLaya = []
        entregar(rapido, {ordem: ["b", "a", "d", "c"], parecidas: [parecida, outra], falta: true})
        compare(resultados(), "badc")
        entregar(pedido("laya_buscar"), {ordem: ["a", "b", "c", "d"], parecidas: [outra, parecida], falta: false})
        compare(resultados(), "abcd")
    }
    function test_pecas_a_marcada_continua_marcada() {
        comBusca(tres)
        ir("TelaPecas")
        digitar("lona")
        const p = pedido("laya_buscar")
        keyClick(Qt.Key_Down)
        compare(lista("listaDePecas").currentIndex, 1)
        entregar(p, {ordem: ["c", "a", "b"], parecidas: []})
        compare(nasPecas(), "cab")
        compare(lista("listaDePecas").currentIndex, 2, "a pessoa tinha marcado a peça b")
    }
    function test_pecas_resposta_de_outro_texto_nao_vale() {
        comBusca(tres)
        ir("TelaPecas")
        digitar("lona")
        const velho = pedido("laya_buscar")
        keyClick("s")
        entregar(velho, {ordem: ["c", "a", "b"], parecidas: [parecida]})
        compare(nasPecas(), "abc")
    }
    function test_pecas_sem_troca_o_enter_vale_na_hora() {
        comBusca(tres)
        ir("TelaPecas")
        digitar("lona")
        entregar(pedido("laya_buscar"), {ordem: ["a", "b", "c"], parecidas: []})
        keyClick(Qt.Key_Return)
        tryVerify(() => abriu(), 2000)
    }
    function test_pecas_so_ele_achou() {
        comBusca([])
        ir("TelaPecas")
        digitar("pastilha sc 124")
        entregar(pedido("laya_buscar"), {ordem: [], parecidas: [parecida]})
        compare(nasPecas(), "d")
        verify(todos(tela, i => i.text === "Parecida" && aVista(i)).length > 0, "a pessoa vê que é uma parecida")
        foto("pecas_so_parecida")
    }

    function resultados() { return tela.resultados.map(p => p.id).join("") }
    function test_vender_digitacao_nao_espera_catalogo() {
        comBusca(tres)
        ir("TelaVender")
        Api.segurarBusca = true
        digitar("lona")
        const p = pedido("produtos_buscar")
        digitar("3*freio")
        entregar(p, {itens: tres})
        compare(resultados(), "")
        tryVerify(() => Api.doLaya.some(c => c.dados.texto === "freio"))
        entregar(pedido("produtos_buscar"), {itens: [tres[1]]})
        compare(resultados(), "b")
        compare(w.activeFocusItem.text, "3*freio")
    }
    function test_vender_toque_na_lista_anterior() {
        comBusca(tres)
        ir("TelaVender")
        digitar("lona")
        pedido("laya_buscar")
        achadas = [parecida]
        digitar("3*pastilha")
        tela.escolherResultado(0)
        compare(tela.carrinho.length, 0)
        compare(aprendeu(), [])
        compare(w.activeFocusItem.text, "3*pastilha")
        tryCompare(tela, "resultadosDe", "pastilha")
    }
    function test_vender_soma_recusada() {
        comBusca(tres)
        ir("TelaVender")
        tela.adicionar("a", "1")
        Api.respostas = Object.assign({}, Api.respostas, {numero_somar: () => ({ok: false, erro: "Confira a quantidade."})})
        digitar("2*lona")
        pedido("laya_buscar")
        keyClick(Qt.Key_Return)
        compare(tela.carrinho[0].quantidade, "1")
        compare(w.activeFocusItem.text, "2*lona")
        compare(aprendeu(), [])
        Api.respostas = Object.assign({}, Api.respostas, {produto_por_codigo: () => ok({id: "a", repetidos: 1})})
        digitar("2*123")
        keyClick(Qt.Key_Return)
        compare(w.activeFocusItem.text, "2*123")
    }
    function test_vender_marcou_a_primeira() {
        comBusca(tres)
        ir("TelaVender")
        digitar("lona")
        const p = pedido("laya_buscar")
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Up)
        entregar(p, {ordem: ["c", "a", "b"], parecidas: []})
        wait(750)
        keyClick(Qt.Key_Return)
        compare(tela.carrinho[0].produtoId, "a")
    }
    function test_pecas_marcou_a_primeira() {
        comBusca(tres)
        ir("TelaPecas")
        digitar("lona")
        const p = pedido("laya_buscar")
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Up)
        entregar(p, {ordem: ["c", "a", "b"], parecidas: []})
        const l = lista("listaDePecas")
        compare(l.model.get(l.currentIndex).id, "a")
    }
    function test_pecas_exata_ja_na_tela() {
        comBusca([Object.assign({}, tres[0], {codigoExato: true}), tres[1]])
        ir("TelaPecas")
        digitar("abc123")
        entregar(pedido("laya_buscar"), {ordem: ["b", "a"], parecidas: []})
        compare(nasPecas(), "ab", "o cadastro pode ter mudado entre as duas consultas")
        conferirMarcas(tela, [])
    }
    function test_vender() {
        comBusca(tres)
        ir("TelaVender")
        digitar("3*lona")
        const p = pedido("laya_buscar")
        compare(p.dados.texto, "lona", "sem a quantidade")
        compare(resultados(), "abc")
        entregar(p, {ordem: ["c", "a", "b"], parecidas: [parecida]})
        compare(resultados(), "cabd")
        conferirMarcas(tela, [3])
        foto("vender")
        keyClick(Qt.Key_Return)
        wait(50)
        compare(tela.carrinho.length, 0, "a peça errada não entra na venda")
        wait(750)
        keyClick(Qt.Key_Return)
        tryCompare(tela.carrinho, "length", 1)
        compare([tela.carrinho[0].produtoId, tela.carrinho[0].quantidade], ["c", "3"])
        compare(aprendeu(), [{texto: "lona", produtoId: "c"}])
        compare(Api.doLaya.length, 0)
    }
    function test_vender_codigo_repetido_fica_como_esta() {
        comBusca(tres)
        ir("TelaVender")
        digitar("lona")
        const p = pedido("laya_buscar")
        tela.avisadoRepetido = "lona"
        entregar(p, {ordem: ["c", "a", "b"], parecidas: [parecida]})
        compare(resultados(), "abc")
    }

    // ---- O assistente de XML ----
    function janelinha(titulo) { return Array.from(ServicosDaTela.janelinhasAbertas).find(j => j.titulo === titulo) }
    function test_assistente_digitacao_nao_espera_catalogo() {
        nova("n0", forns[0], {descricao: "LONA"})
        responder()
        comBusca(tres)
        abrir()
        apertar("botaoRevisarNovas")
        tryCompare(tela, "pagina", "novas")
        tryVerify(() => w.activeFocusItem && w.activeFocusItem.objectName === "caixaLinha0", 3000)
        tela.escolherExistente("n0")
        tryVerify(() => w.activeFocusItem && w.activeFocusItem.text === "lona", 2000)
        const j = janelinha("Qual é a peça?")
        Api.segurarBusca = true
        digitar("freio")
        const p = pedido("produtos_buscar")
        digitar("filtro")
        entregar(p, {itens: [tres[1]]})
        compare(j.itensDe, "lona")
        tryVerify(() => Api.doLaya.some(c => c.dados.texto === "filtro"))
        entregar(pedido("produtos_buscar"), {itens: []})
        compare(j.itensDe, "filtro")
        compare(j.itens.length, 0)
    }
    function test_assistente_preserva_codigo_exato() {
        nova("n0", forns[0], {descricao: "ABC123 LONA"})
        responder()
        const exata = Object.assign({}, tres[0], {codigo: "ABC123", codigoExato: true})
        comBusca([exata, tres[1]])
        abrir()
        apertar("botaoRevisarNovas")
        tryCompare(tela, "pagina", "novas")
        tryVerify(() => w.activeFocusItem && w.activeFocusItem.objectName === "caixaLinha0", 3000)
        Api.doLaya = []
        tela.escolherExistente("n0")
        tryVerify(() => janelinha("Qual é a peça?"), 2000)
        const j = janelinha("Qual é a peça?")
        entregar(pedido("laya_sugerir"), {sugestoes: [tres[2], tres[0]]})
        compare(j.itens.map(x => x.id).join(""), "acb")
        verify(j.itens[0].codigoExato)
        conferirMarcas(j.contentItem, [1])
    }
    function test_assistente_marcou_a_primeira() {
        nova("n0", forns[0], {descricao: "LONA"})
        responder()
        comBusca(tres)
        abrir()
        apertar("botaoRevisarNovas")
        tryCompare(tela, "pagina", "novas")
        tryVerify(() => w.activeFocusItem && w.activeFocusItem.objectName === "caixaLinha0", 3000)
        Api.doLaya = []
        tela.escolherExistente("n0")
        tryVerify(() => w.activeFocusItem && w.activeFocusItem.text === "lona", 2000)
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Up)
        entregar(pedido("laya_sugerir"), {sugestoes: [tres[2]]})
        wait(750)
        keyClick(Qt.Key_Return)
        tryVerify(() => tela.ligacaoDe("n0") !== null, 2000)
        compare(tela.ligacaoDe("n0").produtoId, "a")
    }
    function test_assistente_sugere_na_peca_nova() {
        nova("n0", forns[0], {descricao: "LONA FREIO SCANIA 124"})
        nova("n1", forns[0], {descricao: "PARAFUSO"})
        responder()
        comBusca(tres)
        abrir()
        apertar("botaoRevisarNovas")
        tryCompare(tela, "pagina", "novas")
        // Uma de cada vez, e cada linha que aparece é perguntada uma vez só.
        const respostas = {n0: [tres[2]], n1: []}
        const vistos = []
        for (let i = 0; i < 2; ++i) {
            const p = pedido("laya_sugerir")
            vistos.push(p.dados.id)
            Api.doLaya = []
            entregar(p, {sugestoes: respostas[p.dados.id]})
        }
        compare(vistos.sort(), ["n0", "n1"])
        compare(Api.doLaya.length, 0)
        compare(texto("layaLinha0"), "Parece a peça C · Lona de freio Scania 124")
        verify(!item("layaLinha1"))
        conferirMarcas(tela, [0])
        foto("novas")
        apertar("eEstaLinha0")
        compare(tela.ligacaoDe("n0").produtoId, "c")
        verify(!item("layaLinha0"), "decidida, a sugestão sai")
        conferirMarcas(tela, [])
    }
    function test_assistente_sugestao_na_frente_da_busca_data() {
        return [{tag: "muda de lugar", lista: tres}, {tag: "já era a primeira", lista: [tres[2], tres[0], tres[1]]}]
    }
    function test_assistente_sugestao_na_frente_da_busca(d) {
        nova("n0", forns[0], {descricao: "LONA FREIO SCANIA 124"})
        responder()
        comBusca(d.lista)
        abrir()
        apertar("botaoRevisarNovas")
        tryCompare(tela, "pagina", "novas")
        tryVerify(() => w.activeFocusItem && w.activeFocusItem.objectName === "caixaLinha0", 3000)
        wait(100)
        Api.doLaya = []
        tela.escolherExistente("n0")
        tryVerify(() => janelinha("Qual é a peça?"), 2000)
        const j = janelinha("Qual é a peça?")
        const p = pedido("laya_sugerir")
        compare(p.dados.id, "n0")
        entregar(p, {sugestoes: [Object.assign({}, tres[2], {achou: "Sugestão do Laya"})]})
        compare(j.itens.map(x => x.id).join(""), "cab")
        conferirMarcas(j.contentItem, [0])
        foto("escolher")
        wait(750)
        tryVerify(() => w.activeFocusItem && w.activeFocusItem.text === "lona", 2000, "o cursor está em " + w.activeFocusItem)
        keyClick(Qt.Key_Return)
        tryVerify(() => tela.ligacaoDe("n0") !== null, 2000, "nada foi escolhido")
        compare(tela.ligacaoDe("n0").produtoId, "c")
        compare(aprendeu(), [], "a própria ligação já ensina")
    }

    // O que só o Laya achou não entra pelo Enter de quem nem olhou: na importação, a ligação grava na hora.
    function test_escolher_peca_que_a_busca_nao_achou_data() {
        return [{tag: "a busca não achou nada", achadas: []}, {tag: "a busca achou outra", achadas: [tres[0]]}]
    }
    function test_escolher_peca_que_a_busca_nao_achou(d) {
        nova("n0", forns[0], {descricao: "LONA FREIO SCANIA 124"})
        responder()
        comBusca(d.achadas)
        abrir()
        apertar("botaoRevisarNovas")
        tryCompare(tela, "pagina", "novas")
        tryVerify(() => w.activeFocusItem && w.activeFocusItem.objectName === "caixaLinha0", 3000)
        wait(100)
        Api.doLaya = []
        tela.escolherExistente("n0")
        tryVerify(() => janelinha("Qual é a peça?"), 2000)
        const j = janelinha("Qual é a peça?")
        entregar(pedido("laya_sugerir"), {sugestoes: [Object.assign({}, tres[2], {achou: "Sugestão do Laya"})]})
        compare(j.itens[0].id, "c", "a sugestão continua na frente")
        wait(750)
        keyClick(Qt.Key_Return)
        wait(100)
        verify(j.visible, "O_ENTER_ESCOLHEU_O_QUE_A_BUSCA_NAO_ACHOU")
        compare(tela.ligacaoDe("n0"), null)
        // Com a seta a pessoa marca a sugestão, e aí o Enter vale.
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return)
        tryVerify(() => tela.ligacaoDe("n0") !== null, 2000, "a sugestão marcada não entrou")
        compare(tela.ligacaoDe("n0").produtoId, "c")
    }

    // ---- A aba ----
    function test_aba_data() {
        const l = []
        for (const t of ["dely", "cerejeira"]) for (const o of [false, true]) l.push({tag: t + (o ? "-olho" : ""), tema: t, olho: o})
        return l
    }
    function test_aba(d) {
        Tema.tema = d.tema
        Tema.oculto = d.olho
        comBusca([])
        const gravados = []
        let falha = false
        Api.respostas = Object.assign({}, Api.respostas, {laya_salvar: p => {
            gravados.push(p)
            if (falha) return {ok: false, erro: "Não consegui guardar agora."}
            lida = Object.assign({}, lida, p)
            return ok(lida)
        }})
        lida = {disponivel: true, buscas: true, assistente: true, seguir: true, velocidade: "boa", aprendidas: 12}
        w.estado = {usuario: {id: "u2", nome: "Bia", papel: "caixa", gerente: false}, loja: "Loja", caixa: "Caixa 1", validadeOrcamento: 7}
        ir("TelaConfiguracoes", {secao: "laya"})
        verify(!tela.completo, "sem a senha do gerente")
        verify(aTela().includes("Senha do gerente"), "o resto abre com a senha")
        compare(tela.secao, "laya")
        const buscas = item("laya_buscas"), assistente = item("laya_assistente")
        verify(buscas && assistente)
        compare([buscas.checked, assistente.checked], [true, true])
        compare(texto("quantoOLayaAprendeu"), "Ele já aprendeu com 12 escolhas.")
        foto("aba_" + d.tag)
        wait(400) // A página acaba de se acomodar antes do clique.
        mouseClick(buscas, 12, buscas.height / 2)
        compare(gravados, [{buscas: false}])
        compare([buscas.checked, assistente.checked], [false, true])
        const seguir = item("laya_seguir")
        verify(seguir.checked, "de fábrica, segue o computador")
        compare(texto("comoOLayaEsta"), "Ativo agora: este computador dá conta do Laya.")
        mouseClick(seguir, 12, seguir.height / 2)
        compare(gravados.pop(), {seguir: false})
        compare(texto("comoOLayaEsta"), "Ativo agora: o Laya lê sempre.")
        compare([buscas.checked, assistente.checked, seguir.checked], [false, true, false])
        falha = true
        mouseClick(assistente, 12, assistente.height / 2)
        compare(gravados.length, 2)
        compare([buscas.checked, assistente.checked], [false, true], "não gravou: a caixa volta")
        verify(!aTela().includes("Não consegui guardar agora."), "a falha sai no abismo, e não também na tela")
        compare([w.avisosDoAbismo.texto, w.avisosDoAbismo.tipo], ["Não consegui guardar agora.", "erro"])
    }
    function test_aba_com_o_gerente() {
        comBusca([])
        ir("TelaConfiguracoes")
        verify(tela.completo)
        compare(tela.secao, "loja")
        tela.escolherSecao("laya")
        verify(item("laya_buscas"))
        foto("aba_gerente")
    }
    // Dono, 29/12/2026: Impressão, Aparência, Corretor, Laya e Sobre são de todos.
    function test_abas_de_todos() {
        comBusca([])
        const livres = {imprimirDireto: false, imprimirLocal: true, rodapeVenda: "Obrigado", rodapeOrcamento: "", rodapeOs: "",
                        versao: "0.9.20-dev.4", pecas: 321, dados: "/dados/rustinho.db", dispositivo: "disp-1"}
        const gravados = [], senhas = []
        let recusa = null
        Api.respostas = Object.assign({}, Api.respostas, {
            ajustes_livres_ler: () => ok(livres),
            impressao_salvar: p => { gravados.push(p); return recusa || ok(Object.assign(livres, p)) },
            config_ler: () => { senhas.push("config_ler"); return {ok: false, campo: "gerente", erro: "Só o gerente"} }})
        w.estado = {usuario: {id: "u2", nome: "Bia", papel: "caixa", gerente: false}, loja: "Loja", caixa: "Caixa 1", validadeOrcamento: 7}
        ir("TelaConfiguracoes")
        compare(todos(tela, i => i.escolhido !== undefined && i.modelo !== undefined && aVista(i))[0].modelo.map(x => x.nome),
                ["Impressão", "Aparência", "Corretor", "Laya", "Sobre"])
        compare(tela.secao, "impressao")
        for (const t of ["Mostrar o local da peça (prateleira) no comprovante de venda", "Recado no pé da folha"])
            verify(aTela().includes(t), t)
        foto("aba_livre_impressao")
        // Muda, salva e não pede a senha de ninguém.
        const direto = todos(tela, i => aVista(i) && String(i.text).startsWith("Imprimir direto"))[0]
        mouseClick(direto, 12, direto.height / 2)
        verify(tela.alterado, "mudou")
        keyClick(Qt.Key_F2)
        compare(gravados, [{imprimirDireto: true, imprimirLocal: true, rodapeVenda: "Obrigado", rodapeOrcamento: "", rodapeOs: ""}])
        verify(!tela.alterado, "salvou")
        // Recusado: a mudança fica na tela, por salvar.
        recusa = {ok: false, campo: "", erro: "Não consegui guardar agora."}
        const local = todos(tela, i => aVista(i) && String(i.text).startsWith("Mostrar o local"))[0]
        wait(600)   // a página acaba de descer para o aviso
        mouseClick(local, 12, local.height / 2)
        keyClick(Qt.Key_F2)
        compare(gravados.length, 2)
        compare([tela.alterado, direto.checked, local.checked], [true, true, false], "recusado, continua por salvar")
        recusa = null
        keyClick(Qt.Key_F2)
        verify(!tela.alterado, "salvou na segunda vez")
        for (const [id, frase] of [["aparencia", "Movimento reduzido"], ["corretor", "Idiomas"], ["laya", "Laya"], ["sobre", "321 peças no banco de dados."]]) {
            tela.escolherSecao(id)
            compare(tela.secao, id)
            wait(60)
            verify(aTela().includes(frase), id + ": " + aTela())
            foto("aba_livre_" + id)
        }
        verify(aTela().includes("Rustinho") && aTela().some(x => String(x).startsWith("0.9.20-dev.4")), aTela())
        // As do gerente não se abrem por aqui.
        for (const id of ["loja", "vendas", "receber", "comissao", "gerente", "backup", "caixas", "historico", "fiscal"]) {
            tela.escolherSecao(id)
            compare(tela.secao, "sobre")
        }
        compare(senhas, [])
        compare(Array.from(ServicosDaTela.janelinhasAbertas).length, 0)
    }
    // Com o gerente, mudar só a Impressão também não pede senha.
    function test_impressao_com_o_gerente() {
        comBusca([])
        const cmds = []
        const antes = Api.respostas
        Api.respostas = Object.assign({}, antes, {impressao_salvar: p => { cmds.push("impressao_salvar"); return ok(p) },
                                                 config_salvar: p => { cmds.push("config_salvar"); return ok(p) }})
        ir("TelaConfiguracoes")
        verify(tela.completo)
        tela.escolherSecao("impressao")
        const local = todos(tela, i => aVista(i) && String(i.text).startsWith("Mostrar o local"))[0]
        mouseClick(local, 12, local.height / 2)
        keyClick(Qt.Key_F2)
        compare(cmds, ["impressao_salvar"])
    }
    function test_outra_parte_continua_pedindo_a_senha() {
        comBusca([])
        w.estado = {usuario: {id: "u2", nome: "Bia", papel: "caixa", gerente: false}, loja: "Loja", caixa: "Caixa 1", validadeOrcamento: 7}
        w.abrir("TelaConfiguracoes", {secao: "loja"})
        wait(100)
        verify(!String(pilha().currentItem).includes("TelaConfiguracoes"))
        verify(Array.from(ServicosDaTela.janelinhasAbertas).length > 0, "pede a senha")
    }
    function test_aba_sem_o_arquivo() {
        comBusca([])
        lida = {disponivel: false, buscas: true, assistente: true, seguir: true, velocidade: "", aprendidas: 0}
        ir("TelaConfiguracoes", {secao: "laya"})
        compare(texto("quantoOLayaAprendeu"), "O Laya não veio neste computador. O Rustinho funciona normalmente sem ele.")
        verify(!item("comoOLayaEsta"), "sem ele, não há o que dizer da velocidade")
    }
    function test_aba_arquivo_estragado() {
        comBusca([])
        lida = {disponivel: true, soPalavras: true, buscas: true, assistente: true, seguir: false, velocidade: "", aprendidas: 0}
        ir("TelaConfiguracoes", {secao: "laya"})
        compare(texto("comoOLayaEsta"), "O arquivo do Laya não abriu. O Rustinho continua comparando as palavras.")
    }
}
"""


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(AQUI.parents[1])
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    sistema = bancada.SISTEMA.replace("signal aberto", "signal salvou(int pedido, string resposta)\n    signal aberto")
    return bancada.rodar(raiz, CENA.replace("FOTOS", '"' + fotos + '"'), api=API, extras={"Sistema": sistema}, casos=sys.argv[2:])


if __name__ == "__main__":
    sys.exit(main())
