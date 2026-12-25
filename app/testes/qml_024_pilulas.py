#!/usr/bin/env python3
"""024 T066. As pílulas de escolha, os selos e os passos (01 §2.3, §2.5 e §7.1), nos quatro modos.

- as abas têm 40 e as subabas 32, sem contorno e com sombra; a escolhida se vê pela cor e pelo leitor de tela;
- o grupo é uma parada só do Tab, na escolhida (ou na primeira); as setas, Início e Fim só andam com o anel, Espaço e Enter
  escolhem; tocar ou teclar na já escolhida não muda nada; o foco não some quando a lista muda;
- o número digitado com o anel numa pílula entra no campo que a tela indicou: no de número, no lugar do que havia; no de texto,
  só se ainda vazio (o que já foi escrito não ganha um algarismo a mais); sem campo indicado, ou se ele não puder receber,
  nada muda: nem campo, nem cursor;
- lista de abas e aba, com nome e "escolhida", para o leitor de tela;
- o selo tem 26 e diz a situação em palavras, com as cores da função dele; "Em aberto" é neutro, e o Cód.não-GTIN também;
- os passos são só leitura: cada um tem um sinal além da cor e diz "Etapa 2 de 4: Em serviço".

A tecla presa está em qml_024_teclas.py. Roda a 100% e a 150%.
Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_pilulas.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = """
import QtQuick
import QtQuick.Layouts
import QtTest
import rustinho

Item {
    width: 900; height: 520
    Rectangle {
        id: fundo
        anchors.fill: parent
        color: Tema.fundo
        palette.window: color
        Item { id: antes; width: 10; height: 10; activeFocusOnTab: true }
        ColumnLayout {
            x: 30; y: 20; width: 700; spacing: 16
            Pilulas {
                id: abas
                modelo: [{id: "a", nome: "Em aberto"}, {id: "b", nome: "Pagas"}, {id: "c", nome: "Todas"}]
                atual: "b"
                onEscolhido: id => { escolhas.push(id); atual = id }
            }
            Pilulas {
                id: subabas
                pequenas: true
                modelo: [{id: "hoje", nome: "Hoje"}, {id: "mes", nome: "Este mês"}]
                onEscolhido: id => { escolhas.push(id); atual = id }
            }
            Pilulas {
                id: soltas
                modelo: ["um", "dois", "três", "quatro", "cinco", "seis", "sete"].map(n => ({id: n, nome: "Fornecedor " + n}))
                atual: "um"
                onEscolhido: id => atual = id
            }
            Row {
                spacing: 8
                Chip { id: neutro; texto: "Em aberto" }
                Chip { id: certo; texto: "Paga"; funcao: "certo" }
                Chip { id: atencao; texto: "Vence hoje"; funcao: "atencao" }
                Chip { id: erro; texto: "Vencida"; funcao: "erro" }
                Balao { id: balao; texto: "Cód. barras" }
                Balao { id: naoGtin; texto: "Cód.não-GTIN"; verde: true }
                Balao { id: escolhida; texto: "Cód. barras"; escuro: true }
                Balao { id: naoGtinEscolhida; texto: "Cód.não-GTIN"; escuro: true; verde: true }
                Chip { id: calado }
                Chip { id: apertado; width: 80; texto: "Aguardando a peça chegar" }
            }
            Etapas {
                id: passos
                modelo: [{id: "o", nome: "Orçamento"}, {id: "s", nome: "Em serviço"}, {id: "p", nome: "Pronta"}, {id: "e", nome: "Entregue"}]
                atual: "s"
            }
        }
        Item { id: depois; y: 500; width: 10; height: 10; activeFocusOnTab: true }
    }
    property var escolhas: []
    // As pílulas que indicam o campo do número, como nos prazos, e as que não indicam nenhum, com um campo logo depois.
    Column {
        x: 560; y: 260
        Pilulas { id: antesDoCampo; pequenas: true; modelo: [{id: "x", nome: "30"}, {id: "y", nome: "60"}]; atual: "x"; numeroPara: seguinte }
        Campo { id: seguinte; width: 200; maximo: 3; onEditado: editados.push(texto) }
        Pilulas { id: semCampo; pequenas: true; modelo: [{id: "x", nome: "Loja"}, {id: "y", nome: "Vendas"}]; atual: "x" }
        Campo { id: vizinho; width: 200; maximo: 10; onEditado: editados.push(texto) }
    }
    property var editados: []

  TestCase {
    name: "Pilulas024"
    when: windowShown
    readonly property var modos: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]
    readonly property var lista: ({a: "Em aberto", b: "Pagas", c: "Todas"})

    function todos(item, achar, lista) {
        lista = lista || []
        if (achar(item)) lista.push(item)
        for (const f of item.children) todos(f, achar, lista)
        return lista
    }
    function aVista(item) {
        for (let i = item; i; i = i.parent)
            if (!i.visible || i.opacity === 0) return false
        return true
    }
    // O delegado inteiro da pílula com este nome (a área de clicar).
    function pilula(grupo, nome) {
        const p = todos(grupo, i => i.modelData !== undefined && i.modelData.nome === nome)[0]
        verify(p, "não há a pílula " + nome)
        return p
    }
    function desenho(p) { return findChild(p, "pilulaDaAba") }
    function letra(p) { return todos(p, i => i.text === p.modelData.nome)[0] }
    function init() {
        Tema.tema = "dely"
        abas.modelo = [{id: "a", nome: "Em aberto"}, {id: "b", nome: "Pagas"}, {id: "c", nome: "Todas"}]
        abas.atual = "b"
        subabas.atual = ""
        antes.forceActiveFocus()
        escolhas = []
        mouseMove(fundo, 890, 510)
    }
    function cleanupTestCase() { Tema.tema = "dely" }

    function test_uma_parada_do_tab() {
        keyClick(Qt.Key_Tab)
        verify(pilula(abas, "Pagas").activeFocus, "TAB: não parou na escolhida")
        verify(aVista(findChild(pilula(abas, "Pagas"), "anelDaAba")), "ANEL")
        keyClick(Qt.Key_Tab)
        verify(pilula(subabas, "Hoje").activeFocus, "UMA_PARADA: sem escolhida, para na primeira")
        keyClick(Qt.Key_Tab)
        verify(pilula(soltas, "Fornecedor um").activeFocus, "UMA_PARADA")
        keyClick(Qt.Key_Tab)
        verify(depois.activeFocus, "UMA_PARADA: os selos e os passos não recebem o Tab")
        keyClick(Qt.Key_Backtab)
        keyClick(Qt.Key_Backtab)
        keyClick(Qt.Key_Backtab)
        verify(pilula(abas, "Pagas").activeFocus, "SHIFT_TAB")
        compare(escolhas.length, 0, "o Tab escolheu sozinho")
    }
    function test_setas_inicio_e_fim() {
        const em = (id, oque) => { verify(pilula(abas, lista[id]).activeFocus, oque); compare(abas.atual + escolhas.length, "b0", "SETA_ESCOLHE: " + oque) }
        keyClick(Qt.Key_Tab)
        keyClick(Qt.Key_Right); em("c", "SETA direita")
        keyClick(Qt.Key_Right); em("c", "na ponta não sai do lugar")
        keyClick(Qt.Key_Left); em("b", "SETA esquerda")
        keyClick(Qt.Key_Home); em("a", "INICIO")
        keyClick(Qt.Key_Left); em("a", "na ponta não sai do lugar")
        keyClick(Qt.Key_End); em("c", "FIM")
        // Seta para baixo e as com Ctrl não são do grupo.
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Left, Qt.ControlModifier)
        em("c", "não é do grupo")
        // Continua uma parada só: de qualquer pílula, o Tab e o Shift+Tab saem do grupo; na volta, é a escolhida que o recebe.
        keyClick(Qt.Key_Tab)
        verify(pilula(subabas, "Hoje").activeFocus, "UMA_PARADA, da última")
        keyClick(Qt.Key_Backtab)
        em("b", "VOLTA_NA_ESCOLHIDA")
        keyClick(Qt.Key_Right)
        keyClick(Qt.Key_Backtab)
        verify(antes.activeFocus, "UMA_PARADA, da última para trás")
        keyClick(Qt.Key_Tab)
        keyClick(Qt.Key_Tab)
        for (const t of [Qt.Key_Space, Qt.Key_Return, Qt.Key_Enter]) {
            subabas.atual = ""
            keyClick(t)
            compare(subabas.atual, "hoje", "ESPACO_ENTER")
        }
        escolhas = []
        keyClick(Qt.Key_Right)
        keyClick(Qt.Key_Return)
        compare(escolhas.join(), "mes", "escolhe onde está o anel")
        verify(pilula(subabas, "Este mês").activeFocus)
    }
    function test_ja_escolhida_nao_muda_nada() {
        const p = pilula(abas, "Pagas")
        mouseClick(p)
        keyClick(Qt.Key_Tab)
        for (const t of [Qt.Key_Space, Qt.Key_Return, Qt.Key_Enter])
            keyClick(t)
        verify(p.activeFocus)
        compare(escolhas.length, 0, "JA_ESCOLHIDA")
        mouseClick(pilula(abas, "Todas"))
        compare(escolhas.join(), "c", "outra é escolhida")
        tryVerify(() => pilula(abas, "Todas").activeFocus, 500, "o anel vai para a que foi tocada")
    }
    function test_numero_vai_ao_campo_seguinte() {
        for (const [numerico, havia, fica] of [[true, "", "45"], [true, "9", "45"], [true, "987", "45"], [false, "", "45"]]) {
            seguinte.numerico = numerico
            seguinte.texto = havia
            editados = []
            pilula(antesDoCampo, "60").forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_4)
            verify(seguinte.entrada.activeFocus, "NUMERO_PERDIDO")
            compare(editados.join(), seguinte.texto, "o campo não avisou")
            keyClick(Qt.Key_5)
            compare(seguinte.texto, fica, "NUMERO no campo que tinha " + havia)
            compare(editados.pop(), fica)
        }
        compare(antesDoCampo.atual, "x")
    }
    // O número que não entra não muda nada: nem o texto, nem o cursor, nem a tela é avisada.
    function test_numero_que_nao_entra_data() {
        return [
            {tag: "com Ctrl é atalho", texto: "9", modificador: Qt.ControlModifier},
            {tag: "campo cheio", texto: "987"},
            // O que já foi escrito à mão não ganha, sem a pessoa ver, um algarismo a mais (o número do 1º cheque).
            {tag: "campo de texto já escrito", texto: "9"},
            {tag: "campo de número sem lugar", texto: "", numerico: true, muda: "maximo", para: 0},
            {tag: "campo travado", texto: "9", muda: "somenteLeitura", para: true},
            {tag: "campo de número travado", texto: "9", numerico: true, muda: "somenteLeitura", para: true},
            {tag: "campo desabilitado", texto: "9", muda: "enabled", para: false},
            {tag: "campo escondido", texto: "9", muda: "visible", para: false}
        ]
    }
    function test_numero_que_nao_entra(d) {
        const p = pilula(antesDoCampo, "30"), antes = d.muda ? seguinte[d.muda] : undefined
        seguinte.numerico = !!d.numerico
        seguinte.texto = d.texto
        editados = []
        if (d.muda) seguinte[d.muda] = d.para
        p.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_4, d.modificador || Qt.NoModifier)
        keyClick(Qt.Key_5, d.modificador || Qt.NoModifier)
        const como = [p.activeFocus, seguinte.texto, editados.length]
        if (d.muda) seguinte[d.muda] = antes
        compare(como, [true, d.texto, 0], "NAO_ENTRA")
    }
    // Sem o campo indicado pela tela, o número não escreve no que por acaso vem depois (o nome da loja, a multa, o NCM).
    function test_numero_sem_campo_indicado_data() {
        const r = []
        for (const numerico of [false, true])
            for (const texto of ["", "Loja", "2,00", "0123456789"])
                r.push({tag: (numerico ? "número " : "texto ") + texto, numerico: numerico, texto: texto})
        return r
    }
    function test_numero_sem_campo_indicado(d) {
        vizinho.numerico = d.numerico
        vizinho.texto = d.texto
        editados = []
        for (const nome of ["Loja", "Vendas"]) {
            const p = pilula(semCampo, nome)
            p.forceActiveFocus(Qt.TabFocusReason)
            for (const k of [Qt.Key_7, Qt.Key_8, Qt.Key_9])
                keyClick(k)
            verify(p.activeFocus, "CURSOR saiu da pílula")
        }
        compare(vizinho.texto, d.texto, "ESCREVEU_NO_VIZINHO")
        compare(editados.length, 0)
        compare(semCampo.atual, "x")
    }
    // "Pagas (3)" vira "Pagas (4)" enquanto a pessoa está nela.
    function test_lista_que_muda() {
        keyClick(Qt.Key_Tab)
        abas.modelo = [{id: "a", nome: "Em aberto"}, {id: "b", nome: "Pagas (4)"}, {id: "c", nome: "Todas"}]
        tryVerify(() => pilula(abas, "Pagas (4)").activeFocus, 1000, "FOCO_PERDIDO")
        // Também quando a pessoa já andou para outra.
        keyClick(Qt.Key_Right)
        abas.modelo = [{id: "a", nome: "Em aberto"}, {id: "b", nome: "Pagas (5)"}, {id: "c", nome: "Todas (9)"}]
        tryVerify(() => pilula(abas, "Todas (9)").activeFocus, 1000, "FOCO_PERDIDO ao andar")
        compare(abas.atual, "b")
        keyClick(Qt.Key_Return)
        compare(abas.atual, "c")
        // Quem não está nela não perde o cursor por causa disso.
        depois.forceActiveFocus()
        abas.modelo = [{id: "a", nome: "Em aberto"}, {id: "b", nome: "Pagas"}, {id: "c", nome: "Todas"}]
        abas.atual = "a"
        wait(50)
        verify(depois.activeFocus, "o grupo roubou o foco")
    }
    function test_leitor() {
        compare(abas.Accessible.role, Accessible.PageTabList, "LISTA_DE_ABAS")
        for (const n of ["Em aberto", "Pagas", "Todas"]) {
            const p = pilula(abas, n)
            compare(p.Accessible.role, Accessible.PageTab, "PAPEL_DE_ABA")
            compare(p.Accessible.name, n)
            compare(p.Accessible.selected, n === "Pagas", "ESCOLHIDA no leitor de tela")
        }
    }
    function test_desenho_data() { return modos.map(m => ({tag: m})) }
    function test_desenho(d) {
        Tema.tema = d.tag
        subabas.atual = "mes"
        for (const s of ["fundo", "cartao"]) {
            fundo.color = Tema[s]
            for (const [grupo, alto] of [[abas, 40], [subabas, 32]])
                for (const p of todos(grupo, i => i.modelData !== undefined)) {
                    const f = desenho(p), ativa = p.modelData.id === grupo.atual
                    // A cor muda em 120 ms: espera a cor final, e não um tempo fixo (com a máquina cheia, ela demora mais).
                    const cor = !ativa ? Tema.secundario : grupo === subabas ? Tema.circulo : Qt.tint(Tema.acaoInicio, Qt.alpha(Tema.acaoFim, 0.5))
                    tryVerify(() => Qt.colorEqual(f.color, cor), 3000, "COR de " + p.modelData.nome + ": " + f.color + " em vez de " + cor)
                    compare(f.height, alto, "ALTURA de " + p.modelData.nome)
                    compare(f.radius, alto / 2)
                    compare(f.border.width, 0, "CONTORNO")
                    compare(todos(f, i => i.jeito !== undefined && aVista(i)).length, 1, "SOMBRA")
                    verify(p.height >= 40 && p.width >= 40, "ALVO menor que 40")
                    verify(Tema.paletas.contraste(letra(p).color, Tema.superficie(f.color, fundo.color)) >= 4.5, "CONTRASTE " + p.modelData.nome + " em " + s)
                    verify(Qt.colorEqual(f.color, Tema.secundario) !== ativa, "ESCOLHIDA pela cor: " + p.modelData.nome)
                    verify(letra(p).font.pixelSize >= 14)
                }
            for (const c of [neutro, certo, atencao, erro, balao, naoGtin]) {
                const t = todos(c, i => i.text === c.texto)[0]
                compare(c.height, 26, "SELO de " + c.texto)
                compare(c.radius, 13)
                verify(t.font.pixelSize >= 13, "letra do selo")
                verify(Tema.paletas.contraste(t.color, Tema.superficie(c.color, fundo.color)) >= 4.5, "CONTRASTE do selo " + c.texto + " em " + s)
            }
        }
        fundo.color = Qt.binding(() => Tema.fundo)
        for (const [c, f] of [[neutro, "neutro"], [certo, "certo"], [atencao, "atencao"], [erro, "erro"]])
            verify(Qt.colorEqual(c.color, Tema.selo[f].fundo) && Qt.colorEqual(c.corTexto, Tema.selo[f].texto), "COR_DO_SELO " + f)
        verify(!calado.visible, "SELO_SEM_PALAVRA à vista")
        // Na linha escolhida, o de achado muda de cor; o Cód.não-GTIN, não (T087).
        verify(Qt.colorEqual(escolhida.color, Tema.chipAtual) && Qt.colorEqual(naoGtinEscolhida.color, Tema.selo.neutro.fundo), "SELO_NA_ESCOLHIDA")
        // O que não quer dizer certo nem errado não usa o verde do "Paga".
        verify(Qt.colorEqual(naoGtin.color, Tema.selo.neutro.fundo), "Cód.não-GTIN")
        verify(apertado.children[1].truncated && apertado.children[1].contentWidth <= 80, "o selo apertado passa da ponta")
    }
    // Quando não cabem, quebram a linha; nenhuma sai da tela.
    function test_quebra_a_linha() {
        const l = {}
        for (const p of todos(soltas, i => i.modelData !== undefined)) {
            l[p.y] = true
            verify(p.x >= 0 && p.x + p.width <= soltas.width, "QUEBRA: " + p.modelData.nome + " sai da tela")
        }
        verify(Object.keys(l).length > 1, "coube tudo: a prova não vale")
        compare(soltas.height, Object.keys(l).length * 40 + (Object.keys(l).length - 1) * 8)
    }
    function test_passos_data() { return modos.map(m => ({tag: m})) }
    function test_passos(d) {
        Tema.tema = d.tag
        wait(30)
        const p = todos(passos, i => i.modelData !== undefined)
        compare(p.length, 4)
        compare(p.map(i => i.Accessible.name).join("; "),
                "Etapa 1 de 4: Orçamento, feita; Etapa 2 de 4: Em serviço; Etapa 3 de 4: Pronta, ainda não; Etapa 4 de 4: Entregue, ainda não", "PASSOS")
        for (const i of p) {
            compare(i.height, 32)
            compare(i.border.width, 0)
            verify(!i.activeFocusOnTab, "PASSO com parada do Tab")
            const t = todos(i, x => x.text === i.modelData.nome)[0]
            verify(t, "o passo tem mais que o nome")
            verify(Tema.paletas.contraste(t.color, Tema.superficie(i.color, fundo.color)) >= 4.5, "CONTRASTE do passo " + i.modelData.nome)
        }
        // O sinal, além da cor: visto, ponto cheio e anel.
        const sinal = i => { const s = findChild(p[i], "sinalDaEtapa").children; return (aVista(s[0]) ? "visto" : "") + (aVista(s[1]) ? s[1].color.a > 0 ? "ponto" : "anel" : "") }
        compare([0, 1, 2, 3].map(sinal).join(), "visto,ponto,anel,anel", "SINAL")
    }
  }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    casos = ["Pilulas024::" + c for c in sys.argv[2:]]
    raise SystemExit(max(bancada.rodar(raiz, CENA, casos=casos, escala=e) for e in ("1", "1.5")))
