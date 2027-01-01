#!/usr/bin/env python3
"""024 T071. Clique de verdade em cada botão de cada janelinha do programa, na tela dela, com o Main de verdade.

Uma propriedade nova na janelinha pode tapar o nome de algo da tela, e o botão fica mudo sem ninguém ver. Aqui:
- cada `Painel` do código (e o que nasce dele: a pergunta, a senha, as escolhas) ganha um nome de prova, e todos têm de abrir;
- cada botão aceso e à vista recebe um clique do mouse. O clique tem de chegar, e algo tem de mudar: um pedido ao núcleo,
  outra janelinha, um recado, a tela;
- a tela que troca com a janelinha aberta: a pergunta sem resposta não some calada, e a que só informa não diz "Nada foi
  feito" (PERGUNTAS);
- dentro do vão (dono, 30/12/2026), nos três tamanhos e com um aviso junto: o título e os botões do pé à vista, o resto rolando
  por dentro, nada fora do cartão (SEM_PE: as que não têm botões no pé);
- direto no preto, nos quatro visuais: sem cartão em volta, o texto solto branco, e tudo legível;
- com ela aberta, tocar fora e os atalhos da tela não fazem nada, e nada do que foi digitado se perde; a seta fecha, volta um
  passo ou pergunta, menos nas que esperam (SEM_SETA);
- nenhum erro do QML ("is not a function", nome que não existe).

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_janelinhas_telas.py [raiz] [caso...]
Com RUSTINHO_FOTOS=<pasta>, grava a foto de cada uma no preto.
"""
import json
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
    function semChave(objeto, chave) { const novo = Object.assign({}, objeto); delete novo[chave]; return novo }
    function comGerenteEscolhido(dados, gerentes, i) { return dados }
    function chamarDemorado(cmd, dados, texto, depois) { depois(responder(cmd, dados)) }
    function gravarDemorado(cmd, dados, texto, depois, chave) { depois(responder(cmd, dados)) }
    function imprimir(tipo, id, depois) { depois(JSON.parse(Sistema.imprimir(tipo, id))) }
    function gerentesParaEscolher() { return [] }
    // A consulta do gerente é conferida enquanto a tela está à vista (ConferirConsulta).
    signal conferirConsultas()
    property bool consultasSuspensas: false
    function comandoAtivo() { return false }
    // Para a volta em que o núcleo aceita: o pedido do botão dá certo, com estes dados; o que a tela relê depois, não.
    // O campo que o clique larga ainda arruma o número: esse pedido não conta.
    // Num objeto comum: numa propriedade, a conta refaria as ligações da tela que perguntam ao núcleo.
    readonly property var volta: ({aceita: 0, dados: null})
""").replace('return r !== undefined ? r : {ok: false, erro: "Prova"}',
                                              'return r !== undefined ? r : !cmd.startsWith("numero_") && volta.aceita && volta.aceita-- ? {ok: true, dados: volta.dados} : {ok: false, erro: "Prova"}')
SISTEMA = bancada.SISTEMA.replace("function abrir_em_segundo_plano() {}", """function abrir_em_segundo_plano() {}
    signal salvou(int numero, string resposta)
    function excluir_da_captura(sim) { return true }
    function ocupado() { return false }
    function imprimir(tipo, id) { Api.responder("imprimir", {tipo: tipo, id: id}); return JSON.stringify({ok: true, dados: {impresso: true}}) }
    function nome_do_print(loja) { Api.responder("print"); return "codigo.png" }
    function destino_de_teste_do_print() { return "cancelar" }
    function desenhos_do_print() { return "" }""")

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "JanelinhasTelas024"
    when: windowShown
    width: 100; height: 100
    property var w: null
    property int cliques: 0
    property var abertas: []
    readonly property var nomes: NOMES

    function ok(d) { return {ok: true, dados: d} }
    function initTestCase() {
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        responder()
        w = c.createObject(null)
        w.showNormal()
        w.width = 1366
        w.height = 768
        Api.esperaTerminou()
        w.estado = {usuario: {id: "u1", nome: "Ana", papel: "gerente", gerente: true}, loja: "Loja", caixa: "Caixa 1", validadeOrcamento: 7}
        w.requestActivate()
        tryVerify(() => w.active, 3000)
    }
    function cleanupTestCase() {
        w.visible = false
        w.destroy()
        wait(30)
    }
    readonly property var peca: ({id: "p1", codigo: "101", nome: "Amortecedor", marca: "Cofap", preco: "10,00", precoPadrao: "10,00", estoque: "3", unidade: "UN", ativo: true, aplicacoes: "", local: ""})
    readonly property var contaPaga: ({id: "c1", descricao: "Aluguel", fornecedor: "", categoria: "", categoriaId: "", documento: "", parcela: "1/1", competencia: "",
        vencimento: "10/12/2026", valor: "150,00", saldo: "50,00", pago: "100,00", observacoes: "", situacao: "aberta", compraId: "k1", diasAtraso: 0})
    readonly property var compra: ({id: "k1", situacao: "lancada", numero: "1", fornecedor: "ABC", fornecedorDocumento: "", fornecedorCidade: "", natureza: "", totalProdutos: "", frete: "", ipi: "",
        icmsSt: "", desconto: "", total: "", custoTotal: "", itens: [], duplicatas: [], freteExtra: "", observacoes: "", atualizarPrecos: true, gerarPagar: false, assinaturaTexto: "", autorizacaoTexto: "",
        autorizacao: "", avisoDestinatario: "", chave: "35260611111111000111550010000000421000000421", pendentes: 0, novas: 0, ignorados: 0, parcelasPagar: 0, podeLancar: true})
    readonly property var fichaDaPeca: ({id: "p1", tipo: "peca", nome: "Amortecedor", codigo: "6625", codigoAviso: "", marca: "", unidade: "PC", codigoBarras: "", codigoOriginal: "", categoria: "", ativo: true,
        verCustos: true, custo: "14,09", precos: [{tabela: 1, nome: "Revenda", preco: "28,18", lucro: "100"}], acompanha: true, estoqueInicial: "", estoqueMinimo: "", local: "", ncm: "", cest: "", origem: 0,
        csosn: "102", monofasico: false, anpCodigo: "", anpDescricao: "", variacao: "", variacoes: [], precoAberto: false, ofertaPreco: "", ofertaAte: "", fiscal: {issAliquota: ""}, peso: "", descontoMaximo: "",
        comissao: "", observacoes: "", aplicacoes: [], equivalentes: [], fornecedores: []})
    readonly property var cheque: ({id: "x1", numero: "77", valor: "100,00", situacao: "carteira", bomPara: "10/12/2026", diasPara: 0, conta: "", cliente: "Marina", clienteId: ""})
    function usosDoCheque(usos) { return {usos: usos, versao: "v1", situacao: "carteira", novaConferencia: false} }
    // Outro gerente da loja, com a conta que pode ser recuperada.
    readonly property var outroGerente: ({id: "u2", nome: "Bia", ativo: true, gerente: true, voce: false, contasDeGerente: 1, contaParaSubstituir: "g2", saiuDaLoja: false, cargoPendente: false})
    function responder() {
        const cliente = {id: "p1", nome: "Marina", telefone: "", documento: "", ativo: true}
        Api.respostas = {
            trabalho_guardar: ok({id: "t1", guardadoHora: "14:32", resumoSha256: "h1"}),
            trabalho_concluir: ok({}), trabalho_descartar: ok({}),
            venda_abrir: ok({id: "v1", tipo: "venda", situacao: "concluida", itens: [], pagamentos: [], parcelas: [],
                             cheques: [], total: "0,00", subtotal: "0,00", troco: "0,00", desconto: "0,00"}),
            // As lembranças da busca de cada tela: nada guardado, e o núcleo aceita guardar e apagar.
            lembranca_ler: () => ok({de: "u1", estado: null}),
            lembranca_guardar: d => ok(d.estado === null ? {guardado: false, apagado: true} : {guardado: true}),
            menu: ok({todos: []}), avisos_do_dia: ok([]), permissao: ok({pode: true}),
            // A ficha desta loja libera os custos. Resultados não fazem parte da ficha.
            olho_privacidade: p => ok({protegidos:["resultados"],
                liberados:(p.grupos || []).filter(g => g !== "resultados"), autorizado:false}),
            contas_loja: ok([{id: "caixa-geral", nome: "Caixa geral", saldo: "500,00", saldoInicial: "0,00", ativo: true, tipo: "caixa"},
                             {id: "b1", nome: "Banco", saldo: "900,00", saldoInicial: "0,00", ativo: true, tipo: "banco"}]),
            categorias: ok([{id: "k1", nome: "Aluguel", tipo: "despesa", ativo: true}]),
            unidades_listar: ok(["UN", "PC", "KG"].map(s => ({sigla: s, descricao: "Unidade " + s, fracionada: false, produtos: 0, vendida: 0, linha: 1}))),
            unidade_uso: ok({pecas: 0}),
            produtos_buscar: ok({itens: [peca], total: 1}),
            formas_pagamento: ok([{forma: "dinheiro", nome: "Dinheiro", disponivel: true}, {forma: "pix", nome: "Pix", disponivel: true}]),
            pagar_formas: ok({formas: [{forma: "dinheiro", nome: "Dinheiro", disponivel: true}, {forma: "boleto", nome: "Boleto", disponivel: true}],
                contas: [{id: "caixa-geral", nome: "Caixa geral", saldo: "500,00", tipo: "caixa"}, {id: "b1", nome: "Banco", saldo: "9,00", tipo: "banco"}],
                gaveta: null, categorias: [{id: "k1", nome: "Aluguel", tipo: "despesa", ativo: true}]}),
            pagar_ficha: ok({motivoCancelamento: "", parcela: contaPaga,
                pagamentos: [{id: "g1", data: "10/12/2026", forma: "Pix", chequeNumero: "", origem: "Banco", usuario: "Ana", juros: "0,00", desconto: "0,00",
                              estornado: false, motivoEstorno: "", total: "100,00"}]}),
            receber_calcular: ok({saldo: "120,00", jurosSugerido: "0,00", juros: "0,00", desconto: "0,00", total: "120,00", troco: "0,00",
                                  continuaDevendo: "0,00", abates: [], cheques: null, erro: ""}),
            numero_somar: ok({texto: "150,00"}),
            pagar_calcular: ok({total: "50,00", desconto: "0,00"}),
            // Antes de cada pergunta sobre um cheque, a tela confere os usos dele: aqui, nenhum repetido.
            cheques_painel: d => d && d.conferirId ? ok(usosDoCheque([])) : {ok: false, erro: "Prova"},
            dre_classificacao: ok({categorias: [{id: "k1", nome: "Aluguel", grupo: "g1"}], grupos: [{id: "g1", nome: "Despesas fixas"}]}),
            dre_metas: ok([{periodo: "mes", periodoRotulo: "dezembro de 2026", indicador: "vendas", indicadorNome: "Vendas", vendedor: "Loja", vendedorId: "", meta: "R$ 10,00", realizado: "R$ 5,00", diferenca:"R$ -5,00", percentual:"50%", parte:0.5, atingida:false, unidade:"R$"}]),
            dre_detalhe: ok({nome: "Vendas", quantidade: 1, total: "10,00", itens: [{data: "23/12/2026", descricao: "Venda", detalhe: "", valor: "10,00"}]}),
            usuarios_listar: ok([{id: "u1", nome: "Ana", ativo: true}, outroGerente]),
            codigo_de_recuperacao_previa: ok({semMudancas: "", texto: "O de antes deixa de valer.", ultima: "", revisao: "r1"}),
            codigo_de_recuperacao_ver: ok({codigo: "ABCD-EFGH", matriz: ["101", "010", "101"], loja: "Loja", computador: "Caixa 1", geradoEm: "23/12/2026"}),
            compra_abrir: ok(compra), compra_estornar: ok(Object.assign({}, compra, {situacao: "estornada"})),
            produto_abrir: ok(fichaDaPeca), inicio_copias: ok([{caminho: "/c", quando: "ontem", loja: "Loja"}]),
            precos_previa: ok({precisaConfirmar: true, lucros: [], alcancadas: 1, pecasComPrecoNovo: 1, precosNovos: 1, mudancas: [], previa: "x",
                deFora: {mudadasAMao: 0, precoAberto: 0, semCusto: 0, juntadas: 0, apagadas: 0, acimaDoLimite: 0}}),
            os_abrir: ok({id: "o1", situacao: "orcamento", atrasada: false, historico: [], numero: "12", clienteId: "c", cliente: "Ana", telefone: "", placa: "ABC1234",
                veiculo: "Fiat", km: "", defeito: "", diagnostico: "", observacoes: "", previsao: "", descontoTexto: "", mecanicoId: "", calculo: {itens: [], total: "0,00"}}),
            os_calcular: ok({itens: [], total: "0,00"}), mecanicos: ok([]),
            caixa_fechar_previa: ok({contado: "150,00", esperado: "150,00", diferenca: "0,00", certo: true}),
            caixa_estado: ok({caixa:"Caixa 1", aberto:true, souGaveta:true, historico:[], computadores:[],
                resumo:{sessao:{id:"s1", abertoEm:"2026-12-30T08:00:00", abertoPor:"Ana", troco:"150,00"},
                        esperado:"150,00", porForma:[], recebidoPorForma:[], porUsuario:[], movimentos:[],
                        vendas:0, recebimentos:0, totalRecebido:"0,00", totalVendido:"0,00"}}),
            vendas_listar: ok([]),
            devolucao_venda: ok({numero:3, situacao:"concluida", total:"10,00", itens:[]}),
            devolucao_calcular: ok(null),
            conta_saida_previa: ok({ultimoGerente: false, esperando: null, permissoesParaDeixar: 0, gerentes: [], candidatos: [], escolhasRestantes: 3, lojaCheia: false,
                texto: "", textoSemEscolha: "", textoSemSenha: "", textoSoSairDaLoja: "", textoOutraConta: "", textoRascunhos: "Fica guardado."})
        }
        Api.chamados = []
        Api.volta.aceita = 0
        Tema.oculto = false
    }

    // ---- Achar as coisas ----
    function filhosDe(o) {
        const l = []
        for (const nome of ["contentData", "data", "children", "resources"])
            if (o[nome] !== undefined && o[nome] !== null && o[nome].length !== undefined)
                for (const f of Array.from(o[nome])) l.push(f)
        for (const nome of ["contentItem", "item", "currentItem", "background"])
            if (o[nome]) l.push(o[nome])
        return l
    }
    function achar(nome) {
        const vistos = new Set(), fila = [w]
        while (fila.length) {
            const o = fila.pop()
            if (!o || typeof o !== "object" || vistos.has(o)) continue
            vistos.add(o)
            if (o._prova === nome) return o
            for (const f of filhosDe(o)) fila.push(f)
        }
        return null
    }
    // A seção (ou a tela) onde a janelinha foi escrita.
    function dono(nome) {
        // Pelo lugar em que foi escrita: aberta, o `parent` dela é o vão (dono, 30/12/2026).
        const vistos = new Set(), fila = [w]
        while (fila.length) {
            const o = fila.pop()
            if (!o || typeof o !== "object" || vistos.has(o)) continue
            vistos.add(o)
            for (const f of filhosDe(o)) {
                if (f && f._prova === nome) return o
                fila.push(f)
            }
        }
        return null
    }
    // O lugar dela na janela. O vão tem de ter parado: até lá, os cliques não vão para lugar nenhum (N6).
    function lugarDela(j) {
        const p = j.background.mapToItem(null, 0, 0)
        return {x: p.x, y: p.y, width: j.width, height: j.height}
    }
    function dentroDoVao(j, nome) {
        const v = w.telaPartida
        tryVerify(() => !v.movendo && !v.descartando, 3000, "o vão não parou")
        const l = lugarDela(j)
        verify(v.comFolha && l.y >= v.corteAgora - 0.5 && l.y + l.height <= v.corteAgora + v.vao + 0.5 && v.corteAgora + v.vao <= w.height + 0.5,
               "FORA_DO_VAO: " + nome + " " + JSON.stringify(l) + " em " + v.corteAgora + " a " + (v.corteAgora + v.vao))
    }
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
    function janelinhasAbertas() { return Array.from(ServicosDaTela.janelinhasAbertas || []) }
    function botoes(j) { return todos(j.contentItem, i => i.tipo !== undefined && i.altura !== undefined && i.text !== undefined && aVista(i) && i.enabled && i.width > 0) }

    // Tudo o que a pessoa (ou o núcleo) percebe: os pedidos, as janelinhas abertas, a tela e os textos à vista.
    // Da raiz da janela: as pílulas do vão não são filhas da tela nem da camada das janelinhas.
    function raizDaJanela() { let r = w.contentItem; while (r.parent) r = r.parent; return r }
    function retrato() {
        const textos = todos(raizDaJanela(), i => typeof i.text === "string" && i.text !== "" && aVista(i))
        return JSON.stringify([Api.chamados.length, janelinhasAbertas().map(j => j._prova + j.titulo), String(pilha().currentItem),
                               textos.map(i => i.text + (i.checked === true) + (i.tipo || ""))])
    }

    function limparTudo() {
        for (let i = 0; i < 8 && janelinhasAbertas().length; ++i) {
            for (const j of janelinhasAbertas().reverse()) j.close()
            wait(20)
        }
        if (typeof w.estado === "object")
            responder()
    }
    readonly property var casos: ({CASOS})

    function test_janelinha_data() {
        const l = []
        for (const n in casos) l.push({tag: n})
        return l
    }
    // Ela se abre e cresce no vão: com ele andando, o clique não vai para lugar nenhum.
    function vaoParou(j) {
        const p = w.telaPartida
        // O que mudou nela só pede outra altura ao vão no quadro seguinte.
        wait(60)
        tryVerify(() => !p || !j.noVao || (p.comFolha && p.assentado && !p.descartando), 4000, "o vão não parou")
    }
    // Um toque dentro da janelinha que acabou de abrir: só depois de ela estar parada e desenhada, e o vão também (N6).
    function tocarNela(j, qual) {
        tryVerify(() => j.opened && !w.telaPartida.movendo && !w.telaPartida.descartando, 3000)
        waitForRendering(j.contentItem)
        vaoParou(j)
        wait(40)
        mouseClick(qual())
    }
    function abrirCaso(nome) {
        limparTudo()
        const c = casos[nome] || {}
        const tela = c.tela || ["TelaInicio", {}]
        w.trocarPara(tela[0], tela[1] || {})
        tryVerify(() => pilha().currentItem !== null && !pilha().busy, 2000)
        wait(80)
        const t = pilha().currentItem
        if (c.preparar) c.preparar(t)
        const j = c.qual ? c.qual(t) : achar(nome)
        verify(j, "não achei a janelinha " + nome + " em " + tela[0])
        if (c.abrir) c.abrir(j, t)
        else j.open()
        tryVerify(() => j.opened, 2000, "não abriu: " + nome)
        waitForRendering(j.contentItem)
        wait(40)
        dentroDoVao(j, nome)
        return j
    }
    function test_corrigir_vencimento_mantem_categoria_fora_da_lista() {
        const j = abrirCaso("SecaoPagar#4")
        j.close()
        j.abrirCom(Object.assign({}, contaPaga, {categoriaId: "antiga", categoria: "Frete"}))
        vaoParou(j)
        const categoria = todos(j.contentItem, i => i.rotulo === "Categoria")[0]
        todos(j.contentItem, i => i.rotulo === "Vencimento")[0].texto = "11/12/2026"
        j.salvar()
        const enviado = () => Api.chamados.filter(c => c.cmd === "pagar_alterar").pop().dados
        compare(enviado().categoriaId, "antiga")
        verify(categoria.combo.displayText.includes("Frete"))
        // Depois de uma recusa, tirar a categoria de propósito continua possível.
        categoria.indice = 0
        j.salvar()
        compare(enviado().categoriaId, "")
    }
    function test_releitura_durante_escolha_de_categoria_data() {
        return [{tag: "SecaoPagar#1", cmd: "pagar_lancar"}, {tag: "SecaoPagar#4", cmd: "pagar_alterar"}]
    }
    function test_releitura_durante_escolha_de_categoria(d) {
        const j = abrirCaso(d.tag)
        const categoria = todos(j.contentItem, i => i.rotulo === "Categoria")[0]
        categoria.abrirEscolha()
        const lista = categoria.janelaDeEscolha
        tryVerify(() => lista.opened && lista.opcoes.length > 1)
        const nome = lista.opcoes[1]
        // A consulta pendente da busca termina quando os cartões já estão à vista.
        const s = todos(pilha().currentItem, i => i.protegerFichas !== undefined)[0]
        Api.respostas.pagar_formas.dados.categorias.unshift({id: "outra", tipo: "despesa", nome: "Outra"})
        s.carregar(true)
        lista.escolhida(1)
        lista.close()
        j.salvar()
        compare(Api.chamados.filter(c => c.cmd === d.cmd).pop().dados.categoriaId, "k1")
        compare(categoria.combo.displayText, nome)
    }
    function prepararDeposito(j) {
        j.close()
        const s = todos(pilha().currentItem, i => i.linhaEscolhida !== undefined && i.contas !== undefined)[0]
        Api.respostas.cheques_painel = d => d.conferirId ? ok(usosDoCheque([])) :
            ok({cheques: [], emCarteira: "", quantosEmCarteira: 0, bonsAteHoje: "", proximos30Dias: "", devolvidos: ""})
        s.carregar(true)
        j.abrirCom(cheque)
        return s
    }
    function test_deposito_usa_a_conta_do_cartao() {
        const j = abrirCaso("SecaoCheques#3")
        const s = prepararDeposito(j)
        const campo = todos(j.contentItem, i => i.rotulo === "Em qual conta")[0]
        campo.abrirEscolha()
        const lista = campo.janelaDeEscolha
        tryVerify(() => lista.opened && lista.opcoes.length === 2)
        const nome = lista.opcoes[1]
        Api.respostas.contas_loja = ok([s.contas[0], {id: "b2", nome: "Outro", tipo: "banco"}, s.contas[1]])
        s.carregar(true)
        lista.escolhida(1)
        lista.close()
        j.salvar()
        compare(Api.chamados.filter(c => c.cmd === "cheque_depositar").pop().dados.conta, "b1")
        compare(campo.combo.displayText, nome)
    }
    function test_lancamento_espera_a_consulta_e_volta_com_o_digitado() {
        const j = abrirCaso("SecaoPagar#1")
        const s = todos(pilha().currentItem, i => i.protegerFichas !== undefined)[0]
        const campo = todos(j.contentItem, i => i.rotulo === "Do que é")[0]
        campo.texto = "Teste"
        const categoria = todos(j.contentItem, i => i.rotulo === "Categoria")[0]
        categoria.indice = 1
        categoria.abrirEscolha()
        tryVerify(() => categoria.janelaDeEscolha.opened)
        Api.respostas.permissao = ok({pode: false})
        Api.conferirConsultas()
        verify(!categoria.janelaDeEscolha.visible && !j.visible)
        s.lancar()
        tryVerify(() => janelinhasAbertas().some(p => p.titulo === "Senha do gerente" && p.opened))
        dentroDoVao(janelinhasAbertas().find(p => p.titulo === "Senha do gerente"), "Senha do gerente")
        verify(!j.visible)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !janelinhasAbertas().length)
        Api.respostas.permissao = ok({pode: true})
        s.lancar()
        tryVerify(() => j.opened)
        compare(campo.texto, "Teste")
        compare(j.entrada().categoriaId, "k1")
    }
    function test_fim_da_consulta_fecha_as_escolhas_data() {
        return [{tag: "SecaoPagar#2", rotulo: "De onde sai o dinheiro"}, {tag: "SecaoPagar#4", rotulo: "Categoria"},
                {tag: "SecaoContas#3", rotulo: "Para"}, {tag: "SecaoCheques#3", rotulo: "Em qual conta"},
                {tag: "TelaUsuarios#2", rotulo: "Seu nome"}, {tag: "TelaUsuarios#3", rotulo: "Comissão nas próximas vendas"}]
    }
    function test_fim_da_consulta_fecha_as_escolhas(d) {
        const j = abrirCaso(d.tag)
        if (d.tag === "SecaoCheques#3")
            prepararDeposito(j)
        if (d.tag === "TelaUsuarios#2")
            todos(j.contentItem, i => i.gerentesDaSenha !== undefined)[0].gerentesDaSenha = [outroGerente]
        if (d.tag === "TelaUsuarios#3")
            j.previa = {nome: "Teste", escolherCargo: false, escolherTaxa: true, primeira: "Taxa A", segunda: "Taxa B"}
        const campo = todos(j.contentItem, i => i.rotulo === d.rotulo)[0]
        campo.abrirEscolha()
        const lista = campo.janelaDeEscolha
        tryVerify(() => lista.opened && lista.opcoes.length > 0)
        Api.consultasSuspensas = true
        const ocultou = !aVista(lista.contentItem)
        Api.consultasSuspensas = false
        verify(aVista(lista.contentItem), "não voltou depois da espera")
        Api.respostas.permissao = ok({pode: false})
        Api.conferirConsultas()
        tryVerify(() => !j.visible)
        verify(!lista.visible, "a lista de " + d.rotulo + " ficou aberta" + (ocultou ? "" : " inclusive durante a espera"))
        compare(lista.opcoes.length, 0)
        verify(ocultou, "a lista ficou à vista durante a espera")
    }
    // ---- Direto no preto (dono, 30/12/2026) ----
    // Nenhum cartão em volta; o que está escrito no próprio preto é branco (ou a cor de um erro, de um certo, de uma ação); e
    // tudo se lê, também dentro das pílulas, dos campos e dos pequenos cartões.
    readonly property string fotos: "FOTOS"
    function guardar(img, nome) { if (fotos !== "") img.save(fotos + "/" + nome + ".png") }
    readonly property var visuais: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]
    function test_direto_no_preto_data() {
        const l = []
        for (const v of visuais)
            for (const n of nomes.concat(SEM_BOTAO))
                l.push({tag: v + "/" + n, nome: n, visual: v})
        return l
    }
    function contraste(a, b) { const x = Tema.luminancia(a) + 0.05, y = Tema.luminancia(b) + 0.05; return Math.max(x, y) / Math.min(x, y) }
    // A cor que mais aparece no retângulo do texto: o que há atrás das letras.
    function atrasDe(i, img) {
        const p = i.mapToItem(null, 0, 0), quantos = {}
        for (let y = 1; y < 8; ++y)
            for (let x = 0; x < 24; ++x) {
                // Os tons de um degradê contam juntos.
                const c = Qt.color(String(img.pixel(Math.round(p.x + (x + 0.5) * i.width / 24), Math.round(p.y + y * i.height / 8))))
                const grupo = [c.r, c.g, c.b].map(v => Math.round(v * 8)).join()
                quantos[grupo] = (quantos[grupo] || []).concat([c])
            }
        return Object.values(quantos).sort((a, b) => b.length - a.length)[0][0]
    }
    function test_direto_no_preto(d) {
        Tema.tema = d.visual
        calarOAviso()
        const j = abrirCaso(d.nome)
        // O cursor do campo some e volta: a foto é sem ele.
        wait(120)
        const img = grabImage(raizDaJanela()), l = lugarDela(j), ruim = []
        guardar(img, "preto_" + d.tag.split("/").join("_").split("#").join("_"))
        const ePreto = c => c.r + c.g + c.b < 0.05
        for (const [x, y] of [[6, l.height / 2], [l.width - 6, l.height / 2], [6, l.height - 4]])
            if (!ePreto(Qt.color(String(img.pixel(Math.round(l.x + x), Math.round(l.y + y))))))
                ruim.push("HA_UM_CARTAO em " + [x, y])
        const corDeAviso = [Tema.vermelhoNo(Tema.abismo), Tema.verdeEscuroNo(Tema.abismo), Tema.azulEscuroNo(Tema.abismo), Tema.douradoNo(Tema.abismo)]
        const dentroDaVista = i => { for (let p = i.parent; p; p = p.parent) if (p.clip) { const a = i.mapToItem(p, 0, 0); if (a.y < 0 || a.y + i.height > p.height || a.x < 0 || a.x + i.width > p.width) return false } return true }
        const forte = i => { let o = 1; for (let p = i; p; p = p.parent) o *= p.opacity; return o }
        const ligado = i => { for (let p = i; p; p = p.parent) if (p.enabled === false) return false; return true }
        const textos = todos(j.background, () => true).concat(todos(j.contentItem, () => true)).filter(i => i.font && i.color !== undefined && typeof i.text === "string" && i.text !== "" && i.textFormat !== undefined
                                                                                                     && aVista(i) && i.width > 2 && i.height > 2 && dentroDaVista(i))
        verify(textos.length > 0, "sem texto nenhum")
        for (const i of textos) {
            const fundo = atrasDe(i, img), cor = Qt.color(String(i.color)), quem = i.text.slice(0, 40) + " " + i.color + " em " + fundo
            if (!ligado(i))
                continue
            if (ePreto(fundo) && !Qt.colorEqual(cor, "white") && !corDeAviso.some(c => Qt.colorEqual(c, cor)))
                ruim.push("NAO_E_BRANCO: " + quem)
            const vista = Qt.tint(fundo, Qt.alpha(cor, cor.a * forte(i))), c = contraste(vista, fundo)
            if (c < (i.font.pixelSize >= 24 ? 3 : 4.5))
                ruim.push("NAO_SE_LE (" + c.toFixed(1) + "): " + quem)
        }
        // Os desenhos no próprio preto também aparecem.
        for (const i of todos(j.contentItem, i => i.nome !== undefined && i.cor !== undefined && aVista(i) && i.width > 4 && i.width < 60 && dentroDaVista(i) && ligado(i))) {
            const p = i.mapToItem(null, 0, 0), fundo = Qt.color(String(img.pixel(Math.round(p.x), Math.round(p.y))))
            if (ePreto(fundo) && contraste(Qt.color(String(i.cor)), fundo) < 3)
                ruim.push("DESENHO_APAGADO: " + i.nome + " " + i.cor)
        }
        compare(ruim, [])
        for (const x of janelinhasAbertas().reverse().concat([j])) x.close()
        Tema.tema = "dely"
    }
    function test_janelinha(d) {
        const c = casos[d.tag]
        let quantos = 1
        for (let k = 0; k < quantos; ++k) {
            const j = abrirCaso(d.tag)
            const lista = botoes(j)
            quantos = lista.length
            if (k === 0) {
                abertas = abertas.concat([d.tag])
                console.log("JANELINHA", d.tag, JSON.stringify(lista.map(b => b.text)))
                if (c.botoes !== undefined)
                    compare(lista.map(b => b.text).sort(), c.botoes.slice().sort(), "os botões de " + d.tag)
                const l = lugarDela(j)
                verify(l.height <= w.height && l.y >= 0 && l.x >= 0 && l.x + l.width <= w.width, "FORA_DA_JANELA")
            }
            const b = lista[k]
            if (!b) break
            // Dentro de um miolo que rola, primeiro ele fica à vista.
            for (let p = b.parent; p; p = p.parent)
                if (p instanceof Flickable && p.contentHeight > p.height + 1)
                    p.contentY = Math.max(0, Math.min(p.contentHeight - p.height, b.mapToItem(p.contentItem, 0, 0).y - 20))
            wait(20)
            const o = b.mapToItem(null, 0, 0), q = lugarDela(j)
            verify(o.x >= q.x - 0.5 && o.x + b.width <= q.x + q.width + 0.5 && o.y >= q.y && o.y + b.height <= q.y + q.height + 0.5, "BOTAO_CORTADO: " + b.text)
            let chegou = 0
            const texto = b.text, contar = () => { ++chegou }
            b.clicked.connect(contar)
            // Logo depois de gravar, os botões seguram o clique por um instante, de propósito (YVZ4).
            tryVerify(() => !ServicosDaTela.descartandoCliqueNaLista && !ServicosDaTela.conferindoLinhaDoToque, 2000)
            // Nada pode mudar sozinho enquanto se espera a resposta do botão: sem aviso de antes na tela, e ela parada.
            calarOAviso()
            wait(20)
            dentroDoVao(j, d.tag)
            let antes = ""
            tryVerify(() => { const parado = antes !== "" && retrato() === antes; antes = retrato(); return parado }, 2000, "a tela não parou")
            mouseClick(b)
            compare(chegou, 1, "O_CLIQUE_NAO_CHEGOU: " + d.tag + " › " + texto)
            // O seletor do sistema fica fora do registro de painéis e segura o teclado dos próximos casos.
            if (d.tag === "ImportarCadastros#1") {
                const seletor = j._seletoresDaProva[texto]
                verify(!!seletor, texto)
                tryVerify(() => seletor.visible, 3000, "não abriu o seletor de " + texto)
                seletor.reject()
                tryVerify(() => !seletor.visible, 3000, "o seletor não fechou")
                // Sem gerenciador de janelas, a bancada precisa reativar a janela que ficou atrás.
                w.requestActivate()
                tryVerify(() => w.active && !!w.activeFocusItem, 3000, "o teclado não voltou de " + texto)
            }
            // O aviso entra andando: com a máquina ocupada, leva mais do que 60 ms para aparecer.
            if (!(c.calados || []).includes(texto))
                tryVerify(() => retrato() !== antes, 2000, "BOTAO_MUDO: " + d.tag + " › " + texto)
            wait(60)
            ++cliques
        }
    }
    // Quando o núcleo aceita, o botão termina o que prometeu: a janelinha fecha. Aqui aparece o nome da tela tapado dentro
    // de uma função da janelinha (o recado de "deu certo", a lista que se relê).
    function test_da_certo_data() {
        return test_janelinha_data().filter(d => casos[d.tag].certo !== undefined)
    }
    function test_da_certo(d) {
        const c = casos[d.tag], j = abrirCaso(d.tag)
        // A de mais de um passo (conferir, salvar, concluir): cada botão leva ao seguinte, e o último fecha.
        const passos = [].concat(c.certo[0])
        for (let k = 0; k < passos.length; ++k) {
            for (const f of todos(j.contentItem, i => typeof i.focar === "function" && i.rotulo !== undefined && i.numerico !== undefined && (c.senhas || i.senha !== true) && aVista(i)))
                if (f.texto === "" && !(c.vazios || []).includes(f.rotulo)) f.texto = f.numerico ? "10,00" : "prova"
            tryVerify(() => botoes(j).some(x => x.text === passos[k]), 2000, "não há o botão " + passos[k] + ": " + botoes(j).map(x => x.text))
            vaoParou(j)
            const b = botoes(j).find(x => x.text === passos[k])
            for (let p = b.parent; p; p = p.parent)
                if (p instanceof Flickable && p.contentHeight > p.height + 1)
                    p.contentY = p.contentHeight - p.height
            tryVerify(() => !ServicosDaTela.descartandoCliqueNaLista && !ServicosDaTela.conferindoLinhaDoToque, 2000)
            if (k === passos.length - 1) {
                Api.volta.aceita = 1
                Api.volta.dados = typeof c.certo[1] === "function" ? c.certo[1]() : c.certo[1]
            }
            mouseClick(b)
        }
        tryVerify(() => !j.visible, 2000, "NAO_TERMINOU: " + d.tag + " › " + passos.join(" › "))
    }
    // ---- A tela troca com a janelinha aberta (abrir-e-fechar, item 1) ----
    readonly property var perguntas: (PERGUNTAS)
    function oAviso() { return w.avisosDoAbismo }
    // Só o recado das perguntas: abrir a janelinha com o núcleo de mentira já deixa outros avisos.
    function recados() {
        const a = oAviso()
        return a.vivas().map(c => a.dizer(c).texto).filter(x => x.indexOf("A tela mudou") >= 0)
    }
    function calarOAviso() {
        oAviso().esvaziar()
    }
    function trocarComElaAberta() {
        calarOAviso()
        verify(w.trocarPara("TelaInicio", {}))
        wait(60)
        return recados()
    }
    function test_a_tela_troca_data() { return nomes.concat(SEM_BOTAO).map(n => ({tag: n})) }
    function test_a_tela_troca(d) {
        verify(perguntas[d.tag] !== undefined, "SEM_CLASSE: diga em PERGUNTAS o que a janelinha pergunta, ou [] se ela só informa")
        const j = abrirCaso(d.tag)
        const titulos = perguntas[d.tag].map(x => "“" + x + "”").join(" e em ")
        const recado = trocarComElaAberta()
        // As do Main (o código de recuperação e o quadro da imagem) continuam abertas: não ficam para o caso seguinte.
        if (w.janelinhaViva(j))
            j.close()
        compare(recado, titulos === "" ? [] : ["A tela mudou antes da sua resposta em " + titulos + ". Nada foi feito."])
    }
    // A que grava e continua aberta (Metas, Categorias): "Nada foi feito" seria falso, e o que foi digitado depois de salvar
    // não some calado.
    function test_a_tela_troca_depois_de_gravar_data() { return ["MetasDre#1", "SecaoPagar#5"].map(n => ({tag: n})) }
    function test_a_tela_troca_depois_de_gravar(d) {
        const j = abrirCaso(d.tag)
        Api.gravou()
        verify(j.opened)
        compare(trocarComElaAberta(), ['A tela mudou antes de você terminar em “' + perguntas[d.tag][0]
                                       + '”. Nada foi feito além do que você já tinha confirmado.'], "FALSO ou CALADA: ela já gravou")
    }
    // A conta nova foi criada de dentro da "Transferir": nela também, "Nada foi feito" seria falso.
    function test_a_tela_troca_com_uma_por_cima_que_gravou() {
        abrirCaso("SecaoContas#3")
        const cadastro = achar("SecaoContas#1")
        cadastro.abrirCom(null)
        tryVerify(() => cadastro.opened, 2000)
        Api.gravou()
        cadastro.close()
        wait(40)
        compare(trocarComElaAberta(), ['A tela mudou antes de você terminar em “Transferir de Caixa geral”. Nada foi feito além do que você já tinha confirmado.'])
    }
    // A que abriu depois da gravação não fez nada, mas o recado é um só: o que vale para as duas.
    function test_a_tela_troca_com_uma_que_abriu_depois_da_gravacao() {
        const transferir = abrirCaso("SecaoContas#3")
        Api.gravou()
        const cadastro = achar("SecaoContas#1")
        cadastro.abrirCom(null)
        tryVerify(() => cadastro.opened, 2000)
        verify(transferir.opened)
        compare(trocarComElaAberta(), ['A tela mudou antes de você terminar em “Transferir de Caixa geral” e em “Nova conta da loja”. '
                                       + 'Nada foi feito além do que você já tinha confirmado.'])
    }

    // Com um aviso na tela sobra menos altura: a lista encolhe, e o botão do pé continua dentro da janelinha.
    function test_com_um_aviso_o_botao_cabe_data() { return ["SecaoCheques#1", "SecaoCheques#2", "SecaoPagar#5"].map(n => ({tag: n})) }
    function test_com_um_aviso_o_botao_cabe(d) {
        calarOAviso()
        ServicosDaTela.avisar("Não foi possível guardar a ficha. Confira o nome e tente de novo.", "erro")
        tryVerify(() => oAviso().vivas().length > 0 && w.telaPartida.assentado, 3000)
        const uso = n => ({id: "u" + n, tipo: "deposito", destino: "Banco " + n, caixa: "Caixa " + n, pessoa: "Ana", quando: "10/12/2026", afetadas: []})
        const j = abrirCaso(d.tag)
        if (d.tag === "SecaoCheques#1") j.usos = [1, 2, 3, 4, 5, 6, 7, 8].map(uso)
        if (d.tag === "SecaoPagar#5") j.itens = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map(n => ({id: "c" + n, nome: "Categoria " + n, ativo: true}))
        vaoParou(j)
        verify(w.telaPartida.altura > 0, "SEM_AVISO")
        const q = lugarDela(j)
        for (const b of botoes(j))
            verify(b.mapToItem(null, 0, 0).y + b.height <= q.y + q.height + 0.5, "BOTAO_FORA: " + b.text)
        calarOAviso()
    }
    // ---- Dentro do vão: as medidas ----
    // O primeiro que rola em volta do item, dentro dela.
    function rolagemDe(i, j) {
        for (let p = i.parent; p && p !== j.background.parent; p = p.parent)
            if (p instanceof Flickable && p.contentHeight > p.height + 1)
                return p
        return null
    }
    function test_medidas_data() {
        const l = []
        // Só tamanhos de computador: menos de 800 de largura ficou fora do escopo (dono, 30/12).
        for (const t of [[1366, 768], [1024, 600]])
            for (const n of nomes.concat(SEM_BOTAO))
                l.push({tag: n + "@" + t.join("x"), nome: n, tamanho: t})
        return l
    }
    function test_medidas(d) {
        w.width = d.tamanho[0]
        w.height = d.tamanho[1]
        limparTudo()
        calarOAviso()
        ServicosDaTela.avisar("Não consegui guardar a cópia de hoje. Confira o pendrive do balcão.", "erro")
        const j = abrirCaso(d.nome), v = w.telaPartida, cartao = lugarDela(j), fim = cartao.y + cartao.height
        tryVerify(() => v.pilulas().length > 0 && v.pilulas().every(p => p.opacity === 1), 2000, "sem o aviso junto")
        dentroDoVao(j, d.nome)
        // As pílulas ficam embaixo dela.
        const pilulas = v.corteAgora + v.vao - v.altura
        // Uns pontos da folga entre uma e outra podem faltar na janela mínima; a pílula, não.
        verify(fim <= pilulas + 4, "EM_CIMA_DO_AVISO: acaba em " + fim + ", e as pílulas começam em " + pilulas)
        const lugarDo = i => { const p = i.mapToItem(j.background, 0, 0); return {x: p.x, y: p.y, pe: p.y + i.height, fim: p.x + i.width} }
        const quem = i => i.rotulo || i.text || i.nome || String(i)
        const titulo = todos(j.background, i => i.objectName === "tituloDoTopo" && aVista(i))[0]
        const topo = titulo ? lugarDo(titulo).pe : 0, rolagens = new Set(), ruim = []
        let noPe = 0
        verify(!j.titulo || titulo && lugarDo(titulo).y >= 0, "SEM_TITULO")
        for (const i of todos(j.contentItem, i => aVista(i) && i.width > 0 && i.height > 0 && ((typeof i.text === "string" && i.text !== "") || typeof i.focar === "function" || i.tipo !== undefined && i.altura !== undefined))) {
            const l = lugarDo(i), r = rolagemDe(i, j)
            if (l.x < -1 || l.fim > cartao.width + 1)
                ruim.push("LADO: " + quem(i))
            if (r)
                rolagens.add(r)
            else if (l.y < topo - 1 || l.pe > cartao.height - 3)
                ruim.push("FORA_DO_CARTAO: " + quem(i) + " " + Math.round(l.y) + " a " + Math.round(l.pe) + " em " + Math.round(cartao.height))
            else if (i.tipo !== undefined && i.altura !== undefined)
                ++noPe
        }
        for (const r of rolagens) {
            const l = lugarDo(r)
            if (rolagemDe(r, j) === null && (l.y < topo - 1 || l.pe > cartao.height - 3))
                ruim.push("ROLAGEM_FORA: " + Math.round(l.y) + " a " + Math.round(l.pe))
            if (r.height < 70)
                ruim.push("ROLAGEM_BAIXA: " + Math.round(r.height))
        }
        if (rolagens.size > 0 && noPe === 0 && !SEM_PE[d.nome])
            ruim.push("SEM_PE: os botões rolam com o resto")
        compare(ruim, [])
        fechada(j)
    }
    function fechada(j) {
        for (const x of janelinhasAbertas().reverse().concat([j])) x.close()
        wait(20)
        w.width = 1366
        w.height = 768
    }
    // ---- Tocar fora, os atalhos da tela e a seta ----
    function camposDe(j) { return todos(j.contentItem, i => typeof i.focar === "function" && i.rotulo !== undefined && i.numerico !== undefined && aVista(i)) }
    function test_so_sai_quando_a_pessoa_quer_data() { return test_a_tela_troca_data() }
    function test_so_sai_quando_a_pessoa_quer(d) {
        w.width = 1366
        w.height = 768
        const j = abrirCaso(d.tag), v = w.telaPartida
        // Sem espaço, o F11 avisa e a tela de trás continua parada. A ida com guarda está em qml_janelinhas_guarda.
        const anota = w.podeAnotarJanelinhas
        if (anota) Api.respostas.trabalho_guardar = {ok: false, erro: "Sem espaço."}
        for (const f of camposDe(j))
            if (f.texto === "") f.texto = f.numerico ? "10,00" : "prova"
        calarOAviso()
        wait(60)
        const onde = () => JSON.stringify([janelinhasAbertas().map(x => x._prova), String(pilha().currentItem)])
        const como = () => onde() + JSON.stringify(camposDe(j).map(f => f.texto))
        const antes = como(), pedidos = Api.chamados.length
        // Em cima, na tela; no preto, dos dois lados dela; e embaixo do vão, na tela outra vez.
        const pontos = [[w.width / 2, 20], [w.width / 2, v.corteAgora / 2], [w.width - 4, v.corteAgora + 40], [10, v.corteAgora + 120]]
        if (v.corteAgora + v.vao < w.height - 20) pontos.push([w.width / 2, w.height - 8])
        for (const p of pontos)
            for (const botao of [Qt.LeftButton, Qt.RightButton]) {
                mouseClick(raizDaJanela(), p[0], p[1], botao)
                wait(20)
                compare(como(), antes, "TOCOU_FORA em " + p)
            }
        verify(j.opened)
        const ali = onde()
        for (const [tecla, com] of [[Qt.Key_F2, 0], [Qt.Key_F6, 0], [Qt.Key_Left, Qt.AltModifier], [Qt.Key_P, Qt.AltModifier], [Qt.Key_F11, 0]]) {
            const antesDaTecla = como()
            keyClick(tecla, com)
            wait(10)
            if (anota && tecla === Qt.Key_F11) {
                tryVerify(() => janelinhasAbertas().some(p => p.titulo === "Alterações não guardadas" && p.opened))
                dentroDoVao(janelinhasAbertas().find(p => p.titulo === "Alterações não guardadas"), "F11")
                keyClick(Qt.Key_Escape)
                tryCompare(w, "podeAnotarJanelinhas", true)
                compare(como(), antesDaTecla)
            }
            compare(onde(), ali, "O_ATALHO_AGIU_ATRAS: " + tecla)
        }
        // O que a própria janelinha lê enquanto se digita nela (uma conta, uma busca, o corretor), e o que o Rustinho confere de tempo em
        // tempo, não é da tela.
        const escritas = Api.chamados.slice(pedidos).map(p => p.cmd).filter(c => !/calcular|buscar|previa|listar|somar|formatar|_ler$|lembranca|permissao|trabalho|^backup_(cofre|automatico)$/.test(c))
        compare(escritas, [], "um pedido saiu sozinho")
        const seta = todos(j.background, i => i.objectName === "setaDeRetorno" && aVista(i))
        compare(seta.length, 1, "SEM_A_SETA")
        compare(seta[0].enabled, !SEM_SETA[d.tag], "a seta acesa")
        tryVerify(() => !ServicosDaTela.descartandoCliqueNaLista && !ServicosDaTela.conferindoLinhaDoToque, 2000)
        const passo = retrato()
        mouseClick(seta[0])
        if (SEM_SETA[d.tag]) {
            keyClick(Qt.Key_Escape)
            wait(60)
            verify(j.opened, "a que espera fechou")
            j.close()
        } else {
            tryVerify(() => !j.visible || retrato() !== passo, 2000, "A_SETA_NAO_FEZ_NADA")
        }
    }

    // Os atalhos escritos na tela se apagam com qualquer janelinha aberta, e voltam depois. O Qt já não os entrega por trás de
    // uma janelinha; aqui se cobra que a tela também saiba. (TelaVender e TelaUsuarios ainda contam só com o Qt.)
    function atalhosDe(t) { return Array.from(t.data).filter(o => o && o.activated !== undefined && o.sequence !== undefined && o.context !== undefined) }
    function test_os_atalhos_da_tela_esperam_data() {
        return [["TelaCompras", {}], ["TelaPecas", {}], ["TelaPessoa", {pessoaId: "p1"}], ["TelaEtiquetas", {}], ["TelaOrdem", {}], ["TelaOrdens", {}], ["TelaCompra", {compraId: "k1"}],
                ["TelaPeca", {produtoId: "p1"}], ["TelaConfiguracoes", {secao: "loja"}], ["TelaPessoas", {}], ["TelaOrcamentos", {}], ["TelaPendenciasXml", {}], ["TelaVender", {}], ["TelaUsuarios", {}]].map(t => ({tag: t[0], com: t[1]}))
    }
    function test_os_atalhos_da_tela_esperam(d) {
        limparTudo()
        w.trocarPara(d.tag, d.com)
        tryVerify(() => pilha().currentItem !== null && !pilha().busy && String(pilha().currentItem).startsWith(d.tag + "_"), 2000)
        wait(80)
        const t = pilha().currentItem, atalhos = atalhosDe(t)
        verify(atalhos.length > 0, "não achei os atalhos")
        if (d.tag === "TelaPendenciasXml") {
            t.estado = "pronto"
            t.pagina = "escolhas"
        } else if (d.tag === "TelaCompra") {
            t.compra = Object.assign({}, t.compra, {situacao: "rascunho"})
        } else if (d.tag === "TelaEtiquetas") {
            t.itens = [{quantidade: 1, etiqueta: {produtoId: "p1", nome: "Amortecedor", codigo: "6625", textoBarras: "6625", preco: "28,18", barras: "101"}}]
        }
        const acesos = atalhos.filter(a => a.enabled)
        verify(acesos.length > 0, "nenhum atalho aceso antes")
        ServicosDaTela.confirmar("Prova", "Uma pergunta por cima da tela.", "Sim", () => {})
        tryVerify(() => janelinhasAbertas().length === 1, 2000)
        compare(atalhos.filter(a => a.enabled).map(a => String(a.sequence)), [], "ATALHO_ACESO_ATRAS")
        janelinhasAbertas()[0].close()
        tryVerify(() => acesos.every(a => a.enabled), 2000, "o atalho não voltou")
    }

    // Outro caixa pode ter decidido antes: a junção que não valeu não diz que todos confirmaram, e o código que mudou é dito.
    function test_juntar_diz_o_que_aconteceu_data() {
        const outro = "Estes cadastros também foram juntados em outro computador. A pessoa aparece agora como Bia S."
        return [{tag: "certo", r: {anulada: false, aviso: null, avisoDoCodigo: null}, diz: "Cópia guardada. Todos os caixas confirmaram."},
                {tag: "falta um", r: {anulada: false, aviso: null, pendentes: ["Caixa 2"]}, diz: "Cópia guardada. Falta confirmar em"},
                {tag: "não valeu", r: {anulada: true, aviso: null, avisoDoCodigo: "O código agora é 12."}, diz: "Esta junção não valeu: outro computador mudou estes cadastros antes. Confira a lista de usuários."},
                {tag: "outro cadastro", r: {anulada: false, aviso: outro}, diz: outro},
                {tag: "código", r: {anulada: false, aviso: null, avisoDoCodigo: "O código agora é 12."}, diz: "Cópia guardada. Todos os caixas confirmaram.", codigo: true}]
    }
    function test_juntar_diz_o_que_aconteceu(d) {
        const j = abrirCaso("TelaUsuarios#3")
        j.resultado = Object.assign({id: "u2", eventos: [], pendentes: []}, d.r)
        wait(60)
        const l = todos(j.contentItem, i => typeof i.text === "string" && i.text !== "" && i.font && aVista(i)).map(i => i.text)
        verify(l.includes(d.diz), "FRASE: " + l)
        compare(l.includes("O código agora é 12."), !!d.codigo, "CODIGO: " + l)
    }

    // Nenhuma janelinha do código ficou de fora.
    function test_zz_todas_abriram() {
        console.log("CLIQUES", cliques, "em", abertas.length, "janelinhas")
        compare(nomes.filter(n => !abertas.includes(n)), [])
        verify(cliques >= MINIMO, "poucos cliques: " + cliques)
    }
}
"""

# As janelinhas sem botão: nada para clicar (o quadro "Salvando a imagem…").
SEM_BOTAO = {"PrintDoCodigo#1": "o quadro enquanto a imagem do código é salva"}

# Em que tela mora cada uma e como ela abre lá (`j` é a janelinha, `t` a tela). Sem `abrir`, ela só se abre.
CASOS = {
    "AjusteEstoque#1": 'tela: ["TelaPeca", {produtoId: "p1"}], abrir: j => j.abrirCom("p1", "3", "UN"), certo: ["Ajustar", fichaDaPeca]',
    "ArquivosNaoEntraram#1": 'tela: ["TelaCompras"], preparar: t => { t.errosImportacao = ["a.xml: não é uma nota fiscal"]; t.resumoImportacao = "1 nota importada." }, botoes: ["Tirar da lista"]',
    "ArquivosQueEsperam#1": 'tela: ["TelaCompras"], preparar: t => { t.pendentes = ["/loja/a.xml", "/loja/b.xml"]; t.arquivosSumidos = ["c.xml"] }, botoes: ["Desistir", "Importar agora"]',
    "ClassificarCategorias#2": 'tela: ["TelaPainel", {secao: "dre"}], abrir: j => { const c=achar("ClassificarCategorias#1"); c.abrir(); c.escolhas={k1:""}; j.open() }',
    "DetalheDre#2": 'tela: ["TelaPainel", {secao: "dre"}], abrir: j => { j.parcela={descricao:"Conta",valor:"10,00",vencimento:"23/12/2026",pago:"0,00",saldo:"10,00"}; j.open() }, botoes: []',
    "ClassificarCategorias#1": 'tela: ["TelaPainel", {secao: "dre"}], abrir: j => j.abrir(), certo: ["Salvar", null]',
    "ConferirPrecos#1": 'tela: ["TelaPeca", {produtoId: "p1"}], abrir: j => { verify(!Tema.ocultarGrupo("custos_ficha")); verify(Tema.ocultarGrupo("resultados")); j.acompanhar("p1", "", () => {}) }',
    "ConflitoCnpj#1": 'tela: ["TelaCompras"], abrir: j => j.mostrar({arquivo: "a.xml", lojaNome: "Loja", lojaDocumento: "1", destinatarioNome: "Outra", destinatarioDocumento: "2", emitenteNome: "D", emitenteDocumento: "3", numero: "42", emissao: "hoje", total: "10,00", itens: []}), certo: ["Descartar nota", null]',
    "DetalhesDoAviso#1": '''abrir: () => dono("DetalhesDoAviso#1")._mostrarDetalhes({assunto: "nucleo.fechou", aviso: {id: "fechamento_inesperado.7", titulo: "O Rustinho fechou",
                descricao: "Nada se perdeu.", detalhes: [{rotulo: "Quando", valor: "ontem"}], resolver: "Conferi", acao: "Ver vendas do caixa", funcao: "vender", botoes: []}}),
            certo: ["Conferi", null], botoes: ["Conferi", "Ver vendas do caixa"]''',
    "DetalheDre#1": 'tela: ["TelaPainel", {secao: "dre"}], abrir: j => j.abrir("dre_detalhe", {}), botoes: []',
    "Dialogo#1": 'abrir: () => ServicosDaTela.confirmarDescarteOuAnotar("Descartar?", "Você mudou a ficha.", () => Api.responder("descartou"), () => { Api.responder("anotou"); return true })',
    "EmissaoFiscal#1": """tela: ["TelaFiscal"], qual: () => findChild(w.contentItem, "x") || achar("EmissaoFiscal#1"),
            preparar: () => { const e = dono("EmissaoFiscal#1"); e.pastaLida = "/n"; e.achado = {loja: null, descoberta: {lidas: 3, qrVersao3: false, identificadorCsc: null,
                candidatos: [{cnpj: "11", notas: 2, denegadas: 0, nome: "Loja"}], ignorados: [],
                crt: {valor: "1", outros: [], chaveDaNota: "35260611111111000111650010000000091000000091"}, series: [{modelo: 65, serie: 1, ambiente: 1, ultimoNumero: 9, notas: 2}]}} }""",
    "EscolhaDoRascunho#1": """abrir: j => { j.mostrar([{chave: "nome", rotulo: "Nome", agora: "a", anotado: "b"}], () => Api.responder("escolheu"), () => {}); j.marcar("nome", "agora") },
            botoes: ["Ficar com o de agora", "Usar o anotado", "Continuar"], calados: ["Ficar com o de agora"]""",
    "EscolherOpcao#1": """tela: ["TelaPessoa"], botoes: [],
            abrir: j => j.abrir(["a", "b"], 0), qual: t => Array.from(todos(t, i => i.combo !== undefined && aVista(i))[0].data).find(d => d && d.objectName === "escolherOpcao")""",
    # A busca (o campo sem rótulo) fica vazia: escrita por cima, a lista seria a do texto de antes, e ela não escolhe numa dessas.
    "EscolherPeca#1": 'tela: ["TelaOrdem"], abrir: j => j.abrirCom("AMORT", ""), vazios: [""], certo: ["Usar este item", null]',
    "EscolherUnidade#1": 'tela: ["TelaPeca", {produtoId: "p1"}], abrir: j => j.abrirCom("PC"), certo: ["Criar e usar", {sigla: "QD", lista: []}]',
    "EscolherUnidade#2": 'tela: ["TelaPeca", {produtoId: "p1"}], abrir: j => { achar("EscolherUnidade#1").abrirCom("PC"); j.abrirCom("KG", 0) }, certo: ["Apagar", {lista: [], pecas: 0, substituta: ""}]',
    # A de uma pendência, na aba da importação (T119): ela só existe depois que alguém a chama.
    "DescartarPendencia#1": 'tela: ["TelaPecas"], qual: t => { const i = t.importacao(); i.abrirCom(); tryVerify(() => i.liberada, 2000); i.irParaAba("pendencias"); '
                            'const a = findChild(i.contentItem, "pendenciasDaImportacao"); a.aberta = {id: "x1", descricao: "PASTILHA", codigoFornecedor: "FR-1", numeroNfe: "9", '
                            'destino: "nova", motivo: "", motivoTexto: "Peça ainda não identificada no cadastro para este fornecedor", candidatos: []}; '
                            'a.descartar(); return achar("DescartarPendencia#1") }, abrir: () => {}, certo: ["Descartar", {loteId: "l1", ligacao: "descartada", pendentes: 0}]',
    "ImportarCadastros#1": 'tela: ["TelaPecas"], qual: t => t.importacao(), abrir: j => j.abrirCom(), calados: ["Escolher arquivos", "Escolher uma pasta"]',
    "JanelaCodigoNovo#1": 'abrir: j => j.abrir(), senhas: true, certo: ["Gerar o código", {codigoPendente: true}]',
    "JanelaDaSaida#1": 'abrir: j => j.abrir("sair_da_loja"), botoes: ["Sair da loja"]',
    "JanelaOfertasDePermissoes#1": 'abrir: j => j.abrir([{de: "cb", nome: "Bia", quantas: 5}]), botoes: ["Agora não", "Aceitar"]',
    "JanelaEsqueciASenha#1": 'tela: ["TelaEntrar"], abrir: j => j.abrir("Ana"), senhas: true, certo: ["Criar a senha e entrar", {texto: "Senha trocada.", usuarioId: "u1"}]',
    "Main#1": 'abrir: () => w.mostrarCodigoDeRecuperacao()',
    "MetasDre#1": 'tela: ["TelaPainel", {secao: "dre"}], abrir: j => j.abrir()',
    "PedirGerente#1": 'abrir: j => j.paraChamada("x", {}, "Só o gerente pode: apagar uma peça.", () => Api.responder("feito"), () => {})',
    "PerguntaMotivo#1": 'tela: ["TelaTrocas"], abrir: j => j.perguntar("Cancelar?", "", "Cancelar o vale", m => ({ok: false, erro: "Diga o motivo."}))',
    # Cheque usado em dois caixas: escolhido o uso que fica, o outro é estornado.
    "SecaoCheques#1": """tela: ["TelaFinanceiro", {secao: "cheques"}], certo: ["Confirmar estorno", null], abrir: j => {
                const uso = (id, destino) => ({id: id, tipo: "deposito", destino: destino, caixa: "Caixa " + id, pessoa: "Ana", quando: "hoje", afetadas: []})
                Api.respostas.cheques_painel = d => d && d.conferirId ? ok(usosDoCheque([uso("1", "Banco"), uso("2", "Outro banco")])) : {ok: false, erro: "Prova"}
                j.verificar(cheque)
                tocarNela(j, () => findChild(j.contentItem, "manter-1")) }""",
    "SecaoCheques#2": """tela: ["TelaFinanceiro", {secao: "cheques"}], certo: ["Confirmar repasse", null], abrir: j => {
                Api.respostas.pagar_painel = ok({parcelas: [Object.assign({}, contaPaga, {fornecedorId: "f1", fornecedor: "ABC"})]})
                j.abrirCom(cheque)
                tocarNela(j, () => todos(j.contentItem, i => i.checked !== undefined && String(i.text).startsWith("ABC") && aVista(i))[0]) }""",
    "SecaoCheques#3": 'tela: ["TelaFinanceiro", {secao: "cheques"}], abrir: j => j.abrirCom(cheque), certo: ["Depositar", null]',
    "SecaoCheques#4": 'tela: ["TelaFinanceiro", {secao: "cheques"}], abrir: j => j.abrirCom(Object.assign({}, cheque, {clienteId: "c1"})), certo: ["Registrar", null]',
    "SecaoComissoes#1": 'tela: ["TelaFinanceiro", {secao: "comissoes"}], abrir: j => { j.abrirCom({usuarioId: "u1", nome: "Ana"}); j.jaFechado = "f1" }',
    "SecaoContas#1": 'tela: ["TelaFinanceiro", {secao: "contas"}], abrir: j => j.abrirCom(null), certo: ["Salvar", "b1"]',
    "SecaoContas#2": 'tela: ["TelaFinanceiro", {secao: "contas"}], abrir: j => j.abrirCom("saida"), certo: ["Lançar", null]',
    "SecaoContas#3": 'tela: ["TelaFinanceiro", {secao: "contas"}], abrir: j => j.abrirCom(), certo: ["Transferir", null]',
    "SecaoContas#4": 'tela: ["TelaFinanceiro", {secao: "contas"}], abrir: j => j.abrirCom(), certo: ["Conferir", "0,00"]',
    "SecaoEncomendas#1": 'tela: ["TelaEstoque", {secao: "encomendas"}], abrir: j => j.abrir(), certo: ["Anotar encomenda", {numero: "9"}]',
    "SecaoNotasFiscais#1": """tela: ["TelaFiscal"], preparar: () => { dono("SecaoNotasFiscais#1").detalhe = {explicacao: "A SEFAZ recusou.", pedeConsulta: false, cstat: "539", motivo: "Duplicidade",
                xmlNome: "", chave: "", eventos: [], podeDescartar: true, nota: {id: "n1", modelo: 65, numero: 9, serie: 1, estado: "rejeitada", valor: "10,00", quando: ""}} }""",
    "SecaoNotasFiscais#2": 'tela: ["TelaFiscal"], preparar: () => { dono("SecaoNotasFiscais#2").troca = {ambiente: 1, impedimentos: []} }',
    "SecaoPagar#1": 'tela: ["TelaFinanceiro", {secao: "pagar"}], abrir: j => j.abrirCom(), vazios: ["Fornecedor (opcional)"], certo: ["Lançar", [1]]',
    "SecaoPagar#2": 'tela: ["TelaFinanceiro", {secao: "pagar"}], abrir: j => j.abrirCom(contaPaga), calados: ["Boleto"], certo: ["Pagar", null]',
    "SecaoPagar#3": 'tela: ["TelaFinanceiro", {secao: "pagar"}], abrir: j => j.abrirCom("c1")',
    "SecaoPagar#4": 'tela: ["TelaFinanceiro", {secao: "pagar"}], abrir: j => j.abrirCom(contaPaga), certo: ["Salvar", {parcela: contaPaga, pagamentos: []}]',
    "SecaoPagar#5": 'tela: ["TelaFinanceiro", {secao: "pagar"}], abrir: j => j.abrirCom()',
    "TelaRascunhos#1": 'tela: ["TelaRascunhos"], abrir: j => j.perguntar({id:"a",titulo:"Central",tipoNome:"Peça",resumoSha256:"teste"},false), botoes: ["Descartar rascunho"]',
    "TelaBoasVindas#1": 'tela: ["TelaBoasVindas"]',
    "TelaCaixa#1": 'tela: ["TelaCaixa"], abrir: j => j.abrirCom("sangria"), certo: ["Confirmar", null]',
    "TelaCaixa#2": 'tela: ["TelaCaixa"], abrir: j => j.abrirCom(), certo: ["Salvar", {texto: "Caixa da loja aberto"}]',
    "TelaCaixa#3": 'tela: ["TelaCaixa"], abrir: j => j.abrirCom()',
    "NotasDeOutroCnpj#1": 'tela: ["TelaCompras"], preparar: t => { t.naoImportadas = [{numero: "42", emitenteNome: "D", total: "10,00", arquivos: ["a.xml"]}] }, botoes: ["Descartar"]',
    "TelaCompra#1": 'tela: ["TelaCompra", {compraId: "k1"}], preparar: t => { t.compra = Object.assign({}, t.compra, {fornecedoresPossiveis: [{id: "f2", nome: "Freios Prova", cidade: "Londrina", telefone: "", pecas: 2}]}) }',
    "TelaCompra#2": 'tela: ["TelaCompra", {compraId: "k1"}]',
    "TelaCompra#3": 'tela: ["TelaCompra", {compraId: "k1"}], abrir: (j, t) => t.estornar(), certo: ["Estornar", null]',
    "TelaCompras#1": 'tela: ["TelaCompras"]',
    "TelaConfiguracoes#1": 'tela: ["TelaConfiguracoes"], abrir: j => j.solicitar("x", {}, "", () => {}, null)',
    "TelaDevolucao#1": 'tela: ["TelaDevolucao", {vendaId: "v1"}], preparar: t => { t.feita = {id: "d1", numero: "3", total: "10,00"} }',
    "TelaFiscal#1": 'tela: ["TelaFiscal"]',
    "TelaFiscal#2": 'tela: ["TelaFiscal"]',
    "TelaOrdem#1": 'tela: ["TelaOrdem"], certo: ["Salvar rascunho", () => Api.respostas.os_abrir.dados]',
    "TelaPeca#1": 'tela: ["TelaPeca", {produtoId: "p1"}], abrir: (j, t) => t.abrirVariacao(), certo: [["Conferir comissão", "Salvar"], {variacao: "G", codigo: "9"}]',
    "TelaPendenciasXml#1": 'tela: ["TelaPendenciasXml"]',
    "TelaPendenciasXml#2": """tela: ["TelaPendenciasXml"], preparar: t => {
                t.tri = {itens: [{pendenciaId: "x1", id: "x1", destino: "escolha", motivo: "gtin_ambiguo", candidatas: [], notas: []}], porFornecedor: {}, porMotivo: {gtin_ambiguo: 1}, resumo: {}, impressao: "i",
                         contagem: {certezas: 0, novas: 0, escolhas: 1, gerente: 0}}
                t.opcaoMarcada = 0; t.buscada = {produtoId: "p1", codigo: "9", nome: "Filtro"} }""",
    "TelaReceber#1": 'tela: ["TelaReceber"], abrir: j => j.abrirCom()',
    "TelaReceber#2": 'tela: ["TelaReceber"], abrir: j => { j.recibo = {id: "r1", valor: "10,00", troco: "0,00", continuaDevendo: "0,00"}; j.open() }',
    "TelaReceber#3": 'tela: ["TelaReceber"], abrir: j => j.abrirCom({clienteId: "c1", nome: "Marina"})',
    "TelaTrocas#1": 'tela: ["TelaTrocas"], abrir: j => j.mostrar({id:"d1", numero:82, vendaNumero:1842, valor:"25,00", como:"dinheiro", motivo:"Peça errada", itens:"1 filtro"}, false)',
    "TelaUsuarios#4": 'tela: ["TelaUsuarios", {comecarNovo:true}], preparar: t => { todos(t,i=>i.rotulo==="Nome" && i.entrada)[0].texto="Paula" }, certo: ["Descartar", null]',
    "TelaUsuarios#1": 'tela: ["TelaUsuarios"], abrir: (j, t) => { t.editar(outroGerente); j.abrir() }, senhas: true, certo: ["Recuperar acesso", {id: "u2"}]',
    # Depois de gravar, estas duas mostram o resultado, e o "Concluir" fecha.
    "TelaUsuarios#2": """tela: ["TelaUsuarios"], senhas: true, certo: [["Passar para caixa", "Concluir"], null], abrir: (j, t) => {
                Api.respostas.usuario_retirar_gerencia = d => d.senha && d.id === "u2" && d.destino === "caixa" ? ok({eventos: [], pendentes: ["Caixa 2"]}) : {ok: false, erro: "Prova"}
                t.editar(outroGerente)
                j.abrir(false) }""",
    "TelaUsuarios#3": """tela: ["TelaUsuarios"], senhas: true, certo: [["Conferir", "Confirmar e juntar", "Concluir"], null], abrir: (j, t) => {
                Api.respostas.usuario_conferir_juncao = d => d.senha && d.outro === "u3" ? ok({nome: "Bia", escolherCargo: false, escolherTaxa: false, senhaDeCaixa: false, primeira: "", segunda: ""}) : {ok: false, erro: "Prova"}
                Api.respostas.usuario_juntar = d => d.senha && d.conferencia ? ok({id: "u2", eventos: [], pendentes: []}) : {ok: false, erro: "Prova"}
                j.abrir(outroGerente, [{id: "u3", nome: "Bia S.", gerente: false}]) }""",
    "TelaVenda#1": 'tela: ["TelaVenda", {vendaId: "v1"}], abrir: (j, t) => t.cancelar(), certo: ["Cancelar venda", null]',
    "TelaVender#1": 'tela: ["TelaVender"]',
    "TelaVender#2": 'tela: ["TelaVender"], abrir: (j, t) => { t.ultimaVenda = {id: "v1", numero: "9", total: "10,00", troco: "0,00", pagamentos: [], parcelas: []}; j.open() }',
    "TelaVender#3": 'tela: ["TelaVender"], abrir: j => j.abrirCom()',
}
# As que só mostram, e fecham pela seta: o que nelas é botão faz parte de uma linha ou de uma escolha, e rola com ela.
SEM_PE = {
    "DetalheDre#2": "Consulta de uma conta sem compra associada. Só há valores e a seta de retorno.",
    "EmissaoFiscal#1": "a tela Fiscal não é desta parte: cada série achada tem o botão dela",
    "NotasDeOutroCnpj#1": "cada nota tem o seu Descartar",
    "SecaoNotasFiscais#1": "a tela Fiscal não é desta parte: a nota inteira rola, com os botões no fim",
}
# As que esperam o computador acabar, ou a pessoa dizer que guardou o código: fechá-las no meio perderia o que se espera.
SEM_SETA = {
    "Main#1": "o código de recuperação, que só aparece uma vez: sai pelo botão de quem já o guardou",
    "PrintDoCodigo#1": "a imagem do código ainda está sendo salva",
}
MINIMO = 80

# O que cada uma pergunta, no recado de quando a tela troca antes da resposta. [] é a que só informa: "Nada foi feito" seria
# falso nela.
PERGUNTAS = {
    "AjusteEstoque#1": ["Ajustar estoque"],
    # 023: as três de Compras não perguntam nada: os arquivos e as notas continuam esperando.
    "ArquivosNaoEntraram#1": [],
    "ArquivosQueEsperam#1": [],
    "DetalhesDoAviso#1": [],
    "NotasDeOutroCnpj#1": [],
    "ClassificarCategorias#1": ["Classificar categorias"],
    "ClassificarCategorias#2": ["Classificar categorias", "Salvar a classificação?"],
    "DetalheDre#2": [],
    "ConferirPrecos#1": ["Confira os preços"],
    "ConflitoCnpj#1": ["CNPJ da nota é diferente"],
    "DescartarPendencia#1": ["Importar cadastros por XML", "Descartar a pendência"],
    "DetalheDre#1": [],
    "Dialogo#1": ["Descartar?"],
    "EmissaoFiscal#1": ["O que achei nas notas da loja"],
    "EscolhaDoRascunho#1": ["O cadastro mudou"],
    "EscolherOpcao#1": ["UF"],
    "EscolherPeca#1": ["Qual é a peça ou serviço?"],
    "EscolherUnidade#1": ["Unidade"],
    "EscolherUnidade#2": ["Unidade", "Apagar a unidade KG"],
    "ImportarCadastros#1": ["Importar cadastros por XML"],
    "JanelaCodigoNovo#1": ["Gerar um código novo?"],
    "JanelaDaSaida#1": ["Sair da loja"],
    "JanelaEsqueciASenha#1": ["Esqueci minha senha"],
    "JanelaOfertasDePermissoes#1": ["Permissões para você"],
    "Main#1": [],
    "MetasDre#1": ["Metas"],
    "PedirGerente#1": ["Senha do gerente"],
    "PerguntaMotivo#1": ["Cancelar?"],
    "PrintDoCodigo#1": [],
    "ResolverAli#1": ["O caixa está fechado"],
    "SecaoCheques#1": ["Conferir o cheque nº 77 · R$ 100,00"],
    "SecaoCheques#2": ["Pagar fornecedor com o cheque nº 77"],
    "SecaoCheques#3": ["Depositar o nº 77"],
    "SecaoCheques#4": ["Cheque nº 77 devolvido"],
    "SecaoComissoes#1": ["Fechar comissão de Ana"],
    "SecaoContas#1": ["Nova conta da loja"],
    "SecaoContas#2": ["Saída de Caixa geral"],
    "SecaoContas#3": ["Transferir de Caixa geral"],
    "SecaoContas#4": ["Conferir saldo"],
    "SecaoEncomendas#1": ["Nova encomenda"],
    "SecaoNotasFiscais#1": [],
    "SecaoNotasFiscais#2": ["Voltar para a homologação"],
    "SecaoPagar#1": ["Lançar conta a pagar"],
    "SecaoPagar#2": ["Pagar Aluguel"],
    "SecaoPagar#3": [],
    "SecaoPagar#4": ["Corrigir a conta"],
    "SecaoPagar#5": ["Categorias"],
    "TelaRascunhos#1": ["Descartar este rascunho?"],
    "TelaBoasVindas#1": ["Restaurar a loja"],
    "TelaCaixa#1": ["Sangria"],
    "TelaCaixa#2": ["Caixa da loja toda"],
    "TelaCaixa#3": ["Fechar o caixa"],
    "TelaCompra#1": ["É o mesmo fornecedor?"],
    "TelaCompra#2": ["Conferência no portal da NF-e"],
    "TelaCompra#3": ["Estornar a compra?"],
    "TelaCompras#1": ["Trazer notas de compra pelo XML"],
    "TelaConfiguracoes#1": ["Senha do gerente"],
    "TelaDevolucao#1": [],
    "TelaFiscal#1": ["Ligar o fiscal neste computador"],
    "TelaFiscal#2": ["Nova regra de ST"],
    "TelaOrdem#1": ["Sair da OS?"],
    "TelaPeca#1": ["Tamanho ou cor"],
    "TelaPendenciasXml#1": ["Não é peça nova?"],
    "TelaPendenciasXml#2": ["Fazer o mesmo nestes 0?"],
    "TelaReceber#1": ["Receber"],
    "TelaReceber#2": [],
    "TelaReceber#3": ["Lançar dívida"],
    "TelaTrocas#1": [],
    "TelaUsuarios#1": ["Recuperar acesso"],
    "TelaUsuarios#2": ["Passar gerente para caixa?"],
    "TelaUsuarios#3": ["Juntar cadastros"],
    "TelaUsuarios#4": ["Sair do cadastro?"],
    "TelaVenda#1": ["Cancelar a venda?"],
    "TelaVender#1": ["Receber R$ 0,00"],
    "TelaVender#2": [],
    "TelaVender#3": ["Salvar como orçamento"],
}


def com_nomes(raiz):
    """As fontes com um nome de prova em cada Painel, na mesma linha, e a lista dos nomes. A JanelinhaDoConteudo tem o nome do
    conteúdo que mostra: ela sozinha não abre nada."""
    novas, nomes = {}, []
    for nome, texto in bancada.fontes(raiz).items():
        n = 0

        def marcar(m):
            nonlocal n
            n += 1
            nomes.append(f"{nome}#{n}")
            painel = f'{m[1]}Painel {{ readonly property string _prova: "{nome}#{n}"'
            if nome == "ImportarCadastros":
                painel += '; readonly property var _seletoresDaProva: ({"Escolher uma pasta": seletorPasta, "Escolher arquivos": seletorArquivos})'
            return painel
        def do_conteudo(m):
            nomes.append(m[3] + "#1")
            return f'{m[1]}JanelinhaDoConteudo {{ readonly property string _prova: "{m[3]}#1"{m[2]}        {m[3]} {{'
        mudado = texto if nome == "JanelinhaDoConteudo" else re.sub(r"^( *)Painel \{", marcar, texto, flags=re.M)
        mudado = re.sub(r"^( *)JanelinhaDoConteudo \{(\n(?:(?!^ {8}[A-Z]\w* \{).*\n)*?) {8}([A-Z]\w*) \{", do_conteudo, mudado, flags=re.M)
        if mudado != texto:
            novas[nome] = mudado
    return novas, nomes


if __name__ == "__main__":
    raiz = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else AQUI.parents[1]
    extras, nomes = com_nomes(raiz)
    pedidos = [n for n in nomes if n not in SEM_BOTAO]
    cena = (CENA.replace("FOTOS", os.environ.get("RUSTINHO_FOTOS", "")).replace("NOMES", json.dumps(pedidos)).replace("SEM_BOTAO", json.dumps(list(SEM_BOTAO))).replace("MINIMO", str(MINIMO))
            .replace("SEM_PE[", json.dumps(SEM_PE, ensure_ascii=False) + "[").replace("SEM_SETA[", json.dumps(SEM_SETA, ensure_ascii=False) + "[")
            .replace("(PERGUNTAS)", "(" + json.dumps(PERGUNTAS, ensure_ascii=False) + ")")
            .replace("{CASOS}", "{" + ",\n        ".join(f'"{n}": {{{CASOS.get(n, "")}}}' for n in pedidos) + "}"))
    raise SystemExit(bancada.rodar(raiz, cena, api=API, extras=dict(extras, Sistema=SISTEMA), casos=["JanelinhasTelas024::" + c for c in sys.argv[2:]], tempo=600))
