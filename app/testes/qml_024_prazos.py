#!/usr/bin/env python3
"""024, sobras dos componentes. As pílulas não mexem sozinhas em data, prazo nem parcelas.

Com o Main de verdade e um núcleo de mentira que faz as contas do vencimento como o de verdade:
- venda (crediário e cheques) e Receber (cheques): tocar ou teclar na pílula que já está escolhida não muda nada; as setas
  só andam; escolher OUTRA recalcula. A data digitada só sai do lugar quando a pessoa escolhe outra pílula;
- a pílula acesa nunca diz um prazo diferente da data: nem com a data digitada, nem com o rascunho de outro dia, nem no dia
  do convênio do cliente. Fluxo de caixa e Comissões: mudar a data apaga o período pronto;
- o caminho do balcão é o de sempre: o Receber abre em Dinheiro, o Enter vai à forma seguinte com valor e, no fim, ao
  "Concluir venda"; o número digitado com o foco nas pílulas de prazo entra em "Parcelas" ou no "Nº do 1º cheque" (este só
  quando ainda vazio: o número já escrito não ganha um algarismo a mais); em todas as outras (períodos, ficha da peça), não
  muda campo nenhum;
- Painel, a pílula acesa é a dos números na tela; "Escolher datas" abre e fecha as datas sem apagar o que foi escrito, e
  outro período fecha as datas; Backup, a busca no Google Drive que falha pode ser tentada de novo;
- todo grupo de pílulas diz ao leitor de tela o que ele escolhe.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_prazos.py [raiz] [caso...]
"""
import re
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parent / "bancada024")]
import bancada  # noqa: E402
from qml_024_cortes import VAZIA  # noqa: E402

CENA = """
import QtQuick
import QtTest
import rustinho

TestCase {
    id: teste
    name: "Prazos024"
    when: windowShown
    width: 100; height: 100
    property var w: null
    property var t: null
    property int convenio: 0
    property bool driveFora: true
@VAZIA@
    // As contas do núcleo (crediario.rs e cheques.rs): 30 dias, ou o dia do convênio, ou a data digitada; as outras, de mês em mês.
    function dia(n) { const d = new Date(); d.setDate(d.getDate() + n); return d }
    function br(d) { return Qt.formatDate(d, "dd/MM/yyyy") }
    function ler(s) { const p = s.trim().split("/").map(Number); return p.length === 3 && p[2] > 2000 ? new Date(p[2], p[1] - 1, p[0]) : null }
    function meses(inicio, n) {
        return Array.from({length: n}, (_, i) => {
            const fim = new Date(inicio.getFullYear(), inicio.getMonth() + i + 1, 0).getDate()
            return br(new Date(inicio.getFullYear(), inicio.getMonth() + i, Math.min(inicio.getDate(), fim)))
        })
    }
    function valorDe(d, forma) { const p = (d.pagamentos || []).find(x => x.forma === forma); return p && p.valor ? p.valor : "0,00" }
    function crediario(valor, n, primeiro) {
        const digitada = ler(primeiro), hoje = new Date()
        const conv = convenio ? new Date(hoje.getFullYear(), hoje.getMonth() + (convenio > hoje.getDate() ? 0 : 1), convenio) : null
        const erro = primeiro.trim() !== "" && !digitada ? "Data inválida (use dd/mm/aaaa)." : ""
        return {valor: valor, avisos: [], erro: erro,
                parcelas: valor === "0,00" || erro ? [] : meses(digitada || conv || dia(30), n).map((v, i) => ({numero: i + 1, vencimento: v, valor: valor}))}
    }
    function cheques(valor, c) {
        return {valor: valor, erro: "", campo: "", cheques: valor === "0,00" ? [] : meses(ler(c.primeiroBomPara) || new Date(), c.quantidade).map(v => ({numero: c.numero, bomPara: v, valor: valor}))}
    }
    function initTestCase() {
        const ok = d => ({ok: true, dados: d})
        const conta = {saldo: "120,00", jurosSugerido: "0,00", juros: "0,00", desconto: "0,00", total: "120,00", troco: "0,00", continuaDevendo: "0,00", abates: [], erro: ""}
        Api.respostas = {
            // A busca de cada tela (R8, BuscasDaTela): recusada, o programa repete o pedido até o núcleo confirmar.
            lembranca_ler: () => ok({de: "u1", estado: null}),
            lembranca_guardar: d => ok(d.estado === null ? {guardado: false, apagado: true} : {guardado: true}),
            menu: ok({todos: []}), trabalho_guardar: ok({id: "t1", guardadoHora: "14:32", resumoSha256: "h1", resumo: {id: "t1"}}), trabalho_concluir: ok({}), avisos_do_dia: ok([]), vales_abertos: ok([]), usuarios_listar: ok([]),
            formas_pagamento: ok([["dinheiro", "Dinheiro"], ["pix", "Pix"], ["cheque", "Cheque"], ["crediario", "Crediário"]].map(f => ({forma: f[0], nome: f[1], disponivel: true}))),
            caixa_estado: ok({aberto: true, caixa: "Caixa 1", souGaveta: true, historico: [], resumo: {sessao: {id: "s1", abertoEm: "2026-12-23T08:00:00", abertoPor: "Ana"}}}),
            venda_calcular: d => {
                const pago = (d.pagamentos || []).reduce((s, p) => s + Math.round(parseFloat(String(p.valor).replace(",", ".")) * 100 || 0), 0)
                const falta = Math.max(0, 9245 - pago)
                return ok({itens: d.itens.map(i => Object.assign({}, i, {total: "92,45", preco: "92,45", erro: ""})), subtotal: "92,45", descontoItens: "0,00", desconto: "0,00",
                    total: "92,45", falta: (falta / 100).toFixed(2).replace(".", ","), troco: "0,00", erroDesconto: "", erroEncomenda: "", encomendas: 0,
                    crediario: crediario(valorDe(d, "crediario"), d.parcelas, d.primeiroVencimento), cheques: cheques(valorDe(d, "cheque"), d.cheques)})
            },
            receber_cliente: ok({clienteId: "c1", nome: "Marina", telefone: "", documento: "", recebimentos: [], parcelas: [], situacao: {limite: 0, vencido: "0,00", emAberto: "120,00"}}),
            receber_calcular: d => ok(Object.assign({}, conta, {cheques: cheques("120,00", d.cheques)})),
            fluxo_caixa: ok({de: "01/12/2026", ate: "31/12/2026", entradas: "0,00", saidas: "0,00", resultado: "0,00", resultadoNegativo: false, realizado: [], saldoHoje: "0,00",
                atrasadoReceber: "0,00", atrasadoPagar: "0,00", previsto: [], saldoPrevisto: "0,00", saldoPrevistoNegativo: false}),
            dre_apurar: ok({periodo:{dias:20}}), dre_indicadores: ok(null), comissoes: ok({podeFechar: true, vendedores: [], fechamentos: []}),
            backup_ler: ok({rclone: true, reconectar: false, loteErro: "", fazendo: "", sincronizacao: false, drive: true, driveNaVersao: true, nuvem: true, temSenha: true, pasta: "/x", pastaPadrao: "/x", hora: "18:00", dias: 30, lista: [], ocupado: false, situacao: {nuvemErro: "", nuvemUltimo: "", erro: "", ultimo: "", ultimoTamanho: 0}, protecao: null, interrompida: null}),
            produto_abrir: ok(Object.assign(vazia(), {id: "p0", nome: "Pastilha de freio dianteira Gol G5", codigo: "0142", ncm: "87083090", unidade: "UN", estoque: "12", estoqueValor: 12, verCustos: true, precos: []})),
            produto_sugestoes: ok({marcas: [], categorias: [], montadoras: [], modelos: [], locais: [], unidades: [], origens: [], csosns: [{texto: "Automático", valor: ""}]}),
            backup_nuvem_lista: () => driveFora ? {ok: false, erro: "Sem internet agora."} : ok([])
        }
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.width = 1280; w.height = 900
        w.showNormal()
        Api.esperaTerminou()
        w.estado = {usuario: {id: "u1", nome: "Ana", papel: "gerente", gerente: true}, loja: "Loja", caixa: "Caixa 1"}
    }
    // As respostas da prova têm tudo o que o núcleo manda sempre (veja respostas_do_nucleo): nada sem valor na tela.
    function init() { failOnWarning(/(TelaCaixa|SecaoBackup|SecaoFluxo)\\.qml.*(TypeError|Unable to assign)/) }
    function cleanup() { fecharTudo(); convenio = 0; driveFora = true }
    function cleanupTestCase() { w.visible = false; w.destroy(); wait(30) }
    function fecharTudo() {
        if (t)
            for (const j of janelinhas(t))
                if (j.opened) { j.close(); tryVerify(() => !j.visible, 2000) }
    }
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
    function janelinhas(item, lista) {
        lista = lista || []
        for (const d of Array.from(item.data || [])) {
            if (d && typeof d.open === "function" && d.contentItem) lista.push(d)
            else if (d && d.data) janelinhas(d, lista)
        }
        return item.item ? janelinhas(item.item, lista) : lista
    }
    function tela(nome, dados) {
        w.trocarPara(nome, dados || {})
        wait(400)
        return t = todos(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined)[0].currentItem
    }
    function grupo(raizItem, nome) {
        const g = todos(raizItem, i => i.nome === nome && i.modelo !== undefined && aVista(i))
        compare(g.length, 1, "o grupo " + nome)
        return g[0]
    }
    function pilula(g, nome) {
        const p = todos(g, i => i.modelData !== undefined && i.modelData.nome === nome)[0]
        verify(p, "não há a pílula " + nome)
        return p
    }
    function acesa(g) { const p = todos(g, i => i.ativa === true)[0]; return p ? p.modelData.nome : "" }
    function campo(raizItem, rotulo) {
        const c = todos(raizItem, i => i.entrada !== undefined && i.rotulo !== undefined && i.rotulo.startsWith(rotulo) && aVista(i))
        compare(c.length, 1, "o campo " + rotulo)
        return c[0]
    }
    // O clique de quem já vê a tela parada. Enquanto um recado entra ou sai, as telas mudam de lugar, e o programa descarta o
    // clique de propósito (N6: Main.cliqueDescartado, decisão do dono de 18/11); o recado de um teste ainda saía no seguinte.
    function clicar(i) {
        tryVerify(() => !w.descartandoClique, 3000, "as telas não pararam")
        rolarAte(i)
        mouseClick(i)
    }
    // No vão (dono, 30/12/2026) a janelinha é mais baixa, e o que não cabe rola: a pessoa rola até ver o que vai tocar.
    function rolarAte(item) {
        let m = item.parent
        while (m && !(m.contentY !== undefined && m.contentHeight > m.height + 0.5))
            m = m.parent
        if (!m)
            return
        const y = item.mapToItem(m.contentItem, 0, 0).y
        m.contentY = Math.max(0, Math.min(m.contentHeight - m.height, Math.min(y - 8, Math.max(y + item.height + 8 - m.height, m.contentY))))
        wait(20)
    }
    function digitar(c, texto) {
        c.entrada.forceActiveFocus()
        c.entrada.selectAll()
        keyClick(Qt.Key_Backspace)
        for (const l of texto) keyClick(l)
        compare(c.texto, texto)
    }

    // ---- a janelinha de pagamento, com o crediário ou o cheque à vista ----
    function formaDaVenda(j, nome) {
        const botao = todos(j.contentItem, i => i.text === nome && i.clicked && aVista(i))[0]
        botao.forceActiveFocus()
        keyClick(Qt.Key_Return)
        const valor = () => todos(j.contentItem, i => i.prefixo === "R$" && i.entrada && i.rotulo === nome && aVista(i))[0]
        tryVerify(() => !!valor(), 2000, "o valor em " + nome)
        return valor()
    }
    function pagamento(forma) {
        tela("TelaVender")
        t.carrinho = [{produtoId: "p1", nome: "Pastilha", codigo: "0142", quantidade: "1", preco: "92,45", unidade: "UN"}]
        t.recalcular()
        t.abrirReceber()
        const j = janelinhas(t).find(d => typeof d.dadosPagamento === "function")
        tryVerify(() => j.opened, 2000)
        if (forma) {
            // Dev4: só as formas escolhidas mostram o campo.
            const nome = forma === "cheque" ? "Cheque" : "Crediário"
            digitar(formaDaVenda(j, nome), "92,45")
            wait(50)
        }
        return j
    }
    function recebimento() {
        tela("TelaReceber").abrirCliente("c1")
        t.abrirPagamento()
        const j = janelinhas(t).find(d => d.avisoRascunho !== undefined && d.calc !== undefined)
        tryVerify(() => j.opened, 2000)
        const forma = () => todos(j.contentItem, i => i.text === "Cheque" && i.tipo !== undefined && aVista(i))[0]
        tryVerify(forma, 2000)
        wait(200)
        clicar(forma())
        compare(j.forma, "cheque")
        wait(50)
        return j
    }
    readonly property var onde: ({
        crediario: {abrir: () => pagamento("crediario"), grupo: "Prazo do crediário", data: "1º vencimento", quantas: "Parcelas", primeira: "30", outra: "30/60", vazia: true},
        "cheques da venda": {abrir: () => pagamento("cheque"), grupo: "Prazo dos cheques", data: "Bom para", quantas: "Cheques", primeira: "30", outra: "30/60"},
        "cheques do Receber": {abrir: () => recebimento(), grupo: "Prazo dos cheques", data: "Bom para", quantas: "Cheques", primeira: "30", outra: "30/60"}
    })
    function casosDeOnde() { return Object.keys(onde).map(k => ({tag: k})) }
    // O que a pessoa vê nos dois campos.
    function visto(j, o) { return campo(j.contentItem, o.data).texto + " · " + campo(j.contentItem, o.quantas).texto }
    function insistir(p, oque, conferir) {
        for (const [n, f] of [["CLIQUE", () => clicar(p)], ["ENTER", () => keyClick(Qt.Key_Return)], ["ENTER_DO_LADO", () => keyClick(Qt.Key_Enter)], ["ESPACO", () => keyClick(Qt.Key_Space)]]) {
            p.forceActiveFocus(Qt.TabFocusReason)
            f()
            wait(10)
            conferir(n + " " + oque)
        }
    }
    function test_so_outra_pilula_muda_data() { return casosDeOnde() }
    function test_so_outra_pilula_muda(d) {
        const o = onde[d.tag], j = o.abrir(), g = grupo(j.contentItem, o.grupo), em30 = br(dia(30))
        // Escolher outra recalcula, como sempre.
        clicar(pilula(g, o.outra))
        compare(visto(j, o), (o.vazia ? "" : em30) + " · 2", "OUTRA_RECALCULA")
        compare(acesa(g), o.outra, "ACESA")
        insistir(pilula(g, o.outra), "na escolhida", oque => { compare(visto(j, o), (o.vazia ? "" : em30) + " · 2", oque); compare(acesa(g), o.outra, oque) })
        // A pessoa escreve a data dela: nenhuma pílula diz outro prazo, e só escolher uma delas tira a data dali.
        const minha = br(dia(45))
        digitar(campo(j.contentItem, o.data), minha)
        compare(acesa(g), "", "MENTIRA: com " + minha + " no campo, a pílula acesa diz " + acesa(g))
        pilula(g, o.primeira).forceActiveFocus(Qt.TabFocusReason)
        for (const k of [Qt.Key_Right, Qt.Key_End, Qt.Key_Left, Qt.Key_Home, Qt.Key_Right])
            keyClick(k)
        compare(visto(j, o), minha + " · 2", "SETAS mudaram a data")
        compare(acesa(g), "", "SETAS escolheram")
        keyClick(Qt.Key_Return)
        compare(visto(j, o), o.vazia ? " · 2" : em30 + " · 1", "OUTRA_RECALCULA pelo teclado")
        if (o.vazia)
            return
        // A quantidade digitada também conta: três cheques a partir de 30 dias é o "30/60/90"; quatro não é nenhuma.
        digitar(campo(j.contentItem, o.quantas), "3")
        compare(acesa(g), "30/60/90", "ACESA pela conta dos campos")
        digitar(campo(j.contentItem, o.quantas), "4")
        compare(acesa(g), "", "MENTIRA: quatro cheques")
        clicar(pilula(g, "À vista"))
        compare(visto(j, o), " · 1")
        compare(acesa(g), "À vista")
        insistir(pilula(g, "À vista"), "no À vista", oque => compare(visto(j, o), " · 1", oque))
    }
    // O rascunho feito num dia e retomado noutro: a data é a que a pessoa deixou, e já não é "30".
    function test_rascunho_de_outro_dia_data() { return casosDeOnde() }
    function test_rascunho_de_outro_dia(d) {
        const o = onde[d.tag], j = o.abrir(), g = grupo(j.contentItem, o.grupo), minha = br(dia(27))
        if (o.vazia)
            j.restaurarPagamento(Object.assign(j.dadosPagamento(), {primeiroVencimento: minha, parcelas: "1"}))
        else {
            const painel = todos(j.contentItem, i => typeof i.usarPrazo === "function" && aVista(i))[0]
            const veio = {quantidade: "1", primeiroBomPara: minha, banco: "Itaú", numero: "000123", prazo: "30"}
            if (d.tag === "cheques da venda")
                j.restaurarPagamento(Object.assign(j.dadosPagamento(), {cheques: veio, prazoCheque: "30"}))
            else
                painel.restaurar(veio)
        }
        compare(visto(j, o), minha + " · 1", "RASCUNHO")
        compare(acesa(g), "", "MENTIRA: " + minha + " não é daqui a 30 dias")
        clicar(pilula(g, "30"))
        compare(visto(j, o), (o.vazia ? "" : br(dia(30))) + " · 1", "daqui a 30 dias")
        compare(acesa(g), "30")
    }
    // O cliente de convênio vence no dia dele, e não em 30 dias: nenhuma pílula diz o contrário.
    function test_dia_do_convenio() {
        const o = onde.crediario, j = o.abrir(), g = grupo(j.contentItem, o.grupo)
        compare(acesa(g), "30")
        convenio = dia(30).getDate() === 5 ? 6 : 5
        t.clienteId = "c9"
        j.atualizar()
        compare(acesa(g), "", "MENTIRA: o vencimento é " + j.calc.crediario.parcelas[0].vencimento)
        clicar(pilula(g, "30/60"))
        compare(visto(j, o), " · 2", "a escolha continua valendo para as parcelas")
        compare(j.calc.crediario.parcelas.length, 2)
        compare(acesa(g), "", "MENTIRA no convênio")
        t.clienteId = ""
    }

    // ---- o caminho do balcão ----
    function test_caminho_do_balcao() {
        const j = pagamento(""), valores = todos(j.contentItem, i => i.prefixo === "R$" && i.entrada && aVista(i))
        tryVerify(() => valores[0].entrada.activeFocus, 1000, "FOCO_INICIAL: Dinheiro")
        compare(valores[0].entrada.selectedText, "92,45", "o valor já vem selecionado")
        const concluir = todos(j.contentItem, i => i.text === "Concluir venda" && i.tipo !== undefined)[0]
        keyClick(Qt.Key_Return)
        verify(concluir.activeFocus, "ENTER: só dinheiro, vai ao Concluir")
        // Dividido em três, com o crediário e os cheques abertos: o Enter vai de valor em valor, sem parar nas pílulas.
        digitar(valores[0], "12,45")
        for (const [i, nome] of [[2, "Cheque"], [3, "Crediário"]]) {
            valores[i] = formaDaVenda(j, nome)
            digitar(valores[i], "40,00")
        }
        verify(aVista(grupo(j.contentItem, "Prazo do crediário")) && aVista(grupo(j.contentItem, "Prazo dos cheques")))
        valores[0].focar()
        for (const [n, i] of [["Cheque", valores[2].entrada], ["Crediário", valores[3].entrada], ["Concluir", concluir]]) {
            keyClick(Qt.Key_Return)
            verify(i.activeFocus, "ENTER: devia estar em " + n + ", está em " + w.activeFocusItem)
        }
        compare(Api.chamados.filter(c => c.cmd === "venda_concluir").length, 0)
    }
    // Na v17 as pílulas não recebiam o Tab: quem dava Tab e escrevia o número escrevia no campo seguinte. Nos prazos,
    // continua assim.
    function test_numero_nas_pilulas_data() {
        return [{tag: "crediario", seguinte: "Parcelas"}, {tag: "cheques da venda", seguinte: "Nº do 1º cheque"}, {tag: "cheques do Receber", seguinte: "Nº do 1º cheque"}]
    }
    function test_numero_nas_pilulas(d) {
        const o = onde[d.tag], j = o.abrir(), g = grupo(j.contentItem, o.grupo), alvo = campo(j.contentItem, d.seguinte)
        const antes = acesa(g)
        todos(g, i => i.modelData !== undefined)[2].forceActiveFocus(Qt.TabFocusReason)
        for (const k of ["1", "2"])
            keyClick(k)
        verify(alvo.entrada.activeFocus, "NUMERO_PERDIDO: o cursor ficou em " + w.activeFocusItem)
        compare(alvo.texto, "12", "NUMERO_PERDIDO")
        // O campo avisou a tela, como se a pessoa tivesse escrito nele.
        const c = Api.chamados.filter(x => x.cmd === (d.tag === "cheques do Receber" ? "receber_calcular" : "venda_calcular")).pop().dados
        compare(String(d.tag === "crediario" ? c.parcelas : c.cheques.numero), "12", "a tela não soube do número")
        if (d.tag !== "crediario") {
            compare(acesa(g), antes)
            // Já escrito, o número do cheque não muda sem a pessoa ver: o algarismo teclado na pílula não se junta a ele,
            // e o cursor fica na pílula.
            for (const escrito of ["12", "000123"]) {
                digitar(alvo, escrito)
                const p = pilula(g, "30"), chamados = Api.chamados.length
                p.forceActiveFocus(Qt.TabFocusReason)
                keyClick("5")
                compare(alvo.texto, escrito, "NUMERO_DO_CHEQUE mudou sozinho")
                verify(p.activeFocus, "JÁ ESCRITO: o cursor saiu da pílula")
                compare(Api.chamados.length, chamados, "JÁ ESCRITO: avisou a tela")
                compare(acesa(g), antes, "JÁ ESCRITO: a escolha mudou")
            }
            // Cheio, nada muda, e o cursor não sai do lugar.
            digitar(alvo, "12345678901234567890")
            const p = pilula(g, "30"), chamados = Api.chamados.length
            p.forceActiveFocus(Qt.TabFocusReason)
            keyClick("7")
            compare(alvo.texto, "12345678901234567890")
            verify(p.activeFocus, "CHEIO: o cursor saiu da pílula")
            compare(Api.chamados.length, chamados, "CHEIO: avisou a tela")
        }
    }
    // Fora dos prazos, o número digitado numa pílula não escreve em lugar nenhum: nem data, nem nome, nem dado do imposto.
    function test_numero_fora_dos_prazos_data() {
        return [
            {tag: "fluxo", tela: "TelaFinanceiro", dados: {secao: "fluxo"}, grupos: ["Período"], cheio: "Período"},
            {tag: "comissoes", tela: "TelaFinanceiro", dados: {secao: "comissoes"}, grupos: ["Período"], cheio: "Período"},
            {tag: "painel", tela: "TelaPainel", dados: {secao: "pecas"}, grupos: ["Parte do Painel", "Período"], datas: true},
            {tag: "peca", tela: "TelaPeca", dados: {produtoId: "p0"}, grupos: ["Tipo do cadastro", "Imposto"], cheio: "Nome da peça"},
            {tag: "peca nova", tela: "TelaPeca", dados: {}, grupos: ["Tipo do cadastro", "Imposto"]}
        ]
    }
    function test_numero_fora_dos_prazos(d) {
        tela(d.tela, d.dados)
        const campos = () => todos(t, i => i.entrada !== undefined && i.rotulo !== undefined).map(c => (c.rotulo || c.dica) + "=" + c.texto).join("; ")
        if (d.datas) {
            clicar(pilula(grupo(t, "Período"), "Escolher datas"))
            const datas = todos(t, i => i.dica === "dd/mm/aaaa" && aVista(i))
            digitar(datas[0], "01/12/2026")
            digitar(datas[1], "20/12/2026")
        }
        const antes = campos()
        if (d.tag === "peca")
            verify(antes.includes("Nome da peça=Pastilha de freio") && antes.includes("NCM=87083090"), antes)
        for (const nome of d.grupos) {
            if (d.tela === "TelaPeca" && nome === "Imposto") {
                t.mudarVista("fiscal")
                waitForPolish(w)
            }
            const g = grupo(t, nome), estava = acesa(g)
            for (const p of todos(g, i => i.modelData !== undefined)) {
                const chamados = Api.chamados.length
                p.forceActiveFocus(Qt.TabFocusReason)
                for (const k of ["1", "5"])
                    keyClick(k)
                compare(campos(), antes, "NUMERO_NO_LUGAR_ERRADO: " + nome + ", " + p.modelData.nome)
                verify(p.activeFocus, "CURSOR saiu da pílula " + p.modelData.nome)
                compare(acesa(g), estava, "ESCOLHA mudou sozinha")
                compare(Api.chamados.length, chamados, "a tela foi avisada")
            }
        }
        if (d.tela === "TelaPeca")
            verify(!t.alterado, "ALTERADO sem mudança")
    }

    // ---- os períodos ----
    function test_periodo_data() { return [{tag: "fluxo", passado: "Mês passado"}, {tag: "comissoes", passado: "Mês passado"}] }
    function test_periodo(d) {
        tela("TelaFinanceiro", {secao: d.tag})
        const g = grupo(t, "Período"), datas = () => todos(t, i => i.entrada !== undefined && i.maximo === 10 && aVista(i))
        compare(datas().length, 2)
        for (const k of [0, 1]) {
            clicar(pilula(g, d.passado))
            compare(acesa(g), d.passado)
            const c = datas()[k], pronta = c.texto
            digitar(c, "15/03/2026")
            compare(acesa(g), "", "MENTIRA: a data já não é a do " + d.passado)
            clicar(pilula(g, d.passado))
            compare(c.texto, pronta, "voltar ao período pronto")
        }
    }
    // A pílula acesa é a dos números que estão na tela: abrir as datas não acende "Escolher datas" antes de vê-las.
    function test_painel_desistir_das_datas() {
        tela("TelaPainel", {secao: "pecas"})
        const g = grupo(t, "Período"), datas = () => todos(t, i => i.dica === "dd/mm/aaaa" && aVista(i))
        const pedidos = () => Api.chamados.filter(c => c.cmd === "dre_indicadores")
        const pedido = () => { const f = pedidos().pop().dados; return f.periodo + " " + f.de + " " + f.ate }
        for (const escrito of ["", "01/12/2026"]) {
            compare(acesa(g), "Mês atual")
            const antes = pedidos().length
            clicar(pilula(g, "Escolher datas"))
            tryVerify(() => datas().length === 2, 1000, "ESCOLHER_DATAS")
            compare(acesa(g), "Mês atual", "MENTIRA: os números ainda são os do Mês atual")
            tryVerify(() => datas()[0].entrada.activeFocus, 1000, "o cursor não foi para a data")
            if (escrito)
                digitar(datas()[0], escrito)
            // Tocar no período aceso não muda nada.
            clicar(pilula(g, "Mês atual"))
            compare(datas().length + datas()[0].texto + acesa(g), "2" + escrito + "Mês atual", "a pílula acesa mudou alguma coisa")
            // "Escolher datas" de novo fecha as datas, sem pedir outros números.
            clicar(pilula(g, "Escolher datas"))
            compare(datas().length, 0, "DESISTIR das datas")
            compare(pedidos().length + acesa(g), antes + "Mês atual", "fechar as datas pediu outros números")
        }
        pilula(g, "Escolher datas").forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => datas().length === 2 && datas()[0].entrada.activeFocus, 1000, "pelo teclado, o cursor não foi para a data")
        compare(datas()[0].texto, "01/12/2026", "a data escrita se perdeu ao fechar")
        compare(acesa(g), "Mês atual", "MENTIRA pelo teclado")
        digitar(datas()[1], "20/12/2026")
        // Com as duas datas escritas, mas antes de pedir os números delas, "Escolher datas" ainda fecha sem pedir nada.
        const escritas = pedidos().length
        clicar(pilula(g, "Escolher datas"))
        compare(datas().length + acesa(g) + (pedidos().length - escritas), "0Mês atual0", "DESISTIR com as duas datas escritas")
        // Reabertas com as duas datas escritas, mostram os números delas.
        clicar(pilula(g, "Escolher datas"))
        tryVerify(() => datas().length === 2 && datas()[0].entrada.activeFocus, 1000, "reabrir as datas")
        compare(acesa(g) + " " + pedido(), "Escolher datas personalizado 01/12/2026 20/12/2026")
        // O Enter na última data mostra os números das datas novas.
        digitar(datas()[1], "15/12/2026")
        keyClick(Qt.Key_Return)
        compare(pedido(), "personalizado 01/12/2026 15/12/2026")
        compare(acesa(g), "Escolher datas")
        // O cartão recolhe. A pílula acesa não relê e Mudar repõe o que foi digitado.
        const vistas = pedidos().length
        clicar(pilula(g, "Escolher datas"))
        compare(datas().length + acesa(g) + (pedidos().length - vistas), "0Escolher datas0")
        clicar(todos(t, i => i.text === "Mudar" && typeof i.clicked === "function" && aVista(i))[0])
        tryVerify(() => datas().length === 2)
        compare(datas()[0].texto + " " + datas()[1].texto, "01/12/2026 15/12/2026")
        // Outro período fecha as datas e mostra os números dele.
        clicar(pilula(g, "Mês anterior"))
        compare(datas().length + acesa(g), "0Mês anterior")
        // Reabertas com as duas datas escritas, mostram os números delas.
        clicar(pilula(g, "Escolher datas"))
        tryVerify(() => datas().length === 2, 1000, "reabrir as datas")
        compare(acesa(g) + " " + pedido(), "Escolher datas personalizado 01/12/2026 15/12/2026")
        clicar(pilula(g, "Ano"))
        // As datas guardadas vão junto, mas só "personalizado" as lê (dre.rs).
        compare(datas().length + acesa(g) + " " + pedido().split(" ")[0], "0Ano ano")
    }
    // Por que o clique logo depois de um recado não vale, e o do `clicar` vale: as telas ainda estão mudando de lugar.
    function test_clique_com_o_recado_saindo() {
        tela("TelaPainel", {secao: "pecas"})
        const g = grupo(t, "Período"), datas = () => todos(t, i => i.dica === "dd/mm/aaaa" && aVista(i)).length
        const recado = findChild(w.contentItem, "cartaoDoAviso")
        w.abismoLigado = false // com o abismo, nada muda de lugar em cima dele: a regra é do cartão
        w.avisar("Sem internet agora.", "erro")
        tryVerify(() => aVista(recado) && !w.descartandoClique, 3000, "o recado não chegou")
        mouseClick(recado)
        tryCompare(w, "descartandoClique", true, 1000)
        mouseClick(pilula(g, "Escolher datas"))
        compare(datas(), 0, "o clique valeu com as telas mudando de lugar")
        clicar(pilula(g, "Escolher datas"))
        tryVerify(() => datas() === 2, 1000, "ESCOLHER_DATAS")
        w.abismoLigado = true
    }
    // A lista da nuvem que não veio: a pílula volta ao computador, e tocar nela tenta de novo.
    function test_nuvem_de_novo() {
        const c = Qt.createQmlObject("import rustinho; SecaoBackup { width: 900 }", w.contentItem)
        try {
            c.carregar()
            c.todas = true
            wait(50)
            const g = grupo(c, "Onde o backup está guardado")
            c.y = 300 - g.mapToItem(c, 0, 0).y
            const pedidos = () => Api.chamados.filter(x => x.cmd === "backup_nuvem_lista").length, antes = pedidos()
            clicar(pilula(g, "No Google Drive"))
            tryCompare(c, "buscandoNuvem", false)
            compare(acesa(g), "Neste computador", "NUVEM: sem a lista, não diz que está no Google Drive")
            driveFora = false
            clicar(pilula(g, "No Google Drive"))
            tryCompare(c, "buscandoNuvem", false)
            compare(pedidos(), antes + 2, "NUVEM: não dá para tentar de novo")
            compare(acesa(g), "No Google Drive")
        } finally {
            // O recado da falha fica até o toque e encurta a tela: sai antes do próximo caso.
            w.avisosDoAbismo.esvaziar()
            c.destroy()
            wait(400)
        }
    }
}
""".replace("@VAZIA@", VAZIA)


def sem_nome(raiz):
    """Os grupos de pílulas que não dizem ao leitor de tela o que escolhem."""
    achados = []
    for p in sorted((raiz / "app/qml").glob("*.qml")):
        texto = re.sub(r"//[^\n]*", "", p.read_text(encoding="utf-8"))
        for m in re.finditer(r"\bPilulas\s*\{", texto):
            fundo, fim = 1, m.end()
            while fundo:
                fundo += {"{": 1, "}": -1}.get(texto[fim], 0)
                fim += 1
            # Só o que é do grupo: o que está entre chaves é do modelo ou das ligações.
            proprio = re.sub(r"\{[^{}]*\}", "", texto[m.end():fim - 1])
            if not re.search(r'^\s*nome\s*:\s*"[^"]{4,}"', proprio, re.M):
                achados.append(f"{p.name}:{texto.count(chr(10), 0, m.start()) + 1}")
    return achados


# Os campos que recebem o número digitado numa pílula: só os do caminho do balcão. Um a mais pode escrever onde ninguém pediu.
DESTINOS = {"PainelCheques.qml": ["numero"], "TelaVender.qml": ["campoParcelas"]}


def destinos(raiz):
    achados = {}
    for p in sorted((raiz / "app/qml").glob("*.qml")):
        if p.name != "Pilulas.qml" and (l := re.findall(r"\bnumeroPara\s*[:=]\s*([^\n;}]+)", re.sub(r"//[^\n]*", "", p.read_text(encoding="utf-8")))):
            achados[p.name] = [x.strip() for x in l]
    return achados


# O que o Caixa, o Backup e o Fluxo de caixa leem sem perguntar se veio: o núcleo manda sempre.
SEMPRE = {
    "nucleo/src/operacao/caixa.rs": ('fn caixa_estado(', ['"aberto": ', '"historico": historico,', '"lojaToda": ', '"souGaveta": ']),
    "nucleo/src/integracoes/backup.rs": ('pub fn resumo(', ['"rclone": rclone_ok,', '"drive": drive,', '"driveNaVersao": ', '"situacao": ', '"lista": ']),
    "nucleo/src/operacao/financeiro.rs": ('pub struct Fluxo {', ["pub entradas: String,", "pub saidas: String,", "pub resultado: String,", "pub saldo_hoje: String,"]),
}


def respostas_do_nucleo(raiz):
    faltam = []
    for arquivo, (comeco, campos) in SEMPRE.items():
        texto = (raiz / arquivo).read_text(encoding="utf-8")
        parte = texto[texto.index(comeco):]
        parte = parte[:parte.index("\n}\n") if comeco.startswith("pub") else parte.index("\n    }\n")]
        faltam += [f"{arquivo}: {c}" for c in campos if c not in parte]
    return faltam


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    codigo = bancada.rodar(raiz, CENA, casos=["Prazos024::" + c for c in sys.argv[2:]])
    anonimos = sem_nome(raiz)
    if anonimos:
        print("REPROVADO: SEM_NOME para o leitor de tela: " + ", ".join(anonimos))
    if destinos(raiz) != DESTINOS:
        print(f"REPROVADO: DESTINO do número das pílulas: {destinos(raiz)} em vez de {DESTINOS}")
        codigo = 1
    faltam = respostas_do_nucleo(raiz)
    if faltam:
        print("REPROVADO: o núcleo não manda mais: " + "; ".join(faltam))
    raise SystemExit(codigo or bool(anonimos or faltam))
