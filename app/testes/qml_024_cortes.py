#!/usr/bin/env python3
"""024, sobras dos componentes. Nada cortado nem sobreposto: listas vazias, listas cheias, buscas, botões, sombras e título.

Com o Main de verdade e um núcleo de mentira com listas cheias (nomes compridos e valores altos), em janelas estreitas,
baixas e nas de sempre:
- lista vazia no Estoque: o título e a frase aparecem inteiros, ou a pessoa chega ao fim deles rolando; nada passa por cima
  do que está no topo;
- a dica da busca cabe inteira no campo;
- nenhum botão da ficha da peça passa da borda do cartão dele;
- a sombra dos cartões e o anel do campo não são cortados de lado pela área que rola;
- com as listas cheias, nenhum texto passa por cima de outro nem é cortado pela borda de quem o contém.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_cortes.py [raiz] [caso...]
"""
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

NOMES = ["Pastilha de freio dianteira Gol G5 e Voyage 1.0 e 1.6 com sensor de desgaste", "Filtro de óleo PSL 640",
         "Junta homocinética lado roda VW Gol 1.0 e 1.6 com ABS 22 estrias", "Correia dentada 5PK 1100",
         "Amortecedor dianteiro pressurizado Uno Mille Fire Economy 2004 a 2013", "Lâmpada H4 12V 60/55W"]
GENTE = ["Marina de Albuquerque Cavalcanti e Souza", "Oficina Mecânica do Zé Carlos e Filhos Ltda.", "João", "Transportadora Boa Viagem"]
N = 14
DADOS = {
    "encomendas": [dict(id=f"e{i}", numero=118 + i, caixa="Caixa 2" if i % 3 == 0 else "", clienteId=f"c{i}", cliente=GENTE[i % 4], telefone="(11) 98888-7777",
                        temWhatsapp=i % 2 == 0, descricao=NOMES[i % 6], codigo=f"01{i:02d}", quantidade="12", unidade="UN", desde="há 12 dias", avisado=i % 4 == 0,
                        avisadoEm="ontem às 14h", pagamento=["pago", "falta", "nao"][i % 3], nomePagamento=["Pago", "Falta R$ 1.250,00", "Paga na entrega"][i % 3],
                        situacao=["chegou", "aberta", "pedida", "chegou"][i % 4], nomeSituacao=["Chegou", "Falta pedir", "Pedida", "Chegou"][i % 4],
                        observacoes="Ligar antes de entregar, só depois das 18h", motivo="", podeVender=i % 4 == 0, podeEntregar=i % 4 == 3) for i in range(N)],
    "vendidos": [dict(posicao=i + 1, produtoId=f"p{i}", nome=NOMES[i % 6], marca="Fras-le", unidade="UN", quantidade="1.250", vendas=48, total="128.450,00", lucro="42.310,00",
                      margem="33%", curva="ABC"[i % 3], estoque="1.250", estoqueBaixo=i % 3 == 0, parte=1 / (i + 1)) for i in range(N)],
    "parados": [dict(produtoId=f"p{i}", codigo=f"01{i:02d}", nome=NOMES[i % 6], marca="Fras-le", unidade="UN", local="Prateleira A-3", estoque="1.250", valor="128.450,00",
                     ultimaVenda="12/03/2025" if i % 2 else "", ha="1 ano e 9 meses", ultimaCompra="02/01/2025") for i in range(N)],
    "comprar": [dict(produtoId=f"p{i}", codigo=f"01{i:02d}", nome=NOMES[i % 6], marca="Fras-le", unidade="UN", local="A-3", estoque="2", tem="2", vendido="48", ritmo="16 por mês",
                     sugerido="1.250", custo="48,20", custoTotal="12.450,00", fornecedor="Distribuidora de Autopeças São Jorge do Sul", codigoFornecedor="FR-0142-XT", prioridade=["acabou", "acabando"][i % 2],
                     nomePrioridade=["Acabou", "Acabando"][i % 2], observacao="Vende 16 por mês e só tem 2") for i in range(N)],
    "pedir": [dict(id=f"e{i}", numero=118 + i, caixa="Caixa 2", cliente=GENTE[i % 4], codigo=f"01{i:02d}", descricao=NOMES[i % 6], quantidade="12", unidade="UN", desde="há 12 dias",
                   fornecedor="Distribuidora de Autopeças São Jorge do Sul", codigoFornecedor="FR-0142-XT") for i in range(3)],
    "devedores": [dict(clienteId=f"c{i}", nome=GENTE[i % 4], telefone="(11) 98888-7777", emAberto="12.450,00", vencido="3.120,00" if i % 2 else "0,00", parcelas=12,
                       proximoVencimento="10/01/2027", diasAtraso=128 if i % 2 else 0) for i in range(N)],
    "parcelas": [dict(id=f"k{i}", vendaId=f"v{i}", descricao=["Venda 1180", "Dívida do caderninho antigo da oficina, com juros combinados"][i % 2], parcela=f"{i + 1}/14", vencimento="10/12/2026",
                      valor="1.250,00", pago="150,00" if i % 3 == 0 else "0,00", saldo="1.100,00", juros="38,20" if i % 2 else "0,00", diasAtraso=13 if i % 2 else 0,
                      situacao="vencida" if i % 2 else "aberta", manual=i % 2 == 1) for i in range(N)],
    "recebimentos": [dict(id=f"r{i}", numero=40 + i, caixa="Caixa 1", quando="2026-12-20T15:12:00", forma="Dinheiro", valor="1.250,00", juros="0,00", desconto="0,00", usuario="Ana Souza",
                          estornado=i == 1, motivoEstorno="Valor digitado errado", estornavel=i == 0) for i in range(3)],
    "pagar": [dict(id=f"g{i}", descricao=["Aluguel do galpão da Rua das Acácias, 120, com o condomínio", "Energia"][i % 2], fornecedor="Distribuidora de Autopeças São Jorge do Sul" if i % 3 else "",
                   fornecedorId="f1", categoria="Despesas com o imóvel", categoriaId="x", documento="NF 0012345", compraId="", parcela=f"{i % 3 + 1}/3", vencimento="10/12/2026", valor="12.450,00",
                   pago="1.000,00" if i % 4 == 0 else "0,00", saldo="11.450,00", diasAtraso=13 if i % 2 else 0, situacao="vencida" if i % 2 else "aberta", observacoes="", competencia="12/2026") for i in range(N)],
    "pecas": [dict(id=f"p{i}", nome=NOMES[i % 6], marca="Fras-le", codigo=f"01{i:02d}", estoque="1.250", preco="12.450,00", unidade="UN", ativo=i != 3, servico=i == 5, estoqueBaixo=i % 3 == 0,
                   naoGtin=i % 4 == 1, oferta=i % 5 == 0, aplicacoes="VW Gol 1.0 e 1.6 2008 a 2016, Voyage, Saveiro, Fox e Polo", codigoAchado="Cód. barras" if i == 0 else "", codigoFornecedor="FR-0142-XT",
                   codigoOriginal="5U0698151A", achou="", fornecedorNome="Distribuidora São Jorge", local="Prateleira A-3") for i in range(N)],
}
FONTE = (Path(__file__).parent / "qml_precos_telas.py").read_text(encoding="utf-8")
VAZIA = FONTE[FONTE.index("    function vazia()"):FONTE.index("    function estado(p)")]
# O que as telas com dinheiro perguntam ao Api enquanto estão à vista (ConferirConsulta): nenhum pedido em andamento.
API = bancada.API.rstrip()[:-1] + """    signal conferirConsultas()
    function comandoAtivo() { return false }
}
"""

BASE = """
import QtQuick
import QtTest
import rustinho

TestCase {
    id: teste
    name: "Cortes024"
    when: windowShown
    width: 100; height: 100
    property var w: null
    property var t: null
    property bool cheio: false
    readonly property var lote: DADOS

@VAZIA@
    readonly property var ficha: Object.assign(vazia(), {id: "p0", nome: "Pastilha de freio dianteira Gol G5", codigo: "0142", marca: "Fras-le", categoria: "Freios", custo: "48,20", estoque: "1.250",
        codigoBarras: "7891234567895", local: "A-3", estoqueMinimo: "4", verCustos: true, acompanha: true, criadoEm: "2026-11-02T10:00:00", atualizadoEm: "2026-12-20T15:12:00", atualizadoPor: "Ana Souza",
        precos: [{tabela: 1, nome: "Varejo", preco: "92,45", lucro: "91,80", lucroSugerido: "91,80", lucroSugeridoServico: ""}, {tabela: 2, nome: "Oficina", preco: "80,00", lucro: "65,98", lucroSugerido: "65,98", lucroSugeridoServico: ""}]})
    function initTestCase() {
        const ok = d => ({ok: true, dados: d}), lista = n => cheio ? lote[n] : []
        const sessao = {id: "s1", abertoEm: "2026-12-23T08:02:00", abertoPor: "Ana Souza"}
        const formas = [["dinheiro", "Dinheiro"], ["pix", "Pix"], ["debito", "Cartão de débito"], ["credito", "Cartão de crédito"], ["cheque", "Cheque"], ["crediario", "Crediário"], ["vale", "Vale-troca"]]
        Api.respostas = {
            // A busca de cada tela (R8, BuscasDaTela): recusada, o programa avisa e repete o pedido, e o recado empurra a tela.
            lembranca_ler: () => ok({de: w.estado.usuario.id, estado: null}),
            lembranca_guardar: d => ok(d.estado === null ? {guardado: false, apagado: true} : {guardado: true}),
            menu: ok({todos: []}), avisos_do_dia: ok([]), usuarios_listar: ok([]), vales_abertos: ok([]), permissao: ok({pode: true}), estoque_minimo: ok([]), contas_loja: ok([]), categorias: ok([]),
            trabalho_guardar: ok({id: "t1", guardadoHora: "14:32", resumoSha256: "h1", resumo: {id: "t1"}}), trabalho_concluir: ok({}), trabalho_descartar: ok({}),
            trabalho_listar: ok({meus: [], deOutroCaixa: [], deUsuariosDesativados: [], deixadosNaQueda: [], outrosAtivos: {usuariosComTrabalho: 0, totalTrabalhos: 0}}),
            encomendas_painel: () => ok({aPedir: 12, pedidas: 48, chegaram: 7, semAviso: 3, encomendas: lista("encomendas")}),
            estoque_mais_vendidos: () => ok({dias: 30, total: "1.128.450,00", lucro: "342.310,00", pecas: 1250, curvaA: 120, curvaB: 90, curvaC: 40, resultados: true, itens: lista("vendidos")}),
            estoque_parados: () => ok({dias: 180, quantidade: 1250, valor: "1.128.450,00", nuncaVenderam: 48, resultados: true, itens: lista("parados")}),
            estoque_sugestao: () => ok({diasCompra: 30, diasDeVenda: 90, acabou: 12, acabando: 48, abaixoMinimo: 7, custoTotal: "128.450,00", resultados: true, encomendas: lista("pedir"), itens: lista("comprar")}),
            receber_painel: () => ok({total: "128.450,00", vencido: "31.200,00", venceHoje: "1.250,00", vence7Dias: "12.450,00", clientes: lista("devedores")}),
            receber_cliente: () => ok({clienteId: "c0", nome: "Marina de Albuquerque Cavalcanti e Souza", telefone: "(11) 98888-7777", documento: "123.456.789-09", recebimentos: lista("recebimentos"), parcelas: lista("parcelas"), revisaoBase: "r1",
                situacao: {limite: "15.000,00", vencido: "3.120,00", emAberto: "12.450,00", disponivel: "2.550,00", vencidoDesde: "10/08/2026", diaVencimento: "10"}}),
            receber_calcular: () => ok({saldo: "12.450,00", jurosSugerido: "38,20", juros: "38,20", desconto: "0,00", total: "12.488,20", troco: "0,00", continuaDevendo: "0,00", cheques: null, erro: "", abates: lista("parcelas").slice(0, 6).map(p => ({descricao: p.descricao, parcela: p.parcela, vencimento: p.vencimento, valor: p.valor, resta: "0,00"}))}),
            pagar_formas: ok({formas: formas.map(f => ({forma: f[0], nome: f[1]})), contas: [{id: "caixa-geral", nome: "Caixa geral", saldo: "500,00", tipo: "caixa"}], gaveta: null, categorias: []}),
            pagar_painel: () => ok({total: "128.450,00", vencido: "31.200,00", venceHoje: "1.250,00", vence7Dias: "12.450,00", parcelas: lista("pagar")}),
            produtos_buscar: () => ok({itens: lista("pecas"), total: cheio ? 1250 : 0, temMais: false}), produto_abrir: ok(ficha),
            produto_sugestoes: ok({marcas: [], categorias: [], montadoras: [], modelos: [], locais: [], unidades: [], origens: [], csosns: [{texto: "Automático", valor: ""}]}),
            formas_pagamento: ok(formas.map(f => ({id: f[0], forma: f[0], nome: f[1], disponivel: true}))), numero_somar: ok({texto: "150,00"}),
            venda_calcular: d => ok({itens: d.itens.map((x, i) => Object.assign({}, x, {codigo: "0142", descricao: lote.pecas[i % 14].nome, marca: "Fras-le", unidade: "UN", preco: "1.250,00", precoTabela: "1.250,00", desconto: i % 4 === 0 ? "10,00" : "",
                    total: "15.000,00", estoque: "2", faltaEstoque: i % 3 === 0, falta: i % 3 === 0 ? "10" : "0", encomendar: false, local: "A-3", servico: false, fracionada: false, erro: ""})),
                quantidadeItens: "168", subtotal: "210.000,00", descontoItens: "40,00", desconto: "0,00", total: "209.960,00", pago: "0,00", falta: "209.960,00", troco: "0,00", erroDesconto: "", erroEncomenda: "", encomendas: 0,
                crediario: {valor: "0,00", parcelas: [], avisos: [], erro: "", campo: ""}, cheques: {valor: "0,00", erro: "", campo: "", cheques: []}}),
            caixa_estado: ok({caixa: "Caixa 1", aberto: true, souGaveta: true, gaveta: {nome: "Caixa 1", dispositivo: "x"}, computadores: [], lojaToda: null, historico: [], caixaDaLoja: null,
                resumo: {sessao: sessao, valorInicial: "150,00", vendas: 14, totalVendido: "12.318,40", totalRecebido: "12.468,40", esperado: "10.968,40", canceladas: 1, recebimentos: "1.150,00", sangrias: "1.300,00", suprimentos: "0,00", devolvido: "0,00", desfeitasFora: 0,
                    porForma: [{forma: "dinheiro", nome: "Dinheiro", valor: "11.118,40"}, {forma: "pix", nome: "Pix", valor: "800,00"}], recebidoPorForma: [], porUsuario: [], movimentos: []}}),
            vendas_listar: () => ok(cheio ? lote.devedores.map((c, i) => ({id: "v" + i, tipo: "venda", numero: 1180 + i, caixa: "Caixa 1", cliente: c.nome, vendedor: "Ana Souza", total: "12.450,00", itens: 14, criadoEm: "2026-12-23T10:12:00", situacao: "concluida", formas: "Dinheiro, Cartão de crédito", validade: "", vencido: false})) : []),
            etiqueta_opcoes: ok({modelos: [{id: "a", nome: "Folha com 65"}, {id: "b", nome: "Folha com 33"}, {id: "c", nome: "Térmica 50x30"}]})
        }
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        Api.esperaTerminou()
        // A medida é a da tela inteira: o aviso que o núcleo de mentira provoca sai no cartão, sem abrir o vão (023).
        w.abismoLigado = false
        w.estado = {usuario: {id: "u1", nome: "Ana Souza", papel: "gerente", gerente: true}, loja: "Loja Teste Auto Peças", caixa: "Caixa 1"}
    }
    function cleanup() {
        cheio = false
        Tema.oculto = false
        // A janelinha que ficou aberta num caso que reprovou não atrapalha os seguintes.
        if (ServicosDaTela.janelinhasAbertas.length > 0) {
            for (const j of ServicosDaTela.janelinhasAbertas.slice())
                j.close()
            tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 0, 3000)
        }
    }
    function cleanupTestCase() { w.visible = false; w.destroy(); wait(30) }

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
    function abrir(nome, dados, tamanho) {
        const [l, a] = tamanho.split("x").map(Number)
        w.width = l; w.height = a
        w.trocarPara(nome, dados || {})
        passar(350)
        return t = todos(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined)[0].currentItem
    }
    // Onde o desenho do texto está na janela (sem a folga que sobra dos lados). `inteiro`: o lugar todo do item.
    function caixa(item, inteiro) {
        const texto = !inteiro && item.text !== undefined && item.contentWidth !== undefined
        const l = texto ? Math.min(item.contentWidth, item.truncated ? item.width : item.contentWidth) : item.width, a = texto ? item.contentHeight : item.height
        const h = texto ? (item.effectiveHorizontalAlignment !== undefined ? item.effectiveHorizontalAlignment : item.horizontalAlignment) : 1, v = texto ? item.verticalAlignment : Text.AlignTop
        // Num campo, o texto fica entre as folgas de dentro (a unidade "dias" mora na da direita).
        const e = texto && item.leftPadding || 0, d = texto && item.rightPadding || 0
        const x = h === Text.AlignHCenter ? (item.width - l) / 2 : h === Text.AlignRight ? item.width - l - d : e
        const y = v === Text.AlignVCenter ? (item.height - a) / 2 : v === Text.AlignBottom ? item.height - a : 0
        const p = item.mapToItem(null, x, y)
        return {x: p.x, y: p.y, w: l, h: a}
    }
    function textos(raizItem) {
        return todos(raizItem, i => i.text !== undefined && i.contentWidth !== undefined && i.text !== "" && i.width > 0 && i.height > 0 && aVista(i))
    }
    function rola(i) { return i.contentY !== undefined && i.flickableDirection !== undefined }
    // Quem recorta o item, do mais perto ao mais longe, com o lugar de cada um na janela (guardado: são os mesmos para muitos).
    property var _recortes: new Map()
    function recortes(item) {
        const pai = item.parent
        if (!pai)
            return []
        if (!_recortes.has(pai)) {
            const l = recortes(pai)
            const p = pai.clip === true ? pai.mapToItem(null, 0, 0) : null
            _recortes.set(pai, p ? [{i: pai, x: p.x, y: p.y, w: pai.width, h: pai.height, rola: rola(pai), pagina: paginaDe(pai, p, l)}].concat(l) : l)
        }
        return _recortes.get(pai)
    }
    // A área presa embaixo do topo fixo (no Financeiro, `areaDasSecoes`): ela não anda, e a página que rola passa por dentro
    // dela. Vai sempre até o pé da vista da página, em qualquer ponto da rolagem. Devolve a página, ou null.
    function paginaDe(area, p, deFora) {
        const f = deFora[0]
        return !rola(area) && f && f.rola && area.parent === f.i.contentItem && f.i.contentHeight > f.h + 1
               && Math.abs(p.y + area.height - f.y - f.h) <= 1 ? f.i : null
    }
    // Quanto do item fica de fora de quem o recorta, só do lado que rolar não traz: [esquerda, direita, cima, baixo].
    function cortado(item, passa, inteiro) {
        const c = caixa(item, inteiro), f = [0, 0, 0, 0], e = passa || 0
        for (const r of recortes(item)) {
            if (!(r.rola && r.i.contentWidth > r.w + 1)) {
                f[0] = Math.max(f[0], r.x - (c.x - e))
                f[1] = Math.max(f[1], c.x + c.w + e - r.x - r.w)
            }
            if (r.pagina) {
                // Vale o que a página traz para dentro da área, rolando do começo ao fim.
                const y = c.y + r.pagina.contentY - r.pagina.originY
                f[2] = Math.max(f[2], r.y - y)
                f[3] = Math.max(f[3], y + c.h - (r.pagina.contentHeight - r.pagina.height) - r.y - r.h)
                c.h = Math.min(c.h, r.h)
                c.y = Math.max(r.y, Math.min(c.y, r.y + r.h - c.h))
            } else if (!r.rola) {
                f[2] = Math.max(f[2], r.y - c.y)
                f[3] = Math.max(f[3], c.y + c.h - r.y - r.h)
            } else {
                // No conteúdo que rola: vale o que se alcança rolando do começo ao fim.
                const y = c.y - r.y + r.i.contentY
                f[2] = Math.max(f[2], r.i.originY - r.i.topMargin - y)
                f[3] = Math.max(f[3], y + c.h - (r.i.originY + Math.max(r.i.contentHeight + r.i.bottomMargin, r.h)))
                // Rolando, ele cabe na vista deste: para os de fora, vale o lugar da vista.
                c.h = Math.min(c.h, r.h)
                c.y = Math.max(r.y, Math.min(c.y, r.y + r.h - c.h))
            }
        }
        f[0] = Math.max(f[0], -(c.x - e))
        f[1] = Math.max(f[1], c.x + c.w + e - w.width)
        f[3] = Math.max(f[3], c.y + c.h - w.height)
        return f
    }
    function seTocam(a, b, folga) {
        return Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x) > folga && Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y) > folga
    }
    // O pedaço da caixa que está à vista, dentro de todos os recortes.
    function aparece(item) {
        const c = caixa(item)
        for (const r of recortes(item)) {
            const x = Math.max(c.x, r.x), y = Math.max(c.y, r.y)
            c.w = Math.min(c.x + c.w, r.x + r.w) - x; c.h = Math.min(c.y + c.h, r.y + r.h) - y
            c.x = x; c.y = y
        }
        return c
    }
    // Quanto o texto passa, de lado, do cartão, da linha ou da pílula em que está desenhado. O que a pessoa digita num campo
    // não conta: maior que o campo, ele anda com o cursor.
    function passaDoFundo(item) {
        if (item.cursorPosition !== undefined)
            return 0
        for (let i = item.parent; i; i = i.parent)
            if (i.radius !== undefined && i.color !== undefined && i.color.a > 0) {
                const c = caixa(item), k = caixa(i)
                return Math.max(k.x - c.x, c.x + c.w - k.x - k.w)
            }
        return 0
    }
    // O texto pertence a um botão ou a um cartão de número, que não se encurtam.
    function curto(item) {
        for (let i = item.parent; i; i = i.parent)
            if (i.alturaDada !== undefined || i.tipo !== undefined && i.altura !== undefined && i.background)
                return true
        return false
    }
    // Encurtar um texto pode, mas não no meio de uma data ou de um valor em dinheiro: esses a pessoa lê inteiros. Devolve o
    // primeiro que a reticência come ("10/12/2026", "R$ 1.250,00"), ou "". Só data com o ano: "60/55" é nome de peça.
    // No texto que quebra a linha, o Qt parte ao meio a palavra (o que fica entre dois espaços que quebram) mais larga que
    // a linha: a data ou o valor dentro dela também sai partido, "R$ 1.250,0" numa linha e "0" na outra.
    property TextMetrics medida: TextMetrics {}
    function dadoCortado(i) {
        if (i.wrapMode !== undefined && i.wrapMode !== Text.NoWrap && i.width > 0 && i.text) {
            medida.font = i.font
            medida.elide = Text.ElideNone
            const largura = i.width - (i.leftPadding || 0) - (i.rightPadding || 0)
            for (const p of String(i.text).split(/[ \\n\\t]+/)) {
                const d = p.match(/\\d{1,2}\\/\\d{2}\\/\\d{2,4}|R\\$\\s?[\\d.]+,\\d{2}/)
                medida.text = p
                if (d && medida.advanceWidth > largura + 0.5)
                    return d[0]
            }
        }
        if (i.truncated !== true || i.lineCount > 1)
            return ""
        medida.font = i.font
        medida.elide = i.elide
        medida.elideWidth = i.width
        medida.text = i.text
        const visto = medida.elidedText
        return (i.text.match(/\\d{1,2}\\/\\d{2}\\/\\d{2,4}|R\\$\\s?[\\d.]+,\\d{2}/g) || []).find(x => visto.indexOf(x) < 0) || ""
    }
    // Pares de textos à vista que se cobrem, textos cortados pela borda de quem os contém, textos maiores que o lugar deles e
    // textos encurtados até não dizerem mais nada.
    function defeitos(raizItem) {
        _recortes = new Map()
        const lista = textos(raizItem).map(i => ({i: i, c: aparece(i)})).filter(x => x.c.w > 1 && x.c.h > 1), r = []
        for (let a = 0; a < lista.length; ++a) {
            const f = cortado(lista[a].i)
            if (Math.max(f[0], f[1], f[2], f[3]) > 1.5)
                r.push("CORTADO " + JSON.stringify(lista[a].i.text.slice(0, 40)) + " " + f.map(Math.round))
            const i = lista[a].i
            if (i.truncated !== undefined && i.contentWidth > i.width + 1.5 && !i.truncated)
                r.push("TRANSBORDA " + JSON.stringify(i.text.slice(0, 40)) + " " + Math.round(i.contentWidth - i.width))
            if (passaDoFundo(i) > 1.5)
                r.push("SAI_DO_FUNDO " + JSON.stringify(i.text.slice(0, 40)) + " " + Math.round(passaDoFundo(i)))
            if (i.truncated === true && (i.width < 60 || curto(i)))
                r.push("ESPREMIDO " + JSON.stringify(i.text.slice(0, 40)) + " em " + Math.round(i.width))
            if (dadoCortado(i))
                r.push("DADO_CORTADO " + JSON.stringify(dadoCortado(i)) + " em " + JSON.stringify(i.text.slice(0, 40)))
            for (let b = a + 1; b < lista.length; ++b)
                if (seTocam(lista[a].c, lista[b].c, 2))
                    r.push("SOBREPOSTO " + JSON.stringify(lista[a].i.text.slice(0, 40)) + " × " + JSON.stringify(lista[b].i.text.slice(0, 40)))
        }
        return r
    }
"""


def cena(casos):
    dados = json.dumps(DADOS, ensure_ascii=False)
    return BASE.replace("@VAZIA@", VAZIA).replace("DADOS", dados, 1) + casos + "\n}\n"


CASOS = """
    // Vai até o fim do que rola, com a roda do mouse, como a pessoa faz.
    function rolarAteOFim(i) {
        const falta = () => i.contentY < i.originY + i.contentHeight + (i.bottomMargin || 0) - i.height - 1
        for (let n = 0; n < 60 && falta(); ++n) {
            mouseWheel(i, i.width / 2, i.height / 2, 0, -240)
            wait(25)
        }
        tryVerify(() => !i.moving && !i.flicking, 3000)
        verify(!falta(), "não rola até o fim")
    }
    // Espera a tela parar: as linhas e as janelinhas chegam aos poucos, e mais devagar com o computador ocupado. A linha que
    // acabou de nascer só vai para o lugar no quadro seguinte: sem esperar por ele, duas medidas iguais da tela ainda pela
    // metade passavam por tela parada, com os textos uns por cima dos outros.
    function quieta(raizItem) {
        let antes = ""
        for (let n = 0; n < 60; ++n) {
            assentar(w.contentItem, 0)
            const agora = textos(raizItem).map(i => { const c = caixa(i); return [c.x, c.y, c.w, c.h].map(Math.round) }).join(";")
            if (agora === antes)
                return
            antes = agora
            passar(60)
        }
        fail("a tela não para")
    }
    function listaDoEstoque() { return todos(t, i => i.objectName === "listaDoEstoque" && aVista(i))[0] }

    // ---- lista vazia no Estoque ----
    function test_vazio_data() {
        const r = []
        for (const s of ["encomendas", "vendidos", "parados", "comprar"])
            for (const q of ["340x480", "340x700", "340x860", "400x640", "400x700", "400x800", "400x820", "600x660", "760x560", "900x560", "1280x760", "1366x768"])
                r.push({tag: s + " " + q, s: s, q: q})
        return r
    }
    function test_vazio(d) {
        abrir("TelaEstoque", {secao: d.s}, d.q)
        const l = listaDoEstoque()
        quieta(t)
        const titulo = todos(t, i => i.objectName === "tituloDoVazio" && aVista(i))
        compare(titulo.length, 1, "VAZIO: nada diz que a lista está vazia")
        compare(defeitos(t).join(" | "), "", "VAZIO")
        // A nota do rodapé fala das peças da lista: sem lista, não aparece.
        verify(!textos(t).some(i => /^(Curva ABC|Ideias para peça parada|A quantidade sugerida)/.test(i.text)), "VAZIO: a nota da lista aparece")
        for (const i of [l].concat(todos(l, rola)))
            if (aVista(i))
                rolarAteOFim(i)
        compare(defeitos(t).join(" | "), "", "VAZIO, no fim")
        // Voltando do fim para o começo, a frase e o título passam inteiros pela vista.
        const f = textos(titulo[0].parent)
        verify(d.s === "vendidos" || f.length === 2, "VAZIO: falta a frase")
        for (const x of f.reverse()) {
            const inteiro = () => { const c = caixa(x), v = aparece(x); return v.h >= c.h - 1.5 && v.w >= c.w - 1.5 }
            for (let n = 0; n < 60 && !inteiro(); ++n) {
                mouseWheel(l, l.width / 2, l.height / 2, 0, 30)
                wait(30)
            }
            verify(inteiro(), "VAZIO: não aparece inteiro: " + x.text + JSON.stringify([aparece(x), caixa(x)]))
        }
    }
    // Ao alargar e estreitar a janela, o topo vai e volta para dentro da lista com o que foi digitado e com o cursor no lugar.
    function test_vazio_ao_mudar_a_janela_data() { return ["encomendas", "vendidos"].map(s => ({tag: s, s: s})) }
    function test_vazio_ao_mudar_a_janela(d) {
        abrir("TelaEstoque", {secao: d.s}, "400x800")
        const campo = todos(t, i => i.entrada !== undefined && i.icone === "busca" && aVista(i))[0]
        campo.entrada.forceActiveFocus()
        for (const c of "filtro") keyClick(c)
        for (const q of ["1280x760", "400x800", "600x660", "1366x768", "340x700"]) {
            const [l, a] = q.split("x").map(Number)
            w.width = l; w.height = a
            passar(200)
            quieta(t)
            compare(campo.entrada.text, "filtro", "O que foi digitado, em " + q)
            verify(campo.entrada.activeFocus && aVista(campo), "O cursor saiu da busca, em " + q)
            compare(defeitos(t).join(" | "), "", q)
            const f = cortado(campo)
            verify(Math.max(f[0], f[1]) <= 1, "A busca cortada em " + q + ": " + f)
            const dica = todos(campo, i => i.text === campo.dica && i !== campo.entrada)[0]
            verify(l < 760 || dica.implicitWidth <= dica.width + 0.5, "DICA em " + q + ": precisa de " + dica.implicitWidth + " e tem " + dica.width)
        }
        keyClick("s")
        compare(campo.entrada.text, "filtros")
    }

    // Com a lista cheia e rolada, mudar o topo de lugar não deixa um vão nem esconde a busca de quem alarga ou estreita a janela.
    function test_lista_rolada_ao_mudar_a_janela_data() { return ["encomendas", "vendidos", "parados", "comprar"].map(s => ({tag: s, s: s})) }
    function test_lista_rolada_ao_mudar_a_janela(d) {
        cheio = true
        Tema.oculto = false
        abrir("TelaEstoque", {secao: d.s}, "400x800")
        const campo = todos(t, i => i.entrada !== undefined && i.icone === "busca" && aVista(i))[0]
        for (const q of ["1280x760", "400x800", "1366x768", "600x660"]) {
            const l = listaDoEstoque()
            l.contentY = l.originY + 300
            const [x, y] = q.split("x").map(Number)
            w.width = x; w.height = y
            passar(250)
            quieta(t)
            _recortes = new Map()
            const v = aparece(campo)
            verify(v.w >= campo.width - 1 && v.h >= campo.height - 1, "ROLADA: a busca ficou fora da vista em " + q)
            verify(Math.abs(l.contentY - l.originY) <= 1, "ROLADA: a lista não começa no começo em " + q + ": " + l.contentY + ", " + l.originY)
            compare(defeitos(t).slice(0, 4).join(" | "), "", "ROLADA em " + q)
        }
    }

    // ---- a dica da busca ----
    function test_dica_da_busca_data() {
        const r = []
        for (const s of ["encomendas", "vendidos"])
            for (const q of ["760x700", "800x700", "900x700", "1000x700", "1100x760", "1280x760", "1366x768"])
                r.push({tag: s + " " + q, s: s, q: q})
        return r
    }
    function test_dica_da_busca(d) {
        abrir("TelaEstoque", {secao: d.s}, d.q)
        const c = todos(t, i => i.entrada !== undefined && i.icone === "busca" && aVista(i))[0]
        const p = todos(c, i => i.text === c.dica && i.contentWidth !== undefined && i !== c.entrada)[0]
        verify(p, "sem a dica")
        verify(!p.truncated && p.implicitWidth <= p.width + 0.5, "DICA: precisa de " + p.implicitWidth + " e tem " + p.width)
        const f = cortado(c)
        verify(Math.max(f[0], f[1]) <= 0.5, "DICA: a busca passa da borda: " + f)
        compare(defeitos(t).join(" | "), "")
    }

    // ---- a ficha da peça ----
    function test_ficha_da_peca_data() {
        const r = []
        for (const q of ["340x800", "400x800", "760x700", "900x700", "940x700", "980x700", "1000x700", "1040x700", "1100x760", "1280x760", "1366x768"])
            for (const e of ["12", "128.450,75"])
                r.push({tag: q + " estoque " + e, q: q, e: e})
        return r
    }
    function test_ficha_da_peca(d) {
        Api.respostas.produto_abrir = {ok: true, dados: Object.assign({}, ficha, {estoque: d.e, estoqueValor: 12, unidade: d.e === "12" ? "UN" : "PAR"})}
        abrir("TelaPeca", {produtoId: "p0"}, d.q)
        let n = 0
        for (const b of todos(t, i => i.tipo !== undefined && i.altura !== undefined && i.background && i.width > 0 && aVista(i))) {
            let c = b.parent
            while (c && c.preenchimento === undefined) c = c.parent
            if (!c)
                continue
            ++n
            // O discreto não tem fundo: vale onde começam o ícone e o texto dele.
            const a = caixa(b), k = caixa(c), semFundo = b.tipo === "discreto" ? b.leftPadding : 0
            const passa = Math.max(k.x + c.preenchimento - a.x, a.x + a.w - k.x - k.w + c.preenchimento) - semFundo
            verify(passa <= 1, "CARTAO " + c.titulo + ": " + (b.text || b.icone) + " passa " + passa.toFixed(1))
        }
        verify(n > 0, "nenhum botão nos cartões")
        compare(defeitos(t).slice(0, 4).join(" | "), "", "CARTAO")
    }

    // O título que abre espaço para o estado na janela fina não cresce nas outras: o que vem embaixo do topo fica onde estava.
    function test_altura_do_titulo() {
        abrir("TelaPecas", {}, "1366x768")
        const titulo = findChild(t, "tituloDoTopo"), igual = createTemporaryQmlObject("import QtQuick; Text {}", t)
        igual.font = titulo.font
        igual.text = titulo.text
        for (const l of [1366, 400, 1280]) {
            w.width = l
            wait(150)
            if (l > 400)
                compare(titulo.contentHeight, igual.contentHeight, "ALTURA_DO_TITULO em " + l)
        }
    }

    // ---- as sombras e o anel ----
    // De cada sombra e de cada anel de campo, o que a área que rola corta dos lados.
    function pontas(raizItem) {
        const r = []
        for (const s of todos(raizItem, i => i.jeito !== undefined && i.borda !== undefined && i.width > 0 && aVista(i))) {
            const f = cortado(s.parent, Math.min(s.jeito.desfoque, Math.max(0, caixa(s.parent).x), Math.max(0, w.width - caixa(s.parent).x - s.parent.width)))
            if (Math.max(f[0], f[1]) > 0.5)
                r.push("SOMBRA de " + (s.parent.titulo || s.parent.text || s.parent.rotulo || String(s.parent).split("(")[0]) + " " + f.slice(0, 2).map(Math.round))
        }
        for (const c of todos(raizItem, i => i.entrada !== undefined && i.rotulo !== undefined && aVista(i))) {
            const f = cortado(c.entrada, 5, true)
            if (Math.max(f[0], f[1]) > 0.5)
                r.push("ANEL de " + (c.rotulo || c.dica) + " " + f.slice(0, 2).map(Math.round))
        }
        return r
    }
    function test_sombras_data() {
        const r = []
        for (const [n, p] of [["TelaCaixa", {}], ["TelaEtiquetas", {}], ["TelaReceber", {}], ["TelaVender", {}], ["TelaFinanceiro", {secao: "pagar"}]])
            for (const q of ["400x800", "1000x700", "1280x760", "1366x768"])
                r.push({tag: n + " " + q, n: n, p: p, q: q})
        // A coluna do cliente e do total só rola (e corta) em janela baixa, como com o abismo aberto.
        r.push({tag: "TelaVender 1366x560", n: "TelaVender", p: {}, q: "1366x560"})
        return r
    }
    function test_sombras(d) {
        cheio = true
        abrir(d.n, d.p, d.q)
        if (d.n === "TelaReceber") { t.abrirCliente("c0"); passar(200) }
        quieta(t)
        const l = pontas(t)
        let n = 0
        for (const j of janelinhas(t)) {
            try {
                if (typeof j.abrirCom === "function" && d.n === "TelaReceber") j.abrirCom(t.conta); else j.open()
            } catch (e) { continue }
            passar(250)
            if (!j.visible)
                continue
            ++n
            tryVerify(() => j.opened, 3000)
            quieta(j.contentItem)
            for (const x of pontas(j.contentItem)) l.push((j.titulo || j.objectName) + ": " + x)
            j.close()
            passar(200)
        }
        verify(n > 0 || d.n === "TelaEtiquetas" || d.n === "TelaCaixa", "nenhuma janelinha aberta")
        compare(l.join(" | "), "", "PONTAS")
    }

    // ---- listas cheias ----
    property string q: ""
    readonly property var telas: ({
        "vender": () => {
            abrir("TelaVender", {}, q)
            t.carrinho = lote.pecas.map(p => ({produtoId: p.id, nome: p.nome, codigo: p.codigo, quantidade: "12", preco: "", desconto: "", unidade: "UN"}))
            t.recalcular()
        },
        "vender busca": () => {
            abrir("TelaVender", {}, q)
            const c = todos(t, i => i.entrada !== undefined && i.icone === "busca" && aVista(i))[0]
            c.entrada.forceActiveFocus()
            c.entrada.text = "pastilha"
            keyClick(Qt.Key_Space)
            passar(500)
        },
        "receber": () => abrir("TelaReceber", {}, q),
        "receber conta": () => { abrir("TelaReceber", {}, q); t.abrirCliente("c0") },
        "pagar": () => abrir("TelaFinanceiro", {secao: "pagar"}, q),
        "encomendas": () => abrir("TelaEstoque", {secao: "encomendas"}, q),
        "vendidos": () => abrir("TelaEstoque", {secao: "vendidos"}, q),
        "parados": () => abrir("TelaEstoque", {secao: "parados"}, q),
        "comprar": () => abrir("TelaEstoque", {secao: "comprar"}, q),
        "pecas": () => abrir("TelaPecas", {}, q),
        "caixa": () => abrir("TelaCaixa", {}, q)
    })
    function test_listas_cheias_data() {
        const r = []
        for (const k in telas)
            for (const z of ["340x700", "400x800", "600x660", "760x700", "900x700", "1000x700", "1280x760", "1366x768"])
                r.push({tag: k + " " + z, k: k, z: z})
        // A janela mínima, em que os cartões de total do A pagar ficavam um por cima do outro.
        for (const z of ["340x580", "340x560", "345x570", "350x600", "420x580"])
            for (const k of ["pagar", "receber", "receber conta"])
                r.push({tag: k + " " + z, k: k, z: z})
        return r
    }
    function test_listas_cheias(d) {
        cheio = true
        q = d.z
        Tema.oculto = false
        telas[d.k]()
        passar(300)
        quieta(t)
        let l = defeitos(t)
        for (const r of todos(t, i => rola(i) && aVista(i) && i.contentHeight > i.height + 5)) {
            const y = r.contentY
            r.contentY = r.originY + r.contentHeight - r.height
            wait(100)
            quieta(t)
            l = l.concat(defeitos(t))
            r.contentY = y
            wait(30)
        }
        l = l.filter((x, i) => l.indexOf(x) === i)
        compare(l.length + " " + l.slice(0, 6).join(" | "), "0 ", "CHEIA")
    }
    // No A pagar da janela mínima, rolada até o fim, há pelo menos uma conta inteira à vista: a lista ficava sem altura nenhuma.
    function test_conta_a_vista_data() { return ["340x580", "340x560", "345x570", "350x600", "360x720", "400x800"].map(z => ({tag: z, z: z})) }
    function test_conta_a_vista(d) {
        cheio = true
        Tema.oculto = false
        abrir("TelaFinanceiro", {secao: "pagar"}, d.z)
        wait(200)
        const pagina = findChild(t, "rolagemDoFinanceiro"), l = findChild(t, "listaAPagar")
        pagina.contentY = Math.max(0, pagina.contentHeight - pagina.height)
        quieta(t)
        const y = l.mapToItem(w.contentItem, 0, 0).y, inteiras = Array.from(l.contentItem.children).filter(i => i.item && i.height > 0 && i.y >= l.contentY - 0.5 && i.y + i.height <= l.contentY + l.height + 0.5)
        verify(inteiras.length > 0, "NENHUMA_CONTA à vista em " + d.z + ": a lista tem " + Math.round(l.height))
        verify(y >= 0 && y + inteiras[0].y - l.contentY + inteiras[0].height <= w.height + 0.5, "CONTA fora da janela em " + d.z)
    }
    // Na linha do vencimento, a palavra que anuncia um número ou um valor ("vence 10/12/2026", "de R$ 1.250,00") separada
    // dele por um espaço que quebra, sem precisar: os dois, juntos, cabiam numa linha.
    function separouSemPrecisar(x) {
        if (x.wrapMode === Text.NoWrap || x.text.indexOf("vence") < 0)
            return ""
        medida.font = x.font
        medida.elide = Text.ElideNone
        const largura = x.width - (x.leftPadding || 0) - (x.rightPadding || 0), r = /([^ ]+) ((?:\\d|R\\$)[^ ]*)/g
        for (let m = r.exec(x.text); m; m = r.exec(x.text)) {
            medida.text = m[1] + "\\u00a0" + m[2]
            if (medida.advanceWidth <= largura)
                return " SEPAROU " + JSON.stringify(m[0]) + " em " + Math.round(largura)
        }
        return ""
    }
    // A conta sem fornecedor, categoria nem documento, na janela larga, não tem detalhes; na estreita, o vencimento vem para eles.
    // (A bancada reprova se o texto e a largura ficarem um esperando pelo outro.)
    Component { id: contaSozinha; LinhaContaPagar { } }
    function test_conta_sem_detalhes() {
        const de = Tema.largura
        Tema.largura = 1280
        const item = {id: "a", descricao: "Aluguel do galpão dos fundos", fornecedor: "", categoria: "", documento: "", vencimento: "10/12/2026", parcela: "2/3", valor: "1.250,00",
                      saldo: "1.100,00", pago: "0,00", diasAtraso: 13, situacao: "vencida"}
        const linha = createTemporaryObject(contaSozinha, w.contentItem, {width: 1240, item: item})
        const detalhes = () => todos(linha, i => i.pedacos !== undefined && i.visible).map(i => i.text.replace(/\\s+/g, " ")).join()
        wait(50)
        compare(detalhes(), "")
        for (const largura of [400, 1280, 360]) {
            Tema.largura = largura
            linha.width = largura - 40
            wait(50)
            compare(detalhes(), largura < 760 ? "vence 10/12/2026 (13 dias atrasada)" : "")
        }
        Tema.largura = de
    }
    // A linha em pedaços sozinha, em várias larguras: só os espaços mudam (nada some nem muda de lugar), o "R$" nunca se
    // separa do que vem depois (o valor, escondido "R$ •••" ou negativo), a palavra mais larga que a linha solta o que podia
    // soltar, e o que cabia junto continua junto.
    function pedacosConferidos(x, pedacos) {
        const erros = [], largura = x.width - x.leftPadding - x.rightPadding
        if (x.text.replace(/\\u00a0/g, " ") !== pedacos.filter(p => !!p).join("  ·  "))
            erros.push("MUDOU " + JSON.stringify(x.text))
        if (/R\\$[ \\n\\t]/.test(x.text))
            erros.push("R$_SOLTO " + JSON.stringify(x.text))
        medida.font = x.font
        medida.elide = Text.ElideNone
        for (const p of x.text.split(" ")) {
            medida.text = p
            if (medida.advanceWidth > largura + 0.5 && /(^|[^$])\\u00a0(?=\\d|R\\$)/.test(p))
                erros.push("NAO_SOLTOU " + JSON.stringify(p) + " em " + Math.round(largura))
        }
        const r = /([^ ]+) ((?:\\d|R\\$)[^ ]*)/g
        for (let m = r.exec(x.text); m; m = r.exec(x.text)) {
            medida.text = m[1] + "\\u00a0" + m[2]
            if (medida.advanceWidth <= largura)
                erros.push("SEPAROU " + JSON.stringify(m[0]) + " em " + Math.round(largura))
        }
        return erros.join(" | ")
    }
    function test_texto_em_pedacos() {
        const x = Qt.createQmlObject("import QtQuick; import rustinho; TextoEmPedacos { width: 1000; font.pixelSize: 12 }", teste)
        const casos = [["vence 10/12/2026", "pago R$ 150,00 de R$ 1.250,00", "13 dias de atraso"],
                       ["vence 10/12/2026", "pago R$ ••• de R$ •••"],
                       ["≈ R$ -1.128.450,00", "2 parcelas"],
                       ["", "vence 10/12/2026 (1 dia atrasada)"]]
        for (const pedacos of casos)
            for (const largura of [1000, 300, 200, 150, 110, 90, 70, 50]) {
                x.pedacos = pedacos
                x.width = largura
                compare(pedacosConferidos(x, pedacos), "", largura + " " + JSON.stringify(pedacos))
            }
        // A letra que muda de tamanho mede tudo de novo: o que cabia junto e deixa de caber se solta; o que volta a caber
        // volta a ficar junto.
        x.pedacos = ["vence 10/12/2026"]
        medida.font = x.font
        medida.elide = Text.ElideNone
        medida.text = "vence\\u00a010/12/2026"
        x.width = Math.ceil(medida.advanceWidth) + 6
        compare(x.text, "vence\\u00a010/12/2026", "JUNTO com a letra 12")
        x.font.pixelSize = 24
        compare(x.text, "vence 10/12/2026", "LETRA_MAIOR")
        compare(pedacosConferidos(x, x.pedacos), "", "LETRA_MAIOR")
        x.font.pixelSize = 12
        compare(x.text, "vence\\u00a010/12/2026", "LETRA_MENOR")
        x.destroy()
    }
    // A linha que acabou de nascer ainda não tem a largura do layout: a do texto é a dele mesmo. Se a janela muda nesse instante
    // (a lista cheia faz isso), o texto novo muda a própria largura, e é conferido de novo com ela, sem o Qt reclamar.
    function test_texto_em_pedacos_sem_largura() {
        failOnWarning(/Binding loop/)
        const x = Qt.createQmlObject("import QtQuick; import rustinho; TextoEmPedacos { font.pixelSize: 12 }", teste)
        for (const pedacos of [["cód. 0142"], ["há 200 dias", "cód. 0142", "vence 10/12/2026", "pago R$ 150,00 de R$ 1.250,00"], ["vence 10/12/2026"], ["13 dias"], ["pago R$ 1.250,00"]]) {
            x.pedacos = pedacos
            compare(pedacosConferidos(x, pedacos), "", "SEM_LARGURA " + JSON.stringify(pedacos))
            compare(x.lineCount, 1, "SEM_LARGURA " + JSON.stringify(x.text))
        }
        x.destroy()
    }
    // A tela que fecha no instante em que a busca recarrega a lista: a volta do cursor, combinada para o fim da vez, não procura
    // mais nada na tela que já não existe.
    function test_fechar_ao_recarregar_data() { return ["Encomendas", "Vendidos", "Parados", "Comprar"].map(s => ({tag: s})) }
    function test_fechar_ao_recarregar(d) {
        failOnWarning(/TypeError|ReferenceError/)
        cheio = true
        const c = Qt.createComponent("rustinho/Secao" + d.tag + ".qml")
        compare(c.status, Component.Ready, c.errorString())
        for (let i = 0; i < 5; ++i) {
            const s = c.createObject(w.contentItem, {width: 400, height: 800})
            const campo = todos(s, i => i.entrada !== undefined && i.icone === "busca")[0]
            tryVerify(() => { campo.entrada.forceActiveFocus(); return campo.entrada.activeFocus }, 5000, "o cursor não entrou na busca")
            let recarregou = false
            const t = Qt.createQmlObject("import QtQml; Timer { interval: 1; running: true }", teste)
            t.triggered.connect(() => { recarregou = true; s.destroy(); s.carregar() })
            tryVerify(() => recarregou)
            t.destroy()
            wait(20)
        }
    }
    // A conta aberta na janela estreita do celular: a data de vencimento, o que foi pago e o atraso de cada parcela aparecem
    // inteiros, quebrando a linha em vez de cortar (com ou sem venda por trás, vencida ou em aberto, com o olho aberto ou
    // fechado, quando os valores viram "R$ •••").
    function test_parcela_estreita_data() {
        return ["400x800", "380x760", "360x720"].map(z => ({tag: z, z: z})).concat([{tag: "360x720 olho fechado", z: "360x720", oculto: true}])
    }
    function test_parcela_estreita(d) {
        cheio = true
        Tema.oculto = !!d.oculto
        abrir("TelaReceber", {}, d.z)
        t.abrirCliente("c0")
        passar(300)
        quieta(t)
        const linhas = todos(t, i => i.item !== undefined && i.marcar !== undefined && i.estreita !== undefined)
        verify(linhas.length >= 4, "PARCELAS à vista: " + linhas.length)
        const vistos = {}
        for (const l of linhas) {
            vistos[l.item.situacao + (l.item.manual ? " manual" : "")] = true
            for (const x of todos(l, i => i.text !== undefined && i.truncated !== undefined && i.visible))
                compare(dadoCortado(x) + (x.truncated && x.text.indexOf("vence ") >= 0 ? " CORTADO " + JSON.stringify(x.text) : "")
                        // A linha do vencimento, que quebra, não separa o "R$" do valor, nem o número do que ele conta ("13
                        // dias"), nem começa com o ponto; e o "vence" só se separa da data quando, juntos, não cabem na linha.
                        + (x.text.indexOf("vence") >= 0 && x.wrapMode !== Text.NoWrap && /R\\$ \\S| ·|(^|[\\s(])\\d+ \\S/.test(x.text) ? " PARTE " + JSON.stringify(x.text) : "")
                        + separouSemPrecisar(x), "",
                        l.item.parcela + " em " + d.z)
        }
        compare(Object.keys(vistos).sort().join(", "), "aberta, vencida manual", "TIPOS")
    }
    // Parcelas de alturas diferentes: arrastando a barra até o fim (que salta direto para lá), os pagamentos embaixo da
    // lista ficam inteiros ao alcance, sem pedaço que a roda do mouse não alcança.
    function test_pagamentos_ao_alcance_data() {
        return ["760x700", "1000x700", "400x800"].map(z => ({tag: z, z: z}))
    }
    function test_pagamentos_ao_alcance(d) {
        cheio = true
        Tema.oculto = false
        abrir("TelaReceber", {}, d.z)
        t.abrirCliente("c0")
        passar(300)
        quieta(t)
        const link = todos(t, i => i.text === "Ver pagamentos" && i.clicked && aVista(i))[0]
        verify(!!link)
        link.clicked()
        passar(200)
        const l = findChild(t, "listaDePagamentos")
        verify(!!l && !!l.footerItem && l.footerItem.visible, "PAGAMENTOS na vista do cliente")
        const barra = l.children.filter(i => i.position !== undefined && i.size !== undefined && i.orientation === Qt.Vertical)[0]
        verify(!!barra, "BARRA da lista")
        barra.position = 1 - barra.size
        passar(200)
        quieta(t)
        for (let n = 0; n < 6; ++n) {
            mouseWheel(l, l.width / 2, l.height / 2, 0, -240)
            wait(30)
        }
        passar(200)
        quieta(t)
        const fim = l.footerItem.y + l.footerItem.height, alcance = l.originY + l.contentHeight
        verify(fim <= alcance + 1.5, "PAGAMENTOS fora de alcance em " + d.z + ": " + Math.round(fim - alcance) + " px")
        verify(l.contentY + l.height >= fim - 1.5, "NÃO CHEGA ao fim em " + d.z + ": " + Math.round(fim - l.contentY - l.height) + " px")
        // Os pagamentos são as últimas linhas da lista: o último está ali, com o Recibo dele inteiro à vista.
        const ultimo = l.itemAtIndex(l.count - 1), recibo = ultimo ? todos(ultimo, i => i.text === "Recibo" && i.clicked)[0] : null
        verify(!!recibo, "PAGAMENTO: a última linha não é um pagamento em " + d.z)
        const y = recibo.mapToItem(l, 0, 0).y
        verify(y >= -0.5 && y + recibo.height <= l.height + 0.5, "PAGAMENTO escondido em " + d.z + ": o Recibo está em " + Math.round(y) + " de " + l.height)
    }
    // A janela que cresce com a conta aberta: o que cabia continua cabendo.
    function test_receber_ao_crescer() {
        cheio = true
        Tema.oculto = false
        abrir("TelaReceber", {}, "400x800")
        t.abrirCliente("c0")
        passar(200)
        for (const z of ["760x700", "1000x700", "1366x768", "900x700", "400x800", "1280x760"]) {
            const [l, a] = z.split("x").map(Number)
            w.width = l; w.height = a
            passar(300)
            quieta(t)
            compare(defeitos(t).slice(0, 6).join(" | "), "", z)
            // P21: o valor devido começa à esquerda, junto do rótulo.
            const valor = todos(t, i => i.text === "R$ 12.450,00" && aVista(i))[0], devo = valor.parent
            fuzzyCompare(caixa(valor).x, caixa(devo).x, 1.5, "VALOR_DEVIDO longe da borda em " + z)
        }
    }
"""


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(bancada.rodar(raiz, cena(CASOS), api=API, casos=["Cortes024::" + c for c in sys.argv[2:]], escala="1", tempo=900))
