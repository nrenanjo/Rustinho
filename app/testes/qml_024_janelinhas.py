#!/usr/bin/env python3
"""024 T071. As janelinhas de todo dia, uma a uma: a casca, o foco, a altura e a senha do gerente.

- quatro larguras (460 a senha, 590 a de sempre, 720 as listas, 840 a escolha da peça); cantos 28, sombra, sem contorno,
  folga 34, título 34 e seta 40; na janela estreita, cabem com folga dos dois lados;
- a altura vem do Painel (`alturaLivre`): com menos altura que a janela, as cinco e as outras ficam inteiras, só o miolo
  rola e os botões continuam à vista. Nenhuma delas pergunta a altura da janela ao Tema;
- pergunta de perigo: tom suave, e o foco nasce na seta, nunca no botão. "Anotar" nasce com o foco, no canto;
- o Tab não sai da janelinha; ao fechar, o foco, o cursor, a seleção e o que foi digitado voltam ao lugar exato;
- "Qual é a peça?": o nome de cada peça aparece inteiro, com qualquer balão ao lado, e nada fica por cima de nada;
- a nota de outra loja: quem emitiu e o nome de cada item também aparecem inteiros;
- a unidade nova começada volta inteira (sigla, nome e "vende quebrado"); criada, os campos voltam vazios;
- os lançamentos do resultado: poucos, janelinha pequena; muitos, até 640, e a lista rola;
- a senha do gerente: 4 letras bastam, vazia não vai, errada só ela se limpa, e ela some ao fechar;
- nenhum componente tapa, com uma propriedade dele, o nome de algo da tela em volta.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_janelinhas.py [raiz] [caso...]
"""
import re
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402

API = bancada.API.replace("function cancelarAperto(n) {}", """function cancelarAperto(n) {}
    signal conferirConsultas()
    function chamarAperto(quem, cmd, dados, depois) { depois(responder(cmd, dados)) }""")

# As janelinhas numa janela de verdade, cada uma com o que ela mostra de mais comprido. As capturas usam a mesma cena.
PALCO = """
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import rustinho

Item {
width: 100; height: 100
ApplicationWindow {
    id: janela
    width: 1366; height: 768
    visible: true
    color: Tema.fundo
    font.family: Tema.texto
    onWidthChanged: Tema.largura = width
    onHeightChanged: Tema.altura = height
    property var avisos: []
    property var feitos: []
    function avisar(texto, tipo) { avisos.push([texto, tipo]) }
    function chamarGerente(comando, dados, depois, chave) { depois(Api.responder(comando, dados)) }

    readonly property var pecas: Array(30).fill(0).map((x, i) => ({id: "p" + i, codigo: "" + (100 + i), nome: "Amortecedor dianteiro " + i, marca: "Cofap",
        preco: "10,00", precoPadrao: "10,00", estoque: "3", unidade: "UN", ativo: true, aplicacoes: "", local: ""}))
    // Achadas pelo código do fornecedor, o balão é comprido. As duas primeiras só mudam no fim do nome.
    readonly property var pecasCompridas: [
        {nome: "Amortecedor dianteiro esquerdo Gol G5", achou: "Fornecedor", codigoAchado: "RG08", fornecedorNome: "HIDRAFLUX INDUSTRIAL"},
        {nome: "Amortecedor dianteiro direito Gol G5", achou: "Fornecedor", codigoAchado: "RG09", fornecedorNome: "HIDRAFLUX INDUSTRIAL", naoGtin: true},
        {nome: "Pastilha de freio dianteira Gol 1.0 2013", achou: ""},
        {nome: "Pastilha de freio traseira Gol 1.0 2013", achou: "Cód. barras", marca: "", aplicacoes: "", local: "", codigoFornecedor: ""},
        {nome: "Kit de embreagem com platô, disco e rolamento para Gol, Voyage, Parati e Saveiro 1.6 e 1.8 de 1997 a 2008", achou: "Fornecedor",
         codigoAchado: "7891234567890", fornecedorNome: "DISTRIBUIDORA DE AUTOPEÇAS SILVA", naoGtin: true}]
        .map((x, i) => Object.assign({id: "p" + i, codigo: "" + i, marca: "Cofap", preco: "1.310,00", estoque: "3", unidade: "UN", ativo: true,
            aplicacoes: "Gol 2009 a 2013", local: "A-12", codigoFornecedor: "AMD-7891" + i}, x))
    readonly property var nota: ({arquivo: "teste.xml", lojaNome: "Loja", lojaDocumento: "11.111.111/0001-11", destinatarioNome: "Outra loja", destinatarioDocumento: "22.222.222/0001-22",
        emitenteNome: "Distribuidora", emitenteDocumento: "33.333.333/0001-33", numero: "42", emissao: "23/12/2026", total: "10,00",
        itens: Array(12).fill({codigo: "1", descricao: "Peça", quantidade: "1", unidade: "UN", total: "2,00"})})
    readonly property var unidades: ["UN", "PC", "KG"].concat(Array(37).fill(0).map((x, i) => "U" + i))
        .map((s, i) => ({sigla: s, descricao: "Unidade " + s, fracionada: s === "KG", produtos: 0, vendida: 0, linha: i < 5 ? 1 : i < 10 ? 2 : 3}))
    readonly property string longa: "Você contou R$ 150,00 e o esperado na gaveta era R$ 180,00. Faltam R$ 30,00. Confira as notas e as moedas antes de fechar. ".repeat(6)

    Item {
        id: tela
        anchors.fill: parent
        Campo { id: naTela; objectName: "naTela"; x: 40; y: 40; width: 400; rotulo: "Observação" }
        Botao { id: outroNaTela; x: 40; y: 140; text: "Outro" }
    }
    Dialogo { id: pergunta }
    PedirGerente { id: gerente }
    EscolherOpcao { id: opcao; titulo: "Estado" }
    EscolherUnidade { id: unidade; onEscolhida: s => janela.feitos.push("unidade " + s) }
    EscolherPeca { id: peca; onEscolhida: p => janela.feitos.push("peca " + p) }
    JanelinhaDoConteudo {
        id: cnpj
        property alias conferindo: notaDeOutroCnpj.conferindo
        function mostrar(n) { notaDeOutroCnpj.mostrar(n); open() }
        ConflitoCnpj { id: notaDeOutroCnpj; onDescartar: janela.feitos.push("descartar") }
    }
    DetalheDre { id: dre }
    EscolhaDoRascunho { id: rascunho }

    // A mesma linha, na largura que a tela de Peças der.
    property real larguraSolta: 1200
    property var pecasSoltas: pecasCompridas
    Column {
        id: soltas
        visible: false
        spacing: 6
        Repeater {
            model: janela.pecasSoltas
            LinhaPeca {
                required property var modelData
                required property int index
                width: janela.larguraSolta
                item: modelData
                indice: index
                atual: index === 1
            }
        }
    }

    readonly property var todas: ({
        gerente: {j: gerente, largura: 460, abrir: () => gerente.paraChamada("peca_apagar", {id: "p1"},
            "Só o gerente pode: apagar uma peça. Peça para o gerente digitar a senha.", () => janela.feitos.push("liberado"), () => janela.feitos.push("desistiu"))},
        pergunta: {j: pergunta, largura: 590, abrir: () => pergunta.perguntar("Fechar o caixa?", longa, "Fechar e imprimir", () => janela.feitos.push("feito"), "perigo")},
        anotar: {j: pergunta, largura: 590, abrir: () => pergunta.perguntarComAnotar("Descartar alterações?", "O que você mudou na ficha não foi salvo.",
            () => janela.feitos.push("descartou"), () => janela.feitos.push("anotou"))},
        opcao: {j: opcao, largura: 590, abrir: () => opcao.abrir(unidades.map(u => u.sigla), 1)},
        unidade: {j: unidade, largura: 720, abrir: () => unidade.abrirCom("PC")},
        apagar: {j: null, largura: 590, abrir: () => { unidade.abrirCom("PC"); teste.tryVerify(() => unidade.opened, 2000); unidade.pedirApagar("KG") }},
        peca: {j: peca, largura: 840, abrir: () => peca.abrirCom("AMORT DIANT GOL", "")},
        cnpj: {j: cnpj, largura: 720, abrir: () => { cnpj.mostrar(nota); cnpj.conferindo = true }},
        dre: {j: dre, largura: 720, abrir: () => dre.abrir("dre_detalhe", {})},
        rascunho: {j: rascunho, largura: 720, abrir: () => rascunho.mostrar(["Nome", "Preço", "Local"].map((n, i) =>
            ({chave: "c" + i, rotulo: n, agora: "o de agora", anotado: "o anotado"})), e => janela.feitos.push("escolheu"), () => janela.feitos.push("desistiu"))}
    })
    function prepararRespostas() {
        const ok = d => ({ok: true, dados: d})
        Api.respostas = {produtos_buscar: ok({itens: pecas}), unidades_listar: ok(unidades), unidade_uso: ok({pecas: 2}),
            dre_detalhe: ok({nome: "(-) Custo das peças", quantidade: 40, total: "400,00",
                itens: Array(40).fill(0).map((x, i) => ({data: "23/12/2026", descricao: "Venda " + i, detalhe: "", valor: "10,00"}))}),
            gerente_liberar: ok(null)}
    }

    CASO
}
}
"""

CASO = """
    TestCase {
        id: teste
        name: "Janelinhas024"
        when: windowShown
        readonly property var nomes: Object.keys(janela.todas)

        function initTestCase() {
            verify(ServicosDaTela.registrar(janela))
            janela.requestActivate()
            tryVerify(() => janela.active, 3000)
        }
        function cleanupTestCase() { ServicosDaTela.desregistrar(janela) }
        SignalSpy { id: vezes; target: outroNaTela; signalName: "clicked" }
        function init() {
            tamanho(1366, 768)
            janela.prepararRespostas()
            Api.chamados = []
            janela.avisos = []
            janela.feitos = []
            janela.pecasSoltas = janela.pecasCompridas
        }
        function cleanup() {
            for (const n of nomes) {
                const j = janelinha(n)
                if (j.alturaLivre !== undefined)
                    j.alturaLivre = Qt.binding(() => janela.height)
                j.close()
                tryVerify(() => !j.visible, 2000)
            }
            soltas.visible = false
        }
        function tamanho(l, a) {
            janela.width = l
            janela.height = a
            Tema.largura = l
            Tema.altura = a
            tryCompare(janela.contentItem, "width", l)
            tryCompare(janela.contentItem, "height", a)
        }
        function janelinha(nome) {
            return janela.todas[nome].j || findChild(unidade, "apagarUnidade")
        }
        function abrir(nome) {
            janela.todas[nome].abrir()
            const j = janelinha(nome)
            tryVerify(() => j.opened, 2000, "não abriu: " + nome)
            waitForRendering(j.contentItem)
            assentar(janela.contentItem, 60)
            return j
        }
        function filhos(item, achar, lista) {
            lista = lista || []
            if (achar(item)) lista.push(item)
            for (const f of item.children) filhos(f, achar, lista)
            return lista
        }
        function aVista(item) {
            for (let i = item; i; i = i.parent)
                if (!i.visible || i.opacity === 0) return false
            return true
        }
        function botoes(j) { return filhos(j.contentItem, i => i.tipo !== undefined && i.altura !== undefined && i.text !== undefined && aVista(i)) }
        function botao(j, texto) { return botoes(j).find(b => b.text === texto) }
        function seta(j) { return filhos(j.background, i => i.objectName === "setaDeRetorno")[0] }
        function foco() { return janela.activeFocusItem }
        function dentro(item, dono) {
            for (let i = item; i; i = i.parent)
                if (i === dono) return true
            return false
        }
        function campo(j, rotulo) { return filhos(j.contentItem, i => i.rotulo === rotulo && typeof i.focar === "function")[0] }
        function escrever(j, texto) {
            for (const letra of texto)
                keyClick(letra)
        }
        function porNome() { return nomes.map(n => ({tag: n})) }

        function test_casca_data() { return porNome() }
        function test_casca(d) {
            const j = abrir(d.tag), larga = janela.todas[d.tag].largura
            compare(j.width, larga, "LARGURA")
            const f = j.background
            compare(f.radius, 28, "CANTO")
            verify(filhos(f, i => i.jeito !== undefined && i.jeito === Tema.sombraJanelinha).length === 1, "SOMBRA")
            // A lista das opções entra na folga, para a sombra; os cartões dela começam e acabam onde os outros.
            const c = d.tag === "opcao" ? ["opcao_0", "opcao_4"].map(n => findChild(j.contentItem, n)) : []
            const folga = c.length ? [c[0].mapToItem(f, 0, 0).x, f.width - c[1].mapToItem(f, c[1].width, 0).x] : [j.leftPadding, j.rightPadding]
            // À direita, os cinco cartões inteiros podem deixar até 4 a mais.
            verify(Math.round(folga[0]) === 34 && folga[1] >= 34 && folga[1] < (c.length ? 39 : 34.5), "FOLGA: " + folga)
            compare(j.bottomPadding, 34, "FOLGA")
            const s = seta(j)
            verify(aVista(s) && s.width === 40 && s.height === 40, "SETA")
            const t = filhos(f, i => i.text === j.titulo && i.font !== undefined && aVista(i))[0]
            verify(t, "TITULO")
            compare(t.font.pixelSize, 34, "TITULO")
            // O título não cobre o conteúdo nem a seta.
            const o = t.mapToItem(null, 0, 0)
            verify(o.y + t.height <= j.contentItem.mapToItem(null, 0, 0).y + 0.5 && o.x >= s.mapToItem(null, s.width, 0).x, "SOBREPOSTO")
            // Na janela estreita cabe, com folga dos dois lados, e o título não sai dela.
            tamanho(400, 800)
            assentar(janela.contentItem, 60)
            compare(j.width, 376, "LARGURA na estreita")
            compare(j.x, 12)
            verify(t.mapToItem(null, t.width, 0).x <= j.x + j.width + 0.5, "TITULO sai da janelinha estreita")
        }

        // A altura que o Painel tem é a que vale, mesmo menor que a janela (o vão dos avisos aberto).
        function test_altura_livre_data() {
            const l = []
            for (const n of nomes)
                for (const a of [500, 330])
                    l.push({tag: n + " " + a, quem: n, altura: a})
            return l
        }
        function test_altura_livre(d) {
            const j = janelinha(d.quem)
            verify(j.alturaLivre !== undefined, "SEM_ALTURA_LIVRE: o Painel não diz quanta altura há")
            j.alturaLivre = d.altura
            abrir(d.quem)
            compare(Tema.altura, 768, "a janela inteira continua com a altura dela")
            verify(j.height <= d.altura, "PASSOU_DA_ALTURA: " + j.height + " em " + d.altura)
            const c = j.contentItem, topo = j.background.mapToItem(null, 0, 0).y, fim = topo + j.height
            // Os botões de fora do miolo ficam inteiros dentro da janelinha.
            const presos = botoes(j).filter(b => !filhos(c, i => i instanceof Flickable).some(f => dentro(b, f)))
            if (["opcao", "dre"].indexOf(d.quem) < 0)
                verify(presos.length > 0, "sem botões para conferir")
            for (const b of presos) {
                const y = b.mapToItem(null, 0, 0).y
                verify(y >= topo && y + b.height <= fim - j.bottomPadding + 0.5, "BOTAO_FORA: " + b.text)
                verify(b.x >= 0 && b.mapToItem(c, b.width, 0).x <= c.width + 0.5, "BOTAO_FORA de lado: " + b.text)
            }
            const s = seta(j)
            verify(aVista(s) && s.mapToItem(null, 0, 0).y >= topo, "SETA_FORA")
            // O que não coube rola, e o miolo ainda mostra alguma coisa.
            const rolam = filhos(c, i => i instanceof Flickable && aVista(i) && i.contentHeight > i.height + 1)
            verify(d.altura > 400 || d.quem === "gerente" || d.quem === "anotar" || rolam.length > 0, "NADA_ROLA")
            for (const r of rolam)
                verify(r.height >= 28, "MIOLO_SUMIU: " + r.height)
        }
        function miolo(j) { return filhos(j.contentItem, i => i instanceof Flickable && i.faltaAltura !== undefined)[0] }
        function test_do_tamanho_do_conteudo_data() { return porNome().filter(d => !["opcao", "peca", "dre", "unidade"].includes(d.tag)) }
        function test_do_tamanho_do_conteudo(d) {
            // Cabendo tudo, o miolo não rola nem mostra a barra, e a janelinha tem o tamanho do que está nela.
            if (d.tag === "cnpj" || d.tag === "rascunho")
                tamanho(1366, 1500)
            const j = abrir(d.tag), m = miolo(j)
            compare([Math.ceil(m.contentHeight - m.height) <= 0, m.faltaAltura, m.ScrollBar.vertical.visible], [true, false, false],
                    "ROLA_A_TOA: faltam " + (m.contentHeight - m.height))
            verify(Math.abs(j.height - (j.contentItem.implicitHeight + j.topPadding + j.bottomPadding)) < 1, "TAMANHO: " + j.height)
            if (d.tag === "anotar")
                verify(j.height < 250, "GRANDE_DEMAIS: " + j.height)
            // Faltando altura, a barra aparece, fora do conteúdo.
            j.alturaLivre = d.tag === "gerente" || d.tag === "anotar" ? 170 : 330
            assentar(janela.contentItem, 60)
            const b = m.ScrollBar.vertical, c = m.contentItem.children[0]
            verify(m.faltaAltura && b.visible && b.size < 1, "SEM_BARRA")
            verify(b.mapToItem(null, 0, 0).x >= Array.from(m.contentItem.children).filter(i => i.visible && i.width > 100)[0].mapToItem(null, m.width - 2 * m.beirada, 0).x, "BARRA_POR_CIMA")
        }

        // A nota de outra loja: quem emitiu e cada item aparecem inteiros, um sem cobrir o outro.
        function test_nota_de_outra_loja_inteira_data() {
            return [[1280, 760], [1366, 768], [800, 600], [400, 800], [340, 480]].map(t => ({tag: t[0] + "x" + t[1], l: t[0], a: t[1]}))
        }
        function test_nota_de_outra_loja_inteira(d) {
            tamanho(d.l, d.a)
            const peca = "KIT EMBREAGEM COM PLATO DISCO E ROLAMENTO GOL VOYAGE PARATI SAVEIRO 1.6 1.8 1997/2008"
            cnpj.mostrar(Object.assign({}, janela.nota, {arquivo: "35261233333333000133550010000000421000000421-procNFe.xml",
                emitenteNome: "Distribuidora Nacional de Autopeças e Componentes Automotivos S.A.",
                itens: ["1.6", "1.8"].map(m => ({codigo: "7891234567890", descricao: peca + " " + m, quantidade: "1.234,5", unidade: "UN", total: "12310.00"}))}))
            cnpj.conferindo = true
            tryVerify(() => cnpj.opened, 2000)
            assentar(janela.contentItem, 100)
            const textos = filhos(cnpj.contentItem, i => i.paintedWidth !== undefined && i.text !== "" && aVista(i))
            for (const t of textos)
                verify(t.width > 0 && !t.truncated && t.paintedWidth <= t.width + 0.5 && t.paintedHeight <= t.height + 0.5,
                       "CORTADO: " + t.text + ", " + t.width + " de " + t.implicitWidth)
            for (const m of ["1.6", "1.8"]) {
                const nome = textos.filter(t => t.text === peca + " " + m)
                compare(nome.length, 1)
                const vistos = Array.from(nome[0].parent.children).map(i => area(i, nome[0].parent.parent))
                compare(vistos.length, 4)
                compare(textos.filter(t => t.text === "7891234567890").map(t => t.lineCount), [1, 1], "CODIGO_PARTIDO")
                semCobrir(vistos, nome[0].parent.parent)
                if (Tema.estreito)
                    fuzzyCompare(nome[0].width, nome[0].parent.width, 1, "NOME_ESPREMIDO")
            }
        }
        // O código que a pessoa confere com a nota: 13 dígitos numa linha só, mesmo ao lado de uma quantidade comprida; o de
        // fornecedor muito comprido desce para a linha de baixo, dentro da faixa.
        function test_codigo_do_item_inteiro_data() { return test_nota_de_outra_loja_inteira_data() }
        function test_codigo_do_item_inteiro(d) {
            tamanho(d.l, d.a)
            const codigos = ["7891234567890", "AMORTECEDORDIANTEIROESQUERDO0123456789COFAPGB47612", "42"]
            for (const quantidade of ["100,0000", "1.234.567,8900"]) {
                cnpj.mostrar(Object.assign({}, janela.nota, {itens: codigos.map(c => ({codigo: c, descricao: "KIT EMBREAGEM COM PLATO DISCO E ROLAMENTO GOL VOYAGE PARATI SAVEIRO 1.6 1.8 1997/2008 " + c.slice(0, 2),
                    quantidade: quantidade, unidade: "UNID", total: "1234567.89"}))}))
                cnpj.conferindo = true
                tryVerify(() => cnpj.opened, 2000)
                // As linhas da lista nascem aos poucos, um quadro depois da outra.
                wait(100)
                quadros(janela.contentItem, 6)
                assentar(janela.contentItem, 0)
                for (const c of codigos) {
                    const texto = filhos(cnpj.contentItem, i => i.objectName === "codigoDoItemDaNota" && i.text === c)[0]
                    verify(texto, "CODIGO_SUMIU: " + c)
                    verify(!texto.truncated && texto.paintedWidth <= texto.width + 0.5, "CODIGO_CORTADO: " + c + ", " + texto.paintedWidth + " em " + texto.width)
                    if (c.length <= 13)
                        compare(texto.lineCount, 1, "CODIGO_PARTIDO: " + c)
                    const linha = texto.parent.parent
                    // Cabendo ao lado da quantidade e do valor, ele não gasta uma linha a mais.
                    if (Tema.estreito && c === "42" && quantidade === "100,0000")
                        compare(texto.y, texto.parent.children[2].y, "LINHA_A_TOA")
                    semCobrir(Array.from(texto.parent.children).map(i => area(i, linha)), linha)
                }
                cnpj.close()
                tryVerify(() => !cnpj.visible, 2000)
            }
        }
        // O que se vê de um item, em coordenadas da linha: num texto, só o que está escrito.
        function area(i, linha) {
            const escrito = i.paintedWidth !== undefined
            const l = escrito ? i.paintedWidth : i.width, a = escrito ? i.paintedHeight : i.height
            const p = i.mapToItem(linha, escrito && i.horizontalAlignment === Text.AlignRight ? i.width - l : 0, 0)
            return {x: p.x, y: p.y, l: l, a: a, nome: i.text !== undefined ? i.text : i.texto}
        }
        function conferirLinhaDaPeca(linha, peca) {
            const balao = i => i.larguraMaxima !== undefined && i.texto !== undefined
            const textos = filhos(linha, i => i.paintedWidth !== undefined && i.text !== "" && aVista(i))
            const nome = textos.filter(t => t.text === peca.nome)
            compare(nome.length, 1, "NOME_SUMIU: " + peca.nome)
            verify(nome[0].width > 0 && !nome[0].truncated && nome[0].paintedWidth <= nome[0].width + 0.5,
                   "NOME_CORTADO: " + peca.nome + ", " + nome[0].width + " de " + nome[0].implicitWidth)
            // Só acaba em reticências o balão que já tem a largura toda, com o nome de um fornecedor muito comprido.
            const baloes = filhos(linha, i => balao(i) && aVista(i)), toda = Tema.estreito ? linha.width - 28 : nome[0].parent.width
            for (const t of textos.filter(t => t.truncated))
                verify(baloes.some(b => dentro(t, b) && b.width >= toda - 0.5), "CORTADO: " + t.text)
            compare(baloes.length, (peca.achou ? 1 : 0) + (peca.naoGtin ? 1 : 0), "BALAO_SUMIU")
            for (const b of baloes)
                verify(b.x >= 0 && b.x + b.width <= b.parent.width + 0.5, "BALAO_FORA_DA_COLUNA: " + b.texto)
            semCobrir(textos.filter(t => !baloes.some(b => dentro(t, b))).concat(baloes).map(i => area(i, linha)), linha)
        }
        function semCobrir(vistos, linha) {
            for (let i = 0; i < vistos.length; ++i) {
                const a = vistos[i]
                verify(a.x >= 0 && a.y >= 0 && a.x + a.l <= linha.width + 0.5 && a.y + a.a <= linha.height + 0.5, "FORA_DA_LINHA: " + JSON.stringify(a))
                for (const b of vistos.slice(i + 1))
                    verify(a.x + a.l <= b.x + 0.5 || b.x + b.l <= a.x + 0.5 || a.y + a.a <= b.y + 0.5 || b.y + b.a <= a.y + 0.5,
                           "SOBREPOSTO: " + JSON.stringify([a, b]))
            }
        }
        // Escolher a peça errada mexe em estoque e custo: o nome aparece inteiro, com qualquer balão.
        function test_nome_da_peca_inteiro_data() {
            return [[1280, 760], [1366, 768], [1920, 1080], [800, 600], [400, 800]].map(t => ({tag: t[0] + "x" + t[1], l: t[0], a: t[1]}))
        }
        function test_nome_da_peca_inteiro(d) {
            tamanho(d.l, d.a)
            Api.respostas["produtos_buscar"] = {ok: true, dados: {itens: janela.pecasCompridas}}
            // O que veio na nota é com o que a pessoa compara: também inteiro.
            peca.abrirCom("KIT EMBREAGEM COM PLATO DISCO E ROLAMENTO GOL VOYAGE PARATI SAVEIRO 1.6 E 1.8 DE 1997 A 2008 COM ATUADOR HIDRAULICO", "")
            const j = peca, lista = filhos(j.contentItem, i => i instanceof ListView)[0]
            tryVerify(() => j.opened, 2000)
            assentar(janela.contentItem, 60)
            const naNota = filhos(j.contentItem, i => /^Na nota: /.test(i.text) && aVista(i))[0]
            verify(!naNota.truncated && naNota.paintedWidth <= naNota.width + 0.5, "CORTADO: " + naNota.text)
            for (let i = 0; i < janela.pecasCompridas.length; ++i) {
                // Descendo pela seta, como no balcão: a linha escolhida é a que se confere.
                tryCompare(lista, "currentIndex", i)
                assentar(janela.contentItem, 30)
                conferirLinhaDaPeca(lista.currentItem, janela.pecasCompridas[i])
                keyClick(Qt.Key_Down)
            }
        }
        function test_nome_da_peca_em_qualquer_largura_data() {
            return [700, 772, 899, 900, 960, 1100, 1216, 1302, 1856].map(l => ({tag: "" + l, l: l}))
        }
        function test_nome_da_peca_em_qualquer_largura(d) {
            tamanho(1366, 768)
            janela.larguraSolta = d.l
            soltas.visible = true
            assentar(janela.contentItem, 60)
            const linhas = filhos(soltas, i => i.nomeEmCima !== undefined || i.codigoFornecedorExibido !== undefined)
            compare(linhas.length, janela.pecasCompridas.length)
            linhas.forEach((l, i) => conferirLinhaDaPeca(l, janela.pecasCompridas[i]))
            // As colunas ficam no mesmo lugar em todas, também na peça sem marca nem carro.
            for (const t of ["3 UN", "R$ 1.310,00"])
                compare(new Set(linhas.map(l => Math.round(area(filhos(l, i => i.text === t && aVista(i))[0], l).x))).size, 1, "FORA_DA_COLUNA: " + t)
            // Cabendo na mesma linha, o balão continua ao lado do nome, e a linha não cresce à toa.
            if (d.l >= 1302)
                verify(linhas[0].height < 80 && linhas[1].height < 80, "CRESCEU_A_TOA: " + linhas[0].height)
            // Dev4: duas linhas simples cabem na altura de catálogo. Com o nome em cima, cresce só o necessário.
            if (linhas[2].nomeEmCima)
                verify(linhas[2].height >= Tema.medida.linha && linhas[2].height <= Tema.medida.linhaDupla + Tema.e4)
            else
                compare(linhas[2].height, Tema.medida.linha)
        }

        // Cabendo na coluna, o balão mostra o nome do fornecedor até o fim, por mais comprido que seja.
        function test_balao_usa_a_coluna_toda_data() { return [690, 760, 899, 1302].map(l => ({tag: "" + l, l: l})) }
        function test_balao_usa_a_coluna_toda(d) {
            const antes = janela.pecasCompridas
            tamanho(d.l < 760 ? d.l : 1366, 768)
            const comprida = Object.assign({}, antes[4], {fornecedorNome: "COMERCIAL DE AUTOPEÇAS IRMÃOS SILVA E SOUZA LTDA"})
            janela.pecasSoltas = [comprida]
            janela.larguraSolta = d.l
            soltas.visible = true
            assentar(janela.contentItem, 60)
            const l = filhos(soltas, i => i.codigoFornecedorExibido !== undefined)[0]
            const b = filhos(l, i => i.larguraMaxima !== undefined && i.texto.indexOf("Fornecedor · ") === 0 && aVista(i))[0]
            const escrito = filhos(b, i => i.text === b.texto)[0]
            verify(escrito.implicitWidth > 360, "o nome de prova ficou curto: " + escrito.implicitWidth)
            verify(!escrito.truncated && b.width >= escrito.implicitWidth, "BALAO_CORTADO: " + b.width + " para " + escrito.implicitWidth)
            conferirLinhaDaPeca(l, comprida)
        }
        // Com o nome em cima, a coluna da marca e dos carros é estreita: ela usa duas linhas antes de cortar.
        function test_marca_e_carros_em_duas_linhas_data() { return [700, 772, 899].map(l => ({tag: "" + l, l: l})) }
        function test_marca_e_carros_em_duas_linhas(d) {
            const antes = janela.pecasCompridas
            tamanho(1366, 768)
            const carros = "Gol G5 e G6, Saveiro e Parati, Voyage 1.0 e 1.6 2009 a 2016".slice(0, {"700": 24, "772": 39, "899": 60}[d.tag]).trim()
            janela.pecasSoltas = [Object.assign({}, antes[0], {aplicacoes: carros})]
            janela.larguraSolta = d.l
            soltas.visible = true
            assentar(janela.contentItem, 60)
            const l = filhos(soltas, i => i.codigoFornecedorExibido !== undefined)[0]
            const t = filhos(l, i => i.text === "Cofap  ·  " + carros && aVista(i))[0]
            verify(t && !t.truncated && t.paintedWidth <= t.width + 0.5, "CARROS_CORTADOS: " + t.width + " de " + t.implicitWidth)
            compare(t.lineCount, 2)
        }
        // O nome que veio na nota é com o que a pessoa compara: inteiro, também quando a nota o traz sem nenhum espaço.
        function test_nome_na_nota_sem_espacos_data() { return test_nota_de_outra_loja_inteira_data() }
        function test_nome_na_nota_sem_espacos(d) {
            tamanho(d.l, d.a)
            for (const nome of ["AMORT.DIANT.ESQ.GOL.G5.G6.1.0.1.6.8V.2009.2016.COFAP", "AMORTECEDORDIANTEIRO".repeat(6).slice(0, 112)]) {
                peca.abrirCom(nome, "")
                tryVerify(() => peca.opened, 2000)
                assentar(janela.contentItem, 60)
                const t = filhos(peca.contentItem, i => i.objectName === "nomeNaNota")[0]
                verify(!t.truncated && t.paintedWidth <= t.width + 0.5 && t.paintedHeight <= t.height + 0.5,
                       "VAZOU: " + t.paintedWidth + " em " + t.width)
                semCobrir(Array.from(t.parent.children).filter(i => i.visible && i.height > 0).map(i => area(i, t.parent)), t.parent)
                peca.close()
                tryVerify(() => !peca.visible, 2000)
            }
        }

        // Poucos lançamentos, janelinha pequena; muitos, até 640, e a lista rola.
        function test_lancamentos_do_tamanho_deles() {
            const alturas = []
            for (const n of [1, 6, 40]) {
                Api.respostas["dre_detalhe"] = {ok: true, dados: {nome: "Custo das peças", quantidade: n, total: "10,00",
                    itens: Array(n).fill(0).map((x, i) => ({data: "23/12/2026", descricao: "Venda " + i, detalhe: "", valor: "10,00"}))}}
                const j = abrir("dre"), lista = filhos(j.contentItem, i => i instanceof ListView)[0]
                compare(lista.count, n)
                tryVerify(() => (lista.contentHeight > lista.height + 1) === (n === 40), 1000, "ROLA_A_TOA ou CORTA: " + n)
                alturas.push(j.height)
                j.close()
                tryVerify(() => !j.visible, 2000)
            }
            verify(alturas[0] < 260 && alturas[0] < alturas[1] && alturas[1] < Tema.medida.janelinhaLista, "GRANDE_DEMAIS: " + alturas)
            compare(alturas[2], Tema.medida.janelinhaLista)
        }

        // Na janela estreita, a sigla da unidade fica numa linha só.
        function test_sigla_inteira() {
            for (const l of [1366, 400]) {
                tamanho(l, 800)
                const j = abrir("unidade"), siglas = filhos(j.contentItem, i => ["UN", "PC", "U10", "U36"].includes(i.text) && i.lineCount !== undefined)
                compare(siglas.length, 4)
                for (const s of siglas)
                    compare(s.lineCount, 1, "SIGLA_PARTIDA: " + s.text + " em " + l)
                j.close()
                tryVerify(() => !j.visible, 2000)
            }
        }

        // Na janela estreita não sobra buraco no meio das unidades, e nas duas larguras a ordem é a mesma.
        function test_unidades_sem_buraco_data() { return [{tag: "larga", l: 1366, colunas: 5}, {tag: "estreita", l: 400, colunas: 3}] }
        function test_unidades_sem_buraco(d) {
            tamanho(d.l, 800)
            const j = abrir("unidade"), cartoes = filhos(j.contentItem, i => /^unidade_/.test(i.objectName))
            compare(cartoes.map(c => c.objectName.slice(8)).join(" "), janela.unidades.map(u => u.sigla).join(" "))
            const linhas = {}
            for (const c of cartoes) {
                const y = c.mapToItem(j.contentItem, 0, 0).y
                linhas[y] = (linhas[y] || 0) + 1
            }
            const quantas = Object.keys(linhas).map(Number).sort((a, b) => a - b).map(y => linhas[y])
            quantas.pop()
            verify(quantas.length > 5)
            verify(quantas.every(n => n === d.colunas), "BURACO: " + quantas)
            const lista = janela.unidades.slice()
            const descricao = "Unidade fracionada de comprimento"
            lista[lista.length-1] = Object.assign({},lista[lista.length-1],{descricao:descricao,fracionada:true})
            j.lista = lista
            const rolagem = findChild(j.contentItem,"unidadesGrupos")
            wait(100)
            rolagem.contentY = rolagem.contentHeight - rolagem.height
            wait(80)
            const ultimo = findChild(j.contentItem, "unidade_" + lista[lista.length-1].sigla)
            verify(ultimo.height >= ultimo.implicitContentHeight + ultimo.topPadding + ultimo.bottomPadding)
            for (const texto of [descricao,"quebrado"]) {
                const campo = filhos(ultimo, i => i.text === texto)[0]
                const pos = campo.mapToItem(rolagem,0,0)
                verify(campo.visible && !campo.truncated && campo.contentWidth <= campo.width + 1 &&
                       pos.y >= -1 && pos.y + campo.height <= rolagem.height + 1, texto + " " + pos)
            }
        }

        // A sombra dos cartões não acaba num corte: a lista só corta quando rola, e aí a beirada tem folga dos dois lados.
        function test_sombra_inteira_data() {
            const l = []
            for (const quem of ["opcao", "unidade", "apagar"]) for (const a of [760, 420]) for (const w of [1366, 400])
                l.push({tag: quem + " " + w + "x" + a, quem: quem, l: w, a: a})
            return l
        }
        function test_sombra_inteira(d) {
            tamanho(d.l, d.a)
            const j = abrir(d.quem)
            const cartoes = filhos(j.contentItem, i => /^(opcao|unidade|substituta)_/.test(i.objectName) && i.visible)
            verify(cartoes.length > 30)
            const rolagens = new Set()
            for (const c of cartoes)
                for (let p = c.parent; p && p !== j.contentItem.parent; p = p.parent)
                    if (p.clip === true) {
                        verify(p.contentHeight > p.height, "CORTA_A_TOA")
                        const x = c.mapToItem(p, 0, 0).x
                        verify(x >= 12 && x + c.width <= p.width - 12, "SOMBRA_CORTADA: " + x + " a " + (x + c.width) + " em " + p.width)
                        rolagens.add(p)
                    }
            verify(d.a > 500 || rolagens.size > 0, "nada rola")
        }

        // O título fica no mesmo lugar em todas, também nas que entram na folga.
        function test_titulo_no_lugar() {
            for (const l of [1366, 400]) {
                tamanho(l, 800)
                for (const n of nomes) {
                    const j = abrir(n)
                    compare(seta(j).mapToItem(j.background, 0, 0).x, l === 400 ? 8 : 22, "TITULO: " + n)
                    for (const m of nomes) janelinha(m).close()
                    tryVerify(() => nomes.every(m => !janelinha(m).visible), 2000)
                }
            }
        }

        function test_perigo_suave_e_foco() {
            for (const tipo of ["perigo", "perigoSuave"]) {
                // Nem quem pede `enterConfirma` põe o foco no botão de perigo.
                pergunta.perguntar("Apagar a peça?", "Isto não se desfaz.", "Apagar", () => janela.feitos.push("apagou"), tipo, true)
                tryVerify(() => pergunta.opened)
                wait(30) // o foco chega um instante depois na primeira vez que ela abre
                const b = botao(pergunta, "Apagar")
                compare(b.tipo, "perigoSuave", "PERIGO_SUAVE")
                verify(!b.activeFocus, "PERIGO_COM_FOCO")
                compare(foco(), seta(pergunta), "FOCO_NA_SETA")
                keyClick(Qt.Key_Return)
                tryVerify(() => !pergunta.visible, 2000)
                compare(janela.feitos, [], "o Enter logo ao abrir apagou")
            }
            // Pelo Tab, o botão continua ao alcance.
            pergunta.perguntar("Apagar a peça?", "Isto não se desfaz.", "Apagar", () => janela.feitos.push("apagou"), "perigo")
            tryVerify(() => pergunta.opened)
            keyClick(Qt.Key_Tab)
            verify(botao(pergunta, "Apagar").activeFocus, "o Tab não chegou ao botão")
            keyClick(Qt.Key_Return)
            tryVerify(() => !pergunta.visible, 2000)
            compare(janela.feitos, ["apagou"])
        }
        // Uma pergunta de perigo chega com a janelinha já aberta noutra, com o foco no botão de confirmar: ele não fica lá.
        // `anotar` e `manter`: quem chama completa a pergunta depois de prepará-la, como o Main.qml.
        function test_perigo_com_a_janelinha_ja_aberta_data() {
            return [{tag: "perigo"}, {tag: "enter-na-hora", naHora: true}, {tag: "pelo-tab", tab: true}, {tag: "anotar", outro: "Anotar"},
                    {tag: "manter", outro: "Manter"}, {tag: "do-anotar", antes: "anotar"}, {tag: "sem-seta", semSeta: true}]
        }
        function test_perigo_com_a_janelinha_ja_aberta(d) {
            pergunta.comSeta = !d.semSeta
            if (d.antes)
                pergunta.perguntarComAnotar("Descartar alterações?", "", () => janela.feitos.push("antes"), () => janela.feitos.push("antes"))
            else
                pergunta.perguntar("Imprimir de novo?", "", "Imprimir", () => janela.feitos.push("antes"), d.tab ? "perigo" : "principal")
            tryVerify(() => pergunta.opened)
            wait(30)
            if (d.tab)
                keyClick(Qt.Key_Tab)
            compare(foco(), botao(pergunta, d.antes ? "Anotar" : "Imprimir"), "a primeira pergunta está com o foco no botão")
            const apagar = () => janela.feitos.push("apagou")
            if (d.outro === "Anotar") {
                pergunta.perguntarComAnotar("Descartar alterações?", "", apagar, () => janela.feitos.push("anotou"))
            } else if (d.outro) {
                pergunta.prepararPergunta("Desfazer este lote?", "", "Desfazer", apagar, "perigo", false)
                pergunta.textoOutro = d.outro
                pergunta.aoOutro = () => janela.feitos.push("manteve")
                pergunta.open()
            } else {
                pergunta.perguntar("Apagar a peça?", "Isto não se desfaz.", "Apagar", apagar, "perigo")
            }
            if (!d.naHora) {
                wait(30)
                if (!d.semSeta)
                    compare(foco(), d.outro ? botao(pergunta, d.outro) : seta(pergunta), "FOCO_DA_NOVA")
            }
            keyClick(Qt.Key_Return)
            wait(30)
            compare(janela.feitos, !d.outro ? [] : d.outro === "Anotar" ? ["anotou"] : ["manteve"], "o Enter confirmou a pergunta de perigo")
            pergunta.close()
            tryVerify(() => !pergunta.visible, 2000)
            pergunta.comSeta = true
        }
        // E a comum que chega no lugar de uma de perigo confirma com o Enter, como sempre.
        function test_pergunta_comum_com_a_janelinha_ja_aberta() {
            pergunta.perguntar("Apagar a peça?", "", "Apagar", () => janela.feitos.push("apagou"), "perigo")
            tryVerify(() => pergunta.opened)
            wait(30)
            compare(foco(), seta(pergunta))
            pergunta.perguntar("Imprimir de novo?", "", "Imprimir", () => janela.feitos.push("imprimiu"))
            wait(30)
            compare(foco(), botao(pergunta, "Imprimir"))
            keyClick(Qt.Key_Return)
            tryVerify(() => !pergunta.visible, 2000)
            compare(janela.feitos, ["imprimiu"])
        }
        // Com a senha do gerente por cima, a pergunta nova que chega embaixo não toma o foco dela; ao voltar, o Enter não apaga.
        function test_perigo_por_baixo_da_senha() {
            pergunta.perguntar("Imprimir de novo?", "", "Imprimir", () => janela.feitos.push("imprimiu"))
            tryVerify(() => pergunta.opened)
            wait(30)
            compare(foco(), botao(pergunta, "Imprimir"))
            gerente.paraChamada("x", {}, "Só o gerente pode.", null, null)
            tryVerify(() => gerente.opened)
            wait(30)
            pergunta.perguntar("Apagar a peça?", "", "Apagar", () => janela.feitos.push("apagou"), "perigo")
            wait(30)
            verify(dentro(foco(), gerente.contentItem), "a pergunta de baixo tomou o foco da senha")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !gerente.visible, 2000)
            verify(pergunta.opened)
            keyClick(Qt.Key_Return)
            compare(janela.feitos, [], "o Enter logo ao voltar apagou")
            if (pergunta.visible) {
                wait(30)
                compare(foco(), seta(pergunta))
                pergunta.close()
            }
            tryVerify(() => !pergunta.visible, 2000)
        }
        function test_foco_das_outras_perguntas() {
            const j = abrir("anotar")
            const a = botao(j, "Anotar"), d = botao(j, "Descartar")
            compare(foco(), a, "o Anotar nasce com o foco")
            compare(d.tipo, "perigoSuave")
            // O principal fica no canto, à direita do outro.
            verify(a.mapToItem(null, 0, 0).x > d.mapToItem(null, 0, 0).x, "CANTO")
            j.close()
            tryVerify(() => !j.visible, 2000)
            pergunta.perguntar("Salvar como orçamento?", "", "Salvar", null)
            tryVerify(() => pergunta.opened)
            compare(foco(), botao(pergunta, "Salvar"))
            pergunta.close()
            tryVerify(() => !pergunta.visible, 2000)
            pergunta.perguntar("Imprimir de novo?", "", "Imprimir", null, "principal", false)
            tryVerify(() => pergunta.opened)
            compare(foco(), seta(pergunta), "quem pede enterConfirma: false nasce na seta")
        }
        function test_no_celular_nao_ha_seta() {
            const j = janelinha("pergunta")
            j.comSeta = false
            pergunta.perguntar("Apagar a peça?", "", "Apagar", () => janela.feitos.push("apagou"), "perigo")
            tryVerify(() => j.opened)
            verify(!botao(j, "Apagar").activeFocus, "PERIGO_COM_FOCO sem seta")
            verify(dentro(foco(), j.contentItem), "o foco ficou fora da janelinha")
            keyClick(Qt.Key_Return)
            compare(janela.feitos, [])
            verify(j.opened)
            j.comSeta = true
        }
        function test_setas_rolam_a_pergunta() {
            pergunta.alturaLivre = 330
            const j = abrir("pergunta")
            const m = filhos(j.contentItem, i => i instanceof Flickable)[0]
            verify(m.contentHeight > m.height + 20)
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Down)
            verify(m.contentY > 0, "a seta para baixo não rolou")
            for (let i = 0; i < 40; ++i) keyClick(Qt.Key_Down)
            fuzzyCompare(m.contentY, m.contentHeight - m.height, 0.5, "passou do fim")
            for (let i = 0; i < 40; ++i) keyClick(Qt.Key_Up)
            compare(m.contentY, 0)
        }

        // Nem o Tab nem o Shift+Tab saem da janelinha.
        function test_tab_preso_data() { return porNome() }
        function test_tab_preso(d) {
            naTela.focar()
            const j = abrir(d.tag)
            const vistos = new Set()
            for (const tecla of [Qt.Key_Tab, Qt.Key_Backtab])
                for (let i = 0; i < 12; ++i) {
                    keyClick(tecla)
                    const f = foco()
                    verify(f && (dentro(f, j.contentItem) || dentro(f, j.background)), "ESCAPOU pelo Tab: " + f)
                    vistos.add(f)
                }
            verify(vistos.size >= (d.tag === "dre" ? 1 : 2), "o Tab não anda")
        }

        // O clique fora dela não chega à tela de trás: nada se aperta sem querer.
        function test_fora_nao_passa_data() { return porNome() }
        function test_fora_nao_passa(d) {
            const j = abrir(d.tag)
            vezes.clear()
            mouseClick(outroNaTela)
            compare(vezes.count, 0, "PASSOU para a tela de trás")
            verify(j.opened, "fechou sozinha")
            j.close()
            tryVerify(() => !j.visible, 2000)
            for (const n of nomes) janelinha(n).close()
            tryVerify(() => nomes.every(n => !janelinha(n).visible), 2000)
            mouseClick(outroNaTela)
            compare(vezes.count, 1)
        }
        // Ao fechar, tudo volta ao lugar: o foco, o cursor, a seleção e o que estava digitado.
        function test_volta_ao_lugar_data() {
            const l = []
            for (const n of nomes)
                for (const jeito of ["seta", "Esc"])
                    l.push({tag: n + " pela " + jeito, quem: n, jeito: jeito})
            return l
        }
        function test_volta_ao_lugar(d) {
            naTela.texto = "trocar o amortecedor"
            naTela.focar()
            const f = foco()
            f.select(3, 9)
            const j = abrir(d.quem)
            verify(foco() !== f, "a janelinha não tomou o foco")
            const fechar = q => { if (d.jeito === "Esc") keyClick(Qt.Key_Escape); else mouseClick(seta(q)); tryVerify(() => !q.visible, 2000) }
            fechar(j)
            // A confirmação de apagar abre por cima da lista de unidades: fecha uma, depois a outra.
            if (d.quem === "apagar") {
                verify(unidade.opened, "fechou as duas de uma vez")
                verify(dentro(foco(), unidade.contentItem) || dentro(foco(), unidade.background), "o foco não voltou à de baixo")
                fechar(unidade)
            }
            tryCompare(janela, "activeFocusItem", f, 1000, "FOCO_PERDIDO")
            compare([f.selectionStart, f.selectionEnd, naTela.texto], [3, 9, "trocar o amortecedor"])
            compare(janela.feitos.filter(x => x !== "desistiu"), [])
        }
        // Numa por cima da outra, o foco volta ao campo da de baixo, com o digitado dela.
        function test_uma_por_cima_da_outra() {
            const j = abrir("unidade")
            const nome = campo(j, "Nome da unidade nova")
            nome.focar()
            escrever(j, "quadrado")
            const f = foco()
            gerente.paraChamada("x", {}, "Só o gerente pode.", null, null)
            tryVerify(() => gerente.opened)
            escrever(gerente, "ab")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !gerente.visible, 2000)
            verify(j.opened, "o Esc fechou as duas")
            compare(foco(), f, "FOCO_PERDIDO")
            compare([nome.texto, f.cursorPosition], ["quadrado", 8])
            // Fechar a de baixo não joga fora a unidade nova começada.
            j.close()
            tryVerify(() => !j.visible, 2000)
            abrir("unidade")
            compare(campo(j, "Nome da unidade nova").texto, "quadrado", "PERDEU a unidade nova")
            campo(j, "Nome da unidade nova").texto = ""
        }

        // A unidade nova: fechar sem criar guarda os três campos; o núcleo recusar, também; criar limpa os três.
        function test_unidade_nova_nao_se_perde() {
            const quebrado = () => filhos(unidade.contentItem, i => i.text === "Vende quebrado" && i.checked !== undefined)[0]
            const campos = () => [campo(unidade, "Sigla").texto, campo(unidade, "Nome da unidade nova").texto, quebrado().checked]
            const fechar = jeito => {
                if (jeito === "Esc") keyClick(Qt.Key_Escape); else mouseClick(seta(unidade))
                tryVerify(() => !unidade.visible, 2000)
            }
            const j = abrir("unidade")
            campo(j, "Sigla").focar()
            escrever(j, "QD")
            campo(j, "Nome da unidade nova").focar()
            escrever(j, "quadrado")
            quebrado().toggle()
            for (const jeito of ["seta", "Esc"]) {
                fechar(jeito)
                abrir("unidade")
                compare(campos(), ["QD", "quadrado", true], "PERDEU a unidade nova pela " + jeito)
            }
            Api.respostas["unidade_salvar"] = {ok: false, campo: "sigla", erro: "Já existe."}
            unidade.criar()
            verify(j.opened)
            compare([campos(), campo(j, "Sigla").erro], [["QD", "quadrado", true], "Já existe."], "PERDEU a unidade recusada")
            Api.respostas["unidade_salvar"] = {ok: true, dados: {sigla: "QD", lista: janela.unidades}}
            unidade.criar()
            tryVerify(() => !j.visible, 2000)
            compare(janela.feitos, ["unidade QD"])
            compare(Api.chamados.filter(c => c.cmd === "unidade_salvar").map(c => c.dados), Array(2).fill({sigla: "QD", descricao: "quadrado", fracionada: true}))
            abrir("unidade")
            compare(campos(), ["", "", false], "SOBROU a unidade já criada")
        }

        // ---- A senha do gerente ----
        function campoDaSenha() { return campo(gerente, "Senha do gerente") }
        function liberacoes() { return Api.chamados.filter(c => c.cmd === "gerente_liberar") }
        function test_senha_de_quatro() {
            const j = abrir("gerente")
            verify(dentro(foco(), campoDaSenha()), "a senha nasce com o foco")
            compare(foco().echoMode, TextInput.Password, "SENHA_A_VISTA")
            // Vazia, não vai.
            mouseClick(botao(j, "Liberar"))
            compare(liberacoes().length, 0, "VAZIA")
            compare(campoDaSenha().erro, "Digite a senha do gerente.")
            verify(dentro(foco(), campoDaSenha()))
            escrever(j, "1234")
            keyClick(Qt.Key_Return)
            compare(liberacoes().map(c => c.dados), [{comando: "peca_apagar", dados: {id: "p1"}, senha: "1234"}])
            compare(janela.feitos, ["liberado"])
            tryVerify(() => !j.visible, 2000)
            compare(campoDaSenha().texto, "", "a senha ficou no campo")
        }
        function test_senha_some_ao_fechar_data() { return [{tag: "Esc"}, {tag: "seta"}, {tag: "close"}] }
        function test_senha_some_ao_fechar(d) {
            const j = abrir("gerente")
            escrever(j, "segredo9")
            compare(campoDaSenha().texto, "segredo9")
            if (d.tag === "Esc") keyClick(Qt.Key_Escape)
            else if (d.tag === "seta") mouseClick(seta(j))
            else j.close()
            tryVerify(() => !j.visible, 2000)
            compare(campoDaSenha().texto, "", "SENHA_GUARDADA")
            compare(janela.feitos, ["desistiu"])
            // Em nenhum pedido, aviso ou texto da tela.
            verify(JSON.stringify([Api.chamados, janela.avisos]).indexOf("segredo9") < 0, "SENHA_VAZOU")
            verify(filhos(janela.contentItem, i => typeof i.text === "string" && i.text.indexOf("segredo9") >= 0).length === 0)
        }
        function test_senha_errada_so_ela_se_limpa() {
            const j = abrir("gerente")
            Api.respostas["gerente_liberar"] = {ok: false, campo: "gerente", erro: "Escolha o seu nome."}
            Api.respostas["gerentes_para_escolher"] = {ok: true, dados: [{id: "g1", nome: "Ana"}, {id: "g2", nome: "Bia"}]}
            const nome = () => filhos(j.contentItem, i => i.objectName === "gerenteEscolhido")[0]
            verify(!aVista(nome()), "o nome só aparece quando o núcleo pede")
            escrever(j, "1234")
            keyClick(Qt.Key_Return)
            verify(j.opened)
            compare([campoDaSenha().texto, campoDaSenha().erro], ["", "Escolha o seu nome."])
            verify(dentro(foco(), campoDaSenha()))
            verify(aVista(nome()), "o nome não apareceu")
            compare(nome().rotulo, "Seu nome")
            tryVerify(() => nome().mapToItem(null, 0, 0).y < campoDaSenha().mapToItem(null, 0, 0).y, 1000, "o nome fica em cima da senha")
            nome().indice = 1
            // Senha errada: o nome escolhido fica, e o pedido é o mesmo.
            Api.respostas["gerente_liberar"] = {ok: false, campo: "senha", erro: "Senha incorreta."}
            escrever(j, "9999")
            keyClick(Qt.Key_Return)
            compare([nome().indice, campoDaSenha().texto, campoDaSenha().erro], [1, "", "Senha incorreta."])
            Api.respostas["gerente_liberar"] = {ok: true, dados: null}
            escrever(j, "4321")
            mouseClick(botao(j, "Liberar"))
            tryVerify(() => !j.visible, 2000)
            const l = liberacoes().map(c => c.dados)
            compare(l[2], {comando: "peca_apagar", dados: {id: "p1"}, senha: "4321", gerente: "g2"})
            compare(l.map(x => x.dados), [l[0].dados, l[0].dados, l[0].dados])
            // Outro pedido começa sem o nome nem o erro do anterior.
            abrir("gerente")
            compare([campoDaSenha().texto, campoDaSenha().erro, nome().indice], ["", "", -1])
            verify(!aVista(nome()))
        }
        // O que a senha abre, e até quando.
        function test_o_que_a_senha_abre() {
            const frase = () => filhos(gerente.contentItem, i => typeof i.text === "string" && i.text.length > 20 && aVista(i))[0].text
            abrir("gerente")
            compare(frase(), "Autorize: apagar uma peça. Vale só para isto, uma vez.")
            gerente.paraTela("cadastros", "k", "Trazer cadastros", null, null)
            compare(frase(), "Trazer cadastros: autorize o acesso. Vale até sair desta tela.")
            gerente.consultar("caixa_ver", "Caixa da loja toda", null)
            compare(frase(), "Caixa da loja toda: autorize a consulta. Para gravar, a senha é pedida de novo.")
            // Outra frase do núcleo aparece inteira, com o prazo.
            gerente.paraChamada("x", {}, "O desconto passou do limite.", null, null)
            compare(frase(), "O desconto passou do limite. A senha vale só para isto, uma vez.")
        }
    }
"""

CENA = PALCO.replace("    CASO\n", CASO)


def limpar(texto):
    """O QML sem comentários nem textos entre aspas, com as mesmas linhas."""
    return re.sub(r'"(?:[^"\\\n]|\\.)*"|\'(?:[^\'\\\n]|\\.)*\'|//[^\n]*', lambda m: "" if m[0][0] == "/" else '""', texto)


# As dez da T071 e as três peças delas.
DA_TAREFA = ["Painel", "Dialogo", "PedirGerente", "BlocoDaSenha", "MioloDaJanelinha", "EscolherOpcao", "EscolherUnidade", "EscolherPeca",
             "ConflitoCnpj", "JanelinhaDoConteudo", "DetalheDre", "EscolhaDoRascunho", "LinhaPeca"]


def altura_da_janela(raiz):
    """Quem se mede pela janela inteira em vez de perguntar ao Painel. Nele, só o padrão, de quando ainda não há janela."""
    achados = []
    for nome in DA_TAREFA:
        p = raiz / "app/qml" / (nome + ".qml")
        if not p.exists():
            achados.append(nome + ": não existe")
            continue
        for n, linha in enumerate(limpar(p.read_text(encoding="utf-8")).splitlines(), 1):
            if re.search(r"Tema\.altura\b|[Oo]verlay\.height\b", linha) and not (nome == "Painel" and "property real alturaLivre" in linha):
                achados.append(f"{nome}.qml:{n}")
    return achados


def nomes_da_tela_tapados(raiz):
    """Nome de propriedade, função ou sinal de um componente nosso que tapa o de mesmo nome da tela, numa ligação dele.

    Numa ligação escrita dentro do componente, o QML procura o nome nos `id`, depois no próprio componente, e só então na
    raiz da tela. Se os dois têm o nome, vale o do componente, calado. Usa a mesma leitura do qml_024_botoes_telas, que
    olha os `id` dentro das listas; aqui, a raiz da tela. Usar o do componente de propósito é escrever `nome` na raiz dele."""
    arquivos = {p.stem: limpar(p.read_text(encoding="utf-8")) for d in ("app/qml", "app/base") for p in sorted((raiz / d).glob("*.qml"))}
    declara = re.compile(r"\s*(?:(?:default|required|readonly)\s+)*(?:property\s+[\w<>.]+|signal|function)\s+(\w+)")

    def proprias(nome):
        texto, achadas, fundo = arquivos[nome], set(), 0
        for linha in texto[re.search(r"^[A-Z]\w*\s*\{", texto, re.M).start():].splitlines():
            m = declara.match(linha)
            if m and fundo == 1:
                achadas.add(m[1])
            fundo += linha.count("{") - linha.count("}")
        return achadas

    def base(nome):
        return re.search(r"^([A-Z]\w*)\s*\{", arquivos[nome], re.M)[1]

    def todas(nome):
        return proprias(nome) | (todas(base(nome)) if base(nome) in arquivos and base(nome) != nome else set()) if nome in arquivos else set()

    novos = {n: todas(n) for n in DA_TAREFA if n in arquivos}
    peca = re.compile(r"(?<![\w.])([A-Z]\w*)\s*\{|\{|\}|(?<![\w.])([a-z_]\w*)\b(?!\s*:(?!:))")
    achados = []
    for nome, texto in arquivos.items():
        raiz_da_tela = proprias(nome)
        ids = set(re.findall(r"(?<![\w.])id\s*:\s*(\w+)", texto))
        pilha = []
        for m in peca.finditer(texto):
            if m[0] == "}":
                pilha = pilha[:-1]
            elif m[0].endswith("{"):
                pilha.append(m[1] or (pilha[-1] if pilha else ""))
            elif len(pilha) > 1 and m[2] in raiz_da_tela - ids and m[2] in novos.get(pilha[-1], ()):
                linha = texto.count("\n", 0, m.start())
                # Declarar ou atribuir a do próprio componente (`titulo: titulo`) não é uso da tela.
                if not declara.match(texto.splitlines()[linha]):
                    achados.append(f"{nome}.qml:{linha + 1} ({pilha[-1]}.{m[2]})")
    return sorted(set(achados))


if __name__ == "__main__":
    raiz = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else AQUI.parents[1]
    # Nas que se perguntam se estão na de cima, o Esc de prova é o do teclado: nada de avisos do Main aqui.
    codigo = bancada.rodar(raiz, CENA, api=API, casos=["Janelinhas024::" + c for c in sys.argv[2:]])
    pela_janela, tapados = altura_da_janela(raiz), nomes_da_tela_tapados(raiz)
    contorno = [f"Painel.qml:{n}" for n, l in enumerate(limpar((raiz / "app/qml/Painel.qml").read_text(encoding="utf-8")).splitlines(), 1) if "border" in l]
    if contorno:
        print("REPROVADO: CONTORNO na janelinha: " + ", ".join(contorno))
    if pela_janela:
        print("REPROVADO: ALTURA_DA_JANELA (pergunte a `alturaMaxima`, do Painel): " + ", ".join(pela_janela))
    if tapados:
        print("REPROVADO: NOME_TAPADO (vale o do componente, e não o da tela): " + ", ".join(tapados))
    raise SystemExit(codigo or bool(contorno or pela_janela or tapados))
