#!/usr/bin/env python3
"""024 T157. O assistente de XML: a página Peças novas (02f §8.3 e §10), com o Main de verdade.

- "Cadastrar" vale para todas as marcadas, também as que ainda não apareceram, e antes pergunta por elas; com 2.000 itens;
- "Mostrar mais (faltam N)" de 100 em 100, com o cursor na primeira linha nova, até a última das 2.000;
- um pulo para longe (a linha com problema) não conta como vista nenhuma das que ficaram no meio, nem depois de sair e voltar;
- o filtro "que merecem um olhar", a quantidade mostrada, a linha, as marcas e os nomes voltam depois da seta, do Esc, de outra
  página, do F11, da queda e de fechar;
- a linha cresce com o cursor no nome, e nunca com o mouse por cima; o Enter, o Tab e as setas;
- a linha do cursor saiu da lista enorme: a primeira tecla vale nela, seja qual for;
- só as linhas à vista e mais um pouco são criadas, e a lista enorme anda sem nada sair do lugar;
- nada cortado nem sobreposto nos cinco tamanhos e nos quatro modos.

Com RUSTINHO_FOTOS=<pasta>, os casos do tamanho gravam a página de cada um.

O teste do Qt em QML não manda a tecla com o texto que o Linux dá ao Delete: os casos PecasNovasTeclado024 usam o executável do
qml_024_teclas (app/testes/inicio.cpp), compilado na hora com o Qt do qmltestrunner indicado.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_pecas_novas.py [raiz] [caso...]
"""
import os
import subprocess
import sys
import tempfile
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402
import qml_024_assistente as assistente  # noqa: E402
import qml_inicio019  # noqa: E402


def trecho(de, ate):
    return assistente.CENA[assistente.CENA.index(de):assistente.CENA.index(ate)]


# O núcleo de mentira, a janela e as buscas na tela são os do teste da Visão geral.
COMUM = (assistente.CENA[:assistente.CENA.index("    // ================================================================== Os três montes")]
         .replace('name: "Assistente024"', 'name: "PecasNovas024"')
         + trecho("    readonly property var modos:", "    function test_tamanho(d)"))

CENA = COMUM + """
    // ---- A página ----
    function quem() {
        const i = w.activeFocusItem
        for (let p = i; p; p = p.parent) if (p.objectName) return p.objectName
        return String(i)
    }
    function comNovas(quantas) { for (let i = 0; i < quantas; ++i) nova("n" + i, forns[i % 2], {vale: i % 10 === 3}) }
    function entrar() {
        abrir()
        if (tela.pagina !== "novas") apertar("botaoRevisarNovas")
        tryCompare(tela, "pagina", "novas")
        chegou("caixaLinha0")
    }
    function chegou(nome) { tryVerify(() => quem() === nome, 3000, "o cursor não chegou em " + nome + ", está em " + quem()) }
    function linha(i) { return tela.listaNovas.itemAtIndex(i - tela.inicioJanela) }
    // O clique num ponto que a pessoa vê: primeiro a linha entra na vista e para.
    function assentar(b) {
        let antes = ""
        tryVerify(() => { const p = b.mapToItem(null, 0, 0), agora = p.x + "," + p.y, igual = agora === antes; antes = agora; if (!igual) wait(40); return igual }, 5000)
    }
    function clicar(b) {
        assentar(b)
        prontoParaClique(b)
        // O ponteiro chega antes do clique, como na mão de quem usa.
        mouseMove(b, b.width / 2, b.height / 2)
        mouseClick(b)
    }
    function tocar(b) {
        assentar(b)
        const dedo = touchEvent(b)
        dedo.press(0, b, b.width / 2, b.height / 2).commit()
        wait(60)
        dedo.release(0, b, b.width / 2, b.height / 2).commit()
    }
    function janelinha() { return Array.from(ServicosDaTela.janelinhasAbertas || [])[0] || null }
    function daJanelinha() {
        tryVerify(() => janelinha() !== null && janelinha().opened, 3000, "a janelinha não abriu")
        return todos(janelinha().contentItem.parent, i => typeof i.text === "string" && i.text !== "" && aVista(i))
    }
    function responderCom(texto) {
        const b = daJanelinha().find(i => i.text === texto && i.tipo !== undefined)
        verify(b, "sem o botão " + texto + ": " + daJanelinha().map(i => i.text))
        clicar(b)
        tryVerify(() => janelinha() === null, 10000, "a janelinha não fechou")
    }
    function marcadas() { return tela.contagemNovas().marcadas }
    // O cursor numa linha, e a lista rolada para tão longe que a linha saiu dela.
    function foraDaLista(onde) {
        comNovas(900)
        entrar()
        tela.quantas = {"|": 900}
        tela.montarJanela(0)
        const l = tela.listaNovas
        tela.focarLinha(2, "nome")
        chegou("nomeLinha2")
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_Z)
        const c = item("nomeLinha2")
        c.select(c.length - 1, c.length)
        c.copy()
        c.deselect()
        if (onde === "caixa") {
            tela.focarLinha(2, "caixa")
            chegou("caixaLinha2")
        }
        tryVerify(() => { l.contentY = l.originY + l.contentHeight - l.height; wait(30); return !l.currentItem }, 10000, "a linha do cursor ainda está na lista")
        verify(l.activeFocus)
        return l
    }
    function semPergunta() { verify(janelinha() === null, "perguntou sem precisar: " + (janelinha() ? daJanelinha().map(i => i.text) : "")) }

    // ================================================================== Cadastrar

    function test_cadastrar_com_2000() {
        comNovas(2000)
        entrar()
        compare(texto("contagemNovas"), "2000 marcadas · 0 nomes mudados por você")
        compare(texto("botaoCadastrar"), "Cadastrar as 2000 peças")
        // A primeira resposta é a que não leva nada sem ser vista; a seta e o Esc não levam nada.
        apertar("botaoCadastrar")
        const ditos = daJanelinha().map(i => i.text)
        compare(pedidos.length, 0, "CADASTROU_O_QUE_NAO_APARECEU")
        verify(ditos.includes("Cadastrar também o que não apareceu?"), String(ditos))
        verify(ditos.includes("1900 peças marcadas ainda não apareceram na lista. Elas vão com o nome que veio no XML. O que ficar de fora continua nas pendências."), String(ditos))
        keyClick(Qt.Key_Escape)
        tryVerify(() => janelinha() === null, 3000)
        compare(pedidos.length, 0)
        compare(marcadas(), 2000)
        compare(tela.pagina, "novas")
        // Só as que apareceram: as outras continuam esperando, marcadas.
        apertar("botaoCadastrar")
        compare(daJanelinha().filter(i => i.tipo !== undefined && i.activeFocus).map(i => i.text), ["Só as 100 que apareceram"])
        responderCom("Só as 100 que apareceram")
        assentou()
        compare(pedidos.length, 1)
        compare(pedidos[0].desmarcadas.length, 1900)
        compare(espera.length, 1900)
        compare(marcadas(), 1900)
        compare(tela.cadastradas, 100)
        compare(tela.modeloParaTeste().split("|")[0], "novas:100")
        // Todas, também as que não apareceram (prova 02f-11).
        apertar("botaoCadastrar")
        responderCom("Cadastrar as 1900 peças")
        assentou()
        compare(pedidos[1].desmarcadas.length, 0, "O_NAO_MOSTRADO_FICOU")
        compare(espera.length, 0)
        compare(tela.pagina, "fim")
        compare(tela.cadastradas, 2000)
    }
    function test_o_que_apareceu_nao_e_perguntado() {
        comNovas(130)
        entrar()
        apertar("botaoCadastrar")
        verify(daJanelinha().some(i => i.text === "Só as 100 que apareceram"))
        keyClick(Qt.Key_Escape)
        tryVerify(() => janelinha() === null, 3000)
        tela.mostrarMais()
        wait(50)
        // Por outro fornecedor e de volta: o que já apareceu continua visto.
        keyClick(Qt.Key_Return, Qt.ControlModifier)
        tryVerify(() => pedidos.length === 1, 3000)
        semPergunta()
        compare(pedidos[0].desmarcadas.length, 0)
    }
    function test_so_os_que_merecem_um_olhar_na_lista() {
        comNovas(60)
        entrar()
        tela.vistas = {}
        tela.escolherFiltroNovas("olhar")
        wait(50)
        compare(tela.listaNovas.count, 6)
        apertar("botaoCadastrar")
        responderCom("Só as 6 que apareceram")
        assentou()
        compare(espera.length, 54)
        verify(!espera.some(x => x.vale))
    }
    // Na pergunta entram só as que iriam mesmo sem ninguém ter visto: fora as desmarcadas, as decididas e as de nome digitado.
    function test_a_conta_da_pergunta() {
        comNovas(130)
        entrar()
        tela.alternar("n110")
        tela.descartar("n111")
        tela.ligar("n112", "achada")
        tela.mudarNome("n113", "FILTRO DE OLEO")
        apertar("botaoCadastrar")
        const ditos = daJanelinha().map(i => i.text)
        verify(ditos.some(t => t.startsWith("26 peças marcadas ainda não apareceram na lista.")), "A_CONTA_DA_PERGUNTA " + ditos)
        responderCom("Só as 103 que apareceram")
        assentou()
        compare(espera.map(x => x.id).sort(), ["n110"].concat(Array.from({length: 30}, (_, i) => "n" + (100 + i)).filter(id => !["n110", "n111", "n112", "n113"].includes(id))).sort())
    }
    // A tela leva a pessoa a uma linha lá longe. As do meio estão na lista, mas ninguém passou por elas: continuam por ver.
    function vistasAgora() { return Object.keys(tela.vistas).map(id => Number(id.slice(1))).sort((a, b) => a - b) }
    function naoVistasDitas() {
        apertar("botaoCadastrar")
        const frase = daJanelinha().map(i => i.text).find(t => /não aparec(eu|eram) na lista/.test(t))
        verify(frase, "sem a frase: " + daJanelinha().map(i => i.text))
        return parseInt(frase)
    }
    function desistir() {
        keyClick(Qt.Key_Escape)
        tryVerify(() => janelinha() === null, 3000)
    }
    function test_o_pulo_nao_conta_como_visto_data() {
        return [{tag: "duas iguais no fim", de: 1900, com: 1950}, {tag: "duas iguais no meio", de: 1200, com: 1500}, {tag: "recusada pelo Rustinho", de: 1950, com: -1}]
    }
    function test_o_pulo_nao_conta_como_visto(d) {
        comNovas(2000)
        if (d.com > 0) espera[d.de].descricao = espera[d.com].descricao = "PASTILHA IGUAL"
        else recusa = {lote: {ok: false, erro: "Este nome já é de outra peça.", campo: "linha:n" + d.de}}
        entrar()
        apertar("botaoCadastrar")
        if (d.com < 0) responderCom("Cadastrar as 2000 peças")
        chegou("nomeLinha" + d.de)
        recusa = ({})
        wait(100)
        const antes = vistasAgora()
        verify(antes.includes(d.de), "a linha do cursor não conta como vista")
        verify(antes.length > 100 && antes.length < 120, "O_PULO_CONTOU_COMO_VISTO " + antes.length)
        for (const i of antes) verify(i < 100 || Math.abs(i - d.de) < 12, "VISTA_SEM_APARECER " + i)
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_X)
        tryCompare(item("botaoCadastrar"), "text", "Cadastrar as 2000 peças")
        compare(naoVistasDitas(), 2000 - antes.length)
        compare(pedidos.length, 0, "CADASTROU_SEM_PERGUNTAR")
        responderCom("Só as " + antes.length + " que apareceram")
        assentou()
        compare(pedidos.length, 1)
        compare(espera.length, 2000 - antes.length)
        for (const i of antes) verify(!espera.some(x => x.id === "n" + i))
    }
    // Sair e voltar não transforma as que o pulo passou por cima em vistas.
    function test_o_pulo_e_a_volta_data() { return test_volta_data() }
    function test_o_pulo_e_a_volta(d) {
        comNovas(900)
        entrar()
        tela.irALinha("n850", "nome")
        chegou("nomeLinha850")
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_X)
        const antes = naoVistasDitas()
        verify(antes > 780 && antes < 800, "O_PULO_CONTOU_COMO_VISTO " + antes)
        desistir()
        sairEVoltar(d.tag)
        chegou("nomeLinha850")
        compare(tela.mostradas, 900)
        const depois = naoVistasDitas()
        verify(depois > 780 && depois <= antes, "A_VOLTA_CONTOU_COMO_VISTAS " + antes + " " + depois)
        desistir()
        // As 100 do começo continuam vistas: o que a pessoa já viu não é perguntado de novo.
        for (let i = 0; i < 100; ++i) verify(tela.vistas["n" + i], "ESQUECEU_O_QUE_JA_APARECEU n" + i)
    }
    // Os cadastros mudaram e chegou uma peça no alto, com a pessoa lá embaixo: ela não apareceu.
    function test_a_que_chegou_depois() {
        comNovas(300)
        entrar()
        for (let i = 0; i < 2; ++i) tela.mostrarMais()
        tela.focarLinha(250, "nome")
        chegou("nomeLinha250")
        nova("chegou", forns[0])
        espera = [espera[300]].concat(espera.slice(0, 300))
        tela.carregar("novas")
        assentou()
        chegou("nomeLinha251")
        compare(tela.ordemNovas.indexOf("chegou"), 0)
        compare(naoVistasDitas(), 1, "CONTOU_A_QUE_NAO_APARECEU")
        desistir()
        // Quem volta ao alto vê.
        tela.focarLinha(0, "caixa")
        chegou("caixaLinha0")
        apertar("botaoCadastrar")
        tryVerify(() => pedidos.length === 1, 3000)
        semPergunta()
    }
    // Chegou outro XML com a pessoa perto do começo da lista (as mais novas vêm primeiro, no alto). Quem volta à linha em que
    // estava não viu as de cima: nem pelo "Conferir de novo", nem lendo de novo, nem ao abrir o trabalho guardado.
    function chegaram(n) {
        const antigas = espera.slice()
        for (let i = 0; i < n; ++i) nova("chegou" + i, forns[0])
        espera = espera.slice(antigas.length).concat(antigas)
    }
    function naFrente(posicao) {
        const l = tela.listaNovas, li = linha(posicao)
        return !!li && li.y + li.height > l.contentY && li.y < l.contentY + l.height
    }
    function test_chegaram_no_alto_data() {
        return [{tag: "conferir de novo, linha 61", como: "conferir", de: 60, chegam: 30},
                {tag: "conferir de novo, linha 1", como: "conferir", de: 0, chegam: 30},
                {tag: "lida de novo, linha 31", como: "ler", de: 30, chegam: 40},
                {tag: "lida de novo, linha 31, chegam 60", como: "ler", de: 30, chegam: 60},
                {tag: "sair e abrir, linha 61", como: "sair e abrir", de: 60, chegam: 30},
                {tag: "queda, linha 31", como: "queda", de: 30, chegam: 40},
                {tag: "f11, linha 1", como: "f11", de: 0, chegam: 30}]
    }
    function test_chegaram_no_alto(d) {
        comNovas(80)
        entrar()
        tela.focarLinha(d.de, "nome")
        chegou("nomeLinha" + d.de)
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_Z)
        if (d.como === "conferir") {
            // O outro XML entra enquanto a pessoa trabalha: o Rustinho recusa a gravação e ela confere de novo.
            chegaram(d.chegam)
            recusa = {lote: {ok: false, erro: "Os cadastros mudaram.", campo: "impressao"}}
            apertar("botaoCadastrar")
            tryCompare(tela, "estado", "velha", 3000)
            recusa = ({})
            pedidos = []
            apertar("botaoEstado")
            assentou()
        } else if (d.como === "ler") {
            chegaram(d.chegam)
            tela.carregar("novas")
            assentou()
        } else {
            sairEVoltar(d.como, () => chegaram(d.chegam))
        }
        chegou("nomeLinha" + (d.de + d.chegam))
        compare(tela.ordemNovas.length, 80 + d.chegam)
        compare(tela.nomeDe("n" + d.de), "PECA NOVA n" + d.de + "z")
        wait(100)
        // Só conta a que esteve na frente da pessoa.
        const vistas = []
        for (let i = 0; i < d.chegam; ++i)
            if (tela.vistas["chegou" + i]) {
                verify(naFrente(i), "CONTOU_A_QUE_NAO_APARECEU chegou" + i)
                vistas.push("chegou" + i)
            }
        if (d.de >= 30)
            compare(vistas.length, 0)
        compare(naoVistasDitas(), d.chegam - vistas.length, "A_CONTA_DA_PERGUNTA")
        compare(pedidos.length, 0, "CADASTROU_SEM_PERGUNTAR")
        responderCom("Só as " + (80 + vistas.length) + " que apareceram")
        assentou()
        compare(pedidos.length, 1)
        compare(espera.map(x => x.id).sort(), Array.from({length: d.chegam}, (_, i) => "chegou" + i).filter(id => !vistas.includes(id)).sort(),
                "LEVOU_A_QUE_NAO_APARECEU")
    }
    // Quem estava no "merecem um olhar" e é levado a uma linha de fora dele: as primeiras da lista inteira também não apareceram.
    function test_o_pulo_que_sai_do_olhar() {
        comNovas(2000)
        entrar()
        apertar("soOlhar")
        compare(tela.linhasDoFiltro.length, 200)
        apertar("botaoCadastrar")
        responderCom("Só as 190 que apareceram")
        assentou()
        verify(tela.soOlhar)
        compare(tela.linhasDoFiltro.length, 100)
        recusa = {lote: {ok: false, erro: "Este nome já é de outra peça.", campo: "linha:n1951"}}
        compare(naoVistasDitas(), 1710)
        responderCom("Cadastrar as 1810 peças")
        chegou("nomeLinha" + tela.ordemNovas.indexOf("n1951"))
        verify(!tela.soOlhar)
        recusa = ({})
        keyClick(Qt.Key_X)
        const faltam = naoVistasDitas()
        verify(faltam > 1695 && faltam < 1710, "O_PULO_CONTOU_AS_PRIMEIRAS " + faltam)
    }
    // Quem sobe a lista e passa por todas não é mais perguntado. A janela de 400 também anda para cima.
    function test_passar_por_todas_depois_do_pulo() {
        comNovas(500)
        entrar()
        tela.irALinha("n480", "nome")
        chegou("nomeLinha480")
        const l = tela.listaNovas
        // Só depois de a lista parar na linha pedida: antes disso, ela volta para ela.
        wait(300)
        verify(tela.inicioJanela > 0)
        // A altura das linhas que nunca apareceram é um palpite: a lista só chega ao fim depois de as medir.
        tryVerify(() => { l.positionViewAtEnd(); l.forceLayout(); return tela.vistas["n499"] === true }, 3000, "não chegou ao fim")
        const passo = Math.floor(l.height / 2)
        for (let k = 0; k < 400 && !(l.atYBeginning && tela.inicioJanela === 0); ++k) {
            l.contentY = Math.max(l.originY, l.contentY - passo)
            wait(10)
        }
        verify(l.atYBeginning && tela.inicioJanela === 0, "A_LISTA_NAO_SOBE_ATE_O_COMECO")
        compare(vistasAgora().length, 500, "PASSOU_E_NAO_CONTOU")
        apertar("botaoCadastrar")
        tryVerify(() => pedidos.length === 1, 3000)
        semPergunta()
        compare(pedidos[0].desmarcadas.length, 0)
    }
    // A linha em que a pessoa clicou conta como vista, mesmo quase toda fora, embaixo (na estreita ela não cresce nem faz a
    // lista andar).
    function test_a_linha_clicada_conta_como_vista() {
        tamanho(400, 800)
        comNovas(900)
        entrar()
        const l = tela.listaNovas
        // A primeira, depois da linha do cursor, que a lista ainda não conta (menos de 40 pontos dela à vista), deixada com só
        // 30 pontos do alto à vista.
        const soOAlto = (de) => {
            tela.irALinha(de, "nome")
            chegou("nomeLinha" + tela.linhasDoFiltro.indexOf(de))
            wait(100)
            let k = tela.linhasDoFiltro.indexOf(de) + 1
            while (linha(k).y + 40 <= l.contentY + l.height) k++
            l.contentY = linha(k).y + 30 - l.height
            wait(100)
            verify(!tela.vistas["n" + k], "contou a que só mostra o alto")
            return k
        }
        // No nome: o campo de escrever rola um pouco, até ele aparecer.
        let k = soOAlto("n500")
        const c = item("nomeLinha" + k)
        verify(c.mapToItem(l, 0, 0).y + 10 < l.height, "o nome não aparece")
        mouseMove(c, 30, 8)
        mouseClick(c, 30, 8)
        chegou("nomeLinha" + k)
        wait(100)
        verify(tela.vistas["n" + k], "A_LINHA_DO_CURSOR_NAO_CONTA no nome")
        // Na caixa, que não rola com o clique: a pessoa desmarca e marca de novo a peça, e a lista fica onde estava.
        k = soOAlto("n650")
        const caixa = item("caixaLinha" + k), y = (l.height - caixa.mapToItem(l, 0, 0).y) / 2
        verify(y >= 4, "a caixa não aparece")
        wait(450)
        mouseMove(caixa, caixa.width / 2, y)
        mouseClick(caixa, caixa.width / 2, y)
        chegou("caixaLinha" + k)
        tryVerify(() => !tela.marcada("n" + k), 3000, "o clique não desmarcou")
        wait(450)
        mouseClick(caixa, caixa.width / 2, y)
        tryVerify(() => tela.marcada("n" + k), 3000, "o clique não marcou de novo")
        wait(100)
        verify(linha(k).y + 40 > l.contentY + l.height, "a lista andou até a linha: o teste não prova nada")
        verify(tela.vistas["n" + k], "A_LINHA_DO_CURSOR_NAO_CONTA na caixa")
    }
    // A pessoa rola e manda cadastrar no mesmo instante: o que está na frente dela conta, mesmo antes de a rolagem ser anotada.
    // O pedido vem antes de o Qt rodar o que a rolagem deixou para depois (o Qt.callLater), como uma tecla que já esperava na
    // fila junto com a roda; o keyClick do teste roda essa fila antes da tecla e não mostraria nada.
    function test_cadastrar_logo_depois_de_rolar() {
        comNovas(900)
        entrar()
        tela.irALinha("n500", "nome")
        chegou("nomeLinha500")
        wait(100)
        const l = tela.listaNovas
        l.contentY += l.height
        tela.cadastrar()
        const naTela = []
        for (let i = 0; i < l.count; ++i) {
            const li = l.itemAtIndex(i)
            if (li && li.y + 10 >= l.contentY && li.y + 40 <= l.contentY + l.height)
                naTela.push(tela.linhasDoFiltro[tela.inicioJanela + i])
        }
        verify(naTela.length >= 4, String(naTela))
        for (const id of naTela) verify(tela.vistas[id], "O_QUE_ESTA_NA_FRENTE_NAO_CONTOU " + id)
        verify(daJanelinha().length > 0)
        compare(pedidos.length, 0)
        desistir()
    }
    // Desmarcou tudo o que apareceu: a janelinha leva ao que falta ver, e não oferece um "só" vazio.
    function test_nenhuma_das_que_apareceram() {
        comNovas(130)
        entrar()
        for (let i = 0; i < 100; ++i) tela.desmarcadas["n" + i] = true
        tela.mudou()
        apertar("botaoCadastrar")
        responderCom("Ver antes")
        chegou("nomeLinha100")
        compare(pedidos.length, 0)
        compare(tela.listaNovas.count, 130)
    }
    // Não deu certo agora: o "Tentar de novo" manda o mesmo pedido, sem perguntar outra vez e sem levar o que ficou de fora.
    function test_tentar_de_novo_e_o_mesmo_pedido() {
        comNovas(130)
        entrar()
        recusa = {lote: {ok: false, erro: "Não deu certo agora"}}
        apertar("botaoCadastrar")
        responderCom("Só as 100 que apareceram")
        assentou()
        compare(tela.estado, "falha")
        recusa = ({})
        apertar("botaoEstado")
        assentou()
        semPergunta()
        compare(espera.length, 30, "O_TENTAR_DE_NOVO_LEVOU_O_RESTO")
    }
    // Com o disco cheio, nada foi gravado: o aviso diz o que aconteceu, o que a pessoa fez continua na página e, com espaço de
    // novo, o mesmo botão grava uma vez só.
    function test_disco_cheio() {
        comNovas(3)
        entrar()
        tela.focarLinha(0, "nome")
        chegou("nomeLinha0")
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_Z)
        const nome = item("nomeLinha0").text
        tela.focarLinha(1, "caixa")
        chegou("caixaLinha1")
        keyClick(Qt.Key_Space)
        compare(marcadas(), 2)
        const cheio = "Não deu para gravar: o disco está cheio. Libere espaço neste computador e tente de novo."
        recusa = {lote: {ok: false, erro: cheio}}
        apertar("botaoCadastrar")
        assentou()
        // 023: quem diz é o abismo, em vermelho.
        const fila = w.avisosDoAbismo, dito = () => fila.vivas().map(k => fila.dizer(k)).filter(a => a.texto === cheio)
        tryVerify(() => dito().length > 0, 3000, "a tela não disse que o disco está cheio")
        compare(dito().map(a => a.tipo), ["erro"])
        compare(tela.estado, "pronto")
        compare(marcadas(), 2)
        compare(item("nomeLinha0").text, nome)
        compare(espera.length, 3)
        recusa = ({})
        apertar("botaoCadastrar")
        assentou()
        compare(pedidos.length, 1, "GRAVOU_DUAS_VEZES")
        compare([pedidos[0].desmarcadas, pedidos[0].nomes], [["n1"], {n0: nome}])
        compare(espera.map(p => p.id), ["n1"])
    }
    // "Falta conferir 2 linhas" leva à primeira, mesmo que ela não tenha aparecido.
    function test_falta_conferir_uma_que_nao_apareceu() {
        comNovas(300)
        espera[250].descricao = espera[280].descricao = "FILTRO DE AR"
        espera = espera.slice()
        entrar()
        compare(texto("botaoCadastrar"), "Falta conferir 2 linhas")
        tela.escolherFiltroNovas("olhar")
        wait(50)
        apertar("botaoCadastrar")
        chegou("nomeLinha250")
        compare(pedidos.length, 0)
        verify(!tela.soOlhar)
        compare(tela.listaNovas.count, 300)
        verify(texto("problemaLinha250").startsWith("Esta linha e a de FILTRO DE AR parecem a mesma peça."))
        keyClick(Qt.Key_X)
        tryVerify(() => texto("botaoCadastrar") === "Cadastrar as 300 peças", 2000)
    }
    // O núcleo recusou uma linha que o filtro não mostra: a tela vai até ela.
    function test_a_linha_recusada_aparece() {
        comNovas(180)
        entrar()
        tela.escolherFiltroNovas("olhar")
        tela.vistas = tela.ordemNovas.reduce((n, id) => { n[id] = true; return n }, {})
        recusa = {lote: {ok: false, erro: "Este nome já é de outra peça.", campo: "linha:n150"}}
        apertar("botaoCadastrar")
        assentou()
        chegou("nomeLinha150")
        compare(texto("problemaLinha150"), "Este nome já é de outra peça.")
    }
    function test_nenhuma_marcada() {
        comNovas(2)
        entrar()
        keyClick(Qt.Key_Space)
        keyClick(Qt.Key_Down)
        chegou("caixaLinha1")
        keyClick(Qt.Key_Space)
        const b = item("botaoCadastrar")
        verify(b && !b.enabled, "o Cadastrar sumiu ou continua ativo")
        compare(b.motivoDesabilitado, "Marque pelo menos uma peça.")
        compare(texto("contagemNovas"), "0 marcadas · 0 nomes mudados por você")
        verify(aTela().includes("2 desmarcadas continuam nas pendências."), String(aTela()))
        // O Tab não cai num botão apagado.
        keyClick(Qt.Key_Tab); keyClick(Qt.Key_Tab)
        chegou("jaExisteLinha1")
        keyClick(Qt.Key_Tab); keyClick(Qt.Key_Tab)
        chegou("botaoDepois")
        tela.cadastrar()
        compare(pedidos.length, 0)
    }

    // ================================================================== Mostrar mais

    function test_mostrar_mais() {
        comNovas(241)
        entrar()
        compare(tela.listaNovas.count, 100, "nasceu com tudo")
        tela.focarLinha(99, "nome")
        chegou("nomeLinha99")
        compare(texto("botaoMostrarMais"), "Mostrar mais (faltam 141)")
        keyClick(Qt.Key_Return)
        chegou("botaoMostrarMais")
        // Um anel só: o do botão.
        verify(!item("anelDaLista"), "um anel também em volta da lista inteira")
        keyClick(Qt.Key_Return)
        chegou("nomeLinha100")
        compare(tela.listaNovas.count, 200)
        tela.focarLinha(199, "caixa")
        chegou("caixaLinha199")
        compare(texto("botaoMostrarMais"), "Mostrar mais (faltam 41)")
        clicar(item("botaoMostrarMais"))
        chegou("caixaLinha200")
        compare(tela.listaNovas.count, 241)
        tela.focarLinha(240, "nome")
        chegou("nomeLinha240")
        verify(!item("botaoMostrarMais"))
        keyClick(Qt.Key_Return)
        chegou("botaoCadastrar")
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        chegou("nomeLinha240")
        compare(marcadas(), 241)
    }
    // Como a pessoa faz: rola até o fim e clica, quantas vezes precisar. A janela de 400 anda por baixo.
    function rolarAteOFim() {
        const l = tela.listaNovas
        for (let k = 0; k < 600 && !(l.atYEnd && l.noFim); ++k) {
            mouseWheel(l, l.width / 2, l.height / 2, 0, -2400)
            wait(10)
        }
        verify(l.atYEnd && l.noFim, "NAO_CHEGOU_AO_FIM " + tela.mostradas)
        // O clique com a lista ainda andando só a faz parar.
        tryVerify(() => !l.moving, 3000)
    }
    function test_mostrar_mais_ate_o_fim_com_o_mouse() {
        comNovas(750)
        entrar()
        for (const n of [200, 300, 400, 500, 600, 700, 750]) {
            rolarAteOFim()
            // O primeiro "Mostrar mais" já é trabalho guardado: o vão abre, a lista encolhe, e o botão sai da vista até se rolar.
            if (n === 300) {
                tryVerify(() => w.avisosDoAbismo.total === 1, 3000, "não disse que guardou")
                wait(400)
                oVaoParou()
                rolarAteOFim()
            }
            const b = item("botaoMostrarMais")
            verify(b, "O_MOSTRAR_MAIS_SUMIU com " + tela.mostradas)
            compare(b.text, "Mostrar mais (faltam " + (750 - tela.mostradas) + ")")
            clicar(b)
            tryCompare(tela, "mostradas", n)
        }
        rolarAteOFim()
        verify(!item("botaoMostrarMais"))
        verify(aVista(linha(749)), "a última não aparece")
        // Todas foram pedidas: nada a perguntar.
        apertar("botaoCadastrar")
        tryVerify(() => pedidos.length === 1, 3000)
        semPergunta()
        compare(espera.length, 0)
    }
    function test_mostrar_mais_ate_o_fim_com_o_teclado() {
        comNovas(2000)
        entrar()
        for (let n = 100; n < 2000; n += 100) {
            tela.focarLinha(n - 1, "nome")
            chegou("nomeLinha" + (n - 1))
            keyClick(Qt.Key_Return)
            tryVerify(() => quem() === "botaoMostrarMais", 2000, "O_ENTER_NAO_ACHOU_O_MOSTRAR_MAIS com " + n + ", está em " + quem())
            keyClick(Qt.Key_Return)
            chegou("nomeLinha" + n)
        }
        compare(tela.mostradas, 2000)
        tela.focarLinha(1999, "nome")
        keyClick(Qt.Key_Return)
        chegou("botaoCadastrar")
    }
    // Quem já tinha visto 600 volta e continua achando o botão.
    function test_o_mostrar_mais_depois_de_voltar() {
        comNovas(900)
        entrar()
        for (let n = 100; n < 600; n += 100) tela.mostrarMais()
        chegou("caixaLinha500")
        sairEVoltar("sair e abrir")
        chegou("caixaLinha500")
        rolarAteOFim()
        compare(texto("botaoMostrarMais"), "Mostrar mais (faltam 300)")
    }
    // O segundo clique de um duplo clique cai na linha que nasceu ali: não pode desmarcar.
    readonly property string noXmlComprido: "0004 - PECA DE NOME COMPRIDO NO XML DO FORNECEDOR, COM TUDO O QUE ELE ESCREVEU "
    // Do Cadastrar, o Shift+Tab vai ao "Mostrar mais" lá no fim: a lista vai junto, e o botão aparece inteiro.
    function test_o_fim_de_longe_data() { return [[1280, 760], [400, 800], [340, 480]].map(t => ({tag: t.join("x"), x: t[0], y: t[1]})) }
    function test_o_fim_de_longe(d) {
        tamanho(d.x, d.y)
        comNovas(250)
        // As do fim são mais altas que as primeiras: a altura da lista, vista do alto, é só um palpite.
        espera.forEach((x, i) => { if (i > 60) x.noXml = noXmlComprido + i })
        entrar()
        const l = tela.listaNovas
        verify(!l.atYEnd)
        item("botaoCadastrar").forceActiveFocus(Qt.TabFocusReason)
        chegou("botaoCadastrar")
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        chegou("botaoMostrarMais")
        wait(200)
        const mais = item("botaoMostrarMais"), y = mais.mapToItem(l, 0, 0).y
        verify(y >= 0 && y + mais.height <= l.height, "MOSTRAR_MAIS_CORTADO " + y + " de " + l.height)
    }
    // Um pulo para longe: a linha pedida aparece inteira, e as de cima não a empurram depois.
    function test_pular_para_longe_data() { return test_o_fim_de_longe_data() }
    function test_pular_para_longe(d) {
        tamanho(d.x, d.y)
        comNovas(500)
        espera.forEach((x, i) => { if (i % 3 === 0) x.noXml = noXmlComprido + i })
        entrar()
        const l = tela.listaNovas
        for (const i of [433, 120, 7]) {
            tela.irALinha("n" + i, "nome")
            chegou("nomeLinha" + i)
            // Pela posição: a lista reaproveita a linha que saiu da vista para outra peça (T040), e o mesmo objeto muda de altura.
            const alturas = linhasCriadas(false).map(x => [x.posicao, x.height]), lugar = item("nomeLinha" + i).mapToItem(l, 0, 0).y
            wait(300)
            const c = item("nomeLinha" + i), y = c.mapToItem(l, 0, 0).y
            verify(y >= 0 && y + c.height <= l.height, "A_LINHA_PEDIDA_SUMIU " + i + ": " + y + " de " + l.height)
            fuzzyCompare(y, lugar, 1, "A_LINHA_PEDIDA_ANDOU " + i)
            const ficaram = alturas.filter(([p, h]) => p !== i && linha(p))
            verify(ficaram.length > 0, "INSTRUMENTAÇÃO: nenhuma linha para comparar em volta da " + i)
            for (const [p, h] of ficaram) fuzzyCompare(linha(p).height, h, 0.5, "CRESCEU_DEPOIS " + p)
        }
    }
    function test_duplo_clique_no_mostrar_mais() {
        comNovas(150)
        entrar()
        tela.focarLinha(99, "caixa")
        chegou("caixaLinha99")
        const b = item("botaoMostrarMais")
        parar(b)
        const p = b.mapToItem(w.contentItem, 24, b.height / 2)
        mouseClick(w.contentItem, p.x, p.y)
        chegou("caixaLinha100")
        // O segundo clique cai na caixa da linha que apareceu embaixo do ponteiro.
        for (const c of [item("caixaLinha100"), item("caixaLinha101")]) mouseClick(c)
        wait(30)
        compare(marcadas(), 150, "O_DUPLO_CLIQUE_DESMARCOU")
        compare(tela.listaNovas.count, 150)
    }

    // ================================================================== Nada se perde

    function test_volta_data() { return ["seta", "esc", "depois", "f11", "queda", "sair e abrir"].map(t => ({tag: t})) }
    // `enquantoFora`: o que acontece com a página fechada (outro XML importado, por exemplo).
    function sairEVoltar(como, enquantoFora) {
        if (como === "f11" || como === "queda") {
            if (como === "f11") verify(tela.guardarRascunhoAgora())
            else tryVerify(() => guardado !== "" && JSON.parse(guardado).estado.linhaNovas === tela.linhaNovas, 5000, "não guardou sozinho")
            const antes = tela
            if (enquantoFora) enquantoFora()
            abrir()
            verify(tela !== antes)
        } else {
            if (como === "seta") w.retornar(true)
            else if (como === "depois") apertar("botaoDepois")
            else keyClick(Qt.Key_Escape)
            tryCompare(tela, "pagina", "triagem")
            wait(60)
            if (como === "sair e abrir") {
                keyClick(Qt.Key_Escape)
                tryVerify(() => pilha().currentItem !== tela, 2000)
                if (enquantoFora) enquantoFora()
                abrir()
            }
            if (tela.pagina !== "novas") apertar("botaoRevisarNovas")
        }
        assentou()
        compare(tela.pagina, "novas")
    }
    function test_volta(d) {
        comNovas(420)
        entrar()
        tela.focarLinha(4, "caixa")
        chegou("caixaLinha4")
        keyClick(Qt.Key_Space)
        tela.mostrarMais()
        chegou("caixaLinha100")
        tela.mostrarMais()
        chegou("caixaLinha200")
        tela.mostrarMais()
        chegou("caixaLinha300")
        tela.focarLinha(207, "nome")
        chegou("nomeLinha207")
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_X)
        const digitado = item("nomeLinha207").text
        verify(digitado !== "PECA NOVA n207")
        sairEVoltar(d.tag)
        chegou("nomeLinha207")
        compare(tela.mostradas, 400, "A_QUANTIDADE_SE_PERDEU")
        compare(item("nomeLinha207").text, digitado, "o nome digitado se perdeu")
        verify(!tela.marcada("n4"), "a marca se perdeu")
        compare(marcadas(), 419)
        compare(pedidos.length, 0, "gravou sem ninguém mandar")
        // O Enter continua dali.
        keyClick(Qt.Key_Return)
        chegou("nomeLinha208")
    }
    function test_o_olhar_volta_data() { return test_volta_data() }
    function test_o_olhar_volta(d) {
        comNovas(320)
        entrar()
        apertar("soOlhar")
        compare(tela.listaNovas.count, 32)
        tela.focarLinha(2, "caixa")
        chegou("caixaLinha2")
        sairEVoltar(d.tag)
        verify(tela.soOlhar, "O_OLHAR_SE_PERDEU")
        compare(tela.listaNovas.count, 32)
        chegou("caixaLinha2")
        // As do filtro que ele não mostra continuam contando.
        compare(marcadas(), 320)
    }
    // Quem só conferiu, sem mudar nada, volta à linha; sem ter andado, não deixa trabalho guardado.
    function test_so_conferir_tambem_e_trabalho() {
        comNovas(30)
        entrar()
        wait(2300)
        compare(guardado, "", "guardou sem haver trabalho")
        for (const i of [0, 1, 2, 3]) {
            keyClick(Qt.Key_Return)
            chegou("nomeLinha" + i)
        }
        tryVerify(() => guardado !== "", 5000)
        abrir()
        compare(tela.pagina, "novas")
        chegou("nomeLinha3")
        // 023: quem diz é o abismo, e não a tela.
        const f = w.avisosDoAbismo
        verify(f.vivas().some(k => f.dizer(k).texto.startsWith("Você tinha um trabalho em andamento aqui")))
        verify(!aTela().some(t => t.startsWith("Você tinha um trabalho em andamento aqui")))
    }
    // O filtro guardado já não tem o que mostrar: a página mostra todas.
    function test_o_olhar_que_acabou() {
        comNovas(30)
        entrar()
        apertar("soOlhar")
        verify(tela.guardarRascunhoAgora())
        espera = espera.map(x => Object.assign({}, x, {vale: false}))
        abrir()
        verify(!tela.soOlhar)
        compare(tela.listaNovas.count, 30)
        verify(!item("soOlhar"))
    }
    // Quem clica num nome assim que a página abre fica com o cursor, e nenhuma letra se perde (o pedido do cursor chega depois).
    function test_digitar_logo_ao_abrir() {
        comNovas(3)
        abrir()
        tela.irPara("novas")
        const campo = item("nomeLinha0")
        campo.forceActiveFocus(Qt.MouseFocusReason)
        campo.cursorPosition = campo.length
        for (const t of [Qt.Key_X, Qt.Key_Y]) {
            keyClick(t)
            tela.focarInicio()
        }
        wait(60)
        compare(item("nomeLinha0").text, "PECA NOVA n0xy", "A_PRIMEIRA_LETRA_SE_PERDEU")
        compare(quem(), "nomeLinha0")
    }
    function test_senha_do_gerente_desistida_data() { return [{tag: "Ctrl+Enter no nome", de: "nomeLinha3"}, {tag: "no botão", de: "botaoCadastrar"}] }
    // O caminho inteiro: a janelinha da senha abre por cima, e a pessoa desiste.
    function test_senha_do_gerente_desistida(d) {
        comNovas(5)
        entrar()
        tela.focarLinha(3, "nome")
        if (d.de === "botaoCadastrar") item(d.de).forceActiveFocus(Qt.TabFocusReason)
        chegou(d.de)
        recusa = {lote: {ok: false, erro: "Prova", campo: "gerente"}}
        const antes = quantos("xml_lote_aplicar"), quemEra = w.estado
        w.estado = Object.assign({}, quemEra, {usuario: {id: "u2", nome: "Bia", papel: "caixa", gerente: false}})
        keyClick(Qt.Key_Return, d.de === "botaoCadastrar" ? Qt.NoModifier : Qt.ControlModifier)
        tryVerify(() => janelinha() && janelinha().opened, 3000, "a senha não foi pedida")
        compare(quantos("xml_lote_aplicar"), antes + 1, "o pedido nem saiu")
        keyClick(Qt.Key_Escape)
        tryVerify(() => janelinha() === null, 3000)
        assentou()
        w.estado = quemEra
        wait(80)
        compare(quem(), d.de, "O_CURSOR_SAIU_DO_LUGAR")
        compare(espera.length, 5)
    }

    // ================================================================== A linha

    function test_a_linha_cresce_com_o_cursor() {
        comNovas(20)
        entrar()
        const l = linha(1)
        compare(l.height, 72)
        // O mouse por cima não abre nada, nem tira o cursor de onde está.
        for (let x = 0; x < 8; ++x) mouseMove(l, 80 + x * 9, 20)
        wait(250)
        compare(l.height, 72, "CRESCEU_COM_O_MOUSE")
        compare(quem(), "caixaLinha0")
        l.receberCursor("nome")
        const alturas = []
        tryVerify(() => { alturas.push(l.height); return l.height === 116 }, 2000, "não cresceu: " + l.height)
        verify(alturas.some(h => h > 72 && h < 116), "cresceu num salto: " + alturas)
        const nomes = ["jaExisteLinha1", "descartarLinha1"].map(item)
        for (const b of nomes) {
            const p = b.mapToItem(l, 0, 0)
            verify(p.y >= 60 && p.y + b.height <= 117 && b.width >= b.implicitWidth - 1, b.text + " " + p.y)
        }
        // Ao seguir, ela fecha, e só a do cursor fica aberta.
        keyClick(Qt.Key_Return)
        chegou("nomeLinha2")
        tryCompare(l, "height", 72)
        tryCompare(linha(2), "height", 116)
        // Na caixa, a linha não cresce.
        linha(5).receberCursor("caixa")
        tryCompare(linha(2), "height", 72)
        wait(200)
        compare(linha(5).height, 72)
    }
    function test_movimento_reduzido() {
        comNovas(5)
        entrar()
        const antes = Tema.movimentoReduzidoSistema
        Tema.movimentoReduzidoSistema = true
        linha(1).receberCursor("nome")
        const h = linha(1).height
        Tema.movimentoReduzidoSistema = antes
        compare(h, 116, "deslizou com o movimento reduzido")
    }
    // O clique em outra linha não faz a de cima fechar debaixo do ponteiro; quando ele sai da lista, ela fecha.
    function test_nada_foge_do_ponteiro() {
        comNovas(20)
        entrar()
        clicar(item("nomeLinha1"))
        chegou("nomeLinha1")
        tryCompare(linha(1), "height", 116)
        const c = item("caixaLinha4"), y = c.mapToItem(null, 0, 0).y
        mousePress(c)
        wait(250)
        fuzzyCompare(c.mapToItem(null, 0, 0).y, y, 1, "A_CAIXA_FUGIU")
        mouseRelease(c)
        verify(!tela.marcada("n4"), "o clique se perdeu")
        wait(500)
        compare(linha(1).height, 116, "fechou debaixo do ponteiro")
        mouseMove(w.contentItem, 5, 5)
        tryCompare(linha(1), "height", 72)
        // E a do cursor, aberta pelo mouse perto da borda de baixo, aparece inteira.
        const baixo = tela.listaNovas
        let i = 5
        while (linha(i + 1) && linha(i + 1).y - baixo.contentY + 40 < baixo.height) ++i
        clicar(item("nomeLinha" + i))
        tryCompare(linha(i), "height", 116)
        tryVerify(() => linha(i).y + 116 <= baixo.contentY + baixo.height + 1, 2000, "a linha aberta ficou cortada")
    }
    // Com o dedo não há ponteiro: a linha de antes fecha depois do toque, e não durante ele.
    function test_com_o_dedo() {
        comNovas(20)
        entrar()
        mouseMove(w.contentItem, 5, 5)
        tocar(item("nomeLinha1"))
        chegou("nomeLinha1")
        tryCompare(linha(1), "height", 116)
        const b = item("nomeLinha4"), y = b.mapToItem(null, 0, 0).y, dedo = touchEvent(b)
        dedo.press(0, b, b.width / 2, b.height / 2).commit()
        wait(200)
        fuzzyCompare(b.mapToItem(null, 0, 0).y, y, 1, "O_NOME_FUGIU_DO_DEDO")
        dedo.release(0, b, b.width / 2, b.height / 2).commit()
        chegou("nomeLinha4")
        tryCompare(linha(4), "height", 116)
        tryCompare(linha(1), "height", 72, 5000, "a linha de antes ficou aberta")
        // O botão da linha aberta, com o dedo: a linha continua aberta enquanto a busca está na frente.
        wait(450)
        tocar(item("jaExisteLinha4"))
        tryVerify(() => janelinha() !== null && janelinha().opened, 3000, "a busca não abriu")
        wait(500)
        compare(linha(4).height, 116, "a linha fechou debaixo da busca")
        keyClick(Qt.Key_Escape)
        tryVerify(() => janelinha() === null, 3000)
        tryVerify(() => ["jaExisteLinha4", "nomeLinha4", "caixaLinha4"].includes(quem()), 3000, "o cursor foi parar em " + quem())
    }
    function test_o_tab_e_as_setas() {
        comNovas(6)
        entrar()
        const anda = (tecla, nome, mod) => { keyClick(tecla, mod || Qt.NoModifier); chegou(nome) }
        for (const n of ["nomeLinha0", "jaExisteLinha0", "descartarLinha0", "caixaLinha1", "nomeLinha1", "jaExisteLinha1"]) anda(Qt.Key_Tab, n)
        for (const n of ["nomeLinha1", "caixaLinha1", "nomeLinha0", "caixaLinha0", "marcarTodas"]) anda(Qt.Key_Backtab, n, Qt.ShiftModifier)
        anda(Qt.Key_Tab, "caixaLinha0")
        for (const i of [1, 2, 3]) anda(Qt.Key_Down, "caixaLinha" + i)
        anda(Qt.Key_Up, "caixaLinha2")
        // Na caixa, o Enter vai ao nome dela; no nome, ao próximo; a seta anda de nome em nome.
        anda(Qt.Key_Return, "nomeLinha2")
        anda(Qt.Key_Return, "nomeLinha3")
        anda(Qt.Key_Up, "nomeLinha2")
        anda(Qt.Key_Down, "nomeLinha3")
        compare(tela.contagemNovas().mudados, 0)
        for (const n of ["nomeLinha4", "nomeLinha5", "botaoCadastrar"]) anda(Qt.Key_Return, n)
        compare(pedidos.length, 0, "o Enter que confere os nomes cadastrou")
        anda(Qt.Key_Tab, "botaoDepois")
    }
    // Num nome de duas linhas, a seta anda primeiro dentro dele.
    function test_seta_no_nome_comprido() {
        comNovas(3)
        espera[1].descricao = "PECA ".repeat(30)
        espera = espera.slice()
        entrar()
        linha(1).receberCursor("nome")
        const c = item("nomeLinha1")
        verify(c.lineCount > 1)
        c.cursorPosition = 0
        keyClick(Qt.Key_Down)
        compare(quem(), "nomeLinha1", "saiu do nome no meio dele")
        c.cursorPosition = c.length
        keyClick(Qt.Key_Down)
        chegou("nomeLinha2")
    }
    // Sem nada embaixo do nome, ele fica no meio da linha, ao lado dos outros dados; e não muda de lugar com o que se digita.
    function test_so_o_nome_na_linha() {
        comNovas(3)
        espera[1].noXml = "0004 - OUTRO NOME"
        espera = espera.slice()
        entrar()
        assentou()
        const meio = i => { const c = item("nomeLinha" + i); return c.mapToItem(linha(i), 0, c.height / 2).y - linha(i).base / 2 }
        verify(Math.abs(meio(0)) <= 1, "O_NOME_NAO_ESTA_NO_MEIO " + meio(0))
        verify(meio(1) < -5, "com o nome do XML embaixo, o campo fica no alto")
        linha(0).receberCursor("nome")
        assentou()
        const c = item("nomeLinha0"), lugar = c.mapToItem(linha(0), 0, 0).y
        keyClick(Qt.Key_X)
        assentou()
        compare(c.mapToItem(linha(0), 0, 0).y, lugar, "O_CAMPO_ANDOU_COM_A_LETRA")
        verify(item("noXmlLinha0"), "O_NOME_DO_XML_NAO_APARECEU")
        const fim = c.parent.mapToItem(linha(0), 0, c.parent.height).y
        verify(fim <= linha(0).base, "o nome do XML não cabe na linha")
    }
    // "Voltar atrás" devolve a linha inteira: o aviso e o nome do XML também.
    function test_voltar_atras_devolve_a_linha() {
        comNovas(3)
        espera[0].vale = true
        espera[1].noXml = "0004 - OUTRO NOME"
        espera = espera.slice()
        entrar()
        assentou()
        for (const [i, nome] of [[0, "abreviadoLinha0"], [1, "noXmlLinha1"]]) {
            const alta = linha(i).base
            verify(item(nome), nome)
            tela.descartar("n" + i)
            tryVerify(() => !item(nome), 2000)
            tela.voltarAtras("n" + i)
            tryVerify(() => !!item(nome), 1000, "SUMIU_DA_LINHA " + nome)
            tryCompare(linha(i), "base", alta)
        }
    }
    // A tecla presa não atravessa a lista.
    function test_enter_preso() {
        comNovas(10)
        entrar()
        keyClick(Qt.Key_Return)
        chegou("nomeLinha0")
        const e = {isAutoRepeat: true, accepted: false}
        linha(0).enter(e)
        verify(e.accepted)
        compare(quem(), "nomeLinha0")
    }
    function test_marcar_todas() {
        comNovas(150)
        entrar()
        const todas = () => { clicar(item("marcarTodas")); wait(20) }
        const c = item("marcarTodas")
        verify(c.checked)
        keyClick(Qt.Key_Space)
        verify(!c.checked && c.algumas)
        compare(marcadas(), 149)
        for (const n of [150, 0, 149, 150]) {
            todas()
            compare(marcadas(), n, "AS_DE_ANTES")
        }
        verify(tela.marcada("n0") && c.checked)
        // Só as do filtro: as outras ficam como estão.
        tela.alternar("n5")
        apertar("soOlhar")
        verify(item("marcarTodas").checked)
        todas()
        compare(marcadas(), 134)
        compare(tela.contagemNovas().desmarcadas, 16)
    }
    // O que estava desmarcado antes do "marcar todas" também é trabalho: volta com a pessoa, e cada filtro lembra o dele.
    function test_as_de_antes_voltam_data() { return test_volta_data() }
    function test_as_de_antes_voltam(d) {
        comNovas(60)
        entrar()
        const todas = () => { clicar(item("marcarTodas")); wait(20) }
        tela.alternar("n5")
        tela.alternar("n6")
        todas()
        compare(marcadas(), 60)
        // Noutro filtro, outra conta: a primeira não se perde.
        apertar("soOlhar")
        tela.alternar("n13")
        todas()
        compare(marcadas(), 60)
        apertar("soOlhar")
        if (d.tag === "queda") tryVerify(() => guardado !== "" && Object.keys(JSON.parse(guardado).estado.marcasDeAntes).length === 2, 5000, "o que ela desmarcou não ficou guardado")
        sairEVoltar(d.tag)
        todas()
        compare(marcadas(), 0)
        todas()
        compare(tela.ordemNovas.filter(id => !tela.marcada(id)), ["n5", "n6"], "AS_DE_ANTES_SE_PERDERAM")
        todas()
        apertar("soOlhar")
        todas(); todas()
        compare(tela.ordemNovas.filter(id => !tela.marcada(id)), ["n13"], "AS_DO_OUTRO_FILTRO_SE_PERDERAM")
    }
    // Desmarcou uma por uma até não sobrar nenhuma: a próxima marca todas, e não traz de volta uma escolha antiga.
    function test_nenhuma_feita_a_mao() {
        comNovas(2)
        entrar()
        tela.alternar("n0")
        clicar(item("marcarTodas"))
        compare(marcadas(), 2)
        tela.alternar("n0")
        tela.alternar("n1")
        compare(marcadas(), 0)
        clicar(item("marcarTodas"))
        compare(marcadas(), 2, "TROUXE_UMA_ESCOLHA_ANTIGA")
    }

    // ================================================================== Não é peça nova

    // Com uma janelinha na frente, o Ctrl+Enter não cadastra atrás dela.
    function test_ctrl_enter_com_a_busca_aberta() {
        comNovas(5)
        entrar()
        tela.escolherExistente("n0")
        tryVerify(() => janelinha() && janelinha().opened, 2000)
        keyClick(Qt.Key_Return, Qt.ControlModifier)
        wait(200)
        compare(pedidos.length, 0, "CADASTROU_ATRAS_DA_BUSCA")
        if (janelinha()) janelinha().close()
        tryVerify(() => janelinha() === null, 3000)
        keyClick(Qt.Key_Return, Qt.ControlModifier)
        assentou()
        compare(pedidos.length, 1, "o Ctrl+Enter deixou de cadastrar")
    }
    function test_ja_existe() {
        comNovas(5)
        entrar()
        for (const t of [Qt.Key_Tab, Qt.Key_Tab]) keyClick(t)
        chegou("jaExisteLinha0")
        tryCompare(linha(0), "extra", 44)
        // O Esc fecha a busca e volta ao botão, com a linha ainda aberta.
        keyClick(Qt.Key_Return)
        tryVerify(() => ServicosDaTela.temJanelinhaAberta, 2000)
        tryVerify(() => janelinha().opened, 2000)
        keyClick(Qt.Key_Escape)
        tryVerify(() => janelinha() === null, 3000)
        chegou("jaExisteLinha0")
        compare(linha(0).height, 116)
        keyClick(Qt.Key_Return)
        tryVerify(() => janelinha() && janelinha().opened, 2000)
        janelinha().escolhida("achada")
        tryVerify(() => janelinha() === null, 3000)
        chegou("caixaLinha0")
        compare(texto("decisaoLinha0"), "Ligada à peça 900 · Peça achada")
        compare(texto("nomeDecidida0"), "PECA NOVA n0")
        verify(!item("nomeLinha0"))
        tryCompare(linha(0), "height", 56)
        compare(texto("contagemNovas"), "5 marcadas · 1 ligada a uma peça · 0 nomes mudados por você")
        compare(texto("botaoCadastrar"), "Cadastrar as 4 peças")
        // O Enter e o Tab passam por ela.
        keyClick(Qt.Key_Tab)
        chegou("voltarAtrasLinha0")
        keyClick(Qt.Key_Return)
        chegou("nomeLinha0")
        compare(texto("botaoCadastrar"), "Cadastrar as 5 peças")
        tela.ligar("n1", "achada")
        tela.descartar("n2")
        keyClick(Qt.Key_Return)
        chegou("nomeLinha3")
        compare(texto("decisaoLinha2"), "Descartada. Na nota de compra, marque 'Não lançar' em Compras.")
        tela.cadastrar()
        assentou()
        compare(JSON.stringify(pedidos[0].ligacoes), '{"n1":"achada"}')
        compare(pedidos[0].descartes, ["n2"])
        compare([tela.cadastradas, tela.escolhidas, tela.descartadas], [3, 1, 1])
    }
    function test_a_peca_sumiu_na_hora() {
        comNovas(2)
        entrar()
        tela.ligar("n0", "nao-existe")
        compare(tela.contagemNovas().ligadas, 0, "ligou a uma peça que não existe")
        compare(w.avisosDoAbismo.texto, "Essa peça não existe mais. Escolha outra.")
    }
    function test_descartar() {
        w.estado = {usuario: {id: "u2", nome: "Bia", papel: "caixa", gerente: false}, loja: "Loja", caixa: "Caixa 1", validadeOrcamento: 7}
        comNovas(3)
        entrar()
        for (const n of ["nomeLinha0", "jaExisteLinha0", "descartarLinha0"]) { keyClick(Qt.Key_Tab); chegou(n) }
        verify(!item("avisoDescarte"))
        keyClick(Qt.Key_Return)
        chegou("caixaLinha0")
        verify(tela.descartes.n0)
        compare(texto("avisoDescarte"), "Para descartar 1 item, um gerente precisa confirmar.")
        for (const i of [1, 2]) tela.descartar("n" + i)
        compare(texto("botaoCadastrar"), "Gravar as 3 decisões")
    }
    // Com o mouse: o segundo clique de um duplo clique no nome não aperta o botão que nasceu embaixo.
    function test_duplo_clique_no_nome() {
        comNovas(5)
        entrar()
        clicar(item("nomeLinha1"))
        tryVerify(() => item("descartarLinha1") !== null, 2000)
        item("descartarLinha1").click()
        verify(!tela.descartes.n1, "O_DUPLO_CLIQUE_DESCARTOU")
        wait(450)
        clicar(item("descartarLinha1"))
        verify(tela.descartes.n1)
    }
    // Na janela estreita, a linha não cresce: o "…" abre os dois botões.
    function test_estreita() {
        tamanho(400, 800)
        comNovas(5)
        entrar()
        // Abre no alto, com a frase que explica.
        const l = tela.listaNovas
        fuzzyCompare(l.contentY, l.originY, 0.5, "ABRIU_ROLADA")
        verify(aTela().includes(tela.fraseDasNovas))
        const h = linha(1).height
        linha(1).receberCursor("nome")
        wait(250)
        compare(linha(1).height, h, "cresceu na estreita")
        verify(!item("jaExisteLinha1"))
        keyClick(Qt.Key_Tab)
        chegou("maisLinha1")
        keyClick(Qt.Key_Return)
        verify(daJanelinha().some(i => i.text === "Não é peça nova?"))
        responderCom("Não é peça de revenda: descartar")
        chegou("caixaLinha1")
        verify(tela.descartes.n1)
        clicar(item("maisLinha2"))
        clicar(daJanelinha().find(i => i.objectName === "acaoJaExiste"))
        tryVerify(() => janelinha() && janelinha().escolhida && janelinha().opened, 3000)
        janelinha().escolhida("achada")
        tryVerify(() => janelinha() === null, 3000)
        chegou("caixaLinha2")
        compare(texto("decisaoLinha2"), "Ligada à peça 900 · Peça achada")
    }

    // ================================================================== Os filtros

    function test_filtros() {
        for (let i = 0; i < 9; ++i) nova("n" + i, forns[i < 5 ? 0 : i < 8 ? 1 : 2], {vale: i < 2})
        entrar()
        const pilulas = () => item("filtrosNovas").modelo.map(m => m.nome)
        const quais = ["Todos · 9", "CASA FICTA · 5", "FULANO AUTOPEÇAS · 3", "Distribuidora Paulista de Autopeças · 1"]
        compare(pilulas(), quais)
        compare(texto("soOlhar"), "Só os 2 que merecem um olhar")
        tela.alternar("n6")
        tela.escolherFiltroNovas("f:" + forns[1])
        assentou()
        compare(tela.listaNovas.count, 3)
        compare(pilulas(), quais, "OS_OUTROS_SUMIRAM")
        compare(item("filtrosNovas").atual, "f:" + forns[1])
        verify(!item("soOlhar"), "ninguém deste fornecedor merece um olhar")
        compare(texto("contagemNovas"), "2 marcadas · 0 nomes mudados por você")
        tela.escolherFiltroNovas("")
        assentou()
        compare(tela.listaNovas.count, 9)
        verify(!tela.marcada("n6"))
        apertar("soOlhar")
        compare(tela.listaNovas.count, 2)
        compare(marcadas(), 8)
        apertar("soOlhar")
        compare(tela.listaNovas.count, 9, "o segundo toque não desligou")
    }
    // Não couberam: a lista de escolha tem as mesmas opções.
    function test_filtros_apertados() {
        tamanho(400, 800)
        for (let i = 0; i < 9; ++i) nova("n" + i, forns[i < 5 ? 0 : 1], {vale: i < 2})
        entrar()
        verify(!item("filtrosNovas") && !item("soOlhar"))
        const s = item("seletorFiltrosNovas")
        compare(Array.from(s.modelo), ["Todos · 9", "CASA FICTA · 5", "FULANO AUTOPEÇAS · 4", "Só os 2 que merecem um olhar"])
        s.indice = 3
        s.escolhido()
        wait(50)
        compare(tela.listaNovas.count, 2)
        compare(s.indice, 3)
        s.indice = 2
        s.escolhido()
        assentou()
        compare(tela.listaNovas.count, 4)
        compare(item("seletorFiltrosNovas").indice, 2)
    }

    // ================================================================== A lista enorme

    // As linhas que existem: as em uso ou, com `guardadas`, as que saíram da vista e esperam outra peça (`reuseItems`, T040).
    function linhasCriadas(guardadas) {
        return Array.from(tela.listaNovas.contentItem.children).filter(x => x.ordemDaLinha >= 0 && x.emEspera === guardadas)
    }
    function test_so_as_linhas_a_vista() {
        comNovas(2000)
        entrar()
        const l = tela.listaNovas, folga = l.cacheBuffer
        // A conta é com a lista inteira: quando o "Guardado às" abre o vão, ela encolhe, e as linhas que saem ficam guardadas.
        const inteira = l.height
        const poucas = linhasCriadas(false).length
        tela.quantas = {"|": 2000}
        tela.montarJanela(0)
        compare(tela.mostradas, 2000)
        verify(l.count <= 400, "o modelo tem " + l.count)
        // As que cabem na vista e na folga dela, com a cortada de cada ponta. As guardadas nunca passam de uma vista e a folga.
        const limite = Math.ceil((inteira + 2 * folga) / 72) + 1
        let mais = 0, espera = 0
        for (let y = 0; y < 400 * 72; y += 311) {
            l.contentY = l.originY + Math.min(y, l.contentHeight - l.height)
            wait(0)
            mais = Math.max(mais, linhasCriadas(false).length)
            espera = Math.max(espera, linhasCriadas(true).length)
        }
        console.info("LINHAS: total=2000 no_modelo=" + l.count + " em_uso=" + mais + " guardadas=" + espera + " com_100=" + poucas + " limite=" + limite + " folga=" + folga)
        verify(poucas > 0 && mais <= limite, "linhas demais: " + mais + " de " + limite)
        verify(espera <= limite, "linhas guardadas demais: " + espera + " de " + limite)
        compare(l.cacheBuffer, folga, "a folga cresceu com o total")
    }
    // A janela de 400 anda sem o que a pessoa vê sair do lugar, e o cursor não troca de linha.
    function test_a_janela_anda_sem_pular() {
        comNovas(2000)
        entrar()
        tela.quantas = {"|": 2000}
        tela.montarJanela(0)
        const l = tela.listaNovas
        tela.focarLinha(390, "nome")
        chegou("nomeLinha390")
        tryCompare(linha(390), "height", 116)
        for (const [inicio, posicao] of [[200, 390], [100, 390], [350, 390]]) {
            const antes = linha(posicao).y - l.contentY, cor = String(linha(388).corDoFundo)
            tela.moverJanela(inicio)
            wait(20)
            compare(tela.inicioJanela, inicio)
            compare(l.count, 400)
            fuzzyCompare(linha(posicao).y - l.contentY, antes, 1, "A_LISTA_PULOU")
            compare(String(linha(388).corDoFundo), cor, "a cor alternada trocou")
            compare(quem(), "nomeLinha390")
            for (const i of [inicio, inicio + 199, inicio + 399]) compare(tela.ordemNovas[i], "n" + i)
            compare(linha(posicao).pid, "n390")
        }
        // O cursor ficou para trás, ainda na janela: ela anda e a lista não corre atrás dele.
        tela.focarLinha(700, "nome")
        chegou("nomeLinha700")
        l.positionViewAtIndex(l.count - 1, ListView.End)
        l.forceLayout()
        const alvo = tela.inicioJanela + l.count - 1, y = linha(alvo).y - l.contentY
        tela.moverJanela(tela.inicioJanela + 100)
        for (const t of [0, 60, 400]) {
            wait(t)
            verify(linha(alvo), "A_LISTA_CORREU_ATRAS")
            fuzzyCompare(linha(alvo).y - l.contentY, y, 1, "A_LISTA_CORREU_ATRAS")
        }
        // Rolando com a roda até o fim: a janela acompanha, e a primeira tecla volta à linha do cursor.
        for (let k = 0; k < 6; ++k) {
            l.contentY = l.originY + l.contentHeight - l.height
            wait(60)
        }
        verify(tela.inicioJanela >= 1200, "parou em " + tela.inicioJanela)
        verify(l.activeFocus && !l.currentItem)
        keyClick(Qt.Key_X)
        chegou("nomeLinha700")
        compare(item("nomeLinha700").text, "PECA NOVA n700x")
        // O Enter atravessa o fim da janela.
        tela.focarLinha(1999, "nome")
        chegou("nomeLinha1999")
        tela.focarLinha(0, "caixa")
        chegou("caixaLinha0")
        compare(tela.inicioJanela, 0)
    }
    // Com um total ímpar, a janela que chega ao fim também começa numa linha par: a cor de cada linha não muda.
    function test_a_cor_com_total_impar() {
        comNovas(501)
        entrar()
        tela.quantas = {"|": 501}
        tela.montarJanela(0)
        const l = tela.listaNovas
        l.positionViewAtIndex(300, ListView.Beginning)
        const cor = String(linha(300).corDoFundo), outra = String(linha(301).corDoFundo)
        verify(cor !== outra)
        tela.moverJanela(200)
        verify(tela.inicioJanela > 0 && l.noFim)
        compare([String(linha(300).corDoFundo), String(linha(301).corDoFundo)], [cor, outra], "A_COR_TROCOU")
        compare(tela.inicioJanela + l.count, 501)
    }
    // A linha do cursor saiu da lista: a primeira tecla vale nela, como se ela nunca tivesse saído.
    function test_a_tecla_fora_da_lista_data() {
        const n = "PECA NOVA n2z"
        return [{tag: "letra", tecla: "x", nome: n + "x"}, {tag: "maiúscula com acento", tecla: "Ç", nome: n + "Ç"}, {tag: "espaço", tecla: Qt.Key_Space, nome: n + " "},
                {tag: "apagar", tecla: Qt.Key_Backspace, nome: "PECA NOVA n2"},
                {tag: "delete", tecla: Qt.Key_Delete, nome: n}, {tag: "Ctrl+V", tecla: Qt.Key_V, com: Qt.ControlModifier, nome: n + "z"},
                {tag: "Ctrl+letra", tecla: Qt.Key_B, com: Qt.ControlModifier, nome: n},
                {tag: "Tab", tecla: Qt.Key_Tab, nome: n, em: "jaExisteLinha2"}, {tag: "Shift+Tab", tecla: Qt.Key_Backtab, com: Qt.ShiftModifier, nome: n, em: "caixaLinha2"},
                {tag: "Enter", tecla: Qt.Key_Return, nome: n, em: "nomeLinha3"}, {tag: "seta", tecla: Qt.Key_Down, nome: n, em: "nomeLinha3"},
                {tag: "espaço na caixa", tecla: Qt.Key_Space, nome: n, em: "caixaLinha2", desmarcada: true}, {tag: "seta na caixa", tecla: Qt.Key_Up, nome: n, de: "caixa", em: "caixaLinha1"}]
    }
    function test_a_tecla_fora_da_lista(d) {
        foraDaLista(d.de || (d.desmarcada ? "caixa" : "nome"))
        keyClick(d.tecla, d.com || Qt.NoModifier)
        chegou(d.em || "nomeLinha2")
        compare(JSON.stringify(tela.nomeDe("n2")), JSON.stringify(d.nome), "A_TECLA_SE_PERDEU")
        compare(marcadas(), d.desmarcada ? 899 : 900, "a caixa não obedeceu")
        // E a seguinte também vale uma vez só.
        if (!d.em) {
            keyClick(Qt.Key_Y)
            compare(tela.nomeDe("n2"), d.nome + "y")
        }
    }
    // O Esc é da página, e a tecla que só acompanha outra não mexe em nada.
    function test_o_esc_com_a_linha_fora_da_lista() {
        const l = foraDaLista("nome"), y = l.contentY
        for (const t of [Qt.Key_Shift, Qt.Key_Control, Qt.Key_Alt]) keyClick(t)
        wait(50)
        verify(!l.currentItem)
        compare(l.contentY, y, "a lista correu sem ninguém pedir")
        // O Esc volta de página direto, sem antes levar o cursor de volta à linha.
        const passou = []
        const anotar = () => { passou.push(quem()) }
        w.activeFocusItemChanged.connect(anotar)
        keyClick(Qt.Key_Escape)
        tryCompare(tela, "pagina", "triagem", 3000, "O_ESC_NAO_VOLTOU")
        w.activeFocusItemChanged.disconnect(anotar)
        verify(!passou.some(q => /Linha\\d/.test(q)), "O_ESC_TROUXE_A_LINHA " + passou)
        apertar("botaoRevisarNovas")
        chegou("nomeLinha2")
        compare(tela.nomeDe("n2"), "PECA NOVA n2z")
    }
    // Na caixa, o End vai à última de todas, e não à última da janela; o Home volta à primeira.
    function test_as_pontas() {
        comNovas(900)
        entrar()
        tela.quantas = {"|": 900}
        tela.montarJanela(0)
        keyClick(Qt.Key_End)
        chegou("caixaLinha899")
        keyClick(Qt.Key_Home)
        chegou("caixaLinha0")
    }
    // A lista pede para andar, e a página fecha antes (o erro "Cannot read property 'contentY' of null" reprova o teste todo).
    function test_a_pagina_fecha_com_a_lista_andando() {
        comNovas(900)
        entrar()
        tela.quantas = {"|": 900}
        tela.montarJanela(0)
        const l = tela.listaNovas
        l.contentY = l.originY + l.contentHeight - l.height
        tela.irPara("triagem")
        tela.deslizar(true)
        tela.deslizar(false)
        wait(100)
        compare(tela.pagina, "triagem")
        verify(tela.listaNovas === null)
    }
    // Digitar com 2.000 marcadas: a conta de cada letra cabe num quadro folgado.
    function test_cada_letra_com_2000() {
        comNovas(2000)
        entrar()
        linha(0).receberCursor("nome")
        chegou("nomeLinha0")
        const t = []
        for (let i = 0; i < 21; ++i) {
            const a = Date.now()
            keyClick(Qt.Key_X)
            t.push(Date.now() - a)
        }
        t.sort((a, b) => a - b)
        console.info("LETRA: mediana=" + t[10] + " ms pior=" + t[20] + " ms")
        compare(item("nomeLinha0").text, "PECA NOVA n0" + "x".repeat(21))
    }

    // ================================================================== Os tamanhos

    // Os números da P235, com nomes de verdade.
    function lojaDaP235() {
        lojaDaP234()
        const pecas = [["", "V.SOL.CAM.VW.FORD 2000> 24V.", "84818092", "0104800", "PC", "192.90"],
                       ["N 000935 016002", "PORCA CASTELO ALTA M16X1 5X19MM", "73181600", "0109900", "PC", "14.80"],
                       ["176815X", "JOGO PRISIONEIRO CUBO TRAS M12X1 75X60MM", "73181500", "0109900", "JG", "86.40"],
                       ["000 430 20 70", "SILENCIOSO VALVULA APU", "87083090", "0107500", "PC", "61.20"],
                       ["000 477 13 02", "FILTRO SEPARADOR DE AGUA", "84212300", "0103700", "PC", "118.00"],
                       ["", "RET.CUBO DIANT.110X140X12", "40169300", "0100700", "PC", "37.50"],
                       ["5-280X", "CRUZETA CARDAN 49,2X154,9MM", "87085099", "0107700", "PC", "0"]]
        let k = 0
        espera = espera.map(x => {
            if (x.destino !== "nova" || k >= 42) return x
            const i = k++, [codigo, nome, ncm, cest, un, custo] = pecas[i % 7], n = nome + (i < 7 ? "" : " " + i)
            return Object.assign({}, x, {descricao: n, noXml: codigo === "" ? n : codigo + " - " + n, original: codigo, ncm: ncm, cest: cest, un: un, custo: custo,
                                         vale: codigo === ""})
        })
    }
    function test_tamanho(d) {
        Tema.tema = d.modo
        tamanho(d.x, d.y)
        lojaDaP235()
        entrar()
        tela.mudarNome(tela.ordemNovas[2], "JOGO DE PRISIONEIROS DO CUBO TRASEIRO")
        tela.ligar(tela.ordemNovas[4], "achada")
        tela.desmarcadas[tela.ordemNovas[6]] = true
        tela.mudou()
        linha(0).receberCursor("nome")
        wait(300)
        const l = tela.listaNovas, q = l.parent, barra = item("barraNovasCartao")
        // Com o "Guardado às" no vão, o nome em que a pessoa escreve continua inteiro à vista. O resto se mede sem aviso nenhum.
        tryVerify(() => w.avisosDoAbismo.total === 1, 3000, "não disse que guardou")
        wait(400)
        oVaoParou()
        verify(w.telaPartida.aberto)
        const escrito = item("nomeLinha0"), noAlto = escrito.mapToItem(l, 0, 0).y
        verify(noAlto >= 0 && noAlto + escrito.height <= l.height, "com o vão aberto, o nome saiu da vista: " + noAlto + " + " + escrito.height + " de " + l.height)
        w.avisosDoAbismo.esvaziar()
        tryVerify(() => !w.telaPartida.aberto && !w.telaPartida.movendo, 3000)
        verify(l.height >= (d.y === 480 ? 100 : 300), "a lista ficou sem lugar: " + l.height)
        // O 400 × 800 devolve à lista o que a barra tinha tomado (de 358 para 309).
        if (d.x === 400) verify(l.height >= 358, "A_BARRA_TOMOU_A_LISTA " + l.height)
        verify(item("botaoMostrarMais") === null || aVista(item("botaoMostrarMais")))
        conferirTextos(barra)
        for (const nome of ["filtrosNovas", "soOlhar", "seletorFiltrosNovas"]) if (item(nome)) conferirTextos(item(nome))
        // Cada linha inteira, uma embaixo da outra.
        const linhas = todos(l.contentItem, i => i.ordemDaLinha >= 0 && l.itemAtIndex(i.ordemDaLinha) === i && i.y < l.contentY + l.height && i.y + i.height > l.contentY)
                       .sort((a, b) => a.y - b.y)
        verify(linhas.length >= (d.y === 480 ? 1 : 2))
        linhas.forEach((r, i) => {
            conferirTextos(r)
            if (i > 0) fuzzyCompare(r.y, linhas[i - 1].y + linhas[i - 1].height, 1)
            for (const c of todos(r, x => x.tipo !== undefined || x.cursorRectangle !== undefined).filter(aVista)) {
                const p = c.mapToItem(r, 0, 0)
                verify(p.x >= 0 && p.x + c.width <= r.width && p.y >= -1 && p.y + c.height <= r.height + 1, "FORA_DA_LINHA " + c.text + " " + p + " " + c.height + " de " + r.height)
                if (c.tipo !== undefined) verify(c.width >= c.implicitWidth - 1, "BOTAO_CORTADO " + c.text)
                else verify(c.contentHeight + c.topPadding + c.bottomPadding <= c.height + 1, "NOME_CORTADO " + c.text)
            }
        })
        if (Tema.estreito) verify(!item("filtrosNovas"))
        else {
            // O que veio no XML só passa de uma linha quando não cabe ao lado do nome.
            compare(linha(3).height, 72, "linha alta demais")
            verify(linha(0).campoNome.width >= 340, "o nome ficou com " + linha(0).campoNome.width)
            // Os títulos em cima das colunas.
            const custo = todos(q, i => i.text === "Custo" && aVista(i))[0], valor = item("custoLinha1")
            fuzzyCompare(custo.mapToItem(tela, custo.width, 0).x, valor.mapToItem(tela, valor.width, 0).x, 1)
        }
        // A barra, a lista e a margem: a mesma linha da seta.
        const x = i => i.mapToItem(tela, 0, 0).x
        fuzzyCompare(x(q), x(barra), 1)
        fuzzyCompare(x(q), Tema.medida.margem, 1)
        fuzzyCompare(barra.mapToItem(tela, 0, 0).y - q.mapToItem(tela, 0, q.height).y, Tema.baixo ? 0 : 8, 1)
        if (FOTOS !== "") grabImage(w.contentItem).save(FOTOS + "/" + d.tag + ".png")
        // Rolada até o fim, a última linha termina a uma margem da barra (T-31 do telas_rodape_listas).
        tela.focarLinha(tela.mostradas, "caixa")
        chegou("botaoMostrarMais")
        waitForRendering(l)
        const mais = item("botaoMostrarMais"), noMais = mais.mapToItem(l, 0, 0).y
        verify(noMais >= 0 && noMais + mais.height <= l.height, "MOSTRAR_MAIS_CORTADO " + noMais + " de " + l.height)
        for (let k = 0; k < 3; ++k) { l.positionViewAtEnd(); l.forceLayout() }
        const folga = () => item("barraNovas").mapToItem(tela, 0, 0).y - item("fimDeListaNovas").mapToItem(tela, 0, 0).y
        tryVerify(() => l.atYEnd && Math.abs(folga() - Tema.margem) <= 1, 3000, "FOLGA_DO_FIM " + folga() + " para " + Tema.margem + ", " + [l.contentY, l.originY, l.contentHeight, l.height, l.y, q.y, q.height, l.atYEnd])
        if (FOTOS !== "") {
            wait(400)
            grabImage(w.contentItem).save(FOTOS + "/" + d.tag + "-fim.png")
        }
    }
}
"""


# No Linux, o Delete chega com um caractere que não se vê (U+007F): ele não pode ir parar no nome da peça.
TECLADO = CENA[:CENA.index("    // ================================================================== Cadastrar")].replace(
    'name: "PecasNovas024"', 'name: "PecasNovasTeclado024"') + """
    function bater(tecla, texto) {
        verify(N.tecla(w.activeFocusItem, tecla, true, false, texto))
        verify(N.tecla(w.activeFocusItem, tecla, false, false, texto))
        wait(50)
    }
    function test_o_delete_com_a_linha_fora_da_lista() {
        foraDaLista("nome")
        bater(Qt.Key_Delete, "\\u007f")
        chegou("nomeLinha2")
        compare(JSON.stringify(tela.nomeDe("n2")), JSON.stringify("PECA NOVA n2z"), "CARACTERE_INVISIVEL_NO_NOME")
        bater(Qt.Key_Delete, "\\u007f")
        bater(Qt.Key_X, "x")
        compare(JSON.stringify(tela.nomeDe("n2")), JSON.stringify("PECA NOVA n2zx"))
    }
    function test_outras_teclas_com_texto_data() {
        return [{tag: "Esc", tecla: Qt.Key_Escape, texto: "\\u001b"}, {tag: "Tab", tecla: Qt.Key_Tab, texto: "\\t"}, {tag: "Enter", tecla: Qt.Key_Return, texto: "\\r"},
                {tag: "de função", tecla: Qt.Key_F5, texto: ""}, {tag: "controle", tecla: Qt.Key_unknown, texto: "\\u0085"}]
    }
    function test_outras_teclas_com_texto(d) {
        foraDaLista("nome")
        bater(d.tecla, d.texto)
        compare(JSON.stringify(tela.nomeDe("n2")), JSON.stringify("PECA NOVA n2z"), "CARACTERE_INVISIVEL_NO_NOME")
    }
}
"""


def com_o_teclado(raiz, casos):
    qmake = os.environ.get("QMAKE") or str(Path(os.environ.get("RUSTINHO_QMLTESTRUNNER", "/usr/lib/qt6/bin/qmltestrunner")).with_name("qmake"))
    qt = dict(l.split(":", 1) for l in subprocess.check_output([qmake, "-query"], text=True).splitlines() if ":" in l)
    antes = os.environ.get("RUSTINHO_QMLTESTRUNNER")
    with tempfile.TemporaryDirectory(prefix="rustinho-024-pecas-teclado-") as pasta:
        qml_inicio019.compilar(Path(pasta), (AQUI / "inicio.cpp").read_text(encoding="utf-8"), qt)
        os.environ["RUSTINHO_QMLTESTRUNNER"] = str(Path(pasta) / "build/inicio")
        try:
            return bancada.rodar(raiz, TECLADO, api=assistente.API, casos=casos)
        finally:
            os.environ.pop("RUSTINHO_QMLTESTRUNNER")
            if antes is not None:
                os.environ["RUSTINHO_QMLTESTRUNNER"] = antes


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(AQUI.parents[1])
    fotos, casos = os.environ.get("RUSTINHO_FOTOS", ""), sys.argv[2:]
    teclado = [c for c in casos if c.startswith("PecasNovasTeclado024")]
    tela = [c for c in casos if c not in teclado]
    r = 0
    if tela or not casos:
        r = bancada.rodar(raiz, CENA.replace("FOTOS", '"' + fotos + '"'), api=assistente.API, casos=tela, tempo=900)
    if teclado or not casos:
        r = max(r, com_o_teclado(raiz, teclado))
    return r


if __name__ == "__main__":
    sys.exit(main())
