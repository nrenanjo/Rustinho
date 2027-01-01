#!/usr/bin/env python3
"""024 T103. O Início novo: cada função da tabela do `02a` §2.7 no lugar novo, com o programa inteiro (Main.qml) e o
núcleo de mentira.

- busca universal (Enter abre a primeira lista e F11 foca a barra), Colar e Copiar nas pontas;
- pílulas: abrir, "em breve", estrelinha (fixar e soltar, até 4), toque longo, Rascunhos com a contagem;
- teclado do `05` §13.2: Tab, setas, Início, Fim e Esc;
- os avisos, a queda e a senha nova que não valeu são pílulas do abismo (as regras delas estão em qml_023_inicio.py): aqui, o
  que elas fazem com o resto do Início;
- saudação, nome comprido (o ramo da Cerejeira cede primeiro), data, loja e computador; a grade inteira em 1366 × 768;
- as dicas do mouse, a rolagem que segue o foco e o Tab com a grade rolada.

Cada prova reprova se a função dela for desligada.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_inicio_novo.py [raiz] [caso...]
"""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402
sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_024_configuracoes as loja  # noqa: E402

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "InicioNovo024"
    when: windowShown
    width: 200; height: 100
    property var w: null
    property var t: null
    property var fixas: []
    property var avisos: []
    property var trabalhos: ({ok: true, dados: {meus: [], deOutroCaixa: [], deUsuariosDesativados: [], deixadosNaQueda: [],
                                                outrosAtivos: {usuariosComTrabalho: 0, totalTrabalhos: 0}}})
    readonly property var funcoes: @FUNCOES@
""" + loja.NUCLEO_CONFIG + """

    // ---- o núcleo de mentira: a mesma conta do menu.rs (as fixadas primeiro, até quatro) ----
    function menu() {
        const ordem = fixas.map(id => funcoes.find(f => f.id === id)).concat(funcoes.filter(f => !fixas.includes(f.id)))
        return {ok: true, dados: {todos: ordem.map(f => Object.assign({}, f, {fixo: fixas.includes(f.id), podeFixar: fixas.length < 4}))}}
    }
    function fixar(d) {
        if (d.fixo && fixas.length >= 4)
            return {ok: false, erro: "Já há 4 funções fixadas. Solte uma antes de fixar outra."}
        fixas = d.fixo ? fixas.concat(d.id) : fixas.filter(x => x !== d.id)
        return menu()
    }

    function init() {
        fixas = []
        avisos = []
        trabalhos = {ok: true, dados: {meus: [], deOutroCaixa: [], deUsuariosDesativados: [], deixadosNaQueda: [],
                                       outrosAtivos: {usuariosComTrabalho: 0, totalTrabalhos: 0}}}
        Tema.tema = "dely"
        const dados = novoNucleo()
        Api.respostas = {
            config_ler: {ok:true, dados:dados.config}, gerente_ler: {ok:true, dados:dados.permissoes},
            sync_ler: {ok:true, dados:dados.sync}, backup_ler: {ok:true, dados:dados.backup},
            menu: () => menu(), menu_fixar: d => fixar(d), menu_usar: {ok: true, dados: null},
            avisos_do_dia: () => copia({ok: true, dados: avisos}), trabalho_listar: () => copia(trabalhos),
            permissao: {ok: true, dados: {pode: true}},
            trabalho_queda_vista: {ok: true, dados: null},
            aviso_dispensar: {ok: true, dados: {dispensado: true}}, aviso_resolver: {ok: true, dados: null},
            lembranca_ler: p => Api.lerLembranca(p, w.estado, null),
            lembranca_guardar: p => Api.guardarLembranca(p, w.estado),
            produtos_buscar: {ok: true, dados: {itens: [], total: 0, temMais: false}},
            caixa_estado: {ok: true, dados: {aberto: false, resumo: null, caixa: "Caixa 1", historico: [], lojaToda: false, gaveta: null,
                                          souGaveta: false, caixaDaLoja: null, computadores: []}}
        }
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        verify(w)
        w.showNormal()
        tamanho(1366, 768)
        Api.esperaTerminou()  // a cobertura de "aguarde" da abertura
        w.estado = {usuario: {id: "u1", nome: "Ana Souza"}, loja: "Loja Teste Auto Peças", caixa: "Caixa 1"}
    }
    function cleanup() {
        w.visible = false
        w.destroy()
        w = null
        t = null
        Tema.tema = "dely"
        wait(20)
    }

    function copia(x) { return JSON.parse(JSON.stringify(x)) }
    function tamanho(l, a) { w.width = l; w.height = a; assentar(w.contentItem, 40) }
    function inicio() {
        verify(w.trocarPara("TelaInicio"))
        passar(300)
        t = findChild(w.contentItem, "telaInicio")
        verify(t)
        Api.chamados = []
        return t
    }
    function todos(item, achar, lista) {
        lista = lista || []
        if (achar(item))
            lista.push(item)
        for (const f of item.children)
            todos(f, achar, lista)
        return lista
    }
    function aVista(item) {
        for (let i = item; i; i = i.parent)
            if (!i.visible || i.opacity === 0)
                return false
        return true
    }
    function texto(item, s) { return todos(item, i => i.text === s && aVista(i))[0] || null }
    function pilula(id) { const p = findChild(t, "pilula_" + id); verify(p && aVista(p), "a pílula " + id + " não está no Início"); return p }
    function estrela(id) { const e = findChild(t, "estrela_" + id); verify(e, "a pílula " + id + " não tem estrelinha"); return e }
    function campo() { const b = todos(t, i => i.colarCopiar === true && aVista(i))[0]; verify(b, "a busca sumiu"); return b }
    function pedidos(cmd) { return Api.chamados.filter(c => c.cmd === cmd).map(c => c.dados) }
    function pilha() { return todos(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined)[0] }
    function atual() { return pilha().currentItem }
    function naTela(nome) { return String(atual()).indexOf(nome) === 0 }
    function aviso() { return w.avisosDoAbismo }
    function lugar(i) { return i.mapToItem(w.contentItem, 0, 0) }
    function dentro(i, de) {
        const a = lugar(i), b = lugar(de)
        return a.x >= b.x - 0.5 && a.y >= b.y - 0.5 && a.x + i.width <= b.x + de.width + 0.5 && a.y + i.height <= b.y + de.height + 0.5
    }
    // As pílulas na ordem da tela, de cima para baixo e da esquerda para a direita.
    function ordem() {
        return todos(t, i => String(i.objectName).indexOf("pilula_") === 0 && aVista(i))
            .sort((a, b) => lugar(a).y - lugar(b).y || lugar(a).x - lugar(b).x).map(i => i.item.id)
    }
    readonly property var ordemFixa: funcoes.map(f => f.id).concat("rascunhos")
    function foco() { return w.activeFocusItem }

    // ---- busca ----
    function test_busca_abre_pecas() {
        inicio()
        const b = campo()
        verify(b.entrada.activeFocus, "o cursor não nasce na busca")
        b.entrada.text = "  8PK 1515 "
        keyClick(Qt.Key_F11)
        tryVerify(() => naTela("TelaInicio") && b.entrada.activeFocus)
        compare(b.texto, "  8PK 1515 ")
        keyClick(Qt.Key_Return)
        tryVerify(() => naTela("TelaPecas"), 1500, "BUSCA_ABRE_PECAS")
        compare(atual().buscaInicial, "8PK 1515", "o texto não foi junto")
        compare(pedidos("menu_usar").map(x => x.id).join(), "pecas")
        compare(b.texto, "  8PK 1515 ", "a busca do Início se perdeu")
        // Do Início não há a que voltar: a seta de Peças leva ao Início, sem a faixa de retorno.
        compare(pilha().depth, 2)
    }
    function test_f11_sem_texto_e_com_o_foco_numa_pilula() {
        inicio()
        pilula("vender").forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_F11)
        tryVerify(() => naTela("TelaInicio") && campo().entrada.activeFocus, 1500, "F11_DA_PILULA")
        compare(campo().texto, "")
    }
    function test_dentro_da_barra_data() { return [{tag: "larga", l: 1366, a: 768, n: 1}, {tag: "estreita", l: 400, a: 800, n: 0}] }
    // Na janela estreita, como nas outras buscas, o lugar do "F11" é do texto.
    function test_dentro_da_barra(d) {
        inicio()
        tamanho(d.l, d.a)
        const b = campo(), caixa = b.entrada
        const f11 = todos(t, i => i.text === "F11" && aVista(i))
        compare(f11.length, d.n, "um F11 só, e dentro da barra")
        const colar = todos(b, i => i.nome === "colar" && i.dica !== undefined && aVista(i))[0]
        const copiar = todos(b, i => i.nome === "copiar" && i.dica !== undefined && aVista(i))[0]
        verify(colar && copiar, "COLAR_COPIAR")
        for (const i of f11.concat([colar, copiar]))
            verify(dentro(i, caixa), "F11_DENTRO " + i)
        verify(lugar(colar).x - lugar(caixa).x < 24, "Colar não está na ponta esquerda")
        verify(!d.n || lugar(copiar).x > lugar(f11[0]).x + f11[0].width - 1, "Copiar não vem depois do F11")
        verify(lugar(caixa).x + caixa.width - lugar(copiar).x - copiar.width < 24, "Copiar não está na ponta direita")
        compare(todos(t, i => ["busca", "lupa"].includes(i.nome) && aVista(i)).length, 0, "LUPA na busca")
    }
    function test_colar_e_copiar() {
        inicio()
        const b = campo()
        b.entrada.text = "óleo 5w30"
        const botao = n => todos(b, i => i.nome === n && i.dica !== undefined && aVista(i))[0]
        mouseClick(botao("copiar"))
        b.entrada.text = ""
        passar(900) // "Copiado." empurra a tela; o clique no meio do caminho é descartado de propósito
        mouseClick(botao("colar"))
        compare(b.entrada.text, "óleo 5w30", "COLAR_COPIAR")
        verify(b.entrada.activeFocus)
    }
    function test_lembranca() {
        const nome = "busca/TelaInicio"
        Api.respostas.lembranca_ler = d => Api.lerLembranca(d, w.estado, d.tela === nome ? {textos:{"inicio/":"filtro de óleo"}} : null)
        inicio()
        const b = campo()
        compare(b.entrada.text, "filtro de óleo", "a busca não voltou")
        compare(b.entrada.selectedText, "filtro de óleo", "o texto que voltou não está selecionado")
        Api.chamados = []
        keyClick(Qt.Key_X)
        compare(b.entrada.text, "x")
        verify(pedidos("lembranca_guardar").some(x => x.tela === nome && x.estado?.textos["inicio/"] === "x"), "LEMBRANCA imediata")
        // Só pesquisa a partir do segundo caractere. O retorno conserva a busca.
        keyClick(Qt.Key_Return)
        verify(naTela("TelaInicio"))
        b.entrada.text = "x1"
        keyClick(Qt.Key_Return)
        const ultima = () => pedidos("lembranca_guardar").filter(x => x.tela === nome).pop()
        tryVerify(() => naTela("TelaPecas") && ultima().estado.textos["inicio/"] === "x1", 1500, "LEMBRANCA de uma busca já feita")
    }

    function limparAoSairDoInicio(recusar) {
        const nome = "busca/TelaInicio"
        const mensagem = "Não deu para limpar a busca. Ela pode voltar quando você abrir a tela."
        const erros = () => aviso().vivas().map(k => aviso().dizer(k)).filter(a => a.tipo === "erro").map(a => a.texto)
        const guardar = Api.respostas.lembranca_guardar
        let salva = null, resposta = null
        // A bancada registra o pedido antes de responder. Só uma confirmação muda a lembrança.
        Api.respostas.lembranca_ler = p => Api.lerLembranca(p, w.estado, p.tela === nome ? salva : null)
        Api.respostas.lembranca_guardar = p => {
            if (p.tela !== nome) return guardar(p)
            const limpar = p.estado === null
            const r = limpar && recusar ? {ok: false, erro: "Em uso."} : guardar(p)
            if (limpar) resposta = r
            if (r.ok && (limpar ? r.dados?.apagado : r.dados?.guardado)) salva = p.estado
            return r
        }
        inicio()
        const b = campo()
        keyClick(Qt.Key_X)
        compare(b.entrada.text, "x")
        compare(salva?.textos?.["inicio/"], "x")
        verify(w.trocarPara("TelaPecas", {}))
        tryVerify(() => pedidos("lembranca_guardar").some(x => x.tela === nome && x.estado === null
                                                            && x.de === "u1" && x.geracaoBusca === "sessao-u1"))
        if (recusar) {
            compare(resposta.ok, false)
            compare(salva?.textos?.["inicio/"], "x")
            compare(erros(), [mensagem])
            recusar = false
            tryVerify(() => salva === null, 3000, "a tela saiu e a busca ficou")
            compare(erros(), [mensagem], "a nova tentativa apagou o aviso sem a pessoa dispensar")
        } else {
            compare(erros(), [], "a limpeza da busca deixou um aviso de erro")
        }
        verify(resposta?.ok && resposta.dados?.apagado === true, "a limpeza não foi confirmada")
        compare(salva, null)
    }
    function test_limpar_ao_sair_do_inicio() { limparAoSairDoInicio(false) }
    function test_recusa_ao_limpar_a_busca_do_inicio() { limparAoSairDoInicio(true) }

    // ---- pílulas ----
    function test_abrir_data() {
        return funcoes.filter(f => f.disponivel).map((f, i) => ({tag: f.id, jeito: ["mouse", "Enter", "Espaço", "toque"][i % 4]}))
    }
    function test_abrir(d) {
        inicio()
        const p = pilula(d.tag)
        if (d.jeito === "mouse")
            mouseClick(p, 90, p.height / 2)
        else if (d.jeito === "toque") {
            const dedo = touchEvent(p)
            dedo.press(0, p, 90, p.height / 2).commit()
            dedo.release(0, p, 90, p.height / 2).commit()
        } else {
            p.forceActiveFocus(Qt.TabFocusReason)
            keyClick(d.jeito === "Enter" ? Qt.Key_Return : Qt.Key_Space)
        }
        tryVerify(() => naTela(w.telas[d.tag][0]), 1500, "ABRIR " + d.tag + ": " + atual())
        // Até o fim: a tela só pede os dados dela depois de entrar, e o que ela reclamasse deles aparecia ou não, por sorte.
        tryVerify(() => atual().StackView.status === StackView.Active, 5000, "ABRIR_ATE_O_FIM " + d.tag)
        compare(pedidos("menu_usar").map(x => x.id).join(), d.tag)
    }
    function test_em_breve_data() { return [{tag: "mouse"}, {tag: "tecla"}] }
    function test_em_breve(d) {
        inicio()
        const p = pilula("notas")
        verify(texto(p, "em breve"), "EM_BREVE")
        compare(p.titulo.color, Tema.tintaSuave)
        if (d.tag === "mouse")
            mouseClick(p, 90, p.height / 2)
        else {
            p.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
        }
        compare(aviso().texto, "A função Notas fiscais ainda não está pronta. Chega numa próxima versão.", "EM_BREVE_MUDO")
        verify(naTela("TelaInicio"))
        compare(pedidos("menu_usar").length, 0)
    }
    function test_estrelinha() {
        inicio()
        compare(ordem().join(), ordemFixa.join(), "ordem de fábrica")
        const escolhidas = ["caixa", "notas", "vender", "painel"]
        for (let n = 0; n < 4; ++n) {
            const id = escolhidas[n], e = estrela(id)
            verify(aVista(e), "ESTRELINHA_SUMIU com " + n)
            compare(e.Accessible.name, "Fixar " + pilula(id).item.titulo + " no começo da tela")
            verify(e.width === 40 && e.height === 40, "o lugar de clicar da estrelinha tem menos de 40")
            passar(450) // a grade mudou: um segundo clique no mesmo ponto não vale logo em seguida
            mouseClick(e)
            assentar(w.contentItem, 60)
            compare(fixas.join(), escolhidas.slice(0, n + 1).join(), "FIXAR")
            compare(ordem().slice(0, n + 1).join(), fixas.join(), "ORDEM: as fixadas não foram para o começo")
            compare(pilula(id).desenho.nome, "estrelinhaCheia")
            compare(estrela(id).Accessible.name, "Soltar " + pilula(id).item.titulo)
        }
        // Com quatro, a estrelinha some das outras: o lugar dela é da pílula, e não fixa a quinta.
        for (const id of ordemFixa.filter(x => !escolhidas.includes(x) && x !== "rascunhos"))
            verify(!aVista(estrela(id)), "QUINTA: a estrelinha ficou em " + id)
        passar(450)
        Api.chamados = []
        const p = pilula("pecas")
        mousePress(p, p.width - 22, p.height / 2)
        passar(800)
        mouseRelease(p, p.width - 22, p.height / 2)
        compare(pedidos("menu_fixar").length, 0, "QUINTA")
        compare(fixas.length, 4)
        // Soltar pelo teclado: a função volta para o lugar dela, e o foco vai junto.
        estrela("notas").forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        assentar(w.contentItem, 60)
        compare(fixas.join(), "caixa,vender,painel", "SOLTAR")
        compare(ordem().slice(0, 4).join(), "caixa,vender,painel,pecas")
        verify(estrela("notas").activeFocus, "o foco não seguiu a função")
        verify(aVista(estrela("pecas")), "a estrelinha não voltou")
        verify(naTela("TelaInicio"))
    }
    // Abrir o Início de novo não perde as fixadas: quem as guarda é o núcleo, na hora.
    function test_fixadas_ficam() {
        inicio()
        mouseClick(estrela("caixa"))
        verify(w.trocarPara("TelaRascunhos"))
        passar(200)
        inicio()
        compare(ordem()[0], "caixa")
        compare(pilula("caixa").desenho.nome, "estrelinhaCheia")
    }
    // O núcleo recusou: a tela diz e nada muda.
    function test_fixar_recusado() {
        inicio()
        Api.respostas.menu_fixar = {ok: false, erro: "Já há 4 funções fixadas. Solte uma antes de fixar outra."}
        mouseClick(estrela("caixa"))
        compare(aviso().texto, "Já há 4 funções fixadas. Solte uma antes de fixar outra.")
        compare(ordem().join(), ordemFixa.join())
    }
    function segurar(p, com) {
        passar(450) // a grade acabou de mudar: por um instante, o clique não vale
        const c = p.mapToItem(w.contentItem, 90, p.height / 2)
        if (com === "dedo") {
            const dedo = touchEvent(w.contentItem)
            dedo.press(0, w.contentItem, c.x, c.y).commit()
            passar(800)
            dedo.release(0, w.contentItem, c.x, c.y).commit()
        } else {
            mousePress(w.contentItem, c.x, c.y)
            passar(800)
            mouseRelease(w.contentItem, c.x, c.y)
        }
        assentar(w.contentItem, 60)
    }
    function test_toque_longo_data() { return [{tag: "dedo"}, {tag: "mouse"}] }
    function test_toque_longo(d) {
        inicio()
        segurar(pilula("compras"), d.tag)
        compare(fixas.join(), "compras", "TOQUE_LONGO não fixou")
        segurar(pilula("compras"), d.tag)
        compare(fixas.join(), "", "TOQUE_LONGO não soltou")
        verify(naTela("TelaInicio"), "o toque longo abriu a função")
        fixas = ["caixa", "clientes", "trocas", "vender"]
        t.carregar()
        assentar(w.contentItem, 60)
        Api.chamados = []
        segurar(pilula("pecas"), d.tag)
        compare(pedidos("menu_fixar").length, 0, "o toque longo pediu a quinta")
    }
    function test_rascunhos() {
        inicio()
        compare(pilula("rascunhos").detalhe.text, "", "sem rascunho não há segunda linha")
        compare(ordem()[14], "rascunhos")
        trabalhos.dados.meus = [{id: "r1", titulo: "Venda"}]
        t.carregar()
        verify(texto(pilula("rascunhos"), "1 guardado"), "CONTAGEM de um")
        trabalhos.dados.meus = [{id: "r1", titulo: "Venda"}, {id: "r2", titulo: "Ficha"}]
        trabalhos.dados.deOutroCaixa = [{id: "r3", titulo: "Venda", usuarioId: "u1"}, {id: "r4", titulo: "Venda", usuarioId: "u2"}]
        fixas = ["caixa"]
        t.carregar()
        assentar(w.contentItem, 30)
        verify(texto(pilula("rascunhos"), "3 guardados"), "CONTAGEM: os meus e os meus de outro caixa")
        compare(ordem()[14], "rascunhos", "Rascunhos saiu do fim")
        verify(!aVista(estrela("rascunhos")), "RASCUNHOS_FIXA: tem estrelinha")
        Api.chamados = []
        segurar(pilula("rascunhos"), "mouse")
        compare(pedidos("menu_fixar").length, 0, "RASCUNHOS_FIXA pelo toque longo")
        verify(naTela("TelaInicio"))
        mouseClick(pilula("rascunhos"), 90, 30)
        tryVerify(() => naTela("TelaRascunhos"), 1500, "RASCUNHOS_ABRE")
    }

    // ---- teclado (05 §13.2) ----
    function test_tab() {
        inicio()
        const b = campo()
        const esperado = ["colar", "copiar"].concat(t.universal.listas.concat(["minimo","sem"]).map(k => "lista_" + k))
        for (const id of ordemFixa) {
            esperado.push("pilula_" + id)
            if (id !== "rascunhos")
                esperado.push("estrela_" + id)
        }
        const visto = []
        for (let i = 0; i < esperado.length; ++i) {
            keyClick(Qt.Key_Tab)
            const f = foco()
            visto.push(f && f.nome !== undefined && f.dica !== undefined && f.item === undefined ? f.nome : f ? f.objectName : "?")
        }
        compare(visto.join(" "), esperado.join(" "), "TAB")
        keyClick(Qt.Key_Backtab)
        keyClick(Qt.Key_Backtab)
        compare(foco().objectName, "pilula_configuracoes", "SHIFT_TAB")
        // Colar pelo teclado, sem perder o que está escrito antes.
        b.entrada.text = "abc"
        b.entrada.selectAll()
        b.entrada.copy()
        b.entrada.text = ""
        b.entrada.forceActiveFocus()
        keyClick(Qt.Key_Tab)
        keyClick(Qt.Key_Space)
        compare(b.entrada.text, "abc", "COLAR_COPIAR pelo teclado")
    }
    function test_setas_data() { return [{tag: "4 colunas", l: 1366, n: 4}, {tag: "3 colunas", l: 960, n: 3}, {tag: "2 colunas", l: 1099, a: 500, n: 2}, {tag: "1 coluna", l: 400, a: 800, n: 1}] }
    function test_setas(d) {
        inicio()
        tamanho(d.l, d.a || 768)
        const o = ordem(), n = d.n
        const em = (i, oQue) => compare(foco() ? foco().objectName : "", "pilula_" + o[i], "SETAS " + oQue)
        campo().entrada.forceActiveFocus()
        keyClick(Qt.Key_Down); em(0, "da busca para baixo")
        keyClick(Qt.Key_Right); em(1, "direita")
        keyClick(Qt.Key_Down); em(1 + n, "para baixo")
        keyClick(Qt.Key_Up); em(1, "para cima")
        keyClick(Qt.Key_Left); em(0, "esquerda")
        keyClick(Qt.Key_Left); em(0, "na ponta não sai do lugar")
        keyClick(Qt.Key_End); em(14, "Fim")
        keyClick(Qt.Key_Right); em(14, "na ponta não sai do lugar")
        keyClick(Qt.Key_Down); em(14, "na última linha não sai do lugar")
        const f = findChild(t, "gradeDoInicio").rolagem
        verify(dentro(foco(), f), "a rolagem não acompanhou o foco")
        keyClick(Qt.Key_Home); em(0, "Início")
        verify(dentro(foco(), f), "a rolagem não voltou com o foco")
        // A última linha mais curta: de cima dela, a seta leva à última pílula.
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_Up); em(14 - n, "para cima, a partir da última")
        if (15 % n) {
            keyClick(Qt.Key_Right); em(15 - n, "à direita da coluna da última")
        }
        keyClick(Qt.Key_Down); em(14, "para a linha curta")
        // A estrelinha também anda, e a primeira linha volta para a busca.
        keyClick(Qt.Key_Home)
        keyClick(Qt.Key_Tab)
        compare(foco().objectName, "estrela_" + o[0])
        keyClick(Qt.Key_Right); em(1, "a partir da estrelinha")
        if (n === 1)
            keyClick(Qt.Key_Up)
        keyClick(Qt.Key_Up)
        verify(campo().entrada.activeFocus, "SETAS da primeira linha para a busca")
    }
    function test_esc_limpa_a_busca_e_preserva_a_grade() {
        inicio()
        const b = campo()
        b.entrada.text = "vela"
        keyClick(Qt.Key_Escape)
        compare(b.entrada.text, "", "ESC não apagou a busca")
        pilula("caixa").forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Escape)
        assentar(w.contentItem, 60)
        verify(pilula("caixa").activeFocus && naTela("TelaInicio") && pilha().depth === 1, "ESC")
    }

    // ---- os avisos, a queda e a releitura, nas pílulas do abismo ----
    function umAviso(id, mais) {
        const a = Object.assign({id: id, titulo: "Aviso " + id, tituloLongo: "Aviso " + id, texto: "", atraso: "", funcao: "pecas", categoria: "atencao",
                                 minimizado: false, acao: "Ver " + id, resolver: "", descricao: "O que houve.", resumo: "", detalhes: [], alvo: "", secao: "",
                                 classe: "acao", frase: "Aviso " + id + ".", marca: "", grave: false, parado: false, guardado: false, assunto: id,
                                 juntos: null}, mais)
        return Object.assign({botoes: [umBotao("Ver " + id, "abrir", {funcao: a.funcao, secao: a.secao, alvo: a.alvo})]}, a)
    }
    function umBotao(nome, acao, mais) {
        return Object.assign({nome: nome, acao: acao, funcao: "", secao: "", vista: "", alvo: ""}, mais)
    }
    function pilulas() { return todos(raizDaJanelinha(), i => i.objectName === "pilulaDoAviso" && !i.saindo) }
    function notificacao(id) {
        const n = pilulas().find(i => i.texto === "Aviso " + id + ".")
        verify(n, "o aviso " + id + " não está no Início: " + pilulas().map(i => i.texto))
        return n
    }
    function botoes(em) { return todos(em, i => i.text !== undefined && i.clicked !== undefined && i.visible) }
    function clicar(em, rotulo) {
        const b = botoes(em).find(i => i.text === rotulo)
        verify(b, "não achei o botão " + rotulo)
        assentado()
        mouseClick(b)
        assentar(w.contentItem, 60)
    }
    // Enquanto o vão abre, o clique é de quem mirava a tela de antes.
    function assentado() { passar(700) }
    // A releitura de 20 s.
    function reler() {
        const relogio = Array.from(t.data).find(x => x && x.interval === 20000 && x.repeat === true)
        verify(relogio && relogio.running, "RELEITURA parada com o Início à vista")
        relogio.triggered()
        return relogio
    }
    function test_avisos_destinos_data() {
        return [{tag: "receber", mais: {funcao: "receber"}, tela: "TelaReceber"},
                {tag: "cheques", mais: {funcao: "financeiro"}, tela: "TelaFinanceiro"},
                {tag: "oficina_prontas", mais: {funcao: "oficina"}, tela: "TelaOrdens"},
                {tag: "encomendas", mais: {funcao: "estoque"}, tela: "TelaEstoque"},
                {tag: "xml_pendencias", mais: {secao: "pendencias_xml"}, tela: "TelaPendenciasXml"},
                {tag: "senha.u1", mais: {funcao: "usuarios"}, tela: "TelaUsuarios"},
                {tag: "backup", mais: {funcao: "configuracoes", secao: "backup"}, tela: "TelaConfiguracoes"}]
    }
    function test_avisos_destinos(d) {
        avisos = [umAviso(d.tag, d.mais)]
        inicio()
        clicar(notificacao(d.tag), "Ver " + d.tag)
        tryVerify(() => naTela(d.tela), 1500, "AVISO_ABRE " + d.tag + ": " + atual())
    }
    function test_avisos_acoes() {
        avisos = [umAviso("conta", {resolver: "Conferi", categoria: "critica", alvo: "c1", botoes: [umBotao("Conferi", "resolver")]}),
                  umAviso("nota", {}), umAviso("depois", {funcao: "nao_existe"})]
        inicio()
        // O aviso de uma função que este Rustinho não conhece aparece, sem um botão que não leva a nada.
        compare(botoes(notificacao("depois")).length, 0, "AVISO_SEM_FUNCAO com botão")
        clicar(notificacao("conta"), "Conferi")
        compare(JSON.stringify(pedidos("aviso_resolver")), JSON.stringify([{id: "conta", alvo: "c1"}]), "CONFERI")
        compare(pedidos("aviso_dispensar").length, 0, "o botão dispensou")
        assentado()
        mouseClick(notificacao("nota"), 30, notificacao("nota").height / 2)
        compare(JSON.stringify(pedidos("aviso_dispensar")), JSON.stringify([{id: "nota", marca: ""}]), "DISPENSAR")
    }
    function test_desfazer_lote() {
        avisos = [umAviso("xml_certezas", {classe: "noticia", resolver: "Ver a lista", alvo: "lote:L7",
                                           botoes: [umBotao("Desfazer", "desfazer_lote", {alvo: "lote:L7"})]})]
        Api.respostas.xml_lote_itens = {ok: true, dados: {itens:[{acao: "criar"}, {acao: "ligar"}],desativarCriadas:true}}
        Api.respostas.xml_lote_desfazer = {ok: true, dados: null}
        inicio()
        clicar(notificacao("xml_certezas"), "Desfazer")
        compare(pedidos("xml_lote_itens").map(x => x.lote).join(), "L7")
        compare(pedidos("xml_lote_itens")[0].preverDesfazer,true)
        tryVerify(() => texto(w.Overlay ? w.Overlay.overlay : w.contentItem, "Desfazer este lote?") || texto(raizDaJanelinha(), "Desfazer este lote?"), 1500, "DESFAZER não perguntou")
        compare(pedidos("xml_lote_desfazer").length, 0, "desfez sem perguntar")
        // Com a pergunta na tela, o F11 não abre Peças por trás dela.
        keyClick(Qt.Key_F11)
        passar(200)
        verify(naTela("TelaInicio"), "F11 com uma pergunta aberta")
    }
    function raizDaJanelinha() { let i = w.contentItem; while (i.parent) i = i.parent; return i }
    function test_queda_data() { return [{tag: "Continuar"}, {tag: "Agora não"}] }
    function test_queda(d) {
        trabalhos.dados.meus = [{id: "r1", titulo: "Venda"}, {id: "r2", titulo: "Ficha"}]
        trabalhos.dados.deixadosNaQueda = ["r2"]
        verify(w.trocarPara("TelaInicio"))
        passar(300)
        t = findChild(w.contentItem, "telaInicio")
        const faixa = pilulas()[0]
        verify(faixa && faixa.texto.indexOf("Você tinha 1 rascunho em andamento quando o Rustinho fechou.") === 0, "QUEDA")
        compare(botoes(faixa).map(b => b.text).join(), "Continuar,Agora não")
        compare(pedidos("trabalho_queda_vista").length, 1)
        Api.chamados = []
        clicar(faixa, d.tag)
        compare(pedidos("trabalho_abrir").map(x => x.id).join(), d.tag === "Continuar" ? "r2" : "", "QUEDA " + d.tag)
        tryVerify(() => pilulas().every(p => p.texto.indexOf("Você tinha") < 0), 1500, "a pílula ficou")
        verify(texto(pilula("rascunhos"), "2 guardados"), "os rascunhos sumiram")
    }
    function test_releitura() {
        inicio()
        t.agora = new Date(2020, 0, 1, 9)
        avisos = [umAviso("chegou", {})]
        const relogio = reler()
        verify(notificacao("chegou"), "RELEITURA")
        compare(t.agora.getFullYear() > 2020, true, "a hora da saudação não andou")
        verify(w.abrir("TelaRascunhos", {}) !== null)
        tryVerify(() => naTela("TelaRascunhos") && !relogio.running, 1500, "RELEITURA escondido")
    }
    // O aviso que chega abre o abismo embaixo e não empurra nada: as pílulas que sobram à vista continuam respondendo.
    function test_aviso_empurra() {
        tamanho(1366, 560)
        inicio()
        const p = pilula("orcamentos"), y = lugar(p).y
        avisos = [umAviso("critico", {categoria: "critica", grave: true})]
        reler()
        passar(900)
        compare(lugar(p).y, y, "o aviso empurrou a tela")
        compare(w.contentItem.height, 560 - 96, "o abismo não abriu")
        for (const id of ordemFixa)
            compare(pilula(id).pode, dentroEmParte(pilula(id)), "EMPURRADA " + id)
        verify(!pilula("rascunhos").pode, "nada saiu da vista: a prova não vale")
        mouseClick(p, 90, p.height / 2)
        tryVerify(() => naTela("TelaOrcamentos"), 1500, "EMPURRADA")
    }
    // O vão encolhe a tela aos poucos, e a grade refaz a conta de onde está a área dela. Com o computador engasgado, a
    // conta parava no caminho: as pílulas de baixo ficavam à vista e não recebiam o clique.
    function test_area_de_clicar_acompanha_a_descida() {
        tamanho(1366, 560)
        inicio()
        const p = pilula("orcamentos"), y = lugar(p).y, f = findChild(t, "gradeDoInicio").rolagem
        const confere = quando => fuzzyCompare(p.areaVisivel.y, lugar(f).y + f.contentY, 0.5, "AREA_VELHA " + quando)
        confere("sem o aviso")
        w.avisar("Guardado.", "info")
        tryVerify(() => w.contentItem.height === 560 - 96, 5000, "o abismo não abriu")
        compare(lugar(p).y, y, "o aviso empurrou a tela")
        passar(400)
        confere("com o aviso")
        aviso().esvaziar()
        tryVerify(() => w.contentItem.height === 560, 5000, "a tela não voltou")
        confere("depois do aviso")
    }
    function dentroEmParte(p) {
        const f = findChild(t, "gradeDoInicio").rolagem, a = lugar(p).y, b = lugar(f).y
        return a + p.height > b && a < b + f.height
    }
    // Muitos avisos: os do vão (dois na janela baixa) não escondem a grade inteira, e o Tab chega nela do mesmo jeito.
    function test_muitos_avisos() {
        avisos = [0, 1, 2, 3, 4, 5].map(i => umAviso("critico" + i, {categoria: "critica", grave: true}))
        tamanho(1280, 560)
        inicio()
        const f = findChild(t, "gradeDoInicio").rolagem
        passar(600)
        compare(w.contentItem.height, 560 - 166, "o vão não é o de dois avisos: a prova não vale")
        verify(dentroEmParte(pilula("vender")), "GRADE_ESCONDIDA pelos avisos")
        campo().entrada.forceActiveFocus()
        for (let i = 0; i < 40 && !pilula("vender").activeFocus; ++i)
            keyClick(Qt.Key_Tab)
        verify(pilula("vender").activeFocus && dentro(pilula("vender"), f), "TAB_COM_AVISOS")
    }

    // Com a grade rolada, a primeira pílula está fora da vista: o Tab para nela do mesmo jeito e segue a ordem da grade.
    function test_tab_com_a_grade_rolada_data() { return [{tag: "400x800", l: 400, a: 800}, {tag: "1280x400", l: 1280, a: 400}] }
    function test_tab_com_a_grade_rolada(d) {
        inicio()
        tamanho(d.l, d.a)
        const f = findChild(t, "gradeDoInicio").rolagem, b = campo()
        const rolar = y => { f.contentY = y; assentar(w.contentItem, 60) }
        const fim = f.contentHeight - f.height
        verify(fim > 80, "a grade não rola: a prova não vale")
        rolar(fim)
        verify(!dentro(pilula("vender"), f), "a primeira pílula está à vista: a prova não vale")
        const copiar = todos(b, i => i.nome === "copiar" && i.dica !== undefined && aVista(i))[0]
        copiar.forceActiveFocus(Qt.TabFocusReason)
        for (const id of t.universal.listas.concat(["minimo","sem"])) {
            keyClick(Qt.Key_Tab)
            compare(foco().objectName, "lista_" + id)
            tryVerify(() => dentro(foco(), f))
        }
        const o = ordem()
        for (const id of o)
            for (const nome of ["pilula_" + id].concat(id === "rascunhos" ? [] : ["estrela_" + id])) {
                keyClick(Qt.Key_Tab)
                compare(foco() ? foco().objectName : "", nome, "TAB_ROLADA")
                verify(dentro(foco(), f), "TAB_ROLADA: o foco ficou fora da vista em " + nome)
            }
        // A última pílula é a última parada: o Tab sai da grade, e o Shift+Tab volta por ela, também com a grade rolada.
        keyClick(Qt.Key_Tab)
        verify(!foco() || String(foco().objectName).search(/^(pilula|estrela|porta)/) < 0, "o Tab não saiu da grade: " + foco())
        rolar(0)
        keyClick(Qt.Key_Backtab)
        compare(foco() ? foco().objectName : "", "pilula_rascunhos", "SHIFT_TAB_ROLADA")
        verify(dentro(foco(), f), "SHIFT_TAB_ROLADA fora da vista")
        // De volta a Copiar, passando pelas listas na ordem inversa.
        rolar(0)
        pilula("vender").forceActiveFocus(Qt.TabFocusReason)
        for (const id of t.universal.listas.concat(["minimo","sem"]).reverse()) {
            keyClick(Qt.Key_Backtab)
            compare(foco().objectName, "lista_" + id)
        }
        keyClick(Qt.Key_Backtab)
        verify(foco() === copiar, "o Shift+Tab da primeira pílula não voltou para Copiar: " + foco())
    }
    // O que a pessoa dispensou e ainda vale fica na luzinha: o Tab chega nela, à vista, e a tecla de espaço mostra os avisos.
    function test_tab_na_luzinha() {
        avisos = [umAviso("critico", {categoria: "critica", grave: true, guardado: true})]
        tamanho(1280, 560)
        inicio()
        const luz = findChild(t, "luzDosAvisos")
        verify(luz && aVista(luz), "a luzinha não acendeu")
        compare(pilulas().length, 0, "o dispensado apareceu sozinho")
        campo().entrada.forceActiveFocus()
        const visitados = new Set()
        while (!luz.activeFocus && !visitados.has(foco())) {
            visitados.add(foco())
            keyClick(Qt.Key_Tab)
        }
        verify(luz.activeFocus && dentro(luz, w.contentItem), "TAB_NA_LUZINHA")
        keyClick(Qt.Key_Space)
        assentar(w.contentItem, 60)
        verify(notificacao("critico"))
    }

    // Rolar com o foco numa pílula que sai da vista e volta: a tela anda só o que a pessoa rolou, sem tranco.
    function test_rolar_sem_tranco() {
        tamanho(1280, 400)
        inicio()
        const f = findChild(t, "gradeDoInicio").rolagem
        verify(f.contentHeight - f.height > 100, "a grade não rola: " + f.contentHeight + " em " + f.height)
        estrela("orcamentos").forceActiveFocus(Qt.TabFocusReason)
        for (const y of [120, 112, 104, 96, 88, 80, 72, 64, 56, 48, 40, 32, 24, 16, 8, 0]) {
            f.contentY = y
            wait(20)
            compare(f.contentY, y, "TRANCO")
        }
    }

    // ---- saudação, data, loja e desenho ----
    function test_saudacao_data() {
        return [{tag: "11:59", h: 11, m: 59, s: "Bom dia,"}, {tag: "12:00", h: 12, m: 0, s: "Boa tarde,"},
                {tag: "17:59", h: 17, m: 59, s: "Boa tarde,"}, {tag: "18:00", h: 18, m: 0, s: "Boa noite,"}]
    }
    function test_saudacao(d) {
        inicio()
        t.agora = new Date(2026, 11, 12, d.h, d.m)
        verify(texto(t, d.s), "SAUDACAO " + d.tag)
        compare(findChild(t, "nomeNoInicio").text, "Ana Souza")
        compare(findChild(t, "dataDoInicio").text, "sábado, 12 de dezembro", "DATA")
        compare(findChild(t, "saudacaoDoInicio").Accessible.name, d.s + " Ana Souza")
    }
    function test_nome_data() {
        return [{tag: "curto", n: "Ana", de: 50, ate: 50, corta: false},
                {tag: "medio", n: "Ana Carolina", de: 50, ate: 50, corta: false},
                {tag: "comprido", n: "Maria Aparecida Vasconcelos de Albuquerque Figueiredo", de: 37, ate: 49, corta: false},
                {tag: "comprido demais", n: "Maria Aparecida Vasconcelos de Albuquerque Figueiredo Cavalcanti de Oliveira", de: 36, ate: 36, corta: true}]
    }
    function test_nome(d) {
        Tema.tema = "cerejeira"
        inicio()
        tamanho(1280, 820)
        t.agora = new Date(2026, 11, 12, 15)
        w.estado = {usuario: {id: "u1", nome: d.n}, loja: "Loja", caixa: "Caixa 1"}
        assentar(w.contentItem, 40)
        const n = findChild(t, "nomeNoInicio")
        verify(n.fontInfo.pixelSize >= d.de && n.fontInfo.pixelSize <= d.ate, "NOME " + d.tag + " em " + n.fontInfo.pixelSize)
        compare(n.truncated, d.corta, "NOME " + d.tag)
        compare(n.text, d.n)
        const dica = todosOsObjetos(n).find(x => x && x.objectName === "dicaDoNome")
        verify(dica, "o nome inteiro não está na dica")
        compare(dica.text, d.n)
        mouseMove(n, n.width / 2, n.height / 2)
        if (d.corta)
            tryVerify(() => dica.visible, 2000, "DICA_DO_NOME")
        else {
            wait(100)
            verify(!dica.visible)
        }
        mouseMove(w.contentItem, 2, 2)
    }
    // O nome da pessoa vale mais que o enfeite: o ramo encolhe e, sem lugar para o mínimo dele, some. Só então o nome
    // encolhe, e só depois de 36 ganha reticências.
    function test_nome_vale_mais_que_o_ramo_data() {
        const l = []
        for (const n of ["Ana Souza", "Maria Aparecida", "Carlos Eduardo", "Maria Aparecida Vasconcelos"])
            for (const [x, y] of [[1000, 760], [1280, 760], [1366, 768], [1920, 1080]])
                l.push({tag: n + " " + x + "x" + y, n: n, l: x, a: y})
        return l
    }
    function test_nome_vale_mais_que_o_ramo(d) {
        Tema.tema = "cerejeira"
        inicio()
        tamanho(d.l, d.a)
        t.agora = new Date(2026, 11, 12, 15)
        w.estado = {usuario: {id: "u1", nome: d.n}, loja: "Loja Teste Auto Peças", caixa: "Caixa 1"}
        assentar(w.contentItem, 60)
        const n = findChild(t, "nomeNoInicio"), cheio = n.font.pixelSize, letra = n.fontInfo.pixelSize
        const ramo = () => todos(w.background, i => String(i.source || "").indexOf("ramo") > 0 && aVista(i))[0]
        if (Tema.cabeRamo)
            tryVerify(() => ramo() && ramo().status === Image.Ready, 3000, "o ramo não abriu")
        const r = ramo()
        verify(!r === !Tema.cabeRamo, "RAMO à vista sem caber")
        if (d.n !== "Maria Aparecida Vasconcelos")
            verify(!n.truncated && letra === cheio, "NOME_INTEIRO: " + d.n + " em " + letra + " de " + cheio + (n.truncated ? ", cortado" : ""))
        verify(letra === cheio && !n.truncated || !r, "O_RAMO_CEDE: o nome encolheu com o ramo à vista")
        verify(!n.truncated || letra === 36, "reticências antes de 36")
        if (r) {
            fuzzyCompare(r.height / r.width, 184 / 640, 0.003, "o ramo encolheu fora da proporção")
            verify(r.width >= 250, "o ramo ficou menor que o mínimo dele")
            for (const i of [findChild(t, "saudacaoDoInicio"), n, findChild(t, "dataDoInicio"), findChild(t, "lojaNoInicio")]) {
                const x = lugar(i).x + (i.horizontalAlignment === Text.AlignRight ? i.width - i.contentWidth : 0)
                verify(x + i.contentWidth <= lugar(r).x || x >= lugar(r).x + r.width, "O_RAMO_ENCOSTA em " + i.objectName)
            }
        }
        // Nome curto: o ramo fica como sempre foi.
        if (d.n === "Ana Souza") {
            verify(r, "o ramo sumiu com um nome curto")
            compare(Tema.medida.ramoDe, Math.max(d.l * 0.36, Tema.medida.margem + 450), "o ramo mudou de lugar com um nome curto")
        }
    }
    function dicaDe(item, nome) {
        const d = todosOsObjetos(item).find(x => x && x.objectName === nome)
        verify(d, "não há " + nome)
        return d
    }
    // 02a §2.1: o nome da loja que não coube aparece inteiro na dica, e só quando não coube.
    function test_dica_da_loja() {
        inicio()
        const l = findChild(t, "lojaNoInicio"), dica = dicaDe(l, "dicaDaLoja")
        mouseMove(l, l.width / 2, l.height / 2)
        passar(900)
        verify(!l.truncated && !dica.visible, "dica de um nome que já está inteiro")
        mouseMove(w.contentItem, 2, 2)
        const nome = "Auto Peças e Oficina Mecânica <b>Vasconcelos</b> e Filhos Distribuidora de Autopeças e Acessórios do Interior Paulista Ltda"
        w.estado = {usuario: {id: "u1", nome: "Ana"}, loja: nome, caixa: "Computador do balcão da frente"}
        tamanho(1000, 760)
        verify(l.truncated, "o nome coube: a prova não vale")
        mouseMove(l, l.width / 2, l.height / 2)
        tryVerify(() => dica.visible, 2000, "DICA_DA_LOJA")
        compare(dica.text, nome + " · Computador do balcão da frente")
        compare(dica.contentItem.textFormat, Text.PlainText, "a dica lê marcas")
        mouseMove(w.contentItem, 2, 2)
        tryVerify(() => !dica.visible, 2000, "a dica não some")
    }
    // 010 (T017, B-5): só quem entrou lê que a senha nova não valeu, e só quando não valeu.
    function test_senha_nova_nao_valeu() {
        const frase = "A senha nova que você criou aqui não valeu: vale a que foi trocada no outro computador."
        inicio()
        compare(pilulas().length, 0, "a frase aparece sem motivo")
        w.estado = {usuario: {id: "u1", nome: "Ana Souza"}, loja: "Loja", caixa: "Caixa 1", senhaNovaNaoValeu: frase}
        assentar(w.contentItem, 40)
        compare(pilulas().map(p => p.texto).join("|"), frase, "SENHA_NOVA_NAO_VALEU")
        for (const [l, a] of [[1366, 768], [400, 800]]) {
            tamanho(l, a)
            passar(300)
            const n = todos(pilulas()[0], i => i.text === frase && i.truncated !== undefined)[0]
            verify(n && !n.truncated && n.contentWidth <= n.width + 1 && n.contentHeight <= pilulas()[0].height, "a frase não cabe em " + l)
        }
    }
    function todosOsObjetos(i) { return Array.from(i.data).concat(Array.from(i.resources)) }
    function test_loja() {
        inicio()
        const l = findChild(t, "lojaNoInicio")
        verify(l && aVista(l), "LOJA")
        compare(l.text, "Loja Teste Auto Peças · Caixa 1")
        fuzzyCompare(lugar(l).x + l.width, w.width - Tema.medida.margem, 1)
        w.estado = {usuario: {id: "u1", nome: "Ana Souza"}, loja: "Loja Teste Auto Peças", caixa: ""}
        compare(l.text, "Loja Teste Auto Peças")
    }
    // Nada do alto encosta em nada, com nomes compridos, em todas as larguras e nos dois temas.
    function test_alto_sem_encontro_data() { return [{tag: "dely"}, {tag: "cerejeira"}] }
    function test_alto_sem_encontro(d) {
        Tema.tema = d.tag
        inicio()
        t.agora = new Date(2026, 11, 12, 21)
        w.estado = {usuario: {id: "u1", nome: "Maria Aparecida Vasconcelos de Albuquerque Figueiredo"},
                    loja: "Auto Peças e Oficina Mecânica Vasconcelos e Filhos Ltda", caixa: "Computador do balcão da frente"}
        const nomes = ["saudacaoDoInicio", "nomeNoInicio", "dataDoInicio", "enfeiteDoInicio", "lojaNoInicio"]
        for (const [l, a] of [[400, 800], [560, 800], [700, 800], [820, 900], [1000, 760], [1100, 560], [1280, 760], [1366, 768], [1920, 1080]]) {
            tamanho(l, a)
            const caixas = nomes.map(n => findChild(t, n)).filter(i => aVista(i))
                .map(i => ({n: i.objectName, x: lugar(i).x, y: lugar(i).y, l: i.contentWidth || i.width, a: i.height, d: i.horizontalAlignment === Text.AlignRight ? i.width - i.contentWidth : 0}))
            caixas.push({n: "busca", x: lugar(campo()).x, y: lugar(campo()).y, l: campo().width, a: campo().height, d: 0})
            compare(caixas.length, 6)
            for (const c of caixas)
                verify(c.x + c.d >= 0 && c.x + c.d + c.l <= l + 0.5, l + ": " + c.n + " sai da janela")
            for (let i = 0; i < caixas.length; ++i)
                for (let j = i + 1; j < caixas.length; ++j) {
                    const p = caixas[i], q = caixas[j]
                    // O nome divide a linha com a saudação: só a largura conta. As outras linhas têm a folga da letra (4).
                    verify(p.x + p.d + p.l <= q.x + q.d + 0.5 || q.x + q.d + q.l <= p.x + p.d + 0.5 || p.y + p.a <= q.y + 5 || q.y + q.a <= p.y + 5,
                           "ENCONTRO em " + l + ": " + p.n + " e " + q.n)
                }
        }
    }
    function test_grade_inteira_data() {
        const l = []
        for (const m of ["dely", "dely_noite", "cerejeira", "cerejeira_noite"])
            for (const [x, y] of [[1366, 768], [1280, 760]])
                l.push({tag: m + " " + x + "x" + y, m: m, l: x, a: y})
        return l
    }
    function test_grade_inteira(d) {
        Tema.tema = d.m
        inicio()
        tamanho(d.l, d.a)
        const f = findChild(t, "gradeDoInicio").rolagem
        const linhas = {}
        for (const id of ordemFixa) {
            const p = pilula(id)
            verify(dentro(p, f), "GRADE_CORTADA " + id)
            linhas[Math.round(lugar(p).y)] = true
            compare(p.height, 68)
            verify(!p.titulo.truncated, id + " cortada")
            compare(p.superficie.border.width, 0, "CONTORNO")
            verify(p.circulo.width === 46 && p.circulo.tamanhoIcone === 22 && p.circulo.width === p.circulo.height)
            if (id !== "vender")
                compare(p.superficie.color, Tema.cartao, "COR " + id)
        }
        compare(Object.keys(linhas).length, 4, "linhas da grade")
        const a = pilula("vender"), b = pilula("pecas"), c = pilula("trocas")
        fuzzyCompare(lugar(b).x - lugar(a).x - a.width, 16, 0.5, "VAO entre as colunas")
        fuzzyCompare(lugar(c).y - lugar(a).y, 84, 0.5, "VAO entre as linhas")
        verify(f.contentHeight <= f.height, "a grade rola sem precisar")
        verify(pilula("vender").cheia && ordemFixa.filter(id => pilula(id).cheia).length === 1, "DESTAQUE")
        compare(todos(t, i => String(i.nome || "").indexOf("seta") === 0 && aVista(i)).length, 0, "SETINHA")
        compare(todos(t, i => i.nome === "pino" && aVista(i)).length, 0, "ALFINETE")
    }
    function test_colunas() {
        inicio()
        for (const [l, a, n, h] of [[1920, 1080, 4, 68], [1000, 760, 4, 68], [999, 760, 3, 68], [760, 760, 3, 68], [1099, 500, 2, 64], [700, 800, 1, 64], [400, 800, 1, 64]]) {
            tamanho(l, a)
            const xs = {}
            for (const id of ordemFixa) {
                xs[Math.round(lugar(pilula(id)).x)] = true
                compare(pilula(id).height, h, "altura em " + l)
                verify(!pilula(id).titulo.truncated, "NOME_DA_PILULA cortado em " + l + ": " + id)
            }
            compare(Object.keys(xs).length, n, "COLUNAS em " + l + "x" + a)
        }
    }
    // 02a §2.3: a descrição da função mora na dica do mouse; quem não está pronta também diz para que serve.
    function test_dica_da_funcao_data() { return ordemFixa.map(id => ({tag: id})) }
    function test_dica_da_funcao(d) {
        inicio()
        const p = pilula(d.tag), dica = p.ToolTip
        mouseMove(p, 90, p.height / 2)
        tryVerify(() => dica.toolTip.visible && dica.toolTip.text === p.item.descricao, 2000, "DICA_DA_FUNCAO " + d.tag)
        mouseMove(w.contentItem, 2, 2)
        tryVerify(() => !dica.toolTip.visible, 2000, "a dica não some")
    }
    function test_leitor() {
        fixas = ["caixa"]
        inicio()
        const f = id => funcoes.find(x => x.id === id)
        compare(pilula("caixa").Accessible.name, "Abrir Caixa")
        compare(pilula("caixa").Accessible.description, "fixada. " + f("caixa").descricao, "LEITOR")
        compare(pilula("notas").Accessible.description, "em breve. " + f("notas").descricao, "LEITOR")
        for (const id of ordemFixa)
            verify(pilula(id).item.descricao, id + " sem descrição")
    }
}
"""


def funcoes(raiz):
    """As funções do menu, lidas do núcleo: id, título, descrição, ícone e se já estão prontas."""
    fonte = (Path(raiz) / "nucleo/src/servico/menu.rs").read_text(encoding="utf-8")
    pronta = 4
    lidas = [dict(id=i, titulo=t, descricao=d, icone=c, disponivel=int(e) <= pronta)
             for i, t, d, c, e in re.findall(r'id: "(\w+)",\s+titulo: "([^"]+)",\s+descricao: "([^"]+)",\s+(?://[^\n]*\n\s+)*icone: "(\w+)",\s+etapa: (\d+)', fonte)]
    if len(lidas) != 14:
        raise SystemExit(f"INCONCLUSIVO: li {len(lidas)} funções no menu.rs, e não 14")
    return lidas


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    menu = funcoes(raiz)
    # Todo ícone do menu existe: um nome errado deixaria o círculo vazio.
    desenhos = (raiz / "app/qml/Icone.qml").read_text(encoding="utf-8")
    faltam = [f["icone"] for f in menu if not re.search(r'"' + f["icone"] + r'"|\b' + f["icone"] + r"\s*:", desenhos)]
    if faltam:
        raise SystemExit(f"REPROVADO: ícones do menu sem desenho: {faltam}")
    cena = CENA.replace("@FUNCOES@", json.dumps(menu, ensure_ascii=False))
    api = loja.API.replace("function consultar() {}", """
    function consultar(canal, comando, dados, depois) {
        if (comando === "busca_universal")
            Qt.callLater(() => depois({ok:true,dados:dados.lista === "pecas"
                ? {total:1,itens:[{id:"p1",titulo:"Peça de teste"}]} : {total:0,itens:[]}}))
    }""")
    raise SystemExit(bancada.rodar(raiz, cena, api=api, extras={"Sistema": loja.SISTEMA},
                                   casos=["InicioNovo024::" + c for c in sys.argv[2:]], tempo=400))
