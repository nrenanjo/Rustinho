#!/usr/bin/env python3
"""024 T156. O assistente de XML: a casca, a Visão geral e o pé (02f §8.1, §8.2 e §10), com o Main de verdade.

- os três montes: o zerado continua ("0", "Nada aqui por enquanto."), um só principal, os botões na base, a barra com 6 no mínimo;
- o tempo das escolhas conta decisões (as iguais se resolvem juntas) e arredonda para cima; os 20 s ficam num lugar só;
- as contas são sobre tudo o que espera, também com 2.000 itens, e uma só função diz o que é "igual";
- as listas por fornecedor e por motivo: clique, duplo clique, setas, Enter, e o cursor depois de uma janelinha e do olho;
- os cadastros mudaram: a frase com o botão fica na tela, com o aviso dispensado, e nomes e marcas continuam;
- a opção marcada, a peça da busca e o "Fazer o mesmo" voltam depois de trocar de página, da seta, do Esc, do F11 e da queda;
- nada cortado nem sobreposto nos cinco tamanhos e nos quatro modos.

Com RUSTINHO_FOTOS=<pasta>, os casos do tamanho gravam a Visão geral de cada um.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_assistente.py [raiz] [caso...]
"""
import os
import re
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402

API = bancada.API.replace("function cancelarAperto(n) {}", """function cancelarAperto(n) {}
    function chamarAperto(quem, cmd, dados, depois) { depois(responder(cmd, dados)); return 1 }
    function comResumo(cmd, dados) { return dados }
    function chamarDemorado(cmd, dados, texto, depois) { depois(responder(cmd, dados)) }
    function gravarDemorado(cmd, dados, texto, depois, chave) { depois(responder(cmd, dados)) }
    property bool consultasSuspensas: false
    function gerentesParaEscolher() { return [] }""")


def extras(raiz):
    """O ServicosDaTela de verdade, que também anota cada aviso pedido, com o tipo e as opções."""
    texto = (Path(raiz) / "app/base/ServicosDaTela.qml").read_text(encoding="utf-8")
    linha = "return a.avisar.apply(a, arguments)"
    assert texto.count(linha) == 1 and texto.count("    function avisar(") == 1
    texto = texto.replace(linha, "avisados.push(Array.from(arguments)); " + linha)
    return {"ServicosDaTela": texto.replace("    function avisar(", "    property var avisados: []\n    function avisar(")}

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "Assistente024"
    when: windowShown
    width: 100; height: 100
    property var w: null
    // O núcleo de mentira: o que espera, os lotes, as fichas e o trabalho guardado (como texto: o que não vira texto se perde).
    property var espera: []
    property var lotes: []
    property var fichas: ({})
    property string guardado: ""
    property bool pode: true
    // Um comando que falha nesta volta, e com quê.
    property var recusa: ({})
    // Depois que o lote entra: a triagem seguinte falha.
    property bool quebraDepoisDoLote: false
    // O que cada "Cadastrar" mandou.
    property var pedidos: []

    function ok(d) { return {ok: true, dados: d} }
    readonly property var nomeDoForn: ({"11222333000181": "CASA FICTA", "22333444000181": "FULANO AUTOPEÇAS",
                                        "33444555000181": "Distribuidora Paulista de Autopeças", "44555666000181": "Freios Serra Azul Ltda"})
    readonly property var forns: Object.keys(nomeDoForn)

    // ---- O que espera ----
    function peca(id, extra) {
        const p = Object.assign({id: id, codigo: id.toUpperCase(), nome: "Peça " + id, ativo: true, juntadaCom: "", apagada: false, codigoBarras: "", ncm: "", unidade: "UN", precoAberto: false}, extra || {})
        fichas[id] = p
        return id
    }
    function escolha(id, motivo, forn, candidatos, extra) {
        for (const c of candidatos)
            if (!fichas[c]) peca(c)
        espera.push(Object.assign({id: id, destino: "escolha", motivo: motivo, forn: forn, candidatos: candidatos, nota: "N1", descricao: "ITEM " + id}, extra || {}))
    }
    function nova(id, forn, extra) {
        espera.push(Object.assign({id: id, destino: "nova", motivo: "", forn: forn, candidatos: [], nota: "N1", descricao: "PECA NOVA " + id, vale: false}, extra || {}))
    }
    function gerente(id, forn) { espera.push({id: id, destino: "gerente", motivo: "", forn: forn, candidatos: ["a", "b"], nota: "N1", descricao: "DISPUTA " + id}) }
    // As que o Rustinho associa sozinho ao abrir, num lote.
    function certeza(id, forn, caminho) { espera.push({id: id, destino: "certeza", motivo: "", forn: forn, candidatos: ["a"], nota: "N1", descricao: "CERTA " + id, caminho: caminho}) }
    // Os números da P234: 58 feitas, 241 novas (17 merecem um olhar) e 38 no terceiro monte (2 do gerente), em 12 decisões.
    function lojaDaP234() {
        const novas = [150, 50, 30, 11]
        for (let f = 0; f < 4; ++f)
            for (let i = 0; i < novas[f]; ++i) nova("n" + f + "-" + i, forns[f], {vale: i < [8, 4, 3, 2][f]})
        const grupos = [["possivel_duplicata_descricao", 14, 3], ["fornecedor_ambiguo", 7, 2], ["conflito_gtin_fornecedor", 6, 2],
                        ["peca_desativada", 5, 2], ["codigo_fraco_sem_gtin", 4, 3]]
        for (const [motivo, quantos, decisoes] of grupos)
            for (let i = 0; i < quantos; ++i) {
                const g = i % decisoes
                const c = motivo === "codigo_fraco_sem_gtin" ? [] : motivo === "fornecedor_ambiguo" || motivo === "conflito_gtin_fornecedor" ? ["a" + g, "b" + g]
                        : motivo === "peca_desativada" ? ["d" + g] : ["p" + g]
                if (motivo === "peca_desativada") peca(c[0], {ativo: false})
                escolha("e-" + motivo + i, motivo, forns[motivo === "codigo_fraco_sem_gtin" ? g : 0], c)
            }
        gerente("g1", forns[0])
        gerente("g2", forns[1])
        const certas = [29, 9, 13, 7]
        for (let f = 0, k = 0; f < 4; ++f)
            for (let i = 0; i < certas[f]; ++i, ++k) certeza("c" + k, forns[f], k < 49 ? "gtin" : "codigo_fornecedor")
    }
    function doFiltro(f) {
        return espera.filter(x => (!f || !f.fornecedorDocumento || x.forn === f.fornecedorDocumento) && (!f || !f.chaveNfe || x.nota === f.chaveNfe))
    }
    function triagem(f) {
        const l = doFiltro(f), conta = () => ({certezas: 0, novas: 0, escolhas: 0, gerente: 0})
        const contagem = conta(), porMotivo = {}, porFornecedor = {}
        for (const x of l) {
            const k = {certeza: "certezas", nova: "novas", escolha: "escolhas", gerente: "gerente"}[x.destino]
            contagem[k]++
            if (!porFornecedor[x.forn]) porFornecedor[x.forn] = conta()
            porFornecedor[x.forn][k]++
            if (x.destino === "escolha") porMotivo[x.motivo] = (porMotivo[x.motivo] || 0) + 1
        }
        return ok({itens: l.map(x => ({pendenciaId: x.id, fornecedorDocumento: x.forn, destino: x.destino, motivo: x.motivo, candidatos: x.candidatos, impressao: x.id})),
                   contagem: contagem, porMotivo: porMotivo, porFornecedor: porFornecedor, impressao: "i", chaveCertezas: "k"})
    }
    function responder() {
        Api.respostas = {
            menu: ok({todos: []}), avisos_do_dia: ok([]), permissao: () => ok({pode: teste.pode}), sync_ler: ok({pares: []}),
            xml_triagem: f => quebraDepoisDoLote && lotes.some(l => l.id !== "L1") ? {ok: false, erro: "Não deu certo agora"} : recusa.triagem || triagem(f),
            xml_pendencias_listar: () => ok(espera.map(x => ({id: x.id, descricao: x.descricao, fornecedorDocumento: x.forn, fornecedorNome: nomeDoForn[x.forn],
                codigoFornecedor: "C" + x.id, ncm: x.ncm || "", cest: x.cest || "", unidade: x.un || "", chaveNfe: x.nota, numeroNfe: "1" + x.nota.slice(1), gtins: [], quantidade: "1", valorUnitario: x.custo || "10.00"}))),
            xml_pendencias_pagina: p => {
                const l = doFiltro(p).filter(x => x.destino === "nova"), i = p.depoisDe ? l.findIndex(x => x.id === p.depoisDe) + 1 : 0
                const pagina = l.slice(i, i + p.quantidade)
                return ok({itens: pagina.map(x => ({pendenciaId: x.id, nomeProposto: x.descricao, noXml: x.noXml || x.descricao, valeConferir: x.vale, fornecedorDocumento: x.forn, codigoOriginal: x.original === undefined ? "C" + x.id : x.original})),
                           depoisDe: i + p.quantidade < l.length ? pagina[pagina.length - 1].id : null})
            },
            xml_lote_listar: () => ok(lotes.map(l => Object.assign({}, l, {itens: undefined}))),
            xml_lote_itens: p => {
                const itens = (lotes.find(l => l.id === p.lote) || {itens: []}).itens
                return ok(p.preverDesfazer ? {itens:itens, desativarCriadas:false} : itens)
            },
            xml_lote_aplicar: p => {
                if (recusa.lote) return recusa.lote
                if (p.tipo === "certezas") {
                    const feitas = doFiltro(p.filtro).filter(x => x.destino === "certeza")
                    espera = espera.filter(x => !feitas.includes(x))
                    lotes = [{id: "L1", tipo: "certezas", estado: "feito", quantos: feitas.length, itens: feitas.map(x => ({pendenciaId: x.id, caminho: x.caminho, acao: "ligar",
                                descricao: x.descricao})), quando: "2026-12-24T10:00:00", quem: "Ana"}].concat(lotes)
                    return ok({loteId: "L1", ligadas: feitas.length, irmas: 0, criadas: 0, descartadas: 0, precoAberto: 0, pecasCriadas: [], destravadas: 0, destravadasProntas: 0})
                }
                const novas = p.tipo === "novas" ? doFiltro(p.filtro).filter(x => x.destino === "nova" && !p.desmarcadas.includes(x.id)
                                                                              && !(p.ligacoes || {})[x.id] && !(p.descartes || []).includes(x.id)).map(x => x.id) : []
                const ids = novas.concat(Object.keys(p.ligacoes || {}), p.novas || [], p.descartes || [])
                espera = espera.filter(x => !ids.includes(x.id))
                pedidos.push(p)
                lotes = [{id: "L" + (lotes.length + 2), tipo: p.tipo, estado: "feito", quantos: ids.length, itens: [], quando: "2026-12-24T11:00:00", quem: "Ana"}].concat(lotes)
                return ok({loteId: lotes[0].id, ligadas: Object.keys(p.ligacoes || {}).length, irmas: 0, criadas: novas.length + (p.novas || []).length,
                           descartadas: (p.descartes || []).length, precoAberto: 0, pecasCriadas: [], destravadas: 0, destravadasProntas: 0})
            },
            produto_abrir: p => fichas[p.id] ? ok(fichas[p.id]) : {ok: false, erro: "Prova"},
            produtos_buscar: ok({itens: [{id: "achada", codigo: "900", nome: "Peça achada", marca: "", preco: "10,00", precoPadrao: "10,00", estoque: "3", unidade: "UN", ativo: true, aplicacoes: "", local: ""}], total: 1}),
            lembranca_ler: () => ok({de:"u1", estado:null}),
            lembranca_guardar: p => ok({apagado:p.estado === null, guardado:p.estado !== null}),
            trabalho_abrir: () => guardado === "" ? {ok: true, dados: null} : ok(JSON.parse(guardado)),
            trabalho_guardar: p => {
                if (recusa.guardar) return recusa.guardar
                guardado = JSON.stringify({resumo: {id: "r1", atualizadoTexto: "24/12/2026 14:32"}, estado: p.estado})
                return ok({id: "r1", guardadoHora: "14:32"})
            },
            trabalho_concluir: () => { guardado = ""; return ok(true) }
        }
        Api.chamados = []
    }

    function initTestCase() {
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        zerar()
        w = c.createObject(null)
        w.showNormal()
        Api.esperaTerminou()
        w.requestActivate()
        tryVerify(() => w.active, 3000)
    }
    function cleanupTestCase() {
        w.visible = false
        w.destroy()
        wait(30)
    }
    function zerar() {
        espera = []; lotes = []; fichas = ({}); guardado = ""; pode = true; recusa = ({}); quebraDepoisDoLote = false; pedidos = []
        peca("achada", {codigo: "900", nome: "Peça achada"})
        responder()
    }
    function init() {
        zerar()
        w.estado = {usuario: {id: "u1", nome: "Ana", papel: "gerente", gerente: true}, loja: "Loja", caixa: "Caixa 1", validadeOrcamento: 7}
        Tema.tema = "dely"
        Tema.oculto = false
        tamanho(1366, 768)
    }
    function cleanup() {
        for (let i = 0; i < 5 && Array.from(ServicosDaTela.janelinhasAbertas || []).length; ++i) {
            for (const j of Array.from(ServicosDaTela.janelinhasAbertas).reverse()) j.close()
            wait(20)
        }
        w.trocarPara("TelaPecas", {})
        wait(20)
        // O aviso de um caso não fica para o seguinte: o vão aberto tira altura da página.
        if (w.estado.modoSeguro) w.estado = Object.assign({}, w.estado, {modoSeguro: false})
        w.avisosDoAbismo.esvaziar()
        tryVerify(() => !w.telaPartida || !w.telaPartida.aberto && !w.telaPartida.movendo, 3000, "o vão não fechou")
    }
    function tamanho(l, a) { w.width = l; w.height = a; tryVerify(() => Tema.largura === l && Tema.altura === a, 2000) }

    // ---- Achar as coisas ----
    function todos(item, passa, lista) {
        lista = lista || []
        if (!item) return lista
        if (passa(item)) lista.push(item)
        for (const f of item.children) todos(f, passa, lista)
        return lista
    }
    function aVista(item) {
        for (let i = item; i; i = i.parent)
            if (!i.visible || i.opacity === 0) return false
        return true
    }
    function pilha() { return todos(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined)[0] }
    property var tela: null
    function abrir(props) {
        w.trocarPara("TelaInicio", {})
        tryVerify(() => pilha().currentItem !== null && !pilha().busy, 2000)
        w.abrir("TelaPendenciasXml", props || {})
        tryVerify(() => pilha().currentItem && pilha().currentItem.objectName === "telaPendenciasXml" && !pilha().busy, 3000)
        tela = pilha().currentItem
        assentou()
        return tela
    }
    function assentou() { tryVerify(() => tela.estado !== "carregando" && tela.estado !== "gravando", 5000); wait(60) }
    // O que está à vista com aquele nome (as páginas de antes e de depois da troca podem ter o mesmo).
    function item(nome) { return todos(tela, i => i.objectName === nome && aVista(i))[0] || null }
    function texto(nome) { const i = item(nome); return i ? i.text : "(não está na tela)" }
    function aTela() { return todos(tela, i => typeof i.text === "string" && i.text !== "" && aVista(i)).map(i => i.text) }
    function apertar(nome) {
        assentar(tela, 0)
        const b = typeof nome === "string" ? item(nome) : nome
        verify(b, "não está na tela: " + nome)
        const r = item("rolagemTriagem")
        if (r && todos(r, i => i === b).length) {
            r.contentY = Math.max(0, Math.min(r.contentHeight - r.height, b.mapToItem(r.contentItem, 0, 0).y - 40))
            wait(20)
        }
        prontoParaClique(b)
        mouseClick(b)
    }
    // Aqui o clique vai direto à tela de dentro: quem prova o caminho dele pelo vão é o qml_023_abismo.
    function oVaoParou() { tryVerify(() => !w.telaPartida || !w.telaPartida.descartando, 3000, "o vão não parou") }
    function prontoParaClique(b) {
        oVaoParou()
        parar(b)
        tryVerify(() => !ServicosDaTela.descartandoCliqueNaLista && !ServicosDaTela.conferindoLinhaDoToque && !ServicosDaTela.descartandoCliqueNoMovimento, 3000)
    }
    // Um aviso que chega ou sai empurra a tela inteira, devagar: o clique espera o botão parar.
    function parar(b) {
        let antes = -1
        tryVerify(() => { const y = b.mapToItem(null, 0, 0).y, igual = y === antes; antes = y; if (!igual) wait(50); return igual }, 3000)
    }
    function quantos(cmd) { return Api.chamados.filter(c => c.cmd === cmd).length }
    // O texto do rótulo sem depender de maiúsculas: o que muda aqui é o que ele diz.
    function monte(nome) {
        return {cartao: item(nome), numero: texto("num" + nome), frase: texto("nome" + nome), nota: texto("nota" + nome), apoio: texto("apoio" + nome),
                chamada: texto("tag" + nome), botoes: todos(item(nome), i => i.tipo !== undefined && i.altura !== undefined && aVista(i))}
    }

    // ================================================================== Os três montes

    function test_zerado_continua() {
        nova("n1", forns[0])
        abrir()
        for (const k of ["cartaoCertezas", "cartaoEscolhas"]) {
            const m = monte(k)
            verify(m.cartao, "O_ZERADO_SUMIU: " + k)
            compare(m.numero, "0")
            compare(m.nota, "Nada aqui por enquanto.")
            compare(m.botoes.length, 0, "botão num monte vazio")
            compare(m.apoio, "(não está na tela)")
            verify(!m.cartao.emDestaque)
        }
        compare(monte("cartaoCertezas").chamada, "Feito pelo Rustinho")
        compare(monte("cartaoEscolhas").chamada, "Escolhas")
        // Os três têm a mesma altura e o mesmo alto.
        const l = ["cartaoCertezas", "cartaoNovas", "cartaoEscolhas"].map(item)
        for (const c of l) {
            compare(c.height, l[0].height)
            compare(c.y, l[0].y)
            compare(c.radius, 24)
        }
        fuzzyCompare(l[1].x - l[0].x - l[0].width, 18, 0.5)
    }
    // Acabou antes de o rascunho nascer: nada a guardar, e o "Guardado às" não passa por cima do Fim.
    function test_acabou_nao_guarda_rascunho_data() { return [{tag: "falta uma", acabou: false}, {tag: "acabou", acabou: true}] }
    function test_acabou_nao_guarda_rascunho(d) {
        nova("n1", forns[0])
        abrir()
        tela.associadas = 1
        if (d.acabou) espera = []
        tela.carregar(d.acabou ? "fim" : "triagem")
        assentou()
        tela.mudou()
        wait(2600)
        compare(quantos("trabalho_guardar"), d.acabou ? 0 : 1, "GUARDOU_O_QUE_ACABOU")
    }
    function test_so_escolhas_vira_o_proximo_passo() {
        escolha("e1", "codigo_original", forns[0], ["a"])
        abrir()
        const m = monte("cartaoEscolhas")
        verify(m.cartao.emDestaque)
        compare(m.chamada, "Seu próximo passo")
        compare(m.botoes.map(b => b.tipo), ["principal"])
        compare(monte("cartaoNovas").nota, "Nada aqui por enquanto.")
        compare(monte("cartaoNovas").chamada, "Peças novas")
        verify(!monte("cartaoNovas").cartao.emDestaque)
    }
    function test_os_numeros_da_p234() {
        lojaDaP234()
        abrir()
        compare(texto("fraseTriagem"), "279 itens de XML para conferir. O Rustinho já separou tudo em três montes.")
        compare(texto("barraResolvidas"), "58 de 337 resolvidas")
        compare(texto("rotuloDaPagina"), "Assistente de XML")
        const c = monte("cartaoCertezas"), n = monte("cartaoNovas"), e = monte("cartaoEscolhas")
        compare([c.numero, c.frase, c.chamada, c.apoio], ["58", "já associadas", "Feito pelo Rustinho", "49 pelo código de barras · 9 pelo código do fornecedor"])
        compare([n.numero, n.frase, n.chamada, n.apoio], ["241", "peças novas", "Seu próximo passo", "17 nomes merecem um olhar · 224 parecem prontos"])
        compare([e.numero, e.frase, e.chamada, e.apoio], ["38", "precisam da sua escolha", "Depois", "Perto de 4 minutos, com as escolhas repetidas agrupadas"])
        compare(c.botoes.map(b => [b.text, b.tipo]), [["Ver a lista", "secundario"], ["Desfazer", "discreto"]])
        compare(n.botoes.map(b => [b.text, b.tipo]), [["Revisar e cadastrar", "principal"]])
        compare(e.botoes.map(b => [b.text, b.tipo]), [["Começar", "secundario"]])
        // Um principal só, e os botões na mesma base.
        compare(todos(tela, i => i.tipo === "principal" && aVista(i)).length, 1)
        const base = b => { const p = b.mapToItem(tela, 0, b.height); return Math.round(p.y) }
        compare(base(c.botoes[0]), base(n.botoes[0]))
        compare(base(e.botoes[0]), base(n.botoes[0]))
        compare(texto("rodapeTriagem"), "Pode parar quando quiser. O que já foi feito fica salvo. Nada aqui mexe em estoque, preço de peça que já existe ou nota de compra já lançada.")
        compare(texto("botaoVerFeito"), "Ver o que foi feito")
        compare(texto("tituloFornecedor"), "Por fornecedor")
        compare(texto("tituloMotivo"), "As 38 escolhas, por motivo")
        compare(texto("textoGerente"), "2 itens para conferir em Duplicatas.")
        compare([0, 1, 2, 3, 4].map(i => texto("nomeMotivo" + i) + " | " + texto("dicaMotivo" + i) + " | " + texto("totalMotivo" + i)),
                ["Já existe peça com a mesma descrição | é a mesma ou é nova? | 14", "O código do fornecedor está ligado a mais de uma peça | qual delas? | 7",
                 "O código de barras aponta para uma peça e o código do fornecedor para outra | qual vale? | 6",
                 "A peça achada está desativada | reativar ou escolher outra | 5", "Código do fornecedor curto demais e sem código de barras | conferir antes | 4"])
        // A figura da lua não entra (02f §0.1, RF-11).
        verify(!todos(w.contentItem, i => i.objectName === "orbeDoTopo").length)
    }

    // ================================================================== O tempo

    // Tantas escolhas, em tantas decisões.
    function emGrupos(itens, decisoes) {
        for (let i = 0; i < itens; ++i) escolha("e" + i, "possivel_duplicata_descricao", forns[0], ["p" + (i % decisoes)])
    }
    function test_tempo_data() {
        return [{tag: "38 itens, 12 decisões", itens: 38, decisoes: 12, diz: "Perto de 4 minutos, com as escolhas repetidas agrupadas"},
                {tag: "1 item", itens: 1, decisoes: 1, diz: "Perto de 1 minuto"},
                {tag: "3 iguais", itens: 3, decisoes: 1, diz: "Perto de 1 minuto, com as escolhas repetidas agrupadas"},
                {tag: "12 decisões sem repetir", itens: 12, decisoes: 12, diz: "Perto de 4 minutos"},
                {tag: "3 decisões", itens: 3, decisoes: 3, diz: "Perto de 1 minuto"},
                {tag: "4 decisões, para cima", itens: 4, decisoes: 4, diz: "Perto de 2 minutos"},
                {tag: "13 decisões, para cima", itens: 13, decisoes: 13, diz: "Perto de 5 minutos"},
                {tag: "nenhuma", itens: 0, decisoes: 1, diz: "(não está na tela)"}]
    }
    function test_tempo(d) {
        nova("n1", forns[0])
        emGrupos(d.itens, d.decisoes)
        abrir()
        compare(texto("apoiocartaoEscolhas"), d.diz)
    }
    function test_so_o_gerente_nao_tem_tempo() {
        gerente("g1", forns[0])
        abrir()
        const m = monte("cartaoEscolhas")
        compare([m.numero, m.frase, m.apoio, m.botoes.length], ["1", "em Duplicatas", "(não está na tela)", 0])
        compare(texto("textoGerente"), "1 item para conferir em Duplicatas.")
    }
    // A conta das decisões e o "Fazer o mesmo nos outros" usam a mesma regra: tirando um grupo por vez, dá o mesmo número.
    function test_uma_decisao_e_um_grupo_de_iguais() {
        lojaDaP234()
        escolha("x1", "conflito_gtin_fornecedor", forns[0], ["a0", "b0"])
        escolha("x2", "conflito_gtin_fornecedor", forns[0], ["b0", "a0"])      // ao contrário: a mesma opção liga outra peça
        escolha("x3", "conflito_gtin_fornecedor", forns[1], ["a0", "b0"])      // outro fornecedor
        abrir()
        tela.comecarEscolhas()
        const vistos = {}
        let decisoes = 0
        const lista = tela.escolhas()
        for (let i = 0; i < lista.length; ++i) {
            if (vistos[lista[i].pendenciaId]) continue
            tela.indiceEscolha = i
            ++decisoes
            vistos[lista[i].pendenciaId] = true
            for (const x of tela.iguais()) vistos[x.pendenciaId] = true
        }
        compare(decisoes, 14)
        tela.irPara("triagem")
        wait(60)
        compare(texto("apoiocartaoEscolhas"), "Perto de 5 minutos, com as escolhas repetidas agrupadas")
    }

    // ================================================================== Tudo, e não só o carregado

    function test_2000_itens() {
        for (let i = 0; i < 1500; ++i) nova("n" + String(i).padStart(4, "0"), forns[i % 4], {vale: i % 10 === 0})
        emGrupos(500, 50)
        abrir()
        compare(texto("fraseTriagem"), "2000 itens de XML para conferir. O Rustinho já separou tudo em três montes.")
        compare(texto("numcartaoNovas"), "1500")
        compare(texto("apoiocartaoNovas"), "150 nomes merecem um olhar · 1350 parecem prontos")
        compare(texto("numcartaoEscolhas"), "500")
        compare(texto("apoiocartaoEscolhas"), "Perto de 17 minutos, com as escolhas repetidas agrupadas")
        compare(texto("totalMotivo0"), "500")
        // Nenhuma ficha aberta para contar: só a peça desativada precisa olhar a dela.
        compare(quantos("produto_abrir"), 0, "a Visão geral abriu fichas para contar")
    }
    // 016 T040. Encontrar o mesmo objeto já ligado a uma peça diferente,
    // inclusive quando o fechamento dos botões ainda estava sendo animado.
    function test_t040_reuso_da_linha() {
        for (let i = 0; i < 100; ++i) nova("n" + i, forns[0])
        abrir()
        tela.irPara("novas")
        tryVerify(() => tela.listaNovas && tela.listaNovas.noLugar)
        const lista = tela.listaNovas
        tela.focarLinha(0, "nome")
        const linha = lista.currentItem, editor = linha.campoNome, antes = linha.pid
        tryVerify(() => editor.activeFocus && linha.extra === 44)
        keyClick(Qt.Key_A, Qt.ControlModifier)
        keyClick(Qt.Key_X)
        verify(editor.canUndo)
        const digitado = editor.text
        compare(tela.nomeDe(antes), digitado)
        tela.focarLinha(1, "caixa")
        verify(!linha.aberta && linha.extra > 0, "faltou o início do fechamento")
        for (const i of [40, 80, 20, 60, 95]) {
            tela.focarLinha(i, "caixa")
            lista.forceLayout()
            if (linha && linha.pid !== antes && lista.itemAtIndex(linha.index) === linha) break
        }
        verify(linha && linha.pid !== antes && lista.itemAtIndex(linha.index) === linha, "não exercitou o mesmo editor")
        compare(linha.extra, 0, "a peça nova herdou os botões da anterior")
        verify(!linha.aberta && !editor.canUndo && !editor.canRedo)
        const depois = linha.pid, outroNome = "PECA NOVA " + depois
        compare(editor.text, outroNome)
        linha.receberCursor("nome")
        verify(editor.activeFocus)
        tryCompare(linha, "extra", 44)
        keyClick(Qt.Key_Z, Qt.ControlModifier)
        compare(editor.text, outroNome)
        compare(tela.nomeDe(depois), outroNome)
        compare(tela.nomeDe(antes), digitado)
        tela.focarLinha(0, "nome")
        compare(lista.currentItem.campoNome.text, digitado)
    }

    function test_t018_par_recusado_pelo_nucleo() {
        nova("a", forns[0])
        nova("b", forns[0])
        nova("c", forns[0])
        abrir()
        tela.irPara("novas")
        assentou()
        tela.tratarErroDoLote({campo: "linhas:" + JSON.stringify(["b", "a"]), erro: "Par repetido"})
        compare(tela.contagemNovas().problemas, 2)
        verify(tela.problemaDe("a").includes(tela.nomeDe("b")))
        verify(tela.problemaDe("b").includes(tela.nomeDe("a")))
        tela.mudarNome("b", "NOME CORRIGIDO")
        verify(tela.problemaDe("a").includes("NOME CORRIGIDO"))
        tela.tratarErroDoLote({campo: "linha:c", erro: "Confira a unidade"})
        for (const id of ["a", "b"]) {
            tela.alternar(id)
            compare(tela.contagemNovas().problemas, 1)
            compare(tela.problemaDe("c"), "Confira a unidade")
            tela.alternar(id)
            compare(tela.contagemNovas().problemas, 3)
            tela.descartar(id)
            compare(tela.contagemNovas().problemas, 1)
            tela.voltarAtras(id)
            compare(tela.contagemNovas().problemas, 3)
            tela.ligar(id, "achada")
            compare(tela.contagemNovas().problemas, 1)
            tela.voltarAtras(id)
            compare(tela.contagemNovas().problemas, 3)
        }
        compare(quantos("xml_lote_aplicar"), 0)
    }

    function test_t018_par_no_filtro() {
        nova("a", forns[0])
        nova("b", forns[0])
        nova("c", forns[1])
        abrir()
        tela.irPara("novas")
        assentou()
        tela.tratarErroDoLote({campo: "linhas:" + JSON.stringify(["b", "a"]), erro: "Par repetido"})
        compare(tela.contagemNovas().problemas, 2)
        tela.escolherFiltroNovas("f:" + forns[0])
        assentou()
        compare(tela.ordemNovas.length, 2)
        compare(tela.contagemNovas().problemas, 2, "perdeu o par ao filtrar")
        tela.escolherFiltroNovas("f:" + forns[1])
        assentou()
        compare(tela.ordemNovas.length, 1)
        compare(tela.contagemNovas().problemas, 0)
        tela.escolherFiltroNovas("")
        assentou()
        compare(tela.ordemNovas.length, 3)
        compare(tela.contagemNovas().problemas, 2, "o par não voltou em Todos")
        Api.respostas.xml_triagem = f => {
            const r = triagem(f)
            for (const item of r.dados.itens)
                if (item.pendenciaId === "b") item.impressao = "outra"
            return r
        }
        tela.escolherFiltroNovas("f:" + forns[0])
        assentou()
        compare(tela.ordemNovas.length, 2)
        compare(tela.contagemNovas().problemas, 0, "ficou o aviso antigo depois da mudança")
        compare(quantos("xml_lote_aplicar"), 0)
    }

    function test_t018_descartar_com_nome_invalido() {
        nova("a", forns[0])
        nova("b", forns[1])
        abrir()
        tela.irPara("novas")
        assentou()
        tela.mudarNome("a", "x".repeat(121))
        tela.tratarErroDoLote({campo: "linha:a", erro: "Corrija o nome"})
        compare(tela.contagemNovas().problemas, 1)
        tela.descartar("a")
        compare(tela.contagemNovas().problemas, 0)
        compare(tela.problemaDe("a"), "")
        tela.voltarAtras("a")
        compare(tela.problemaDe("a"), "Corrija o nome")
        tela.descartar("a")
        tela.escolherFiltroNovas("f:" + forns[1])
        assentou()
        compare(tela.contagemNovas().problemas, 0)
        tela.escolherFiltroNovas("")
        assentou()
        tela.voltarAtras("a")
        compare(tela.problemaDe("a"), "Corrija o nome", "perdeu o aviso durante a troca de fornecedor")
        tela.mudarNome("a", "CORRIGIDO")
        compare(tela.contagemNovas().problemas, 0)
        compare(quantos("xml_lote_aplicar"), 0)
    }

    function test_t040_filtro_sem_reler_as_mesmas_paginas() {
        for (let i = 0; i < 402; ++i) nova("n" + i, forns[i % 2])
        // O núcleo faz a triagem por id. A lista e as páginas seguem a data
        // de criação antes do id. Usar ordens distintas no mesmo conjunto.
        Api.respostas.xml_triagem = f => {
            const r = triagem(f)
            r.dados.itens.sort((a,b) => a.pendenciaId.localeCompare(b.pendenciaId))
            return r
        }
        abrir()
        tela.irPara("novas")
        assentou()
        const paginas = quantos("xml_pendencias_pagina"), triagens = quantos("xml_triagem")
        verify(paginas >= 3)
        tela.mudarNome("n0", "NOME DO PRIMEIRO")
        tela.alternar("n2")
        tela.escolherFiltroNovas("f:" + forns[1])
        assentou()
        compare(quantos("xml_triagem"), triagens + 1)
        compare(tela.ordemNovas.length, 201)
        compare(tela.ordemNovas[0], "n1")
        compare(tela.ordemNovas[200], "n401")
        compare(tela.infoNovas.n1.codigoOriginal, "Cn1")
        compare(tela.nomeDe("n401"), "PECA NOVA n401")
        compare(quantos("xml_pendencias_pagina"), paginas, "pediu novamente as páginas sem mudança")
        // Outra peça ganha uma descrição diferente no mesmo id entre as duas leituras.
        espera[1].descricao = "NOME ATUALIZADO NA NOTA"
        espera[1].original = "NOVO"
        espera[1].vale = true
        tela.carregar("novas")
        assentou()
        verify(quantos("xml_pendencias_pagina") > paginas)
        compare(tela.nomeDe("n1"), espera[1].descricao)
        compare(tela.infoNovas.n1.codigoOriginal, "NOVO")
        verify(tela.infoNovas.n1.valeConferir)
        tela.escolherFiltroNovas("")
        assentou()
        compare(tela.ordemNovas.length, 402)
        compare(tela.nomeDe("n0"), "NOME DO PRIMEIRO")
        verify(!tela.marcada("n2"))
    }

    // O número de cada motivo é o do núcleo.
    function test_motivo_pela_conta_do_nucleo() {
        escolha("e1", "codigo_original", forns[0], ["a"])
        escolha("e2", "codigo_so_de_simbolos", forns[0], [])
        escolha("e3", "codigo_fraco_sem_gtin", forns[0], [])
        escolha("e4", "certeza_desfeita", forns[0], ["a"])
        peca("j", {ativo: true})
        peca("d", {ativo: false})
        escolha("e5", "peca_desativada", forns[0], ["j"])
        escolha("e6", "peca_desativada", forns[0], ["d"])
        const antes = Api.respostas.xml_triagem
        Api.respostas = Object.assign({}, Api.respostas, {xml_triagem: f => { const r = antes(f); r.dados.porMotivo.codigo_original = 700; return r }})
        abrir()
        const linhas = {}
        for (let i = 0; item("motivo" + i); ++i) linhas[texto("nomeMotivo" + i)] = texto("totalMotivo" + i)
        compare(linhas, {"O código do fornecedor é o código original de uma peça": "700", "Código do fornecedor curto demais e sem código de barras": "2",
                         "A associação automática foi desfeita": "1", "A peça achada está desativada": "1", "A ligação da peça precisa de confirmação": "1"})
    }

    // ================================================================== A barra

    function test_barra_com_6_no_minimo() {
        for (let i = 0; i < 1990; ++i) nova("n" + i, forns[0])
        escolha("e1", "codigo_original", forns[0], ["a"])
        abrir()
        const novas = todos(item("barraXml"), i => i.objectName === "barraNovas")[0], esc = todos(item("barraXml"), i => i.objectName === "barraEscolhas")[0]
        compare(esc.width, 6)
        compare(esc.height, 11)
        verify(!item("barraFeitas"), "o trecho zerado não some")
        fuzzyCompare(novas.width + esc.width + 4, item("barraXml").width, 1)
        compare(item("barraXml").Accessible.name, "0 já resolvidas, 1990 peças novas e 1 escolha, de 1991 itens")
    }

    // ================================================================== As listas

    function test_fornecedor_um_clique_e_duplo() {
        lojaDaP234()
        abrir()
        compare([0, 1, 2, 3].map(i => texto("nomeFornecedor" + i) + " " + texto("totalFornecedor" + i)),
                ["CASA FICTA 214", "FULANO AUTOPEÇAS 61", "Distribuidora Paulista de Autopeças 44", "Freios Serra Azul Ltda 18"])
        compare(item("linhaFornecedor0").height, 56)
        // Nenhuma linha escolhida antes de alguém andar na lista, e as contas numa coluna só.
        compare([item("listaFornecedores").currentIndex, item("listaMotivos").currentIndex], [-1, -1])
        for (const k of ["trilho", "totalFornecedor"])
            for (let i = 1; i < 4; ++i) compare(item(k + i).mapToItem(tela, 0, 0).x, item(k + 0).mapToItem(tela, 0, 0).x, k + i)
        const antes = quantos("xml_triagem")
        const l = item("linhaFornecedor1"), r = item("rolagemTriagem")
        r.contentY = r.contentHeight - r.height
        prontoParaClique(l)
        mouseDoubleClickSequence(l)
        tryVerify(() => tela.filtroFornecedor === forns[1], 2000)
        assentou()
        compare(quantos("xml_triagem") - antes, 1, "o duplo clique agiu duas vezes")
        compare(tela.pagina, "triagem")
        compare(texto("textoDoFiltro"), "Só FULANO AUTOPEÇAS")
        compare(texto("fraseTriagem"), "52 itens deste fornecedor para conferir. O Rustinho já separou tudo em três montes.")
        verify(!item("porFornecedor"), "com um só, a lista não aparece")
        apertar("botaoVerTodos")
        assentou()
        compare(tela.filtroFornecedor, "")
        verify(item("porFornecedor"))
        verify(!item("filtroFornecedorAtivo"))
    }
    // Dois pedidos antes de a tela responder (a tecla presa, dois toques no mesmo quadro): a tela age uma vez só.
    function test_dois_pedidos_no_mesmo_instante() {
        lojaDaP234()
        abrir()
        let antes = quantos("xml_triagem")
        const l = item("linhaFornecedor1")
        l.abriuLinha(); l.abriuLinha()
        assentou()
        compare(quantos("xml_triagem") - antes, 1, "AGIU_DUAS_VEZES")
        antes = quantos("xml_triagem")
        const b = item("botaoVerTodos")
        b.clicked(); b.clicked()
        assentou()
        compare(quantos("xml_triagem") - antes, 1, "AGIU_DUAS_VEZES")
        const m = item("motivo2")
        m.abriuLinha(); m.abriuLinha()
        tryCompare(tela, "pagina", "escolhas")
        compare(tela.itemEscolha().motivo, "conflito_gtin_fornecedor")
        // E, no meio de uma gravação, nenhuma: a página de antes ainda pode receber a tecla.
        tela.irPara("triagem")
        assentou()
        tela.estado = "gravando"
        tela.chaveNfe = "N1"
        tela.trabalharSoNele(forns[1])
        tela.verTodos()
        tela.comecarEscolhas()
        compare([tela.estado, tela.pagina, tela.filtroFornecedor, tela.chaveNfe], ["gravando", "triagem", "", "N1"], "AGIU_NA_GRAVACAO")
        tela.estado = "pronto"
    }
    // O fornecedor que já não tem nada esperando continua na conta, mas não abre: nem com o clique, nem com as setas.
    function test_fornecedor_sem_saldo() {
        nova("n1", forns[0]); nova("n2", forns[2])
        certeza("c1", forns[1], "gtin"); certeza("c2", forns[1], "gtin")
        abrir()
        compare([0, 1, 2].map(i => texto("nomeFornecedor" + i) + " " + texto("totalFornecedor" + i)).sort(),
                ["CASA FICTA 1", "Distribuidora Paulista de Autopeças 1", "FULANO AUTOPEÇAS 2"].sort())
        const lista = item("listaFornecedores"), i = [0, 1, 2].find(k => texto("nomeFornecedor" + k) === "FULANO AUTOPEÇAS")
        const antes = quantos("xml_triagem")
        mouseClick(item("linhaFornecedor" + i))
        wait(80)
        compare([tela.filtroFornecedor, quantos("xml_triagem"), lista.currentIndex], ["", antes, -1], "ABRIU_SEM_SALDO")
        verify(item("linhaFornecedor" + i).nomeDaLinha.endsWith(", tudo resolvido"))
        lista.forceActiveFocus(Qt.TabFocusReason)
        for (let k = 0; k < 4; ++k) {
            verify(lista.currentIndex !== i, "a seta parou nela")
            keyClick(k < 2 ? Qt.Key_Down : Qt.Key_Up)
        }
    }
    // A lista que sai com a página dela não deixa nenhum pedido para trás (o Qt reclamava, e a bancada reprova).
    function test_a_lista_sai_com_a_pagina() {
        lojaDaP234()
        abrir()
        const lista = item("listaMotivos")
        lista.forceActiveFocus(Qt.TabFocusReason)
        lista.currentIndex = 2
        tela.irPara("novas")
        wait(120)
        compare(tela.pagina, "novas")
        tela.irPara("triagem")
        wait(120)
        item("listaFornecedores").currentIndex = 1
        tela.estado = "carregando"
        wait(120)
        tela.estado = "pronto"
        wait(60)
        verify(item("listaFornecedores"))
    }
    // Aberta por uma nota: o que está filtrado aparece, e "Ver todos" mostra o resto.
    function test_aberta_por_uma_nota() {
        nova("n1", forns[0], {nota: "N77"})
        nova("n2", forns[1], {nota: "N77"})
        nova("n3", forns[0])
        abrir({chaveNfe: "N77"})
        compare(texto("textoDoFiltro"), "Só a nota 177")
        compare(texto("fraseTriagem"), "2 itens desta nota para conferir. O Rustinho já separou tudo em três montes.")
        apertar("linhaFornecedor1")
        assentou()
        compare(texto("textoDoFiltro"), "Só FULANO AUTOPEÇAS, na nota 177")
        apertar("botaoVerTodos")
        assentou()
        compare(texto("fraseTriagem"), "3 itens de XML para conferir. O Rustinho já separou tudo em três montes.")
    }
    function test_motivo_comeca_por_ele() {
        lojaDaP234()
        abrir()
        const r = item("rolagemTriagem")
        r.contentY = r.contentHeight - r.height
        const linha = item("motivo2")
        prontoParaClique(linha)
        mouseDoubleClickSequence(linha)
        tryCompare(tela, "pagina", "escolhas")
        wait(60)
        compare(tela.indiceEscolha, 0)
        compare(tela.itemEscolha().motivo, "conflito_gtin_fornecedor")
        // Os outros vêm depois: nenhum sai da conta.
        compare(tela.escolhas().length, 36)
        compare(texto("rotuloDaPagina"), "Pendências de identificação · escolha 1 de 36")
        compare(tela.escolhas().slice(0, 6).filter(x => x.motivo === "conflito_gtin_fornecedor").length, 6)
        tela.irPara("triagem")
        wait(60)
        apertar("botaoComecarEscolhas")
        tryCompare(tela, "pagina", "escolhas")
        compare(tela.itemEscolha().motivo, "possivel_duplicata_descricao", "Começar é do começo")
    }
    // As setas andam na lista, a página acompanha, e o Enter abre a linha.
    function test_setas_e_enter() {
        lojaDaP234()
        tamanho(1280, 600)
        abrir()
        const lista = item("listaMotivos"), r = item("rolagemTriagem")
        lista.forceActiveFocus(Qt.TabFocusReason)
        compare(lista.currentIndex, 0)
        for (let i = 1; i < 5; ++i) {
            keyClick(Qt.Key_Down)
            compare(lista.currentIndex, i)
        }
        wait(60)
        const y = item("motivo4").mapToItem(r, 0, 0).y
        verify(y >= -1 && y + 56 <= r.height + 1, "a linha do cursor ficou fora da vista: " + y)
        keyClick(Qt.Key_Return)
        tryCompare(tela, "pagina", "escolhas")
        compare(tela.itemEscolha().motivo, "codigo_fraco_sem_gtin")
    }
    // As listas são inteiras: com o dedo, o mouse ou a roda em cima delas, quem anda é a página, e nenhuma linha abre.
    function test_arrastar_em_cima_da_lista_data() {
        const l = []
        for (const lista of ["linhaFornecedor1", "motivo1"]) for (const como of ["dedo", "mouse", "roda"]) l.push({tag: lista + "-" + como, linha: lista, como: como})
        return l
    }
    function test_arrastar_em_cima_da_lista(d) {
        lojaDaP234()
        tamanho(400, 800)
        abrir()
        const r = item("rolagemTriagem"), l = item(d.linha), antes = quantos("xml_triagem")
        r.contentY = Math.min(l.mapToItem(r.contentItem, 0, 0).y - 420, r.contentHeight - r.height - 200)
        wait(60)
        const y = r.contentY, p = l.mapToItem(r, l.width / 4, l.height / 2)
        verify(r.contains(p) && r.contentHeight - r.height - y >= 200, "a prova não vale")
        if (d.como === "dedo") {
            const t = touchEvent(r)
            t.press(1, r, p.x, p.y).commit()
            for (let i = 1; i <= 8; ++i) { t.move(1, r, p.x, p.y - 20 * i).commit(); wait(15) }
            t.release(1, r, p.x, p.y - 160).commit()
        } else if (d.como === "mouse") {
            mousePress(r, p.x, p.y)
            for (let i = 1; i <= 8; ++i) mouseMove(r, p.x, p.y - 20 * i, 15)
            mouseRelease(r, p.x, p.y - 160)
        } else {
            mouseWheel(r, p.x, p.y, 0, -240)
        }
        tryVerify(() => r.contentY - y >= 90, 1000, "NAO_ROLOU: " + (r.contentY - y))
        tryCompare(r, "moving", false, 3000)
        compare(tela.pagina, "triagem")
        compare(tela.filtroFornecedor, "", "O_ARRASTO_ABRIU")
        compare(quantos("xml_triagem"), antes)
    }
    // O Tab passa por todos, uma vez cada, e volta.
    function test_tab_passa_por_tudo() {
        lojaDaP234()
        abrir()
        compare(quem(), "botaoRevisarNovas", "o cursor abre no principal")
        const visto = []
        for (let i = 0; i < 20; ++i) {
            keyClick(Qt.Key_Tab)
            const q = quem()
            if (visto.includes(q)) break
            visto.push(q)
        }
        const daqui = ["botaoComecarEscolhas", "listaFornecedores", "botaoVerFeito", "listaMotivos", "botaoDiferencas"]
        compare(visto.filter(q => daqui.includes(q)).sort(), daqui.slice().sort(), String(visto))
        for (const q of ["botaoVerCertezas", "botaoDesfazerCertezas", "botaoRevisarNovas"]) verify(visto.includes(q), "o Tab não chega: " + q + " em " + visto)
    }
    // Quem está com o cursor: o botão, ou a lista em que está a linha.
    function quem() {
        for (let i = w.activeFocusItem; i; i = i.parent)
            if (i.objectName && i.objectName !== "alvoDaLinha" && !/^(linhaFornecedor|motivo)\\d/.test(i.objectName)) return i.objectName
        return "(ninguém)"
    }

    // ================================================================== O cursor

    // A lista teve o cursor, uma janelinha abriu e fechou: ele volta para onde estava, e a lista não o toma de ninguém.
    function test_cursor_depois_da_janelinha() {
        lojaDaP234()
        abrir()
        item("listaFornecedores").forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Down)
        compare(quem(), "listaFornecedores")
        item("botaoDesfazerCertezas").forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => ServicosDaTela.temJanelinhaAberta, 2000)
        passar(250)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !ServicosDaTela.temJanelinhaAberta, 2000)
        passar(250)
        compare(quem(), "botaoDesfazerCertezas", "a lista tomou o cursor")
        compare(tela.pagina, "triagem")
    }
    // Restam só disputas em Duplicatas. Sem botão principal, a tela fica com o cursor.
    function test_cursor_sem_principal() {
        gerente("g1", forns[0])
        gerente("g2", forns[1])
        abrir()
        compare(quem(), "telaPendenciasXml")
        item("listaFornecedores").forceActiveFocus(Qt.TabFocusReason)
        compare(quem(), "listaFornecedores")
        tela.focarInicio()
        wait(60)
        compare(quem(), "telaPendenciasXml", "a lista tomou o cursor da tela")
        keyClick(Qt.Key_Escape)
        tryVerify(() => pilha().currentItem !== tela, 2000)
    }
    // O olho troca o nome sem documento por pontinhos: a lista não se refaz e o cursor fica na linha.
    function test_olho_nao_tira_o_cursor() {
        lojaDaP234()
        abrir()
        const lista = item("listaFornecedores")
        lista.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Down)
        const linha = lista.currentItem
        Tema.oculto = true
        wait(60)
        verify(lista.currentItem === linha, "a lista se refez")
        compare(quem(), "listaFornecedores")
        compare(lista.currentIndex, 1)
    }
    // A triagem que se relê com a página aberta troca as linhas no mesmo lugar.
    function test_a_lista_se_refaz_no_lugar() {
        lojaDaP234()
        abrir()
        const lista = item("listaMotivos")
        lista.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Down)
        compare(lista.model[lista.currentIndex].id, "conflito_gtin_fornecedor")
        espera = espera.filter(x => x.motivo !== "possivel_duplicata_descricao")
        tela.tri = triagem({}).dados
        wait(60)
        compare(lista.count, 4)
        compare(lista.model[lista.currentIndex].id, "conflito_gtin_fornecedor", "a linha do cursor trocou")
        compare(quem(), "listaMotivos")
        compare(texto("tituloMotivo"), "As 24 escolhas, por motivo")
    }

    // ================================================================== O gerente

    function test_linha_do_gerente_data() { return [{tag: "gerente", pode: true}, {tag: "caixa", pode: false}] }
    function test_linha_do_gerente(d) {
        pode = d.pode
        if (!d.pode)
            w.estado = Object.assign({}, w.estado, {usuario: {id: "u2", nome: "Bia", papel: "caixa", gerente: false}})
        nova("n1", forns[0])
        gerente("g1", forns[0])
        gerente("g2", forns[0])
        abrir()
        compare(tela.daLoja.usuario.gerente, d.pode)
        compare(texto("textoGerente"), "2 itens para conferir em Duplicatas.")
        compare(texto("botaoDiferencas"), "Abrir Diferenças entre caixas")
        verify(item("botaoDiferencas").enabled)
        compare(texto("chameGerente"), "(não está na tela)")
        compare(texto("tituloMotivo"), "Em Duplicatas")
    }

    // ================================================================== Os estados

    function oAviso() { return w.avisosDoAbismo }
    readonly property string mudaram: "Os cadastros mudaram desde a conferência."
    function test_cadastros_mudaram_data() { return [{tag: "pela frase"}, {tag: "pelo aviso"}] }
    function test_cadastros_mudaram(d) {
        for (let i = 0; i < 6; ++i) nova("n" + i, forns[0])
        abrir()
        tela.irPara("novas")
        wait(100)
        tela.mudarNome("n1", "NOME QUE EU DIGITEI")
        tela.alternar("n2")
        recusa = {lote: {ok: false, erro: "Os cadastros mudaram.", campo: "impressao"}}
        tela.cadastrar()
        assentou()
        compare(tela.estado, "velha")
        compare(texto("textoEstado"), mudaram)
        compare(texto("botaoEstado"), "Conferir de novo")
        const a = oAviso()
        verify(a.ativo && a.texto === mudaram, "o aviso não disse o mesmo: " + a.texto)
        compare(a.tipo, "acao", "o aviso não é dos que pedem uma ação")
        // O que o aviso leva: o botão que confere, um só por assunto, e parado até a pessoa resolver.
        const pedido = ServicosDaTela.avisados[ServicosDaTela.avisados.length - 1], opcoes = pedido[2] || {}
        compare([pedido[0], pedido[1], opcoes.botao, opcoes.assunto, opcoes.parado], [mudaram, "acao", "Conferir de novo", "cadastros_mudaram", true])
        // Sem os cadastros mudados (a pessoa já conferiu), o botão dele não faz nada.
        tela.estado = "pronto"
        const antes = quantos("xml_triagem")
        opcoes.acao()
        wait(30)
        compare(quantos("xml_triagem"), antes, "o botão do aviso conferiu fora de hora")
        tela.estado = "velha"
        // Dispensar o aviso não tira a frase da tela, nem trocar de página.
        a.esvaziar()
        wait(60)
        compare(a.total, 0)
        compare(texto("textoEstado"), mudaram, "a frase saiu com o aviso")
        tela.irPara("triagem")
        wait(60)
        compare(texto("textoEstado"), mudaram, "a frase saiu com a página")
        compare(quem(), "botaoEstado")
        recusa = ({})
        if (d.tag === "pela frase") apertar("botaoEstado")
        else opcoes.acao()
        assentou()
        compare(tela.estado, "pronto")
        verify(!item("textoEstado"))
        compare(tela.nomeDe("n1"), "NOME QUE EU DIGITEI")
        verify(!tela.marcada("n2"), "a marca se perdeu")
    }
    function noAbismo() { return oAviso().vivas().map(k => oAviso().dizer(k)) }
    function velha() {
        for (let i = 0; i < 6; ++i) nova("n" + i, forns[0])
        abrir()
        oAviso().esvaziar()
        tela.mudaramOsCadastros()
        wait(60)
        compare(noAbismo().map(a => [a.texto, a.botao]), [[mudaram, "Conferir de novo"]])
    }
    // 023: conferido pela frase da tela, o aviso sai junto, e volta se mudarem de novo. A tela que fecha também o leva.
    function test_o_aviso_sai_com_a_conferencia() {
        velha()
        apertar("botaoEstado")
        assentou()
        compare(noAbismo().map(a => a.texto), [], "o aviso ficou dizendo que os cadastros mudaram")
        tela.mudaramOsCadastros()
        wait(60)
        compare(noAbismo().map(a => a.texto), [mudaram], "o aviso não voltou")
        abrir()
        wait(300)
        compare(noAbismo().map(a => a.texto), [], "o aviso ficou sem a tela dele")
    }
    // 023: o "Guardado às" passa pelo abismo, uma vez, e não fica parado no alto. Sem o abismo, o alto continua dizendo.
    function noAlto() { const l = todos(tela, i => i.objectName === "guardadoAs" && aVista(i)); return l.length ? l[0].text : "" }
    function test_o_guardado_passa_pelo_abismo() {
        for (let i = 0; i < 6; ++i) nova("n" + i, forns[0])
        abrir()
        oAviso().esvaziar()
        tela.soOlhar = true
        tela.mudou()
        tryVerify(() => guardado !== "", 5000, "não guardou")
        tryVerify(() => noAbismo().some(a => a.texto === "Guardado às 14:32" && a.tipo === "info"), 1500, "CALOU")
        compare(noAlto(), "", "DITO_DUAS_VEZES")
        oAviso().esvaziar()
        tela.mudou()
        wait(2600)
        compare([noAbismo().map(a => a.texto), noAlto()], [[], ""], "REPETIU_A_CADA_GUARDADA")
        w.abismoLigado = false
        tryVerify(() => noAlto() === "Guardado às 14:32", 1500, "SEM_O_ABISMO_NINGUEM_DIZ")
        w.abismoLigado = true
    }
    // Com outra tela em cima (o F11), o botão do aviso confere e diz que conferiu.
    Component { id: outraTela; Item { property string nomeNaNavegacao: "Outra tela" } }
    function test_conferir_com_outra_tela_em_cima_data() { return [{tag: "deu certo"}, {tag: "não deu", falha: true}] }
    function test_conferir_com_outra_tela_em_cima(d) {
        velha()
        const p = pilha(), antes = quantos("xml_triagem")
        p.push(outraTela, {}, StackView.Immediate)
        wait(60)
        verify(!tela.visible)
        if (d.falha) recusa = {triagem: {ok: false, erro: "Não deu certo agora"}}
        oAviso().agir(oAviso().vivas()[0], false)
        assentou()
        verify(quantos("xml_triagem") > antes, "não conferiu")
        compare(noAbismo().map(a => [a.texto, a.tipo]),
                [d.falha ? ["Não deu para conferir os cadastros agora. Volte às pendências e tente de novo.", "erro"]
                         : ["Cadastros conferidos. Volte às pendências para continuar.", "ok"]], "a pessoa ficou sem resposta")
        p.pop(StackView.Immediate)
        oAviso().esvaziar()
        // Com a tela à vista, a própria tela é a resposta.
        recusa = ({})
        tela.mudaramOsCadastros()
        wait(60)
        oAviso().agir(oAviso().vivas()[0], false)
        assentou()
        compare(noAbismo().map(a => a.texto), [])
    }
    // Sem a triagem lida, nenhum monte diz zero; a frase não mente sobre o que foi gravado.
    function test_falha_ao_abrir() {
        nova("n1", forns[0])
        recusa = {triagem: {ok: false, erro: "Não deu certo agora"}}
        abrir()
        compare(tela.estado, "falha")
        verify(!item("cartaoNovas"), "monte com zero sem ter lido nada")
        compare(texto("textoEstado"), "Não deu para terminar agora. Nada foi gravado.")
        compare(quem(), "botaoEstado")
        recusa = ({})
        keyClick(Qt.Key_Return)
        assentou()
        compare(texto("numcartaoNovas"), "1")
    }
    function test_falha_depois_de_gravar() {
        nova("n1", forns[0])
        nova("n2", forns[0])
        escolha("e1", "codigo_original", forns[0], ["a"])
        abrir()
        tela.irPara("novas")
        wait(60)
        quebraDepoisDoLote = true
        tela.cadastrar()
        assentou()
        compare(tela.estado, "falha")
        compare(lotes.length, 1)
        compare(texto("textoEstado"), "Não deu para terminar agora. O que já foi feito está salvo.")
        quebraDepoisDoLote = false
        apertar("botaoEstado")
        assentou()
        compare(lotes.length, 1, "gravou de novo")
        verify(!item("textoEstado"))
    }
    function test_vazio() {
        abrir()
        compare(tela.estado, "vazio")
        const l = aTela()
        verify(l.includes("Nenhum item de XML esperando. Tudo organizado."), String(l))
        verify(!l.includes("Ver todos") && !l.includes("Ver o que foi feito"))
        nova("n1", forns[0])
        lotes = [{id: "L9", tipo: "novas", estado: "feito", quantos: 1, itens: [], quando: "2026-12-24T10:00:00", quem: "Ana"}]
        abrir({chaveNfe: "OUTRA"})
        verify(aTela().includes("Nenhum item desta nota esperando."), String(aTela()))
        verify(aTela().includes("Ver o que foi feito"))
        apertar(todos(tela, i => i.objectName === "acaoDoVazio" && aVista(i))[0])
        assentou()
        compare(texto("numcartaoNovas"), "1")
    }
    // A espera diz o que faz, no lugar dos montes.
    function test_carregando() {
        nova("n1", forns[0])
        abrir()
        tela.estado = "carregando"
        wait(40)
        compare(item("textoCarregando").texto, "Separando os itens…")
        verify(!item("cartaoNovas"))
        tela.estado = "pronto"
    }

    // ================================================================== Nada se perde

    function test_gravarAntesDeDesfazer_data() {
        return [{tag: "ligacao"}, {tag: "emAndamento"}]
    }
    function test_gravarAntesDeDesfazer(d) {
        lotes = [{id: "L9", tipo: "novas", estado: "feito", quantos: 1,
                  itens: [{acao: "criar", produtoId: "achada", descricao: "Peça achada"}],
                  quando: "2026-12-24T10:00:00", quem: "Ana"}]
        if (d.tag === "ligacao") {
            nova("n1", forns[0])
            abrir()
            tela.ligar("n1", "achada")
        } else {
            deixarPelaMetade()
        }
        recusa = {guardar: {ok: false, erro: "Sem espaço para guardar."}}
        tela.verFeito()
        verify(tela.rascunhoFalhou)
        const antes = quantos("xml_lote_itens")
        tela.desfazer("L9")
        compare(quantos("xml_lote_itens"), antes, "abriu a prévia sem guardar a escolha")
        verify(!ServicosDaTela.temJanelinhaAberta)
        compare(quantos("xml_lote_desfazer"), 0)
        const aviso = oAviso()
        tryVerify(() => aviso.ativo && aviso.texto.includes("guardar suas escolhas"))
        aviso.esvaziar()
        recusa = ({})
        tela.desfazer("L9")
        verify(!tela.rascunhoFalhou)
        const e = JSON.parse(guardado).estado
        compare(d.tag === "ligacao" ? e.ligacoes.n1.produtoId : e.emAndamento.e1.buscada, "achada")
        compare(quantos("xml_lote_itens"), antes + 1)
        tryVerify(() => ServicosDaTela.temJanelinhaAberta, 2000)
        compare(quantos("xml_lote_desfazer"), 0, "desfez sem confirmação")
    }

    // Marca a segunda opção da escolha `qual`, com a busca e o "Fazer o mesmo".
    function deixarPelaMetade() {
        for (let i = 0; i < 6; ++i) escolha("e" + i, "codigo_original", forns[0], ["p" + (i % 2)])
        nova("n1", forns[0])
        abrir()
        apertar("botaoComecarEscolhas")
        wait(60)
        tela.pular()
        wait(40)
        compare(tela.itemEscolha().pendenciaId, "e1")
        keyClick(Qt.Key_2)
        tryVerify(() => ServicosDaTela.temJanelinhaAberta, 2000)
        const j = Array.from(ServicosDaTela.janelinhasAbertas)[0]
        j.escolhida("achada")
        tryVerify(() => !ServicosDaTela.temJanelinhaAberta, 2000)
        passar(200)
        apertar("fazerNosIguais")
        verify(tela.fazerNosIguais)
    }
    function conferirAMetade(deOnde) {
        assentou()
        compare(tela.itemEscolha().pendenciaId, "e1", deOnde)
        compare(tela.opcaoMarcada, 1, "a opção marcada se perdeu: " + deOnde)
        verify(tela.buscada && tela.buscada.produtoId === "achada", "a peça da busca se perdeu: " + deOnde)
        verify(aTela().includes("→ 900 · Peça achada"), String(aTela()))
        verify(tela.fazerNosIguais && item("fazerNosIguais").checked, "o Fazer o mesmo se perdeu: " + deOnde)
        compare(quantos("xml_lote_aplicar"), 0, "gravou sem ninguém mandar")
    }
    function test_escolha_pela_metade_data() {
        return ["outra escolha e volta", "seta", "esc", "peças novas", "f11", "queda", "sair e abrir"].map(t => ({tag: t}))
    }
    function test_escolha_pela_metade(d) {
        deixarPelaMetade()
        if (d.tag === "outra escolha e volta") {
            tela.anterior()
            wait(40)
            compare(tela.opcaoMarcada, -1, "a marca de uma apareceu em outra")
            tela.pular()
            wait(40)
        } else if (d.tag === "seta" || d.tag === "esc" || d.tag === "peças novas") {
            if (d.tag === "seta") w.retornar(true)
            else keyClick(Qt.Key_Escape)
            tryCompare(tela, "pagina", "triagem")
            wait(60)
            if (d.tag === "peças novas") {
                apertar("botaoRevisarNovas")
                wait(60)
                apertar("botaoDepois")
                wait(60)
            }
            apertar("botaoComecarEscolhas")
            tryCompare(tela, "pagina", "escolhas")
        } else if (d.tag === "sair e abrir") {
            keyClick(Qt.Key_Escape)
            tryCompare(tela, "pagina", "triagem")
            wait(60)
            keyClick(Qt.Key_Escape)
            tryVerify(() => pilha().currentItem !== tela, 2000)
            abrir()
            apertar("botaoComecarEscolhas")
        } else {
            // O F11 manda guardar já; na queda só há o que o relógio guardou sozinho.
            if (d.tag === "f11") verify(tela.guardarRascunhoAgora())
            else tryVerify(() => guardado.includes('"achada"') && guardado.includes('"iguais":true'), 4000, "não guardou sozinho")
            compare(JSON.parse(guardado).estado.pagina, "escolhas")
            const antes = tela
            abrir()
            verify(tela !== antes)
            conferirAVolta()
        }
        conferirAMetade(d.tag)
    }
    // 023: o trabalho retomado é dito no abismo, e não solto na tela. Sem o abismo, a frase fica na tela, sem o cartão.
    readonly property string retomado: "Você tinha um trabalho em andamento aqui, guardado às 14:32. Ele continua de onde parou."
    function conferirAVolta() {
        verify(noAbismo().some(a => a.texto === retomado && a.tipo === "info"), "o abismo não disse: " + noAbismo().map(a => a.texto))
        verify(!aTela().includes(retomado), "a frase está nos dois lugares")
        w.abismoLigado = false
        verify(aTela().includes(retomado), String(aTela()))
        w.abismoLigado = true
    }
    // Só a peça da busca, sem tocar em mais nada depois dela.
    function test_a_peca_da_busca_sozinha_data() { return ["esc", "seta", "queda"].map(t => ({tag: t})) }
    function test_a_peca_da_busca_sozinha(d) {
        escolha("e1", "codigo_original", forns[0], ["p"])
        nova("n1", forns[0])
        abrir()
        apertar("botaoComecarEscolhas")
        wait(60)
        keyClick(Qt.Key_2)
        tryVerify(() => ServicosDaTela.temJanelinhaAberta, 2000)
        Array.from(ServicosDaTela.janelinhasAbertas)[0].escolhida("achada")
        tryVerify(() => !ServicosDaTela.temJanelinhaAberta, 2000)
        if (d.tag === "queda") {
            tryVerify(() => guardado.includes('"achada"'), 5000, "não guardou sozinho")
            abrir()
        } else {
            if (d.tag === "seta") w.retornar(true)
            else keyClick(Qt.Key_Escape)
            tryCompare(tela, "pagina", "triagem")
            wait(60)
            apertar("botaoComecarEscolhas")
            tryCompare(tela, "pagina", "escolhas")
        }
        verify(tela.buscada && tela.buscada.produtoId === "achada", "A_PECA_DA_BUSCA_SE_PERDEU")
        verify(aTela().includes("→ 900 · Peça achada"), String(aTela()))
    }
    // A peça da busca foi apagada enquanto a escolha esperava: a tela diz, e pede outra.
    function test_a_peca_da_busca_sumiu_data() { return ["não existe", "apagada", "não deu para ler"].map(t => ({tag: t})) }
    function test_a_peca_da_busca_sumiu(d) {
        deixarPelaMetade()
        verify(tela.guardarRascunhoAgora())
        if (d.tag === "apagada") peca("achada", {codigo: "900", nome: "Peça achada", apagada: true})
        else {
            const antes = Api.respostas.produto_abrir
            const r = Object.assign({}, Api.respostas)
            r.produto_abrir = p => p.id !== "achada" ? antes(p) : {ok: false, erro: d.tag === "não existe" ? "Esta peça não existe mais. Ela pode ter sido apagada agora." : "Não deu certo agora"}
            Api.respostas = r
        }
        abrir()
        compare(tela.itemEscolha().pendenciaId, "e1")
        compare(tela.opcaoMarcada, 1, "a opção marcada se perdeu")
        verify(!aTela().some(t => t.startsWith("→  ·")), "A_PECA_VOLTOU_SEM_NOME")
        if (d.tag === "não deu para ler") {
            // Ainda é a que a pessoa escolheu: a tela não diz que ela sumiu.
            verify(aTela().includes("→ 900 · Peça achada"), String(aTela()))
            compare(texto("erroEscolha"), "(não está na tela)")
            return
        }
        compare(tela.buscada, null)
        compare(texto("erroEscolha"), "A peça que você escolheu não existe mais. Escolha de novo.")
        keyClick(Qt.Key_Return)
        tryVerify(() => ServicosDaTela.temJanelinhaAberta, 2000, "o Enter não reabriu a busca")
        compare(quantos("xml_lote_aplicar"), 0)
        keyClick(Qt.Key_Escape)
    }
    // Só a opção marcada já é trabalho: sem ela no rascunho, a queda a levava.
    function test_so_a_opcao_marcada_ja_e_trabalho() {
        escolha("e1", "codigo_original", forns[0], ["p"])
        abrir()
        apertar("botaoComecarEscolhas")
        wait(60)
        keyClick(Qt.Key_3)
        tryVerify(() => guardado !== "", 4000, "não guardou")
        abrir()
        compare(tela.opcaoMarcada, 2)
        // Marcar não refaz os cartões: o cursor continua no que a pessoa marcou.
        const c = item("opcao1")
        c.forceActiveFocus()
        keyClick(Qt.Key_Space)
        compare(tela.opcaoMarcada, 0)
        verify(item("opcao1") === c && c.activeFocus, "o cartão se refez e o cursor saiu")
        // Gravada, ela não volta a segurar nada.
        keyClick(Qt.Key_Return)
        assentou()
        compare(Object.keys(tela.emAndamento).length, 0)
    }
    function test_rev4_quarta_opcao_pelo_teclado() {
        escolha("e1", "gtin_ambiguo", forns[0], ["p1", "p2", "p3"])
        abrir()
        apertar("botaoComecarEscolhas")
        wait(60)
        compare(tela.opcoesDe(tela.itemEscolha()).length, 4)
        tela.proxima()
        verify(tela.erroEscolha.includes("4"))
        keyClick(Qt.Key_4)
        compare(tela.opcaoMarcada, 3)
    }
    function test_rev4_mesma_descricao_deixa_escolher_qual_das_pecas() {
        escolha("e1", "possivel_duplicata_descricao", forns[0], ["p1", "p2"])
        abrir()
        apertar("botaoComecarEscolhas")
        wait(60)
        const ops = tela.opcoesDe(tela.itemEscolha())
        compare(ops.filter(o => o.acao === "ligar").map(o => o.produtoId), ["p1", "p2"])
        verify(ops[0].titulo.includes("P1") && ops[1].titulo.includes("P2"))
        keyClick(Qt.Key_2)
        compare(tela.emAndamento.e1.produtoId, "p2")
    }
    function test_rev4_barras_ambiguas_sem_candidata_permite_buscar() {
        escolha("e1", "gtin_ambiguo", forns[0], [])
        abrir()
        apertar("botaoComecarEscolhas")
        wait(60)
        const ops = tela.opcoesDe(tela.itemEscolha())
        verify(ops.some(o => o.acao === "buscar"))
        verify(ops.some(o => o.acao === "nova"))
        compare(tela.opcaoMarcada, -1)
    }
    // A opção volta pelo que ela faz: com as candidatas trocadas, a marca não passa para outra peça.
    function test_a_marca_nao_troca_de_peca() {
        escolha("e1", "gtin_ambiguo", forns[0], ["p1", "p2"])
        abrir()
        apertar("botaoComecarEscolhas")
        wait(60)
        keyClick(Qt.Key_2)
        verify(tela.guardarRascunhoAgora())
        espera = espera.map(x => Object.assign({}, x, {candidatos: ["p0", "p1", "p2"]}))
        peca("p0")
        abrir()
        compare(tela.opcoesDe(tela.itemEscolha())[tela.opcaoMarcada].produtoId, "p2", "a marca passou para outra peça")
        verify(tela.guardarRascunhoAgora())
        espera = espera.map(x => Object.assign({}, x, {candidatos: ["p0", "p1"]}))
        abrir()
        compare(tela.opcaoMarcada, -1)
        compare(texto("erroEscolha"), "Os cadastros mudaram, e a opção marcada não vale mais. Escolha de novo.")
    }
    // Outra pessoa resolveu uma de antes: a tela volta à mesma escolha, e não à mesma posição.
    function test_volta_a_mesma_escolha() {
        for (let i = 0; i < 4; ++i) escolha("e" + i, "codigo_original", forns[0], ["p" + i])
        abrir()
        apertar("botaoComecarEscolhas")
        wait(60)
        tela.pular()
        tela.pular()
        wait(40)
        compare(tela.itemEscolha().pendenciaId, "e2")
        verify(tela.guardarRascunhoAgora())
        espera = espera.filter(x => x.id !== "e0")
        abrir()
        compare(tela.itemEscolha().pendenciaId, "e2")
    }
    // A escolha pela metade de um fornecedor segura o trabalho guardado quando a de outro acaba.
    function test_a_metade_de_outro_fornecedor_nao_some() {
        escolha("e1", "codigo_original", forns[0], ["p1"])
        escolha("e2", "codigo_original", forns[1], ["p2"])
        abrir()
        apertar("botaoComecarEscolhas")
        wait(60)
        keyClick(Qt.Key_3)
        keyClick(Qt.Key_Escape)
        tryCompare(tela, "pagina", "triagem")
        wait(60)
        apertar("linhaFornecedor1")
        assentou()
        apertar("botaoComecarEscolhas")
        wait(60)
        keyClick(Qt.Key_1)
        keyClick(Qt.Key_Return)
        assentou()
        compare(espera.length, 1)
        verify(guardado !== "", "o trabalho guardado foi jogado fora")
        verify(tela.guardarRascunhoAgora())
        compare(JSON.parse(guardado).estado.emAndamento.e1.opcao, 2)
    }
    // Um fornecedor acabou com o de outro ainda por decidir. O que a pessoa desmarcou no outro mudou quando o cadastro em
    // lote já rodava: a guarda espera a vez dela, sem dizer que falhou, e o Fim não conta como resolvido o que ficou.
    function test_o_fim_de_um_fornecedor_nao_perde_o_do_outro() {
        nova("n1", forns[0]); nova("n2", forns[0]); nova("n3", forns[1]); nova("n4", forns[1])
        abrir()
        tela.irPara("novas")
        assentou()
        tela.alternar("n3")
        tela.escolherFiltroNovas("f:" + forns[0])
        assentou()
        Api.consultasSuspensas = true
        recusa = {guardar: {ok: false, erro: "Aguarde: o Rustinho ainda está terminando a operação anterior."}}
        Api.chamados = []
        tela.mudou()
        wait(2600)
        const pediu = quantos("trabalho_guardar"), falhou = tela.rascunhoFalhou
        espera = espera.filter(x => x.forn === forns[1])
        recusa = ({})
        Api.consultasSuspensas = false
        tela.carregar("novas")
        assentou()
        tryVerify(() => guardado !== "", 4000, "A_ESCOLHA_DO_OUTRO_SE_PERDEU")
        verify(JSON.parse(guardado).estado.desmarcadas.n3)
        compare([pediu, falhou], [0, false], "FALHOU_EM_VEZ_DE_ESPERAR")
        compare(tela.pagina, "fim")
        compare(texto("tituloFim"), "Pronto: as 2 pendências deste fornecedor foram resolvidas.")
        compare(texto("faltamDeOutros"), "Ainda há 2 de outros fornecedores.")
        apertar("botaoVerOutros")
        assentou()
        compare([tela.pagina, tela.restantes(), tela.marcada("n3"), tela.marcada("n4")], ["triagem", 2, false, true])
        // Sem filtro, o Fim continua contando tudo.
        espera = []
        tela.carregar("novas")
        assentou()
        compare(texto("tituloFim"), "Pronto: as 4 pendências foram resolvidas.")
        verify(!item("faltamDeOutros"))
    }
    // O nome digitado em Peças novas, sem sair do campo.
    function test_nome_digitado() {
        nova("n1", forns[0])
        nova("n2", forns[0])
        abrir()
        apertar("botaoRevisarNovas")
        tryVerify(() => quem() === "caixaLinha0", 3000)
        const campo = item("nomeLinha0")
        campo.forceActiveFocus()
        verify(campo.activeFocus)
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_X)
        const digitado = campo.text
        verify(digitado !== "PECA NOVA n1")
        keyClick(Qt.Key_Escape)
        tryCompare(tela, "pagina", "triagem")
        wait(60)
        apertar("botaoRevisarNovas")
        tryVerify(() => quem() === "nomeLinha0", 3000)
        compare(item("nomeLinha0").text, digitado)
        verify(guardado.includes(digitado), "não foi para o trabalho guardado")
    }

    // ================================================================== Os tamanhos

    readonly property var modos: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]
    function test_tamanho_data() {
        const l = []
        for (const m of modos)
            for (const [x, y] of [[1280, 760], [1366, 768], [1920, 1080], [400, 800], [340, 480]]) l.push({tag: m + "-" + x + "x" + y, modo: m, x: x, y: y})
        return l
    }
    // Nenhum texto passa do lugar dele, sai da tela ou encosta em outro.
    function conferirTextos(onde) {
        const caixas = []
        for (const t of todos(onde, i => typeof i.text === "string" && i.text !== "" && i.contentWidth !== undefined && i.wrapMode !== undefined && aVista(i))) {
            const p = t.mapToItem(tela, 0, 0), v = [p.x, p.y, p.x + t.width, p.y + t.height]
            verify(!t.truncated, "CORTADO " + t.text)
            verify(t.contentWidth <= t.width + 1 && t.contentHeight <= t.height + 1, "VAZOU " + t.text + " " + t.contentWidth + "x" + t.contentHeight + " em " + t.width + "x" + t.height)
            verify(v[0] >= -1 && v[2] <= tela.width + 1, "FORA " + t.text + " " + v)
            for (const [u, outro] of caixas)
                verify(u[2] <= v[0] + 1 || v[2] <= u[0] + 1 || u[3] <= v[1] + 1 || v[3] <= u[1] + 1, "UM_SOBRE_O_OUTRO " + t.text + " / " + outro)
            caixas.push([v, t.text])
        }
        return caixas.length
    }
    function test_tamanho(d) {
        Tema.tema = d.modo
        tamanho(d.x, d.y)
        lojaDaP234()
        abrir()
        wait(120)
        const r = item("rolagemTriagem")
        verify(r.height >= 150, "sobrou pouco para os montes: " + r.height)
        // Abre no alto, mesmo com o cursor num botão mais embaixo; ao andar com o Tab, a página acompanha.
        compare(r.contentY, 0, "ABRIU_ROLADA")
        compare(w.activeFocusItem, item("botaoRevisarNovas"))
        verify(conferirTextos(r) >= 40)
        // Os montes, as listas e o pé: dentro da página, sem um sobre o outro, com a mesma margem da seta.
        const blocos = ["cartaoCertezas", "cartaoNovas", "cartaoEscolhas", "porFornecedor", "porMotivo", "podeParar"].map(item)
        const caixas = blocos.map(b => { const p = b.mapToItem(r.contentItem, 0, 0); return [p.x, p.y, p.x + b.width, p.y + b.height, b.objectName] })
        for (const c of caixas) {
            verify(c[0] >= Tema.medida.margem - 1 && c[2] <= tela.width - Tema.medida.margem + 1, "MARGEM " + c)
            for (const o of caixas) verify(o === c || o[2] <= c[0] || c[2] <= o[0] || o[3] <= c[1] || c[3] <= o[1], "UM_SOBRE_O_OUTRO " + c + " / " + o)
            verify(c[3] <= r.contentHeight, "abaixo do fim da rolagem " + c)
        }
        const seta = todos(tela, i => i.objectName === "setaDeRetorno")[0]
        fuzzyCompare(seta.mapToItem(tela, 0, 0).x, caixas[0][0], 6)
        for (const b of todos(r, i => i.tipo !== undefined && i.altura !== undefined && aVista(i)))
            verify(b.width >= b.implicitWidth - 1 && b.mapToItem(tela, b.width, 0).x <= tela.width, "BOTAO_CORTADO " + b.text)
        // A lista inteira, sem rolagem dentro da rolagem.
        for (const k of ["listaFornecedores", "listaMotivos"]) fuzzyCompare(item(k).height, item(k).contentHeight, 1)
        if (FOTOS !== "") {
            const alto = Math.ceil(r.contentHeight - r.height)
            grabImage(w.contentItem).save(FOTOS + "/" + d.tag + ".png")
            if (alto > 4) {
                r.contentY = alto
                wait(60)
                grabImage(w.contentItem).save(FOTOS + "/" + d.tag + "-fim.png")
            }
        }
    }
    // Com pouca coisa, no tamanho mais comum tudo aparece sem rolar: o que foi feito, e a linha do gerente.
    function test_pouca_coisa_cabe_sem_rolar() {
        tamanho(1280, 760)
        certeza("c1", forns[0], "gtin"); certeza("c2", forns[0], "gtin"); nova("n1", forns[0])
        abrir()
        for (const preparar of [null, () => gerente("g1", forns[0])]) {
            if (preparar) { preparar(); tela.carregar("triagem"); assentou() }
            const r = item("rolagemTriagem")
            for (const k of ["botaoVerFeito"].concat(preparar ? ["botaoDiferencas"] : [])) {
                const b = item(k), y = b.mapToItem(r, 0, 0).y
                verify(y >= 0 && y + b.height <= r.height, "FORA_DA_VISTA " + k + " " + y + " de " + r.height)
            }
            compare(r.contentY, 0)
        }
    }
    // As outras páginas dentro da casca nova: a barra de ações presa embaixo, os botões inteiros e a lista com lugar.
    function test_barra_de_acoes_data() { return test_tamanho_data().filter(d => d.modo === "dely") }
    function test_barra_de_acoes(d) {
        tamanho(d.x, d.y)
        lojaDaP234()
        for (let i = 0; i < 3; ++i) escolha("y" + i, "codigo_original", forns[0], ["z"])
        abrir()
        for (const [pagina, barra, botoes] of [["novas", "barraNovas", ["botaoCadastrar", "botaoDepois"]], ["escolhas", "barraEscolhas", ["botaoProxima", "botaoPular", "botaoAnterior"]]]) {
            tela.indiceEscolha = 1
            tela.irPara(pagina)
            wait(150)
            const c = item(barra + "Cartao"), p = c.mapToItem(tela, 0, 0)
            verify(c.height >= (Tema.baixo ? 40 : 86), pagina + ": " + c.height)
            verify(p.y + c.height <= tela.height && p.x >= 0 && p.x + c.width <= tela.width, "fora da tela")
            conferirTextos(c)
            const l = botoes.map(item)
            for (const b of l) {
                const q = b.mapToItem(c, 0, 0)
                verify(q.x >= 0 && q.x + b.width <= c.width && q.y >= 0 && q.y + b.height <= c.height && b.width >= b.implicitWidth - 1, "BOTAO_CORTADO " + b.text)
            }
            // Larga: a explicação à esquerda e os botões à direita, na mesma linha. Estreita: um embaixo do outro; em Peças novas são
            // duas linhas, a conta com o "Deixar para depois" e, embaixo, o Cadastrar.
            const novas = pagina === "novas"
            const texto = novas ? item("contagemNovas")
                        : todos(c, i => typeof i.text === "string" && i.text.length > 20 && i.wrapMode !== undefined && aVista(i))[0]
            const t = texto.mapToItem(c, 0, 0), b0 = (novas && Tema.estreito ? l[0] : l[l.length - 1]).mapToItem(c, 0, 0)
            if (novas && Tema.estreito) {
                const q = l[1].mapToItem(c, 0, 0)
                verify(q.x >= t.x + texto.width - 1 && q.y + l[1].height <= b0.y + 1, "não são duas linhas")
                compare(new Set(todos(c, i => i.tipo !== undefined && aVista(i)).map(i => i.mapToItem(c, 0, 0).y)).size, 2)
            }
            verify(Tema.estreito ? b0.y >= t.y + texto.height - 1 : b0.x >= t.x + texto.width - 1, "a barra não separou o texto dos botões")
        }
        verify(item("barraEscolhas"))
        tela.irPara("novas")
        wait(100)
        verify(item("listaNovas").height >= 90, "a lista ficou sem lugar: " + item("listaNovas").height)
    }
}
"""


def conferir_texto(raiz):
    """O que só se vê lendo: os 20 s num lugar só, nenhum fundo próprio e nenhum "contorno"."""
    tela = (Path(raiz) / "app/qml/TelaPendenciasXml.qml").read_text(encoding="utf-8")
    codigo = re.sub(r"//.*", "", tela)
    faltas = []
    if len(re.findall(r"\bsegundosPorDecisao\s*:\s*20\b", codigo)) != 1 or len(re.findall(r"(?<![\w.])20\s*/\s*60|\*\s*20\b", codigo)):
        faltas.append("os segundos por decisão não estão num lugar só")
    if re.search(r"tipo:.*\"contorno\"", codigo):
        faltas.append("ainda há botão de contorno")
    if re.search(r"Rectangle\s*\{\s*anchors\.fill:\s*parent;\s*color:\s*Tema\.fundo", codigo):
        faltas.append("a tela ainda pinta o fundo dela")
    for f in faltas:
        print("REPROVADO:", f)
    return 1 if faltas else 0


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(AQUI.parents[1])
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    casos = sys.argv[2:]
    r = bancada.rodar(raiz, CENA.replace("FOTOS", '"' + fotos + '"'), api=API, extras=extras(raiz), casos=casos, tempo=600)
    return max(r, conferir_texto(raiz))


if __name__ == "__main__":
    sys.exit(main())
