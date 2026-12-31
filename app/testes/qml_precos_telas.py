#!/usr/bin/env python3
"""0.9.20: "Acompanhar tabela principal" e o lucro sugerido, nas telas (decisão do proprietário de 20/12/2026).

A ficha da peça, as Configurações e a janelinha "Confira os preços" de verdade, com a senha do gerente e a escolha do
rascunho de verdade. Só o núcleo é simulado (`Sistema.qml`, com as regras de nucleo/src/catalogo/precos.rs que estas
telas usam), e da janela vêm as funções do Main.qml que elas chamam.

  F  a ficha diz o que foi digitado em cada linha, e nada do que a pessoa digitou se perde nem muda em silêncio:
     a tabela mudou com a ficha aberta; uma compra mudou o custo com a ficha aberta; o rascunho e o "Continuar"
     depois de uma queda; a ficha nova com a sugestão mudada; o serviço com o lucro de serviço. Escrever o mesmo preço
     ou o mesmo lucro de novo também é digitar: protege a peça e volta igual em todos esses casos. O mesmo lucro, com o
     mesmo custo, não refaz a conta: um preço escrito à mão não muda em centavos.
  A  o interruptor: desliga ao digitar, devolve e desfaz, religa com a prévia e a senha; desistir não muda nada.
  C  as Configurações: a prévia, a confirmação e a senha; a prévia vencida refeita sem perder o digitado; as tabelas
     mudadas em outro caixa; "Reaplicar uma tabela".
  O  olho fechado, ou pessoa sem acesso a custos: nem lucro, nem sugestão, nem prévia.
  L  a disposição: nada passa da borda dos cartões da ficha, da menor janela à maior, com e sem os avisos, nos 4 temas;
     o preço alto e o nome comprido de uma tabela aparecem inteiros.

    python3 app/testes/qml_precos_telas.py [raiz do projeto] [caso...]
"""

import os
from pathlib import Path
import re
import shutil
import subprocess as sp
import sys
import tempfile

RAIZ = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]).resolve()
APP = RAIZ / "app"

# O que as telas chamam, com o registro dos pedidos; `nucleo(comando, dados)` vem do NUCLEO.
SISTEMA = r"""pragma Singleton
import QtQuick
QtObject {
    id: sis
    signal terminou(int pedido, string resposta)
    signal consultado(string canal, int pedido, string resposta)
    signal guardou(string erro, string pasta)
    signal aberto(string erro)
    property var pedidos: []
    // Uma vez só, antes do comando: o que outro caixa faz nesse meio-tempo.
    property var antesDe: ({})
    property int _numero: 0
    property int _chave: 0
    function anotar_desenho(api) {}
    function abrir_em_segundo_plano() {}
    function fazendo() { return "" }
    function ocupado() { return false }
    function cancelar_aperto(n) {}
    function consultar(canal, c, j) { return 0 }
    function chamar(c, j) {
        const f = antesDe[c]
        if (f) {
            antesDe = Object.assign({}, antesDe, {[c]: null})
            f()
        }
        pedidos.push({c: c, d: JSON.parse(j)})
        return JSON.stringify(nucleo(c, JSON.parse(j)))
    }
    function chamar_demorado(c, j) {
        const n = ++_numero
        Qt.callLater(() => sis.terminou(n, sis.chamar(c, j)))
        return n
    }
    // Outro caixa, ou outra tela: grava sem passar pela tela do teste.
    function outro(c, d) {
        const r = nucleo(c, d.chaveOperacao ? d : Object.assign({chaveOperacao: "outro-" + (++_chave) + "-" + Math.random()}, d))
        if (!r.ok)
            throw new Error("outro caixa, " + c + ": " + JSON.stringify(r))
        return r.dados
    }
    function dos(c) { return pedidos.filter(p => p.c === c).map(p => p.d) }
NUCLEO
}
"""

NUCLEO = r"""
    property var tabelas: []
    property var pecas: ({})
    property var trabalhos: ({})
    property var liberado: null
    property bool gerente: true
    property bool gerenteConfirmado: false
    property int _id: 0

    function zerar() {
        pedidos = []
        antesDe = ({})
        tabelas = [1, 2, 3, 4, 5].map(n => ({numero: n, nome: n === 1 ? "Revenda" : "Tabela " + n,
                                             lucroPadrao: n === 1 ? "100" : "", lucroServico: ""}))
        pecas = ({})
        trabalhos = ({})
        liberado = null
        gerente = true
        gerenteConfirmado = false
        telefone = ""
    }
    function entrarComoCaixa() { gerente = false }

    function ler(t) {
        t = String(t || "").trim()
        return t === "" ? null : Math.round(parseFloat(t.replace(/\./g, "").replace(",", ".")) * 100)
    }
    function dinheiro(c) {
        if (c === null || c === undefined)
            return ""
        const s = (Math.abs(c) / 100).toFixed(2).split(".")
        return (c < 0 ? "-" : "") + s[0].replace(/\B(?=(\d{3})+(?!\d))/g, ".") + "," + s[1]
    }
    function percentual(l) { return l === null || l === undefined ? "" : dinheiro(l).replace(/,?0+$/, "") || "0" }
    function pct(l) {
        if (l === null || l === undefined)
            return ""
        const s = dinheiro(l)
        return s.endsWith(",00") ? s.slice(0, -3) : s.replace(/0$/, "")
    }
    function precoDo(custo, l) { return Math.round(custo * (10000 + l) / 10000) }
    function lucroDo(custo, p) { return custo > 0 && p !== null ? Math.round((p - custo) * 10000 / custo) : null }
    function sugestao(t, servico) { return ler(servico ? t.lucroServico : t.lucroPadrao) }
    function protegida(p) { return p.linhas.some(l => l.protegido) }
    function erro(campo, texto) { return {ok: false, campo: campo, erro: texto} }
    function ok(d) { return {ok: true, dados: d} }

    function vazia() {
        const f = {atualizadoEm: "", atualizadoPor: "", criadoEm: "", criadoPor: "", codigoPrevisto: "1", codigoAviso: "",
                   estoque: "0", estoqueValor: 0, origem: 0, unidade: "UN", tipo: "produto", ativo: true}
        for (const k of ["anpCodigo", "anpDescricao", "categoria", "cest", "codigo", "codigoBarras", "codigoOriginal", "comissao",
                         "csosn", "custo", "descontoMaximo", "estadoPrecos", "estoqueInicial", "estoqueMinimo", "id", "juntadaCom",
                         "local", "marca", "ncm", "nome", "observacoes", "ofertaAte", "ofertaPreco", "peso", "variacao"])
            f[k] = ""
        for (const k of ["aplicacoes", "equivalentes", "fornecedores", "gradeItens", "gtins", "historico", "juntadas"])
            f[k] = []
        for (const k of ["apagada", "fracionada", "monofasico", "ofertaValendo", "precoAberto"])
            f[k] = false
        const fiscal = {importado: false, incentivoFiscal: false}
        for (const k of ["biodiesel", "cide", "cnae", "codif", "codigoMunicipio", "cofinsAliquota", "cofinsCst", "cofinsValor",
                         "glp", "gnImportado", "gnNacional", "ipiAliquota", "ipiCst", "ipiEnquadramento", "ipiSelo",
                         "ipiSeloQuantidade", "ipiValor", "issAliquota", "issExigibilidade", "naturezaReceita", "nbs",
                         "percentualOrigem", "pisAliquota", "pisCst", "pisValor", "servicoCodigo", "servicoDescricao",
                         "temperatura", "ufOrigem", "valorPartida"])
            fiscal[k] = ""
        f.fiscal = fiscal
        f.tributacao = {alerta: "", automatico: true, cfop: "", comSt: null, csosn: "", decidido: false, explicacao: ""}
        return f
    }
    function estado(p) {
        return (gerente ? "c" + p.custo + ":" : "s") + p.tipo + JSON.stringify(p.linhas.map(l => gerente ? l : [l.preco, l.protegido]))
    }
    function fichaDe(p) {
        const f = Object.assign({}, p.ficha)
        f.acompanha = !protegida(p)
        f.estadoPrecos = estado(p)
        f.verCustos = gerente
        f.custo = gerente && p.custo > 0 ? dinheiro(p.custo) : ""
        f.precos = tabelas.map((t, i) => ({tabela: t.numero, nome: t.nome, preco: dinheiro(p.linhas[i].preco),
                                           lucro: gerente ? pct(p.linhas[i].lucro) : "",
                                           lucroSugerido: gerente ? t.lucroPadrao : "",
                                           lucroSugeridoServico: gerente ? t.lucroServico : ""}))
        return f
    }
    function salvarPeca(f) {
        const p = f.id ? pecas[f.id] : null
        const nova = !p
        const antes = p ? p.custo : 0
        const custo = gerente ? ler(f.custo) || 0 : antes
        const eraProtegida = !nova && protegida(p)
        if (!nova && f.estadoPrecos && f.estadoPrecos !== estado(p)) {
            if (custo !== antes || (f.acompanha === false && !eraProtegida) || f.precos.some(l => l.digitado))
                return erro("estadoPrecos", "Os preços desta peça mudaram enquanto a ficha estava aberta. Nada foi gravado: "
                            + "confira os preços de agora e salve de novo.")
            pecas[f.id] = Object.assign({}, p, {ficha: Object.assign({}, p.ficha, {nome: f.nome, marca: f.marca})})
            return ok(fichaDe(pecas[f.id]))
        }
        let digitou = false
        const linhas = []
        for (let i = 0; i < 5; i++) {
            const l = f.precos[i]
            const g = nova ? {preco: null, lucro: null, protegido: false} : p.linhas[i]
            const naFicha = {preco: ler(l.preco), lucro: ler(l.lucro)}
            if (l.digitado === undefined)
                return erro("", "Interno: a linha " + (i + 1) + " não diz o que foi digitado.")
            let r
            if (l.digitado === "preco") {
                r = naFicha.preco === g.preco && custo === antes ? g : {preco: naFicha.preco, lucro: lucroDo(custo, naFicha.preco)}
            } else if (l.digitado === "lucro" && custo === antes && g.preco !== null && naFicha.lucro === g.lucro && naFicha.preco === g.preco) {
                r = g
            } else if (l.digitado === "lucro") {
                r = {preco: custo > 0 ? precoDo(custo, naFicha.lucro) : naFicha.preco, lucro: naFicha.lucro}
                if (naFicha.preco !== null && naFicha.preco !== r.preco)
                    return erro("lucro" + (i + 1), "O lucro e o preço desta tabela não combinam.")
            } else if (nova) {
                r = custo > 0 && naFicha.lucro !== null ? {preco: precoDo(custo, naFicha.lucro), lucro: naFicha.lucro}
                                                        : {preco: null, lucro: null}
            } else {
                r = custo === antes ? g
                  : custo > 0 && g.lucro !== null ? {preco: precoDo(custo, g.lucro), lucro: g.lucro}
                  : {preco: g.preco, lucro: lucroDo(custo, g.preco)}
            }
            if (!l.digitado && naFicha.preco !== null && naFicha.preco !== r.preco)
                return erro("preco" + (i + 1), "O lucro e o preço desta tabela não combinam.")
            digitou = digitou || !!l.digitado
            linhas.push({preco: r.preco, lucro: r.lucro})
        }
        if (!digitou && f.acompanha === true && eraProtegida)
            return erro("acompanha", "Para a peça voltar a acompanhar a tabela principal, confira antes os preços que mudam.")
        if (!f.precoAberto && linhas[0].preco === null)
            return erro("preco1", "Informe o preço de revenda.")
        const proteger = digitou || eraProtegida || f.acompanha === false
        const id = f.id || "p" + (++_id)
        pecas[id] = {id: id, custo: custo, tipo: f.tipo, linhas: linhas.map(l => ({preco: l.preco, lucro: l.lucro, protegido: proteger})),
                     ficha: Object.assign(vazia(), f, {id: id, codigo: f.codigo || String(_id), atualizadoEm: "2026-12-23T10:00:00Z"})}
        return ok(fichaDe(pecas[id]))
    }

    // O que muda: {acao: "mudar", tabelas} | {acao: "reaplicar", tabela, servico} | {acao: "acompanhar", produtoId}.
    function plano(e) {
        const lucros = []
        const novas = e.acao === "mudar" ? e.tabelas : tabelas
        for (const t of tabelas) {
            const n = novas.find(x => x.numero === t.numero) || t
            for (const servico of [false, true]) {
                const a = sugestao(t, servico)
                const d = sugestao(n, servico)
                if (e.acao === "mudar" ? a !== d : e.acao === "reaplicar" && e.tabela === t.numero && !!e.servico === servico)
                    lucros.push({tabela: t.numero, nome: t.nome, servico: servico, antes: pct(a), depois: pct(d)})
            }
        }
        const de = {mudadasAMao: 0, precoAberto: 0, semCusto: 0, juntadas: 0, apagadas: 0, acimaDoLimite: 0}
        const mudancas = []
        const grava = []
        let examinadas = 0
        for (const id of Object.keys(pecas)) {
            const p = pecas[id]
            const servico = p.tipo === "servico"
            if (e.acao === "acompanhar" ? id !== e.produtoId : !lucros.some(l => l.servico === servico))
                continue
            examinadas++
            if (e.acao !== "acompanhar" && protegida(p)) { de.mudadasAMao++; continue }
            if (p.ficha.precoAberto) { de.precoAberto++; if (e.acao !== "acompanhar") continue }
            else if (p.custo <= 0) { de.semCusto++; if (e.acao !== "acompanhar") continue }
            for (const t of e.acao === "acompanhar" ? tabelas : novas.filter(x => lucros.some(l => l.tabela === x.numero && l.servico === servico))) {
                const l = p.linhas[t.numero - 1]
                const s = sugestao(t, servico)
                const muda = s !== null && p.custo > 0 && !p.ficha.precoAberto
                const preco = muda ? precoDo(p.custo, s) : l.preco
                if (e.acao === "acompanhar" || preco !== l.preco || (muda && s !== l.lucro))
                    grava.push({id: id, i: t.numero - 1, preco: preco, lucro: muda ? s : l.lucro})
                if (preco !== l.preco)
                    mudancas.push({produtoId: id, codigo: p.ficha.codigo, nome: p.ficha.nome, tabela: t.numero, nomeTabela: t.nome,
                                   antes: dinheiro(l.preco), depois: dinheiro(preco)})
            }
        }
        const pecasNovas = new Set(mudancas.map(m => m.produtoId)).size
        return {grava: grava, dados: {previa: JSON.stringify([lucros, grava, pecas]), lucros: lucros, examinadas: examinadas,
                                      precisaConfirmar: grava.length > 0 || (e.acao === "mudar" && lucros.length > 0),
                                      alcancadas: new Set(grava.map(g => g.id)).size, pecasComPrecoNovo: pecasNovas,
                                      precosNovos: mudancas.length, deFora: de, mudancas: mudancas.slice(0, 200)}}
    }
    function aplicar(e) {
        for (const g of plano(e).grava) {
            const p = JSON.parse(JSON.stringify(pecas[g.id]))
            p.linhas[g.i] = {preco: g.preco, lucro: g.lucro, protegido: false}
            pecas[g.id] = p
        }
    }
    // Falta conferir, a prévia venceu ou falta a senha para este pedido exato.
    function recusaDosPrecos(c, d, p, previa) {
        if (!p.dados.precisaConfirmar)
            return null
        if (previa !== p.dados.previa)
            return erro("previaPrecos", previa ? "Os preços ou as tabelas mudaram depois da conferência. Nada foi gravado: "
                        + "confira de novo antes de confirmar." : "Confira o que muda nos preços antes de confirmar.")
        if (!gerenteConfirmado && liberado !== c + JSON.stringify(d))
            return erro("precos", "Mudar estes preços pede a senha de um gerente.")
        liberado = null
        return null
    }

    function nucleo(c, d) {
        switch (c) {
        case "produto_novo":
            return ok(Object.assign(vazia(), {acompanha: true, verCustos: gerente, precos: tabelas.map(t => (
                {tabela: t.numero, nome: t.nome, preco: "", lucro: gerente ? t.lucroPadrao : "",
                 lucroSugerido: gerente ? t.lucroPadrao : "", lucroSugeridoServico: gerente ? t.lucroServico : ""}))}))
        case "produto_abrir":
            return pecas[d.id] ? ok(fichaDe(pecas[d.id])) : erro("", "Peça não encontrada.")
        case "produto_salvar":
            return salvarPeca(d)
        case "produto_sugestoes":
            return ok({marcas: [], categorias: [], montadoras: [], modelos: [], locais: [], unidades: [], origens: [],
                       csosns: [{texto: "Automático", valor: ""}]})
        case "preco_calcular": {
            const custo = ler(d.custo) || 0
            const l = ler(d.lucro)
            const p = ler(d.preco)
            const peloPreco = () => ok({lucro: custo > 0 && p ? pct(lucroDo(custo, p)) : d.lucro, preco: d.preco})
            const peloLucro = () => ok({lucro: d.lucro, preco: custo > 0 && l !== null ? dinheiro(precoDo(custo, l)) : d.preco})
            return d.de === "preco" || (d.de !== "lucro" && l === null) ? peloPreco() : peloLucro()
        }
        case "numero_formatar": {
            const v = ler(d.texto)
            return v === null || isNaN(v) ? ok({texto: d.texto})
                 : ok({texto: d.tipo === "dinheiro" ? dinheiro(v) : d.tipo === "percentual" ? pct(v) : d.texto})
        }
        case "precos_previa":
            return gerente ? ok(plano(d).dados) : erro("", "Só quem vê custos e lucros confere estes preços.")
        case "precos_aplicar": {
            if (d.acao === "acompanhar" && !protegida(pecas[d.produtoId]))
                return erro("acompanha", "Esta peça já acompanha a tabela principal.")
            const r = recusaDosPrecos(c, d, plano(d), d.previa)
            if (r)
                return r
            aplicar(d)
            return ok(null)
        }
        case "gerente_liberar":
            if (d.senha !== "12345678")
                return erro("senha", "Senha errada.")
            liberado = d.comando + JSON.stringify(d.dados)
            return ok(null)
        case "config_ler":
            return ok({loja: "Loja", caixa: "Caixa 1", cnpj: "", crediarioCarencia: "", crediarioJuros: "", crediarioMulta: "",
                       dados: "", dispositivo: "x", endereco: "", imprimirDireto: false, imprimirLocal: false,
                       orcamentoValidade: "7", pecas: 0, rodapeOrcamento: "", rodapeOs: "", rodapeVenda: "",
                       telefone: telefone, uf: "", ufs: ["SP"], versao: "x", verLucro: gerente,
                       tabelas: tabelas.map(t => Object.assign({}, t, gerente ? {} : {lucroPadrao: "", lucroServico: ""}))})
        case "config_salvar": {
            const e = {acao: "mudar", tabelas: d.tabelas}
            const r = recusaDosPrecos(c, d, plano(e), d.previaPrecos)
            if (r)
                return r
            aplicar(e)
            tabelas = tabelas.map(t => Object.assign({}, t, d.tabelas.find(x => x.numero === t.numero)))
            telefone = d.telefone
            return ok(null)
        }
        case "trabalho_guardar": {
            const id = d.id || "t" + (++_id)
            trabalhos[id] = d.estado
            return ok({id: id, guardadoHora: "10:00"})
        }
        case "trabalho_abrir":
            return ok({estado: trabalhos[d.id], resumo: {id: d.id, atualizadoTexto: "hoje"}})
        case "trabalho_concluir": case "trabalho_descartar":
            delete trabalhos[d.id]
            return ok(null)
        case "permissao":
            return ok({pode: gerente, gerente: gerente})
        }
        return erro("", "Simulado: " + c)
    }
    property string telefone: ""
"""

TESTE = r"""import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

Item {
    id: raiz
    width: 200
    height: 200

    // A janela, com as funções do Main.qml que estas telas chamam.
    Component {
        id: janelaC
        ApplicationWindow {
            id: janela
            width: raiz.larguraDaJanela
            height: 900
            visible: true
            // Os testes de senha simulam uma operadora com acesso aos custos.
            property var estado: ({usuario: {nome: "Ana", gerente: Sistema.gerenteConfirmado}})
            property var avisos: []
            property bool retornandoDeF11: false
            property var guiaAtiva: null
            property var validacaoAtiva: null
            property var janelinhasAbertas: []
            property bool textosDaTela: false
            readonly property alias pilha: pilha
            readonly property alias senhaDaJanela: pedirGerente
            readonly property alias escolha: escolhaDoRascunho
            readonly property var nomesDasAcoes: ({configuracoes: "Configurações da loja"})
            function avisar(t, k) { avisos.push({texto: t, tipo: k || "info"}) }
            function confirmar(titulo, texto, botao, depois) {}
            function iniciarValidacaoProgressiva(t, f) { return false }
            function reavaliarValidacaoProgressiva() {}
            function encerrarValidacaoProgressiva(t) {}
            function atualizarEstado() {}
            function rolarAteItem(r, i, m, f) { if (f) f() }
            function voltar() { pilha.pop() }
            function abrir() {}
            MAIN
            StackView { id: pilha; anchors.fill: parent }
            PedirGerente { id: pedirGerente }
            EscolhaDoRascunho { id: escolhaDoRascunho }
            Component.onCompleted: ServicosDaTela.registrar(janela)
            Component.onDestruction: ServicosDaTela.desregistrar(janela)
        }
    }
    property int larguraDaJanela: 1300
    Component { id: pecaC; TelaPeca {} }
    Component { id: configC; TelaConfiguracoes { secao: "vendas" } }

    TestCase {
        name: "precosNasTelas"
        when: windowShown
        property var j: null

        function init() {
            Tema.oculto = false
            Sistema.zerar()
            j = createTemporaryObject(janelaC, raiz)
            verify(!!j, "a janela não abriu")
            tryVerify(() => ServicosDaTela.disponivel)
        }
        function cleanup() {
            Tema.oculto = false
            j.pilha.clear(StackView.Immediate)
            ServicosDaTela.desregistrar(j)
            j.close()
        }

        // ---------- Achar e usar os controles ----------
        function achar(it, teste) {
            if (!it)
                return null
            if (teste(it))
                return it
            for (const lista of [it.children, it.contentItem ? [it.contentItem] : []])
                for (let i = 0; i < lista.length; ++i) {
                    const r = achar(lista[i], teste)
                    if (r)
                        return r
                }
            return null
        }
        function chamado(nome, onde) { return achar(onde || j.pilha.currentItem, x => x.objectName === nome) }
        function painel(nome) {
            // As janelinhas ficam na camada de cima da janela.
            const t = j.pilha.currentItem
            for (const lista of [t.data, t.resources])
                for (let i = 0; i < lista.length; ++i)
                    if (lista[i] && lista[i].objectName === nome)
                        return lista[i]
            return null
        }
        function linha(n) { return achar(j.pilha.currentItem, x => x.tabela === n && x.campoPreco !== undefined) }
        function campo(rotulo) { return achar(j.pilha.currentItem, x => x.rotulo === rotulo && x.editado !== undefined && x.entrada !== undefined) }
        function campoNome() { return achar(j.pilha.currentItem, x => x.rotulo !== undefined && /^Nome d/.test(x.rotulo) && x.entrada !== undefined) }
        // Digita como a pessoa: o campo com o foco, tudo selecionado, e o texto por cima.
        function digitar(c, texto) {
            verify(!!c, "o campo não apareceu")
            if (!c.visible && /^Nome d/.test(c.rotulo)) j.pilha.currentItem.mudarVista("principal")
            c.entrada.forceActiveFocus()
            c.entrada.selectAll()
            c.entrada.remove(c.entrada.selectionStart, c.entrada.selectionEnd)
            c.entrada.textEdited()
            for (const letra of texto) {
                if (letra.charCodeAt(0) < 128) {
                    keyClick(letra)
                } else {  // o teste do Qt só tem as teclas sem acento
                    c.entrada.insert(c.entrada.cursorPosition, letra)
                    c.entrada.textEdited()
                }
            }
            tryCompare(c, "texto", texto)
        }
        function sair() { j.pilha.currentItem.forceActiveFocus() }
        function textos(it, out) {
            if (!it || it.visible === false)
                return out
            if (typeof it.text === "string" && it.text !== "")
                out.push(it.text)
            if (it.contentItem && it.children !== undefined && Array.prototype.indexOf.call(it.children, it.contentItem) < 0)
                textos(it.contentItem, out)
            for (let i = 0; i < (it.children || []).length; ++i)
                textos(it.children[i], out)
            return out
        }
        function escrito(it) { return textos(it, []).join("\n") }
        function ultimoAviso() { return j.avisos.length ? j.avisos[j.avisos.length - 1].texto : "" }
        function ultimo(comando) {
            const l = Sistema.dos(comando)
            verify(l.length > 0, "nenhum pedido " + comando)
            return l[l.length - 1]
        }
        function digitados(d) { return d.precos.map(p => p.digitado) }
        function senha(p, texto) {
            tryVerify(() => p.opened, 3000, "a senha do gerente não foi pedida")
            const c = achar(p.contentItem, x => x.rotulo === "Senha do gerente" && x.entrada !== undefined)
            c.texto = texto || "12345678"
            p.liberar()
        }
        function dentroDaPrevia(p, teste) {
            for (const lista of [p.contentData, p.contentItem.data])
                for (let i = 0; lista && i < lista.length; ++i)
                    if (lista[i] && teste(lista[i]))
                        return lista[i]
            return null
        }
        function senhaDaPrevia(p) { return dentroDaPrevia(p, x => typeof x.paraChamada === "function") }

        // ---------- A loja ----------
        function cadastrar(nome, dados) {
            const f = Object.assign(Sistema.outro("produto_novo", {}), {nome: nome}, dados || {})
            f.precos = f.precos.map(p => {
                const novo = Object.assign({}, p, {digitado: ""}, (dados && dados.linhas || {})[p.tabela] || {})
                return novo
            })
            delete f.linhas
            f.trabalhoId = ""
            return Sistema.outro("produto_salvar", f).id
        }
        function daLoja(id) { return Sistema.outro("produto_abrir", {id: id}) }
        function mudarTabela(tabela, campo, valor) {
            const c = Sistema.outro("config_ler", {})
            c.tabelas[tabela - 1][campo] = valor
            c.previaPrecos = Sistema.outro("precos_previa", {acao: "mudar", tabelas: c.tabelas}).previa
            c.chaveOperacao = "tabela-" + Math.random()
            Sistema.outro("gerente_liberar", {senha: "12345678", comando: "config_salvar", dados: c})
            Sistema.outro("config_salvar", c)
        }
        // O custo muda e os preços seguem o lucro gravado, como na compra que atualiza os preços.
        function compra(id, custo) {
            const f = daLoja(id)
            f.custo = custo
            f.trabalhoId = ""
            f.precos = f.precos.map(p => Object.assign({}, p, {digitado: "", preco: ""}))
            Sistema.outro("produto_salvar", f)
        }
        function abrirPeca(id, mais) {
            j.pilha.push(pecaC, Object.assign({produtoId: id || ""}, mais || {}), StackView.Immediate)
            const t = j.pilha.currentItem
            tryVerify(() => !!t.ficha, 3000, "a ficha não abriu: " + ultimoAviso())
            waitForRendering(t)
            Sistema.pedidos = []
            return t
        }
        function abrirConfiguracoes() {
            j.pilha.push(configC, {}, StackView.Immediate)
            const t = j.pilha.currentItem
            tryVerify(() => !!t.config, 3000, "as Configurações não abriram: " + ultimoAviso())
            waitForRendering(t)
            Sistema.pedidos = []
            return t
        }
        function lucroDaTabela(n, servico) {
            const nome = servico ? "campoLucroServico" : "campoLucroTabela"
            const l = achar(j.pilha.currentItem, x => x.numero === n && x.nomeTexto !== undefined)
            return achar(l, x => x.objectName === nome)
        }

        // ---------- F: a ficha ----------
        function test_f1_cada_linha_diz_o_que_foi_digitado() {
            const id = cadastrar("Filtro", {custo: "10"})
            const t = abrirPeca(id)
            digitar(campoNome(), "Filtro de ar")
            t.salvar()
            compare(ultimoAviso(), "Alterações salvas.")
            let d = ultimo("produto_salvar")
            compare(digitados(d), ["", "", "", "", ""])
            compare(d.acompanha, true)
            verify(d.estadoPrecos !== "", "a ficha manda a referência dos preços")

            digitar(linha(1).campoPreco, "25")
            compare(t.acompanha, false)
            t.salvar()
            d = ultimo("produto_salvar")
            compare(digitados(d), ["preco", "", "", "", ""])
            compare(d.acompanha, false)
            compare(daLoja(id).precos[0].preco, "25,00")
            compare(daLoja(id).precos[0].lucro, "150")
            compare(daLoja(id).acompanha, false)

            t.mostrarOutros = true
            digitar(linha(2).campoLucro, "30")
            t.salvar()
            compare(digitados(ultimo("produto_salvar")), ["", "lucro", "", "", ""], "o preço já salvo não é digitado de novo")
            compare(daLoja(id).precos[1].preco, "13,00")
        }

        // Os dois casos da revisão. A pessoa é avisada, e nada do que digitou se perde.
        function test_f2_a_tabela_mudou_com_a_ficha_aberta() {
            const id = cadastrar("Filtro", {custo: "10"})
            const t = abrirPeca(id)
            digitar(campoNome(), "Filtro de ar")
            t.mostrarOutros = true
            digitar(linha(2).campoPreco, "17")
            mudarTabela(1, "lucroPadrao", "80")

            t.salvar()
            compare(daLoja(id).nome, "Filtro", "nada foi gravado")
            verify(/preços desta peça mudaram/.test(ultimoAviso()), "a pessoa é avisada: " + ultimoAviso())
            compare(linha(1).precoTexto, "18,00", "a ficha mostra o preço de agora")
            compare(linha(2).precoTexto, "17", "o preço digitado continua")
            compare(campoNome().texto, "Filtro de ar", "o nome digitado continua")
            compare(t.acompanha, false)
            const nota = chamado("precosQueMudaram")
            verify(nota.visible && nota.text.indexOf("Revenda: R$ 20,00 → R$ 18,00") >= 0, "o que mudou fica à vista: " + nota.text)

            t.salvar()
            compare(ultimoAviso(), "Alterações salvas.")
            const p = daLoja(id)
            compare([p.nome, p.precos[0].preco, p.precos[1].preco, p.acompanha], ["Filtro de ar", "18,00", "17,00", false])
            verify(!chamado("precosQueMudaram").visible)
        }

        function test_f3_a_compra_mudou_o_custo_com_a_ficha_aberta() {
            const id = cadastrar("Filtro", {custo: "10"})
            const t = abrirPeca(id)
            digitar(linha(1).campoPreco, "25")
            compare(linha(1).lucroTexto, "150")
            compra(id, "20")

            t.salvar()
            compare(daLoja(id).precos[0].preco, "40,00", "nada foi gravado")
            verify(/preços desta peça mudaram/.test(ultimoAviso()), ultimoAviso())
            compare(campo("Custo").texto, "20,00", "o custo de agora")
            compare(linha(1).precoTexto, "25", "o preço digitado continua")
            compare(linha(1).lucroTexto, "25", "com o lucro sobre o custo de agora")
            const nota = chamado("precosQueMudaram")
            verify(nota.visible && nota.text.indexOf("Custo: R$ 10,00 → R$ 20,00") >= 0
                   && nota.text.indexOf("Revenda: R$ 20,00 → R$ 40,00") >= 0, nota.text)

            t.salvar()
            const p = daLoja(id)
            compare([p.custo, p.precos[0].preco, p.precos[0].lucro, p.acompanha], ["20,00", "25,00", "25", false])
        }

        function test_f4_salvar_outra_coisa_nao_desfaz_a_mudanca_e_avisa() {
            const id = cadastrar("Filtro", {custo: "10"})
            const t = abrirPeca(id)
            digitar(campoNome(), "Filtro de ar")
            mudarTabela(1, "lucroPadrao", "80")
            t.salvar()
            const p = daLoja(id)
            compare([p.nome, p.precos[0].preco, p.acompanha], ["Filtro de ar", "18,00", true])
            compare(ultimoAviso(), "Alterações salvas. Os preços já tinham mudado no cadastro: confira.")
            compare(linha(1).precoTexto, "18,00")
            verify(chamado("precosQueMudaram").visible)
        }

        function test_f5_o_preco_digitado_nao_muda_com_o_custo() {
            const id = cadastrar("Filtro", {custo: "10"})
            const t = abrirPeca(id)
            digitar(campo("Custo"), "20")
            compare(linha(1).precoTexto, "40,00", "ninguém mexeu no preço: segue o lucro da tabela")
            compare(t.acompanha, true, "mudar o custo não desliga")
            digitar(linha(1).campoPreco, "33")
            digitar(campo("Custo"), "30")
            compare(linha(1).precoTexto, "33,00")
            compare(linha(1).lucroTexto, "10")
            digitar(linha(1).campoLucro, "50")
            compare(linha(1).precoTexto, "45,00")
            digitar(campo("Custo"), "40")
            compare([linha(1).lucroTexto, linha(1).precoTexto], ["50", "60,00"])
            t.salvar()
            const p = daLoja(id)
            compare([p.custo, p.precos[0].lucro, p.precos[0].preco], ["40,00", "50", "60,00"])
        }

        // Um rascunho guardado, ou o "Continuar" depois de uma queda: o que mudou no cadastro nesse meio-tempo entra, e o
        // que a pessoa digitou volta.
        // `versaoAnterior`: o rascunho de antes de a ficha dizer o que foi digitado.
        function retomar(id, digitarNaFicha, nesseTempo, versaoAnterior) {
            const t = abrirPeca(id)
            digitarNaFicha(t)
            verify(t.guardarRascunhoAgora(true), "o rascunho não foi guardado")
            const guardado = ultimo("trabalho_guardar")
            const r = Api.chamar("trabalho_guardar", Object.assign({}, guardado, {id: t.rascunhoId, chaveOperacao: "x" + Math.random()}))
            verify(r.ok, JSON.stringify(r))
            j.pilha.clear(StackView.Immediate)
            nesseTempo()
            // O núcleo devolve o estado como o recebeu, com as chaves em outra ordem.
            const estado = JSON.parse(JSON.stringify(guardado.estado))
            for (const f of versaoAnterior ? [estado.ficha, estado.base] : []) {
                delete f.acompanha
                delete f.estadoPrecos
                f.precos.forEach(p => delete p.digitado)
            }
            return abrirPeca(id, {rascunhoRecuperado: {estado: estado, resumo: {id: r.dados.id, atualizadoTexto: "hoje"}}})
        }

        function test_f6_rascunho_com_a_tabela_mudada() {
            const id = cadastrar("Filtro", {custo: "10"})
            const t = retomar(id, t => digitar(campoNome(), "Filtro de ar"), () => mudarTabela(1, "lucroPadrao", "80"))
            compare(campoNome().texto, "Filtro de ar")
            compare(linha(1).precoTexto, "18,00", "o preço em que ninguém mexeu é o de agora")
            compare(t.acompanha, true)
            verify(chamado("precosQueMudaram").visible, "a pessoa vê que o preço mudou")
            t.salvar()
            const p = daLoja(id)
            compare([p.nome, p.precos[0].preco, p.acompanha], ["Filtro de ar", "18,00", true])
        }

        function test_f7_rascunho_com_preco_digitado_e_o_cadastro_mudado() {
            for (const lado of ["anotado", "agora"]) {
                const id = cadastrar("Filtro " + lado, {custo: "10"})
                const t = retomar(id, t => digitar(linha(1).campoPreco, "25"), () => compra(id, "20"))
                tryVerify(() => j.escolha.opened, 3000, "o preço mudou dos dois lados: a pessoa escolhe")
                compare(j.escolha.conflitos.map(c => c.chave), ["precos"])
                wait(0)
                j.escolha.marcar("precos", lado)
                mouseClick(achar(j.escolha.contentItem, x => x.objectName === "escolhaDoRascunhoContinuar"))
                tryVerify(() => !j.escolha.visible)
                compare(campo("Custo").texto, "20,00")
                compare(linha(1).precoTexto, lado === "agora" ? "40,00" : "25")
                compare(t.acompanha, lado === "agora")
                if (lado === "anotado") {
                    t.salvar()
                    const p = daLoja(id)
                    compare([p.custo, p.precos[0].preco, p.acompanha], ["20,00", "25,00", false])
                }
                wait(0)
                j.pilha.clear(StackView.Immediate)
            }
        }

        function test_f8_rascunho_de_peca_nova_com_a_sugestao_mudada() {
            const t = retomar("", t => {
                digitar(campoNome(), "Correia")
                digitar(campo("Custo"), "10")
                t.mostrarOutros = true
                digitar(linha(2).campoPreco, "17")
            }, () => mudarTabela(1, "lucroPadrao", "80"))
            compare([linha(1).lucroTexto, linha(1).precoTexto], ["80", "18,00"], "a sugestão de agora")
            compare(linha(2).precoTexto, "17", "o digitado volta")
            verify(chamado("precosQueMudaram").visible)
            t.salvar()
            const p = daLoja(t.produtoId)
            compare([p.nome, p.precos[0].preco, p.precos[1].preco, p.acompanha], ["Correia", "18,00", "17,00", false])
        }

        function test_f9_peca_nova_com_a_sugestao_mudada_confere_antes() {
            const t = abrirPeca("")
            compare(t.acompanha, true, "a peça nova vem acompanhando")
            digitar(campoNome(), "Correia")
            digitar(campo("Custo"), "10")
            compare(linha(1).precoTexto, "20,00")
            mudarTabela(1, "lucroPadrao", "80")
            t.salvar()
            compare(Sistema.dos("produto_salvar").length, 0, "nada foi gravado com um preço que a pessoa não viu")
            compare(linha(1).precoTexto, "18,00")
            verify(/preços mudaram enquanto/.test(ultimoAviso()), ultimoAviso())
            t.salvar()
            const p = daLoja(t.produtoId)
            compare([p.precos[0].preco, p.acompanha], ["18,00", true])
        }

        function test_f10_o_servico_usa_o_lucro_de_servico() {
            mudarTabela(1, "lucroServico", "50")
            const t = abrirPeca("")
            digitar(campoNome(), "Troca de óleo")
            digitar(campo("Custo"), "10")
            compare(linha(1).precoTexto, "20,00")
            const pilulas = achar(t, x => x.escolhido !== undefined && x.modelo !== undefined
                                          && JSON.stringify(x.modelo).indexOf("Serviço (sem estoque)") >= 0)
            verify(!!pilulas, "a escolha entre peça e serviço")
            pilulas.escolhido("servico")
            compare([linha(1).lucroTexto, linha(1).precoTexto], ["50", "15,00"])
            compare(t.acompanha, true)
            pilulas.escolhido("produto")
            compare(linha(1).precoTexto, "20,00")
            pilulas.escolhido("servico")
            t.salvar()
            const p = daLoja(t.produtoId)
            compare([p.tipo, p.precos[0].preco, p.precos[0].lucro, p.acompanha], ["servico", "15,00", "50", true])
        }

        // Escrever o mesmo valor de novo é digitar (regra do proprietário): a tabela não mexe mais nesta peça.
        function test_f11_repetir_o_mesmo_valor_protege() {
            for (const nova of [false, true])
                for (const [qual, texto] of [["campoPreco", "20,00"], ["campoPreco", "20"], ["campoLucro", "100"], ["campoLucro", "100,0"]]) {
                    const caso = (nova ? "peça nova, " : "peça cadastrada, ") + qual + " " + texto
                    Sistema.zerar()
                    const t = abrirPeca(nova ? "" : cadastrar("Filtro", {custo: "10"}))
                    digitar(campoNome(), "Filtro de ar")
                    if (nova)
                        digitar(campo("Custo"), "10")
                    compare([linha(1).lucroTexto, linha(1).precoTexto, marca().checked], ["100", "20,00", true], caso)
                    digitar(linha(1)[qual], texto)
                    compare([marca().checked, t.alterado], [false, true], caso)
                    t.salvar()
                    const d = ultimo("produto_salvar")
                    // Na peça cadastrada, o lucro repetido mantém o preço: é ele que vai como digitado.
                    compare([digitados(d)[0], d.acompanha], [nova && qual === "campoLucro" ? "lucro" : "preco", false], caso)
                    const id = t.produtoId
                    compare(daLoja(id).acompanha, false, caso)
                    mudarTabela(1, "lucroPadrao", "80")
                    compare([daLoja(id).precos[0].preco, daLoja(id).precos[0].lucro], ["20,00", "100"], caso + ": a tabela mexeu nela")
                    j.pilha.clear(StackView.Immediate)
                }
        }

        // O preço digitado era igual ao da ficha, e o cadastro mudou antes de salvar: ele não dá lugar ao novo em silêncio.
        function test_f12_o_mesmo_preco_digitado_e_o_cadastro_mudado() {
            for (const compraNoMeio of [false, true]) {
                Sistema.zerar()
                const id = cadastrar("Filtro", {custo: "10"})
                const t = abrirPeca(id)
                digitar(linha(1).campoPreco, "20,00")
                digitar(campoNome(), "Filtro de ar")
                if (compraNoMeio)
                    compra(id, "15")
                else
                    mudarTabela(1, "lucroPadrao", "80")
                const agora = compraNoMeio ? "R$ 30,00" : "R$ 18,00"
                t.salvar()
                compare(daLoja(id).nome, "Filtro", "nada foi gravado antes de a pessoa conferir")
                verify(/preços desta peça mudaram/.test(ultimoAviso()), ultimoAviso())
                compare([linha(1).precoTexto, campoNome().texto, marca().checked], ["20,00", "Filtro de ar", false])
                const nota = chamado("precosQueMudaram")
                verify(nota.visible && nota.text.indexOf("Revenda: R$ 20,00 → " + agora) >= 0, nota.text)
                t.salvar()
                const p = daLoja(id)
                compare([p.nome, p.custo, p.precos[0].preco, p.acompanha],
                        ["Filtro de ar", compraNoMeio ? "15,00" : "10,00", "20,00", false])
                j.pilha.clear(StackView.Immediate)
            }
        }

        function test_f13_rascunho_com_o_mesmo_preco_digitado() {
            const id = cadastrar("Filtro", {custo: "10"})
            const t = retomar(id, t => digitar(linha(1).campoPreco, "20,00"), () => mudarTabela(1, "lucroPadrao", "80"))
            tryVerify(() => j.escolha.opened, 3000, "o preço digitado e o da tabela são outros: a pessoa escolhe")
            compare(j.escolha.conflitos.map(c => c.chave), ["precos"])
            wait(0)
            j.escolha.marcar("precos", "anotado")
            mouseClick(achar(j.escolha.contentItem, x => x.objectName === "escolhaDoRascunhoContinuar"))
            tryVerify(() => !j.escolha.visible)
            wait(0)
            compare([linha(1).precoTexto, t.acompanha], ["20,00", false])
            t.salvar()
            compare([daLoja(id).precos[0].preco, daLoja(id).acompanha], ["20,00", false])
        }

        // F2 com o foco ainda no campo: a mesma quantia escrita de outro jeito não é uma mudança das tabelas.
        function test_f14_peca_nova_salva_com_o_foco_no_preco() {
            for (const [custo, qual, texto, preco] of [["10", "campoPreco", "20", "20,00"], ["10", "campoLucro", "100,0", "20,00"],
                                                       ["1000", "campoPreco", "2000", "2.000,00"]]) {
                const t = abrirPeca("")
                digitar(campoNome(), "Correia")
                digitar(campo("Custo"), custo)
                digitar(linha(1)[qual], texto)
                keyClick(Qt.Key_F2)
                tryVerify(() => Sistema.dos("produto_salvar").length === 1, 1000, texto + ": não salvou, e avisou: " + ultimoAviso())
                compare(ultimoAviso(), "Peça cadastrada.")
                compare([daLoja(t.produtoId).precos[0].preco, daLoja(t.produtoId).acompanha], [preco, false])
                j.pilha.clear(StackView.Immediate)
            }
            // A sugestão mudou só onde a pessoa escreveu o preço dela: nada do que ela vê muda, e nada a segura.
            const t = abrirPeca("")
            digitar(campoNome(), "Correia")
            digitar(campo("Custo"), "10")
            digitar(linha(1).campoPreco, "20")
            mudarTabela(1, "lucroPadrao", "80")
            t.salvar()
            compare(ultimoAviso(), "Peça cadastrada.")
            compare(daLoja(t.produtoId).precos[0].preco, "20,00")
        }

        // O rascunho que não anotou o que foi digitado: o que está diferente é da pessoa, e o resto segue o cadastro.
        function test_f15_rascunho_da_versao_anterior() {
            const id = cadastrar("Filtro", {custo: "10"})
            let t = retomar(id, t => { digitar(campoNome(), "Filtro de ar"); digitar(linha(1).campoPreco, "25") }, () => {}, true)
            compare([campoNome().texto, linha(1).precoTexto, t.acompanha], ["Filtro de ar", "25", false])
            compare(digitados(t.coletar()), ["preco", "", "", "", ""])
            t.salvar()
            compare([daLoja(id).precos[0].preco, daLoja(id).acompanha], ["25,00", false])
            j.pilha.clear(StackView.Immediate)

            const outra = cadastrar("Vela", {custo: "10"})
            t = retomar(outra, t => digitar(campoNome(), "Vela nova"), () => mudarTabela(1, "lucroPadrao", "80"), true)
            compare([campoNome().texto, linha(1).precoTexto, t.acompanha], ["Vela nova", "18,00", true])
        }

        // Outro caixa mudou o preço e também o nome: a pessoa vê os dois, e o nome que ela escreveu continua.
        function test_f16_outro_campo_mudado_dos_dois_lados() {
            const id = cadastrar("Filtro", {custo: "10"})
            const t = abrirPeca(id)
            digitar(campoNome(), "Filtro de ar")
            digitar(linha(1).campoPreco, "25")
            const f = daLoja(id)
            Sistema.outro("produto_salvar", Object.assign(f, {nome: "Filtro de óleo", trabalhoId: "",
                                                              precos: f.precos.map(p => Object.assign({}, p, {digitado: ""}))}))
            mudarTabela(1, "lucroPadrao", "80")
            t.salvar()
            compare(campoNome().texto, "Filtro de ar")
            const nota = chamado("precosQueMudaram")
            verify(nota.visible && nota.text.indexOf("Nome: Filtro → Filtro de óleo") >= 0
                   && nota.text.indexOf("Revenda: R$ 20,00 → R$ 18,00") >= 0, nota.text)
            t.salvar()
            compare([daLoja(id).nome, daLoja(id).precos[0].preco], ["Filtro de ar", "25,00"])
        }

        // A peça que já não acompanhava as tabelas: voltar ao preço salvo não deixa nada por salvar. Se o preço mudar no
        // cadastro nesse meio-tempo, o que a pessoa escreveu continua valendo.
        function test_f18_o_mesmo_preco_na_peca_que_nao_acompanha() {
            const id = cadastrar("Filtro", {custo: "10", acompanha: false, linhas: {1: {digitado: "preco", preco: "25", lucro: "150"}}})
            const t = abrirPeca(id)
            digitar(linha(1).campoPreco, "26")
            compare(t.alterado, true)
            digitar(linha(1).campoPreco, "25,00")
            compare([t.alterado, linha(1).lucroTexto, marca().checked], [false, "150", false])
            compra(id, "20")
            t.salvar()
            verify(/preços desta peça mudaram/.test(ultimoAviso()), ultimoAviso())
            compare([linha(1).precoTexto, t.alterado, daLoja(id).precos[0].preco], ["25,00", true, "50,00"])
            t.salvar()
            compare([daLoja(id).custo, daLoja(id).precos[0].preco], ["20,00", "25,00"])
        }

        // O lucro gravado de um preço escrito à mão tem duas casas (62%, para 2.000,00 sobre 1.234,56): escrevê-lo de novo
        // não leva o preço a 1.999,99. Mudando o lucro, ou o custo, a conta é feita.
        function test_f19_repetir_o_mesmo_lucro_nao_mexe_no_preco() {
            const id = cadastrar("Turbina", {custo: "1.234,56", acompanha: false,
                                             linhas: {1: {digitado: "preco", preco: "2.000,00", lucro: "62"}}})
            for (const texto of ["62", "62,0"]) {
                const t = abrirPeca(id)
                compare([linha(1).lucroTexto, linha(1).precoTexto], ["62", "2.000,00"])
                digitar(linha(1).campoLucro, "63")
                compare(linha(1).precoTexto, "2.012,33", "outro lucro faz a conta")
                digitar(linha(1).campoLucro, texto)
                compare(linha(1).precoTexto, "2.000,00", "o preço não muda em centavos")
                digitar(campoNome(), "Turbina " + texto)
                t.salvar()
                compare(ultimoAviso(), "Alterações salvas.")
                compare(digitados(ultimo("produto_salvar"))[0], "preco")
                compare([daLoja(id).precos[0].preco, daLoja(id).precos[0].lucro], ["2.000,00", "62"])
                j.pilha.clear(StackView.Immediate)
            }
            // Com o custo mudado, o lucro escrito vale, e o preço é o dele, na ordem que for.
            for (const custoAntes of [true, false]) {
                const t = abrirPeca(cadastrar("Turbo", {custo: "1.234,56", acompanha: false,
                                                        linhas: {1: {digitado: "preco", preco: "2.000,00", lucro: "62"}}}))
                if (custoAntes)
                    digitar(campo("Custo"), "1.000,00")
                digitar(linha(1).campoLucro, "62")
                if (!custoAntes)
                    digitar(campo("Custo"), "1.000,00")
                compare(linha(1).precoTexto, "1.620,00")
                t.salvar()
                compare(digitados(ultimo("produto_salvar"))[0], "lucro")
                compare([daLoja(t.produtoId).precos[0].preco, daLoja(t.produtoId).precos[0].lucro], ["1.620,00", "62"])
                j.pilha.clear(StackView.Immediate)
            }
        }

        // O mesmo lucro escrito, e uma compra muda o custo antes de salvar: continua sendo o lucro que a pessoa escreveu.
        function test_f20_o_mesmo_lucro_digitado_e_a_compra_no_meio() {
            const id = cadastrar("Turbina", {custo: "1.234,56", acompanha: false,
                                             linhas: {1: {digitado: "preco", preco: "2.000,00", lucro: "62"}}})
            const t = abrirPeca(id)
            digitar(linha(1).campoLucro, "62")
            digitar(campoNome(), "Turbina nova")
            compra(id, "1.000,00")
            t.salvar()
            verify(/preços desta peça mudaram/.test(ultimoAviso()), ultimoAviso())
            compare([linha(1).lucroTexto, linha(1).precoTexto], ["62", "1.620,00"])
            t.salvar()
            compare([daLoja(id).nome, daLoja(id).precos[0].preco, daLoja(id).precos[0].lucro], ["Turbina nova", "1.620,00", "62"])
        }

        // Mudou o custo e escreveu o preço de antes: o lucro é o dele sobre o custo novo, e não o que estava gravado.
        function test_f21_o_preco_de_antes_com_o_custo_novo() {
            const id = cadastrar("Filtro", {custo: "10"})
            const t = abrirPeca(id)
            digitar(campo("Custo"), "16")
            compare(linha(1).precoTexto, "32,00")
            digitar(linha(1).campoPreco, "20,00")
            compare([linha(1).lucroTexto, linha(1).precoTexto], ["25", "20,00"])
            t.salvar()
            const p = daLoja(id)
            compare([p.custo, p.precos[0].preco, p.precos[0].lucro, p.acompanha], ["16,00", "20,00", "25", false])
        }

        // A sugestão da tabela escrita de outro jeito ("100,0" no lugar de "100") é a mesma: nada segura o salvar.
        function test_f22_a_mesma_sugestao_escrita_de_outro_jeito() {
            const t = abrirPeca("")
            digitar(campoNome(), "Correia")
            digitar(campo("Custo"), "10")
            const novas = Sistema.tabelas.map(x => Object.assign({}, x))
            novas[0].lucroPadrao = "100,0"
            Sistema.tabelas = novas
            t.salvar()
            compare(linha(1).lucroTexto, "100", "a ficha salva mostra o lucro gravado")
            compare(ultimoAviso(), "Peça cadastrada.")
            compare([daLoja(t.produtoId).precos[0].preco, daLoja(t.produtoId).acompanha], ["20,00", true])
        }

        // Os dois lados mexeram num campo que se resume no mesmo texto: a nota diz o campo, e nunca "a → a".
        function test_f23_a_nota_nunca_diz_que_mudou_para_o_mesmo() {
            const carro = {montadora: "VW", modelo: "Gol", motor: "1.0", anoInicio: "2010", anoFim: "", observacao: ""}
            const id = cadastrar("Filtro", {custo: "10", aplicacoes: [carro]})
            const t = abrirPeca(id)
            const linhaCarro = achar(t, x => x.modelo === "Gol" && x.sugestoesMontadora !== undefined)
            verify(!!linhaCarro, "a linha do veículo")
            digitar(achar(linhaCarro, x => x.dica === "De" && x.entrada !== undefined), "2012")
            digitar(campoNome(), "Filtro de ar")
            const f = daLoja(id)
            Sistema.outro("produto_salvar", Object.assign(f, {nome: "Filtro de cabine", trabalhoId: "",
                aplicacoes: [Object.assign({}, carro, {anoFim: "2015"})],
                precos: f.precos.map(p => Object.assign({}, p, {digitado: ""}))}))
            mudarTabela(1, "lucroPadrao", "80")
            digitar(linha(1).campoPreco, "25")
            t.salvar()
            const nota = chamado("precosQueMudaram")
            const ditas = nota.text.split("\n").slice(1)
            verify(nota.visible && ditas.indexOf("Aplicações") >= 0 && ditas.indexOf("Nome: Filtro → Filtro de cabine") >= 0, nota.text)
            for (const d of ditas) {
                const lados = d.replace(/^[^:]*: /, "").split(" → ")
                verify(lados.length === 1 || lados[0] !== lados[1], "a nota diz que mudou para o mesmo: " + d)
            }
        }

        // Apagar o preço é não querer preço nesta tabela: a ficha mostra o que será gravado, e o interruptor o traz de volta.
        function test_f17_peca_nova_com_o_preco_apagado() {
            mudarTabela(2, "lucroPadrao", "30")
            const t = abrirPeca("")
            digitar(campoNome(), "Correia")
            t.mostrarOutros = true
            digitar(linha(2).campoPreco, "5")
            digitar(linha(2).campoPreco, "")
            compare([linha(2).lucroTexto, linha(2).precoTexto, marca().checked], ["", "", false])
            digitar(campo("Custo"), "10")
            compare([linha(1).precoTexto, linha(2).precoTexto], ["20,00", ""])
            t.salvar()
            const p = daLoja(t.produtoId)
            compare([p.precos[0].preco, p.precos[1].preco, p.precos[1].lucro, p.acompanha], ["20,00", "", "", false])
            j.pilha.clear(StackView.Immediate)

            const outra = abrirPeca("")
            outra.mostrarOutros = true
            digitar(linha(2).campoPreco, "5")
            digitar(linha(2).campoPreco, "")
            digitar(campo("Custo"), "10")
            clicarNaMarca()
            compare([linha(2).lucroTexto, linha(2).precoTexto, marca().checked], ["30", "13,00", true])
        }

        // ---------- A: o interruptor ----------
        function clicarNaMarca() {
            const t = j.pilha.currentItem
            t.mudarVista("precos")
            wait(40)
            waitForPolish(j)
            const m = marca()
            verify(m.visible)
            const r = achar(t, x => x.cancelFlick !== undefined && x.contentHeight > x.height && x.visible)
            if (r) {
                r.contentY = Math.min(r.contentHeight - r.height, Math.max(0, m.mapToItem(r.contentItem, 0, 0).y - r.height / 2))
                wait(40)
            }
            mouseClick(m)
        }
        function marca() { return chamado("acompanharTabela") }
        function test_a1_antes_de_salvar_ligar_devolve_a_tabela_e_desligar_devolve_o_digitado() {
            const t = abrirPeca(cadastrar("Filtro", {custo: "10"}))
            compare(marca().text, "Acompanhar tabela principal")
            compare(marca().checked, true)
            digitar(linha(1).campoPreco, "25")
            compare(marca().checked, false, "digitar um preço desliga")
            clicarNaMarca()
            compare([marca().checked, linha(1).precoTexto], [true, "20,00"])
            compare(t.alterado, false, "voltou ao que está salvo")
            clicarNaMarca()
            compare([marca().checked, linha(1).precoTexto], [false, "25,00"], "o que foi digitado não se perdeu")
            compare(Sistema.dos("precos_previa").length, 0, "nada gravado muda: não há o que conferir")
        }

        // Quem desfaz o que foi digitado é o interruptor; escrever de novo o valor de antes não é desfazer.
        function test_a1b_o_interruptor_desfaz_o_que_foi_digitado() {
            const id = cadastrar("Filtro", {custo: "10", linhas: {1: {lucro: "33,33"}}})
            const t = abrirPeca(id)
            for (const [qual, texto] of [["campoPreco", "13,33"], ["campoLucro", "33,33"]]) {
                digitar(linha(1)[qual], qual === "campoPreco" ? "25" : "50")
                compare([marca().checked, t.alterado], [false, true])
                digitar(linha(1)[qual], texto)
                compare([marca().checked, t.alterado, linha(1).lucroTexto, linha(1).precoTexto], [false, true, "33,33", "13,33"],
                        "o lucro gravado não é arredondado")
                clicarNaMarca()
                compare([marca().checked, t.alterado, linha(1).lucroTexto, linha(1).precoTexto], [true, false, "33,33", "13,33"])
            }
            digitar(campoNome(), "Filtro de ar")
            t.salvar()
            const d = ultimo("produto_salvar")
            compare([digitados(d), d.acompanha], [["", "", "", "", ""], true])
            compare(daLoja(id).acompanha, true)
        }

        function test_a2_desligar_sem_digitar_protege() {
            const id = cadastrar("Filtro", {custo: "10"})
            const t = abrirPeca(id)
            clicarNaMarca()
            compare([marca().checked, linha(1).precoTexto, t.alterado], [false, "20,00", true])
            t.salvar()
            compare(daLoja(id).acompanha, false)
            mudarTabela(1, "lucroPadrao", "80")
            compare(daLoja(id).precos[0].preco, "20,00", "a tabela não mexe mais nela")
        }

        function test_din02_gerente_conectado_confere_sem_repetir_senha() {
            Sistema.gerenteConfirmado = true
            const id = cadastrar("Filtro", {custo: "10", acompanha: false, linhas: {1: {digitado: "preco", preco: "25", lucro: "150"}}})
            const t = abrirPeca(id)
            const conferir = painel("conferirPrecos")
            clicarNaMarca()
            tryVerify(() => conferir.opened)
            mouseClick(chamado("confirmarPrecos", conferir.contentItem))
            tryVerify(() => t.acompanha, 3000, "o gerente já está conectado")
            compare(Sistema.dos("gerente_liberar").length,0)
        }

        function test_a3_religar_tem_a_previa_e_a_senha() {
            const id = cadastrar("Filtro", {custo: "10", acompanha: false, linhas: {1: {digitado: "preco", preco: "25", lucro: "150"}}})
            const t = abrirPeca(id)
            compare(marca().checked, false)
            digitar(campoNome(), "Filtro de ar")
            const conferir = painel("conferirPrecos")

            // Desistir (a seta ou o Esc) não muda nada.
            clicarNaMarca()
            tryVerify(() => conferir.opened, 3000, "a prévia não abriu")
            verify(escrito(conferir.contentItem).indexOf("R$ 25,00 → R$ 20,00") >= 0, escrito(conferir.contentItem))
            conferir.close()
            tryVerify(() => !conferir.visible)
            compare([marca().checked, daLoja(id).acompanha, daLoja(id).precos[0].preco], [false, false, "25,00"])

            // Desistir da senha volta à prévia, sem gravar.
            clicarNaMarca()
            tryVerify(() => conferir.opened)
            const s = senhaDaPrevia(conferir)
            mouseClick(chamado("confirmarPrecos", conferir.contentItem))
            tryVerify(() => s.opened, 3000, "religar pede a senha do gerente")
            s.close()
            tryVerify(() => !s.visible)
            compare(Sistema.dos("precos_aplicar").length, 0)
            verify(conferir.opened)

            mouseClick(chamado("confirmarPrecos", conferir.contentItem))
            senha(s)
            tryVerify(() => t.acompanha, 5000, "não religou: " + JSON.stringify(j.avisos))
            compare([marca().checked, linha(1).precoTexto, campoNome().texto], [true, "20,00", "Filtro de ar"])
            compare(daLoja(id).nome, "Filtro", "o resto da ficha continua por salvar")
            verify(t.alterado)
            verify(!conferir.visible)
            t.salvar()
            const p = daLoja(id)
            compare([p.nome, p.precos[0].preco, p.acompanha], ["Filtro de ar", "20,00", true])
        }

        // A prévia sai do custo gravado; o que a pessoa escreveu e não salvou é lembrado nela.
        function test_a4_religar_com_o_custo_por_salvar() {
            const id = cadastrar("Filtro", {custo: "10", acompanha: false, linhas: {1: {digitado: "preco", preco: "25", lucro: "150"}}})
            const t = abrirPeca(id)
            const conferir = painel("conferirPrecos")
            clicarNaMarca()
            tryVerify(() => conferir.opened, 3000, ultimoAviso())
            compare(chamado("observacaoDosPrecos", conferir.contentItem).visible, false, "nada por salvar, nada a lembrar")
            conferir.close()
            tryVerify(() => !conferir.visible)
            digitar(campo("Custo"), "20")
            clicarNaMarca()
            tryVerify(() => conferir.opened, 3000, ultimoAviso())
            const e = escrito(conferir.contentItem)
            verify(e.indexOf("R$ 25,00 → R$ 20,00") >= 0 && /O custo que você digitou continua na ficha/.test(e), e)
            mouseClick(chamado("confirmarPrecos", conferir.contentItem))
            senha(senhaDaPrevia(conferir))
            tryVerify(() => t.acompanha, 5000, "não religou: " + JSON.stringify(j.avisos))
            compare([daLoja(id).custo, daLoja(id).precos[0].preco], ["10,00", "20,00"])
            compare([linha(1).precoTexto, t.alterado], ["40,00", true], "a ficha segue o custo por salvar")
            t.salvar()
            compare([daLoja(id).custo, daLoja(id).precos[0].preco, daLoja(id).acompanha], ["20,00", "40,00", true])
        }

        // Religar traz a peça de agora. Os preços a pessoa acabou de conferir na prévia; o outro campo em que os dois lados
        // mexeram ela ainda não viu, e ele continua na nota.
        function test_a5_religar_com_outro_campo_mudado_dos_dois_lados() {
            const id = cadastrar("Filtro", {custo: "10", acompanha: false, linhas: {1: {digitado: "preco", preco: "25", lucro: "150"}}})
            const t = abrirPeca(id)
            digitar(campoNome(), "Filtro de ar")
            const f = daLoja(id)
            Sistema.outro("produto_salvar", Object.assign(f, {nome: "Filtro de óleo", trabalhoId: "",
                                                              precos: f.precos.map(p => Object.assign({}, p, {digitado: ""}))}))
            const conferir = painel("conferirPrecos")
            clicarNaMarca()
            tryVerify(() => conferir.opened, 3000, ultimoAviso())
            mouseClick(chamado("confirmarPrecos", conferir.contentItem))
            senha(senhaDaPrevia(conferir))
            tryVerify(() => t.acompanha, 5000, "não religou: " + JSON.stringify(j.avisos))
            compare([campoNome().texto, linha(1).precoTexto], ["Filtro de ar", "20,00"])
            const nota = chamado("precosQueMudaram")
            verify(nota.visible && nota.text.indexOf("Nome: Filtro → Filtro de óleo") >= 0, "o nome do outro caixa: " + nota.text)
            verify(nota.text.indexOf("Revenda") < 0, "o preço já foi conferido na prévia: " + nota.text)
        }

        // ---------- C: as Configurações ----------
        function lojaComPecas() {
            const r = {segue: cadastrar("Anel", {custo: "10"}),
                       mao: cadastrar("Bucha", {custo: "10", acompanha: false, linhas: {1: {digitado: "preco", preco: "25", lucro: "150"}}}),
                       aberta: cadastrar("Cola", {custo: "10", precoAberto: true}),
                       servico: cadastrar("Troca de óleo", {custo: "10", tipo: "servico", acompanha: false,
                                                            linhas: {1: {digitado: "preco", preco: "30", lucro: "200"}}})}
            Sistema.pedidos = []
            return r
        }

        function test_c1_a_previa_a_confirmacao_e_a_senha() {
            const pecas = lojaComPecas()
            const t = abrirConfiguracoes()
            t.secao = "loja"
            digitar(achar(t, x => /^Telefone/.test(x.rotulo || "") && x.entrada !== undefined), "4002")
            t.secao = "vendas"
            digitar(lucroDaTabela(1), "80")
            t.salvar()
            const conferir = painel("conferirPrecos")
            tryVerify(() => conferir.opened, 3000, "a prévia não abriu: " + ultimoAviso())
            const e = escrito(conferir.contentItem)
            for (const x of ["Revenda · peças: 100% → 80%", "1 peça muda de preço.", "Anel", "R$ 20,00 → R$ 18,00",
                             "Ficam como estão:", "1 peça com preço mudado à mão", "1 peça com preço digitado na hora da venda"])
                verify(e.indexOf(x) >= 0, "falta \"" + x + "\" em:\n" + e)
            verify(e.indexOf("Troca de óleo") < 0, "o lucro das peças não mexe em serviço")
            compare(daLoja(pecas.segue).precos[0].preco, "20,00", "a prévia só mostra")
            mouseClick(chamado("confirmarPrecos", conferir.contentItem))
            const s = senhaDaPrevia(conferir)
            senha(s, "87654321")
            tryVerify(() => s.opened && Sistema.dos("gerente_liberar").length === 1)
            wait(50)
            compare(Sistema.dos("config_salvar").length, 0, "senha errada não grava")
            senha(s)
            tryVerify(() => ultimoAviso() === "Configurações salvas.", 5000, JSON.stringify(j.avisos))
            compare(daLoja(pecas.segue).precos[0].preco, "18,00")
            compare(daLoja(pecas.mao).precos[0].preco, "25,00")
            compare(daLoja(pecas.aberta).precos[0].preco, "20,00")
            compare(lucroDaTabela(1).texto, "80")
        }

        function test_c2_o_lucro_de_servico_tem_a_coluna_dele() {
            const id = cadastrar("Troca de óleo", {custo: "10", tipo: "servico", linhas: {1: {lucro: "100"}}})
            const t = abrirConfiguracoes()
            digitar(lucroDaTabela(1, true), "50")
            t.salvar()
            const conferir = painel("conferirPrecos")
            tryVerify(() => conferir.opened, 3000, ultimoAviso())
            const e = escrito(conferir.contentItem)
            verify(e.indexOf("Revenda · serviços: sem sugestão → 50%") >= 0 && e.indexOf("1 serviço muda de preço.") >= 0, e)
            mouseClick(chamado("confirmarPrecos", conferir.contentItem))
            senha(senhaDaPrevia(conferir))
            tryVerify(() => ultimoAviso() === "Configurações salvas.", 5000, JSON.stringify(j.avisos))
            compare(daLoja(id).precos[0].preco, "15,00")
            const tabelas = Sistema.outro("config_ler", {}).tabelas
            compare([tabelas[0].lucroPadrao, tabelas[0].lucroServico], ["100", "50"])
        }

        // Os preços mudaram entre a prévia e a senha: nada é gravado, a prévia é refeita, e o digitado continua.
        function test_c3_previa_vencida() {
            const id = cadastrar("Anel", {custo: "10"})
            const t = abrirConfiguracoes()
            digitar(lucroDaTabela(1), "80")
            t.salvar()
            const conferir = painel("conferirPrecos")
            tryVerify(() => conferir.opened, 3000, ultimoAviso())
            Sistema.antesDe = {config_salvar: () => compra(id, "20")}
            mouseClick(chamado("confirmarPrecos", conferir.contentItem))
            senha(senhaDaPrevia(conferir))
            tryVerify(() => Sistema.dos("precos_previa").length === 2 && conferir.opened, 5000, "a prévia não foi refeita")
            const e = escrito(conferir.contentItem)
            verify(e.indexOf("Nada foi gravado") >= 0 && e.indexOf("R$ 40,00 → R$ 36,00") >= 0, e)
            compare(lucroDaTabela(1).texto, "80", "o lucro digitado continua")
            compare(daLoja(id).precos[0].preco, "40,00")
            mouseClick(chamado("confirmarPrecos", conferir.contentItem))
            senha(senhaDaPrevia(conferir))
            tryVerify(() => ultimoAviso() === "Configurações salvas.", 5000, JSON.stringify(j.avisos))
            compare(daLoja(id).precos[0].preco, "36,00")
        }

        function test_c4_desistir_nao_grava_nem_perde_o_digitado() {
            const id = cadastrar("Anel", {custo: "10"})
            const t = abrirConfiguracoes()
            digitar(lucroDaTabela(1), "80")
            t.salvar()
            const conferir = painel("conferirPrecos")
            tryVerify(() => conferir.opened, 3000, ultimoAviso())
            conferir.close()
            tryVerify(() => !conferir.visible)
            compare(lucroDaTabela(1).texto, "80")
            verify(t.alterado, "a mudança continua por salvar")
            compare(Sistema.dos("config_salvar").length, 0)
            compare(daLoja(id).precos[0].preco, "20,00")
        }

        // Outro caixa mudou a tabela com esta tela aberta: salvar outra coisa não desfaz, sem a pessoa ver, a mudança dele.
        function test_c5_outro_caixa_mudou_a_tabela() {
            const id = cadastrar("Anel", {custo: "10"})
            const t = abrirConfiguracoes()
            digitar(lucroDaTabela(2), "30")
            mudarTabela(1, "lucroPadrao", "80")
            t.salvar()
            compare(Sistema.dos("config_salvar").length, 0)
            compare([lucroDaTabela(1).texto, lucroDaTabela(2).texto], ["80", "30"], "o de agora, e o digitado")
            verify(/mudaram em outro caixa/.test(ultimoAviso()), ultimoAviso())
            t.salvar()
            const conferir = painel("conferirPrecos")
            tryVerify(() => conferir.opened, 3000, ultimoAviso())
            mouseClick(chamado("confirmarPrecos", conferir.contentItem))
            senha(senhaDaPrevia(conferir))
            tryVerify(() => ultimoAviso() === "Configurações salvas.", 5000, JSON.stringify(j.avisos))
            const p = daLoja(id)
            compare([p.precos[0].preco, p.precos[1].preco], ["18,00", "13,00"])
        }

        // O mesmo, sem a pessoa ter mexido em nenhum lucro: nada é gravado, ela vê a tabela de agora e o que digitou fica.
        function test_c5b_outro_caixa_mudou_a_tabela_e_a_pessoa_mudou_outra_coisa() {
            const id = cadastrar("Anel", {custo: "10"})
            const t = abrirConfiguracoes()
            t.secao = "loja"
            const telefone = achar(t, x => /^Telefone/.test(x.rotulo || "") && x.entrada !== undefined)
            digitar(telefone, "4002")
            mudarTabela(1, "lucroPadrao", "80")
            t.salvar()
            verify(/mudaram em outro caixa/.test(ultimoAviso()), ultimoAviso())
            compare([lucroDaTabela(1).texto, telefone.texto, t.alterado], ["80", "4002", true])
            compare(Sistema.outro("config_ler", {}).telefone, "", "nada foi gravado")
            t.salvar()
            compare(ultimoAviso(), "Configurações salvas.")
            const c = Sistema.outro("config_ler", {})
            compare([c.telefone, c.tabelas[0].lucroPadrao, daLoja(id).precos[0].preco], ["4002", "80", "18,00"])
        }

        function test_c6_salvar_outra_coisa_nao_abre_a_previa() {
            cadastrar("Anel", {custo: "10"})
            const t = abrirConfiguracoes()
            digitar(lucroDaTabela(1), "100,00")
            t.salvar()
            compare(ultimoAviso(), "Configurações salvas.")
            compare(Sistema.dos("precos_previa").length, 0, "100 e 100,00 são o mesmo lucro")
        }

        // Quem acompanha e ficou com outro lucro (uma compra que não atualizou os preços) volta ao da tabela.
        function test_c7_reaplicar_uma_tabela() {
            const id = cadastrar("Anel", {custo: "10"})
            mudarTabela(2, "lucroServico", "40")
            const f = daLoja(id)
            abrirConfiguracoes()
            const conferir = painel("conferirPrecos")
            chamado("reaplicarTabela").clicked()
            const lista = dentroDaPrevia(conferir, x => x.objectName === "escolherOpcao")
            tryVerify(() => lista && lista.opened, 3000, "com duas tabelas, a pessoa escolhe qual")
            const e = escrito(lista.contentItem)
            verify(e.indexOf("Revenda · peças · 100%") >= 0 && e.indexOf("Tabela 2 · serviços · 40%") >= 0, e)
            lista.escolhida(0)
            tryVerify(() => conferir.opened, 3000, ultimoAviso())
            verify(escrito(conferir.contentItem).indexOf("Nenhum preço já cadastrado muda.") >= 0, escrito(conferir.contentItem))
            compare(ultimo("precos_previa").acao, "reaplicar")
            compare([ultimo("precos_previa").tabela, ultimo("precos_previa").servico], [1, false])
            compare(chamado("confirmarPrecos", conferir.contentItem).visible, false, "nada a gravar, nada a confirmar")
        }

        // A janelinha tem o tamanho do conteúdo; a lista comprida rola dentro dela, com o botão à vista.
        function test_c8_a_lista_comprida_rola_com_o_botao_a_vista() {
            for (const quantas of [2, 38]) {
                for (let i = 0; i < quantas; ++i)
                    cadastrar("Peça " + i, {custo: "10"})
                const t = abrirConfiguracoes()
                digitar(lucroDaTabela(1), "80")
                t.salvar()
                const conferir = painel("conferirPrecos")
                tryVerify(() => conferir.opened, 3000, ultimoAviso())
                const lista = chamado("previaDosPrecos", conferir.contentItem)
                const botao = chamado("confirmarPrecos", conferir.contentItem)
                tryVerify(() => (lista.contentHeight > lista.height + 1) === (quantas > 2), 3000,
                          quantas + " peças: " + lista.contentHeight + " em " + lista.height)
                compare(lista.ScrollBar.vertical.policy === ScrollBar.AlwaysOff, quantas === 2,
                        "a barra de rolar só aparece quando há o que rolar")
                verify(botao.visible && botao.mapToItem(null, 0, botao.height).y <= j.height, "o botão saiu da janela")
                conferir.close()
                j.pilha.clear(StackView.Immediate)
            }
        }

        // ---------- L: a disposição ----------
        function mudarJanela(w) {
            j.width = w
            Tema.largura = w
            waitForRendering(j.pilha)
            wait(20)
        }
        // O que passa da borda de dentro do cartão. O campo vale pelo quadro dele; a sombra de um quadro é desenhada em
        // volta dele. O botão discreto começa 10 antes, para o texto dele alinhar com os outros.
        function foraDoCartao(cartao) {
            const fora = []
            const olhar = x => {
                if (!x.visible || x.width <= 0 || x.jeito !== undefined)
                    return
                const inicio = x.mapToItem(cartao, 0, 0).x
                const fim = inicio + Math.max(x.width, x.paintedWidth || 0)
                if (fim > cartao.width - cartao.preenchimento + 0.5 || inicio < cartao.preenchimento - 10.5)
                    fora.push((x.rotulo || x.text || String(x)) + " vai de " + inicio.toFixed(0) + " a " + fim.toFixed(0))
                if (x.truncated)
                    fora.push("cortado: " + x.text)
                // Nas pílulas, a área de clicar passa do desenho de propósito: mede cada pílula desenhada, e não a caixa delas.
                if (x.folga !== undefined && x.modelo !== undefined) {
                    const desenhos = []
                    achar(x, y => { if (y.objectName === "pilulaDaAba") desenhos.push(y); return false })
                    if (desenhos.length !== x.modelo.length)
                        fora.push("pílulas desenhadas: " + desenhos.length + " de " + x.modelo.length)
                    desenhos.forEach(olhar)
                    return
                }
                // O título do campo aparece inteiro.
                if (x.entrada !== undefined)
                    fora.push(...Array.from(x.children).filter(y => y.visible && y.truncated).map(y => "título cortado: " + y.text + " " + x.width.toFixed(0) + "/" + y.implicitWidth.toFixed(0)))
                else
                    for (let k = 0; k < x.children.length; ++k)
                        olhar(x.children[k])
            }
            const dentro = cartao.conteudo
            for (let k = 0; k < dentro.length; ++k)
                if (dentro[k].visible !== undefined && dentro[k].mapToItem !== undefined)
                    olhar(dentro[k])
            return fora
        }
        function cartoesDaFicha(t) {
            const l = []
            achar(t, x => { if (x.preenchimento !== undefined && x.titulo !== undefined && x.visible) l.push(x); return false })
            // O dos preços primeiro.
            return l.sort((a, b) => (b.titulo === "Preços") - (a.titulo === "Preços"))
        }
        function test_l1_nada_passa_da_borda_dos_cartoes() {
            const larguras = [1920, 1600, 1366, 1280, 1216, 1100, 1024, 936, 935, 900, 830, 760, 759, 620, 400, 382, 340]
            // A janela muda de tamanho com a ficha aberta: diminui, cresce e volta.
            const temas = {
                dely: larguras,
                dely_noite: larguras.slice().reverse(),
                cerejeira: [1280, 340, 936, 935, 1920, 760, 1100],
                cerejeira_noite: [400, 1280, 900, 1366, 340, 1024]
            }
            const antes = {tema: Tema.tema, largura: Tema.largura}
            try {
                const t = abrirPeca(cadastrar("Anel de vedação do motor", {custo: "10"}))
                const cheia = t.ficha
                const aviso = "Este código também está na peça FILTRO DE OLEO DO MOTOR. Mude um dos dois."
                const formas = {
                    "sem aviso": {},
                    "com o aviso do código": {codigoAviso: aviso},
                    "o caixa, com o aviso": {codigoAviso: aviso, verCustos: false},
                    "juntada, com o aviso": {codigoAviso: aviso, verCustos: false, juntadaCom: "Anel de vedação do motor 1.0"},
                    "estoque grande": {codigoAviso: aviso, estoque: "1.234.567,891"},
                    "não-GTIN": {codigoAviso: aviso}
                }
                t.mostrarOutros = true
                linha(1).campoPreco.texto = "12.345,67"
                achar(t, x => x.text === "Em oferta" && x.checked !== undefined).checked = true
                t.precosQueMudaram = [{nome: "Preço de revenda", antes: "R$ 1.234,56", depois: "R$ 12.345,67", custo: false, outro: false}]
                for (const tema in temas)
                    for (const largura of temas[tema]) {
                        Tema.tema = tema
                        mudarJanela(largura)
                        for (const forma in formas)
                            conferirCartoes(t, tema + " " + largura + ", " + forma, Object.assign({}, cheia, formas[forma]))
                        // Com a letra mais larga (a do computador, se a do programa faltar), o texto da marca quebra a linha.
                        const marcas = ["Acompanhar tabela principal", "Em oferta", "Preço digitado na hora da venda"]
                            .map(m => achar(t, x => x.text === m && x.checked !== undefined))
                        marcas.forEach(m => m.font.letterSpacing = 5)
                        conferirCartoes(t, tema + " " + largura + ", letra larga", t.ficha)
                        marcas.forEach(m => m.font.letterSpacing = 0)
                        // Daqui em diante, só a largura conta: basta um tema.
                        if (tema !== "dely")
                            continue
                        // O preço alto, em todas as tabelas.
                        const linhas = [1, 2, 3, 4, 5].map(linha)
                        const precos = linhas.map(l => l.precoTexto)
                        linhas.forEach(l => l.campoPreco.texto = "999.999,99")
                        conferirCartoes(t, "preço alto, " + largura, cheia)
                        linhas.forEach((l, k) => l.campoPreco.texto = precos[k])
                        // O nome de tabela mais comprido que as Configurações aceitam, com e sem espaço; o caixa vê o nome
                        // em cima do preço.
                        const nomes = linhas.map(l => l.nome)
                        for (const nome of ["Distribuidores do interior SPO", "DISTRIBUIDORESDOINTERIORDESAOP"])
                            for (const verCustos of [true, false]) {
                                compare(nome.length, 30)
                                linhas.forEach(l => l.nome = nome)
                                conferirCartoes(t, nome + (verCustos ? ", " : ", o caixa, ") + largura,
                                                Object.assign({}, cheia, {verCustos: verCustos}))
                            }
                        linhas.forEach((l, k) => l.nome = nomes[k])
                    }
            } finally {
                Tema.tema = antes.tema
                mudarJanela(raiz.larguraDaJanela)
                Tema.largura = antes.largura
            }
        }
        // O preço que cresce enquanto a pessoa digita vai para baixo do lucro sem perder o cursor nem uma letra.
        function test_l2_digitar_um_preco_alto() {
            try {
                abrirPeca(cadastrar("Motor", {custo: "10"}))
                mudarJanela(1024)
                const l = linha(1), e = l.campoPreco.entrada
                e.forceActiveFocus()
                e.selectAll()
                const ao_lado = []
                for (const letra of "999.999,99") {
                    keyClick(letra)
                    wait(20)
                    verify(waitForPolish(j, 20000), "a tela não terminou de se arrumar")
                    verify(e.activeFocus, "perdeu o cursor em " + e.text)
                    verify(e.contentWidth <= e.width - e.leftPadding - e.rightPadding, e.text + " não cabe em " + e.width)
                    ao_lado.push(l.campoPreco.parent.parent.columns)
                }
                compare(l.precoTexto, "999.999,99")
                compare([ao_lado[0], ao_lado[9]], [3, 1], "o preço baixo fica ao lado do lucro; o alto, embaixo")
                // Na menor janela, o preço principal fica embaixo também quando é baixo.
                mudarJanela(340)
                digitar(l.campoPreco, "20,00")
                compare(l.campoPreco.parent.parent.columns, 1)
            } finally {
                mudarJanela(raiz.larguraDaJanela)
            }
        }
        function conferirCartoes(t, caso, ficha) {
            // A permissão simulada deve corresponder à ficha exibida durante o arranjo.
            Sistema.gerente = ficha.verCustos
            t.mudarVista("principal")
            t.ficha = ficha
            // Quem não vê custos mudou um preço: a frase que ensina a desfazer está à vista.
            t.acompanha = ficha.verCustos
            chamado("campoCodigoBarras").texto = caso.endsWith("não-GTIN") ? "ABC-123456" : ""
            wait(20)
            waitForPolish(j)
            verify(chamado("precosQueMudaram").visible, caso)
            compare(chamado("naoGtinFicha").visible, caso.endsWith("não-GTIN"), caso)
            const cartoes = cartoesDaFicha(t)
            const precos = cartoes.find(c => c.titulo === "Preços")
            verify(!!precos && cartoes.length >= 4, caso + ": " + cartoes.map(c => c.titulo))
            for (const c of cartoes) {
                // Com a máquina cheia, o arranjo pode levar mais que um quadro.
                for (let n = 0; n < 20 && foraDoCartao(c).length > 0; ++n)
                    wait(50)
                compare(foraDoCartao(c), [], caso + ", cartão " + c.titulo + " de " + c.width.toFixed(0))
            }
            // As duas colunas ficam lado a lado sem se tocar, ou uma embaixo da outra; e dentro da tela. Lado a lado, um
            // texto comprido na coluna da esquerda não encolhe a dos preços.
            const peca = cartoes.find(c => c.titulo === "Peça")
            const a = peca.mapToItem(t, 0, 0), b = precos.mapToItem(t, 0, 0)
            verify(b.x >= a.x + peca.width + 12 ? precos.width >= 340 : b.x === a.x && b.y > a.y + peca.height,
                   caso + ": " + [a.x, peca.width, b.x, precos.width])
            verify(b.x + precos.width <= t.width, caso)
            const principal = linha(1).campoPreco.entrada
            verify(principal.contentWidth <= principal.width - principal.leftPadding - principal.rightPadding, caso + " preço principal")
            t.mudarVista("precos")
            wait(20)
            waitForPolish(j)
            compare(chamado("desfazerPreco").visible, !ficha.verCustos, caso)
            verify(chamado("precosQueMudaram").visible, caso)
            const outros = cartoesDaFicha(t)
            verify(outros.some(c => c.titulo === "Tabelas de preço") && outros.length >= 3, caso)
            for (const c of outros)
                compare(foraDoCartao(c), [], caso + ", cartão " + c.titulo + " de " + c.width.toFixed(0))
            for (const n of [1, 2, 3, 4, 5]) {
                // O preço aparece inteiro no campo: cortado, "12.345,67" pareceria "45,67".
                const l = linha(n), e = l.campoPreco.entrada
                verify(e.contentWidth <= e.width - e.leftPadding - e.rightPadding,
                       caso + ", tabela " + n + ": " + e.text + " não cabe em " + e.width.toFixed(0))
                // Lado a lado, o lucro e o preço ficam na mesma altura, também quando só um dos títulos quebra a linha.
                const altura = c => c.entrada.mapToItem(l, 0, 0).y
                if (l.campoLucro.visible && l.columns > 1)
                    compare(altura(l.campoPreco), altura(l.campoLucro), caso + ", tabela " + n)
            }
        }

        // ---------- O: o olho e quem não vê custos ----------
        function test_o1_olho_fechado() {
            const id = cadastrar("Filtro", {custo: "10", acompanha: false, linhas: {1: {digitado: "preco", preco: "25", lucro: "150"}}})
            Tema.oculto = true
            const t = abrirPeca(id)
            const e = escrito(t)
            verify(!/lucro|sugerid|% sobre/i.test(e), "o olho fechado fala de lucro: " + e.match(/.*(lucro|sugerid|% sobre).*/i))
            clicarNaMarca()
            wait(50)
            compare(painel("conferirPrecos").visible, false, "a prévia não abre com o olho fechado")
            verify(/Mostrar valores/.test(ultimoAviso()), ultimoAviso())
            compare(marca().checked, false)
            // Fechar o olho com a prévia aberta a fecha.
            Tema.oculto = false
            clicarNaMarca()
            tryVerify(() => painel("conferirPrecos").opened)
            Tema.oculto = true
            tryVerify(() => !painel("conferirPrecos").visible)
            j.pilha.clear(StackView.Immediate)

            abrirConfiguracoes()
            verify(!/lucro/i.test(escrito(j.pilha.currentItem)), "as Configurações falam de lucro com o olho fechado")
            compare(chamado("reaplicarTabela").visible, false)
        }

        function test_o2_escolha_do_rascunho_perde_acesso() {
            const id = cadastrar("Filtro", {custo:"10"})
            const t = retomar(id, t=>digitar(campo("Custo"), "15"), ()=>compra(id, "20"))
            tryVerify(()=>j.escolha.opened)
            verify(j.escolha.conflitos.some(c=>c.chave==="custo"))
            Sistema.entrarComoCaixa()
            Api.conferirConsultas()
            tryVerify(()=>!j.escolha.visible)
            verify(!j.escolha.conflitos.length)
            compare(Sistema.dos("produto_salvar").length,0)
        }

        function test_o2_revogacao_entre_rascunho_e_ficha() {
            const id = cadastrar("Filtro", {custo:"10"})
            const t = retomar(id, t=>digitar(campo("Custo"),"15"), ()=>{
                compra(id,"20")
                Sistema.entrarComoCaixa()
                j.estado = {usuario:{nome:"Bia",gerente:false}}
            })
            verify(!t.verCustos)
            verify(!j.escolha.conflitos.some(c=>c.chave==="custo"),"a pergunta recebeu o custo restrito")
            compare(t.coletar().custo,"")
        }

        function test_o2_conflito_ao_liberar_custos() {
            for (const caso of ["agora","anotado","voltou"]) {
                const lado = caso === "voltou" ? "agora" : caso
                const id = cadastrar("Anel "+lado, {custo:"10"})
                const primeira = abrirPeca(id)
                digitar(campoNome(),"Anel anotado")
                digitar(campo("Custo"),"15")
                verify(primeira.guardarRascunhoAgora(true))
                const chave = primeira.rascunhoId
                const estado = JSON.parse(JSON.stringify(Sistema.trabalhos[chave]))
                j.pilha.clear(StackView.Immediate)
                compra(id,"20")
                Sistema.entrarComoCaixa()
                for (const f of [estado.base,estado.ficha]) {
                    f.custo = ""
                    f.precos.forEach(p=>{p.lucro="";p.digitado=""})
                }
                const t = abrirPeca(id,{rascunhoRecuperado:{resumo:{id:chave},estado:estado}})
                verify(!t.verCustos)
                digitar(campoNome(),"Anel azul")
                Sistema.gerente=true
                Api.conferirConsultas()
                tryVerify(()=>j.escolha.opened && j.escolha.conflitos.some(c=>c.chave==="custo"),2000)
                compare(Sistema.dos("produto_salvar").length,0)
                if (caso === "voltou") {
                    compra(id,"10")
                    j.escolha.marcar("custo","agora")
                    mouseClick(achar(j.escolha.contentItem,x=>x.objectName==="escolhaDoRascunhoContinuar"))
                    tryVerify(()=>j.escolha.opened && j.escolha.conflitos.some(c=>c.chave==="custo" && c.agora==="10,00"),2000)
                    verify(!j.escolha.completo)
                }
                for (const c of j.escolha.conflitos)
                    j.escolha.marcar(c.chave,lado)
                mouseClick(achar(j.escolha.contentItem,x=>x.objectName==="escolhaDoRascunhoContinuar"))
                tryVerify(()=>!j.escolha.visible)
                compare(campoNome().texto,"Anel azul")
                compare(Sistema.ler(campo("Custo").texto),caso==="voltou"?1000:lado==="agora"?2000:1500)
                compare(Sistema.dos("produto_salvar").length,0)
                j.pilha.clear(StackView.Immediate)
            }
        }

        function test_o2_ficha_anotada_retorna_com_a_permissao() {
            const id = cadastrar("Anel", {custo: "10"})
            const primeira = abrirPeca(id)
            digitar(campoNome(), "Anel anotado")
            digitar(campo("Custo"), "15")
            digitar(linha(1).campoLucro, "60")
            verify(primeira.guardarRascunhoAgora(true))
            const chave = primeira.rascunhoId
            const estado = JSON.parse(JSON.stringify(Sistema.trabalhos[chave]))
            const custoGuardado = estado.ficha.custo
            compare(Sistema.ler(custoGuardado), 1500)
            j.pilha.clear(StackView.Immediate)
            Sistema.entrarComoCaixa()
            j.estado = {usuario: {nome: "Bia", gerente: false}}
            for (const f of [estado.base, estado.ficha]) {
                f.custo = ""
                f.precos.forEach(p => {p.lucro="";p.digitado=""})
            }
            const t = abrirPeca(id,{rascunhoRecuperado:{resumo:{id:chave},estado:estado}})
            verify(!t.verCustos)
            digitar(campoNome(), "Anel azul")
            Sistema.gerente = true
            Api.conferirConsultas()
            tryCompare(t,"verCustos",true)
            compare(campoNome().texto,"Anel azul")
            compare(campo("Custo").texto,custoGuardado)
            compare(linha(1).lucroTexto,"60")
            compare(linha(1).precoTexto,"24,00")
            verify(t.guardarRascunhoAgora(true))
            compare(Sistema.trabalhos[chave].ficha.custo,custoGuardado)
        }

        function test_o2_acesso_muda_com_a_ficha_aberta() {
            const id = cadastrar("Anel", {custo: "10"})
            for (const produto of [id, ""]) {
                Sistema.entrarComoCaixa()
                j.estado = {usuario: {nome: "Bia", gerente: false}}
                const t = abrirPeca(produto)
                verify(!t.verCustos)
                digitar(campoNome(), "Anel azul")
                Sistema.gerente = true
                Api.conferirConsultas()
                tryCompare(t, "verCustos", true, 2200)
                compare(campoNome().texto, "Anel azul")
                compare(t.coletar().custo, produto ? "10,00" : "")
                verify(linha(1).campoLucro.visible)
                verify(t.alterado)
                Api.consultasSuspensas = true
                const cartao = cartoesDaFicha(t).find(c => c.titulo === "Preços")
                tryVerify(() => !t.verCustos || cartao.opacity === 0 || !linha(1).campoLucro.visible,
                          1200, "valores expostos durante a suspensão")
                Sistema.entrarComoCaixa()
                Api.conferirConsultas()
                Api.consultasSuspensas = false
                tryCompare(cartao,"opacity",1,1200)
                tryCompare(t, "verCustos", false, 2200)
                verify(!linha(1).campoLucro.visible)
                verify(!/lucro|sugerid|% sobre/i.test(escrito(t)))
                compare(campoNome().texto, "Anel azul")
                verify(t.alterado)
                j.pilha.clear(StackView.Immediate)
            }
        }

        function test_o2_salvar_informa_como_abriu() {
            const id = cadastrar("Anel", {custo: "10"})
            for (const acesso of [true, false]) {
                Sistema.gerente = acesso
                const t = abrirPeca(id)
                digitar(campoNome(), acesso ? "Anel azul" : "Anel verde")
                t.salvar()
                compare(ultimo("produto_salvar").custosNaTela, acesso)
                j.pilha.clear(StackView.Immediate)
            }
        }
        function test_o2_quem_nao_ve_custos() {
            const id = cadastrar("Filtro", {custo: "10", acompanha: false, linhas: {1: {digitado: "preco", preco: "25", lucro: "150"}}})
            const segue = cadastrar("Anel", {custo: "10"})
            Sistema.entrarComoCaixa()
            j.estado = {usuario: {nome: "Bia", gerente: false}}
            const t = abrirPeca(id)
            const e = escrito(t)
            verify(!/lucro|sugerid|% sobre/i.test(e), e.match(/.*(lucro|sugerid|% sobre).*/i))
            clicarNaMarca()
            wait(50)
            compare(painel("conferirPrecos").visible, false)
            compare(Sistema.dos("precos_previa").length, 0)
            verify(/gerente/.test(ultimoAviso()), ultimoAviso())
            compare(marca().checked, false)
            j.pilha.clear(StackView.Immediate)

            // A compra mudou o preço com a ficha aberta: ela vê o preço novo, e nada sobre custo.
            const t2 = abrirPeca(segue)
            digitar(campoNome(), "Anel de vedação")
            compare(digitados(t2.coletar()), ["", "", "", "", ""])
        }

        // Escrever o mesmo preço de novo faz salvar pedir a senha do gerente: a ficha conta a saída a quem não vê custos,
        // sem falar de custo nem de lucro.
        function test_o3_quem_nao_ve_custos_sabe_como_desfazer() {
            const id = cadastrar("Anel", {custo: "10"})
            const aMao = cadastrar("Bucha", {custo: "10", acompanha: false, linhas: {1: {digitado: "preco", preco: "25", lucro: "150"}}})
            const saida = () => {
                j.pilha.currentItem.mudarVista("precos")
                return chamado("desfazerPreco")
            }
            abrirPeca(id)
            digitar(linha(1).campoPreco, "20,00")
            compare(saida().visible, false, "o gerente vê a explicação dele")
            j.pilha.clear(StackView.Immediate)
            Sistema.entrarComoCaixa()
            j.estado = {usuario: {nome: "Bia", gerente: false}}

            const t = abrirPeca(id)
            compare(saida().visible, false, "ninguém mexeu no preço")
            digitar(campoNome(), "Anel de vedação")
            digitar(linha(1).campoPreco, "20,00")
            verify(saida().visible, "a pessoa não sabe como desfazer")
            compare(saida().text, "Não quer mudar o preço? Toque em “Acompanhar tabela principal” e ele continua como estava.")
            verify(!/lucro|sugerid|custo|% sobre/i.test(escrito(t)), escrito(t))
            clicarNaMarca()
            compare([saida().visible, marca().checked, linha(1).precoTexto], [false, true, "20,00"])
            t.salvar()
            const d = ultimo("produto_salvar")
            compare([digitados(d), d.acompanha], [["", "", "", "", ""], true], "salva sem mexer no preço")
            j.pilha.clear(StackView.Immediate)

            // Na peça que já não acompanha a tabela, a marca é do gerente; na peça nova, ninguém pede senha.
            abrirPeca(aMao)
            digitar(linha(1).campoPreco, "25,00")
            compare(saida().visible, false)
            j.pilha.clear(StackView.Immediate)
            abrirPeca("")
            digitar(linha(1).campoPreco, "25,00")
            compare(saida().visible, false)
        }
    }
}
"""

CASOS = len(re.findall(r"\bfunction test_\w+\(", TESTE))
# Da janela de verdade: a mescla do rascunho e a senha do gerente.
DO_MAIN = ("mesclarRascunho", "chamarGerente", "formaErradaGerente", "podeGerente", "comGerente", "escolherDoRascunho")


def funcao(main, nome):
    """Do `function nome(` até a chave que fecha a primeira que ela abre."""
    inicio = main.index("    function " + nome + "(")
    fim = main.index("{", inicio) + 1
    nivel = 1
    while nivel:
        nivel += (main[fim] == "{") - (main[fim] == "}")
        fim += 1
    return main[inicio:fim]


def montar(pasta, sistema=None, teste=None):
    """O módulo `rustinho` com os arquivos do projeto e o núcleo simulado. Devolve o arquivo do teste."""
    mod = pasta / "rustinho"
    mod.mkdir()
    linhas = ["module rustinho", "singleton Sistema 1.0 Sistema.qml"]
    (mod / "Sistema.qml").write_text(sistema or SISTEMA.replace("NUCLEO\n", NUCLEO))
    for sub in ("base", "qml"):
        for f in sorted((APP / sub).glob("*.qml")):
            texto = f.read_text()
            if "qrc:/qt/qml/rustinho/" in texto:
                for subpasta in ("icone", "fontes"):
                    texto = texto.replace(f"qrc:/qt/qml/rustinho/{subpasta}/", (APP / subpasta).as_uri() + "/")
                (mod / f.name).write_text(texto)
            else:
                shutil.copyfile(f, mod / f.name)
            linhas.append(("singleton " if texto.startswith("pragma Singleton") else "") + f"{f.stem} 1.0 {f.name}")
    (mod / "qmldir").write_text("\n".join(linhas) + "\n")
    main = (APP / "qml" / "Main.qml").read_text()
    q = pasta / "tst_precos_telas.qml"
    q.write_text((teste or TESTE).replace("            MAIN\n", "\n".join(funcao(main, n) for n in DO_MAIN) + "\n"))
    return q


def main():
    runner = os.environ.get("RUSTINHO_QMLTESTRUNNER", "qmltestrunner")
    with tempfile.TemporaryDirectory() as tmp:
        q = montar(Path(tmp))
        casos = ["precosNasTelas::" + c for c in sys.argv[2:]]
        r = sp.run([runner, "-import", tmp, "-input", str(q), *casos], stdout=sp.PIPE, stderr=sp.STDOUT, text=True, errors="replace", timeout=600,
                   env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software"))
        print(r.stdout, flush=True)
        if r.returncode:
            sys.exit(1)
        quantidade = len(casos) or CASOS
        if f"Totals: {quantidade + 2} passed, 0 failed, 0 skipped," not in r.stdout:
            sys.exit(f"PRECOS_TELAS: a contagem não é {quantidade + 2} aprovados")
        if re.search(r"TypeError|ReferenceError|Binding loop|is not a type|Cannot open:|Cannot load font:", r.stdout):
            sys.exit("PRECOS_TELAS: erro de QML na saída")
        print("PRECOS_TELAS_OK", quantidade)


if __name__ == "__main__":
    main()
