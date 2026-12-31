#!/usr/bin/env python3
"""023 (dono, 30/12/2026). As janelinhas abrem dentro do vão que parte a tela, medidas na imagem da janela, com o Main de verdade.

- o vão se abre logo abaixo do que a pessoa tocou, que continua à vista em cima; um botão do alto o abre embaixo do cabeçalho;
- a de dentro de outra toma o lugar dela no mesmo vão, e a de antes volta com o que foi digitado;
- as janelinhas ficam direto no preto, com as cores do tema nos campos, nas opções e nos botões;
- com conteúdo alto, em cima ficam o título da tela e a linha tocada; o que não couber rola por dentro;
- o aviso vai embaixo da janelinha, no mesmo vão; o do modo seguro, sozinho, fica encostado no pé da janela;
- a tela em volta continua clara, não responde, e no fim está como estava, com a mesma rolagem;
- a seta da janelinha fica no canto de cima do vão, à esquerda; o Esc faz o mesmo;
- a escrita como uma coluna simples ganha o miolo que rola, na ordem em que foi escrita; a roda do mouse e o Tab ficam nela;
- o que se abre de dentro dela (sugestões, corretor, menu da linha) cabe no lugar dela, por cima do cartão e das pílulas;
- ao dar lugar a outra e voltar, ela continua com o que foi digitado, e a espera do computador a esconde só enquanto dura.

Com RUSTINHO_FOTOS=<pasta>, grava cada caso.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_janelinha_no_vao.py [raiz] [caso...]
"""
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402
import partida_real  # noqa: E402
import qml_023_abismo as abismo  # noqa: E402

# O que as telas daqui perguntam a mais ao núcleo e ao programa.
API = abismo.laya.API.replace("    function gravar(cmd, dados)", """    function comandoAtivo(cmd) { return false }
    function semChave(objeto, chave) { const novo = Object.assign({}, objeto); delete novo[chave]; return novo }
    function comGerenteEscolhido(dados, gerentes, i) { return dados }
    function lembrarResumo(r) {}
    property var _fontes: ({})
    property var confirmados: ({})
    signal conferirConsultas()
    function gravar(cmd, dados)""", 1)
assert "function comandoAtivo" in API
SISTEMA = bancada.SISTEMA.replace("function abrir_em_segundo_plano() {}", """function abrir_em_segundo_plano() {}
    signal salvou(int pedido, string resposta)
    function excluir_da_captura(sim) { return true }
    function ocupado() { return false }""")

CENA = (abismo.CENA[:abismo.CENA.index("    // ================================================================== Tempo")]
        .replace('name: "Abismo023"', 'name: "JanelinhaNoVao"').replace("import QtQuick\n", "import QtQuick\nimport QtQuick.Layouts\n", 1)) + r"""
    // ================================================================== A loja inventada
    readonly property var pecas: [["6625", "Cubo de roda dianteiro Scania 124 e R440", "Maxion", "1.480,00", "2"], ["7712", "Lona de freio traseira MB 1620 e 1318", "Fras-le", "186,00", "24"],
                                  ["8090", "Válvula pedal do freio Volvo FH 540", "Wabco", "912,50", "3"], ["9314", "Filtro separador de água MB Axor", "Tecfil", "74,90", "18"]]
    readonly property var unidades: [["UN", "Unidade"], ["PC", "Peça"], ["PAR", "Par"], ["JG", "Jogo"], ["KIT", "Kit"], ["CX", "Caixa"], ["CJ", "Conjunto"], ["RL", "Rolo"], ["MT", "Metro"], ["CM", "Centímetro"],
                                     ["KG", "Quilo"], ["GR", "Grama"], ["LT", "Litro"], ["ML", "Mililitro"], ["GL", "Galão"], ["BD", "Balde"], ["TB", "Tubo"], ["FR", "Frasco"], ["SC", "Saco"], ["PT", "Pacote"]]
    readonly property var fichaDaPeca: ({id: "p1", tipo: "peca", nome: "Cubo de roda dianteiro Scania 124 e R440", codigo: "6625", codigoAviso: "", marca: "Maxion", unidade: "PC", codigoBarras: "7890001112223", codigoOriginal: "1392157",
        categoria: "Rodas e cubos", ativo: true, verCustos: true, custo: "740,00", precos: [{tabela: 1, nome: "Balcão", preco: "1.480,00", lucro: "100"}], acompanha: true, estoque: "2", estoqueValor: 2, estoqueInicial: "", estoqueMinimo: "1",
        local: "Prateleira A-3", ncm: "87087090", cest: "", origem: 0, csosn: "102", monofasico: false, anpCodigo: "", anpDescricao: "", variacao: "", variacoes: [], precoAberto: false, ofertaPreco: "", ofertaAte: "",
        fiscal: {issAliquota: ""}, peso: "", descontoMaximo: "", comissao: "", observacoes: "", aplicacoes: [], equivalentes: [], fornecedores: []})
    function naLoja() {
        limpo()
        const daVenda = pecas.map((p, i) => ({produtoId: "p" + i, quantidade: i === 1 ? "4" : "1", preco: "", desconto: ""}))
        n.config = Object.assign(n.config, {uf: "SP", ufs: ["AC", "AL", "AM", "AP", "BA", "CE", "DF", "ES", "GO", "MA", "MG", "MS", "MT", "PA", "PB", "PE", "PI", "PR", "RJ", "RN", "RO", "RR", "RS", "SC", "SE", "SP", "TO"],
                                          loja: "Autopeças Serra Azul", endereco: "Rua das Oficinas, 120"})
        Api.respostas = Object.assign({}, Api.respostas, {
            categorias: ok([{id: "k1", nome: "Aluguel", tipo: "despesa", ativo: true}]),
            pagar_formas: ok({formas: [["dinheiro", "Dinheiro"], ["pix", "Pix"], ["boleto", "Boleto"], ["cheque", "Cheque"]].map(f => ({forma: f[0], nome: f[1], disponivel: true})),
                contas: [{id: "caixa-geral", nome: "Caixa geral", saldo: "500,00", tipo: "caixa"}, {id: "b1", nome: "Banco", saldo: "9.000,00", tipo: "banco"}], gaveta: null,
                categorias: ["Água", "Aluguel", "Comissões", "Contador", "Energia", "Fornecedores", "Frete", "Impostos", "Internet", "Salários"].map((c, i) => ({id: "k" + i, nome: c, tipo: "despesa", ativo: true}))}),
            pagar_painel: ok({total: "18.450,00", vencido: "1.200,00", venceHoje: "0,00", vence7Dias: "3.450,00", parcelas: ["Aluguel do galpão", "Energia", "Distribuidora Rota Sul", "Frete da semana"].map((d, i) => ({
                id: "g" + i, descricao: d, fornecedor: "", fornecedorId: "", categoria: "Aluguel", categoriaId: "k1", documento: "", compraId: "", parcela: "1/1", vencimento: "0" + (i + 5) + "/01/2027", valor: "1.200,00", pago: "0,00",
                saldo: "1.200,00", diasAtraso: 0, situacao: "aberta", observacoes: "", competencia: "01/2027"}))}),
            pagar_previa: ok([{parcela: "1/1", vencimento: "10/01/2027", valor: "1.200,00"}]),
            numero_somar: ok({texto: "1.200,00"}), numero_formatar: d => ok({texto: d.texto || ""}),
            unidades_listar: ok(unidades.map(u => ({sigla: u[0], descricao: u[1], fracionada: false, produtos: 0, vendida: 0, linha: 1}))), unidade_uso: ok({pecas: 0}),
            produto_abrir: ok(fichaDaPeca),
            produto_sugestoes: ok({marcas: [], categorias: [], montadoras: [], modelos: [], locais: [], unidades: [], origens: [], csosns: [{texto: "Automático", valor: ""}]}),
            formas_pagamento: ok([["dinheiro", "Dinheiro"], ["pix", "Pix"], ["debito", "Cartão de débito"], ["credito", "Cartão de crédito"], ["crediario", "Crediário"], ["cheque", "Cheque"]].map(f => ({id: f[0], forma: f[0], nome: f[1], disponivel: true}))),
            vales_abertos: ok([]),
            orcamento_carregar: ok({orcamentoId: "o1", numero: 31, clienteId: "", clienteNome: "", desconto: "", itens: daVenda}),
            venda_calcular: d => ok({itens: d.itens.map((x, i) => Object.assign({}, x, {codigo: pecas[i % 4][0], descricao: pecas[i % 4][1], marca: pecas[i % 4][2], unidade: "UN", preco: pecas[i % 4][3], precoTabela: pecas[i % 4][3], desconto: "",
                    total: i === 1 ? "744,00" : pecas[i % 4][3], estoque: pecas[i % 4][4], faltaEstoque: false, falta: "0", encomendar: false, local: "A-3", servico: false, fracionada: false, erro: "", avisoEstoque: ""})),
                quantidadeItens: "7", subtotal: "3.211,40", descontoItens: "0,00", desconto: "0,00", total: "3.211,40", pago: "3.211,40", falta: "0,00", troco: "0,00", erroDesconto: "", erroEncomenda: "", encomendas: 0,
                crediario: {valor: "0,00", parcelas: [], avisos: [], erro: "", campo: ""}, cheques: {valor: "0,00", erro: "", campo: "", cheques: []}}),
            caixa_estado: ok({caixa: "Caixa 1", aberto: true, souGaveta: true, gaveta: {nome: "Caixa 1", dispositivo: "x"}, computadores: [], lojaToda: null, historico: [], caixaDaLoja: null, resumo: {sessao: {abertoPor: "Ana", abertoEm: "2026-12-30T08:00:00"}}}),
            trabalho_guardar: ok({id: "t1", guardadoHora: "14:32", resumoSha256: "h1", resumo: {id: "t1"}}), trabalho_concluir: ok({}), trabalho_descartar: ok({}),
            trabalho_listar: ok({meus: [], deOutroCaixa: [], deUsuariosDesativados: [], deixadosNaQueda: [], outrosAtivos: {usuariosComTrabalho: 0, totalTrabalhos: 0}})
        })
    }
    // ================================================================== O que a pessoa vê
    function campoCom(rotulo) { return todos(tela, i => i.rotulo === rotulo && aVista(i))[0] }
    function botaoCom(onde, texto) { return todos(onde, i => i.text === texto && i.clicked !== undefined && i.down !== undefined && aVista(i))[0] }
    function abertas() { return ServicosDaTela.janelinhasAbertas }
    function deCima() { return abertas()[abertas().length - 1] }
    function quieta() {
        wait(30)
        tryVerify(() => w.janelinhasFechando.length === 0, 4000, "a janelinha não acabou de fechar")
        parado()
        // A pílula que chega ainda sobe até o lugar dela.
        tryVerify(() => pilulas().every(p => p.opacity === 1) && !partida.movendo, 3000, "a pílula não parou")
        wait(100)
    }
    function abriuNoVao(quantas) {
        tryVerify(() => abertas().length === (quantas || 1) && deCima().opened, 3000, "a janelinha não abriu")
        quieta()
        return deCima()
    }
    function fecharam() {
        tryVerify(() => abertas().length === 0, 3000, "a janelinha não fechou")
        quieta()
        camadaInteira()
    }
    // A camada das janelinhas, dos menus e das dicas volta a ter a altura da tela.
    function camadaInteira() {
        const c = partida.camada
        compare([c.height, c.clip, c.opacity], [w.height - partida.vao, false, 1], "a camada não voltou")
    }
    function imagem() { return grabImage(raizDaJanela()) }
    function guardar(img, nome) { if (fotos !== "") img.save(fotos + "/" + nome + ".png") }
    function preto(img, x, y) { return img.red(x, y) < 3 && img.green(x, y) < 3 && img.blue(x, y) < 3 }
    // Onde o vão começa e acaba, conferido na imagem: a maior faixa preta encostada no lado direito da janela, onde não há
    // seta nem conteúdo. A luz das bordas toma até 20 pontos de cada lado dela.
    function faixaPreta(img) {
        let maior = [0, 0], de = -1
        for (let y = 0; y <= img.height; ++y) {
            const p = y < img.height && preto(img, img.width - 3, y)
            if (p && de < 0) de = y
            if (!p && de >= 0) {
                if (y - de > maior[1] - maior[0]) maior = [de, y]
                de = -1
            }
        }
        const vao = [partida.corteAgora, partida.corteAgora + partida.vao]
        verify(maior[1] - maior[0] > 60 && maior[0] - vao[0] >= 0 && maior[0] - vao[0] <= 20 && vao[1] - maior[1] >= 0 && vao[1] - maior[1] <= 20,
               "o vão não aparece onde devia: preto em " + maior + ", vão em " + vao)
        return vao
    }
    function cor(img, x, y) { return [img.red(x, y), img.green(x, y), img.blue(x, y)] }
    // A mesma imagem, ponto por ponto, numa faixa: de cada uma, a partir de que altura.
    function iguais(a, ya, b, yb, altura, o_que) {
        let diferentes = 0, contados = 0
        for (let y = 0; y < altura; y += 3)
            for (let x = 5; x < a.width - 5; x += 7) {
                contados++
                const p = cor(a, x, ya + y), q = cor(b, x, yb + y)
                if (Math.abs(p[0] - q[0]) + Math.abs(p[1] - q[1]) + Math.abs(p[2] - q[2]) > 6) diferentes++
            }
        // Um campo que perdeu o cursor muda uns pontos; um véu, ou uma linha fora do lugar, muda quase todos.
        verify(contados > 0 && diferentes <= contados * 0.02, o_que + ": " + diferentes + " de " + contados + " pontos mudaram")
    }
    function lugar(item) { const p = item.mapToItem(null, 0, 0); return {x: p.x, y: p.y, w: item.width, h: item.height, pe: p.y + item.height} }
    // A tela em volta do vão: a mesma imagem de antes, clara; em cima, o título e a linha tocada (`l`), logo acima do vão;
    // embaixo, o que vinha depois dela. Sem lugar, a linha subiu até perto do cabeçalho.
    function emVolta(antes, img, vao, l) {
        const y = partida.visto(l.y, false, true), subiu = l.y - y, cabecalho = 60
        verify(subiu >= 0 && y >= cabecalho && y + l.h <= vao[0] && vao[0] - y - l.h <= 32, "a linha tocada não está logo acima do vão: " + y + " a " + (y + l.h) + " em " + vao)
        if (subiu === 0) {
            iguais(antes, 0, img, 0, vao[0] - 20, "em cima do vão")
        } else {
            iguais(antes, 0, img, 0, cabecalho, "o título da tela")
            iguais(antes, Math.round(l.y) + 4, img, Math.round(y) + 4, Math.round(l.h) - 24, "a linha tocada")
        }
        const altura = Math.min(img.height - vao[1], img.height - vao[0] - subiu) - 24
        if (altura > 20)
            iguais(antes, vao[0] + subiu + 20, img, vao[1] + 20, altura, "embaixo do vão")
        return subiu
    }
    // A janelinha inteira dentro do vão, e a seta no canto de cima dele, à esquerda.
    function dentroDoVao(j, vao, quando) {
        const fundo = lugar(j.background)
        verify(fundo.y >= vao[0] && fundo.pe <= vao[1], (quando || "") + " a janelinha saiu do vão: " + JSON.stringify(fundo) + " em " + vao)
        const setas = todos(raizDaJanela(), i => i.objectName === "setaDeRetorno" && aVista(i) && lugar(i).y >= vao[0] && lugar(i).pe <= vao[1])
        compare(setas.length, 1, (quando || "") + " setas no vão")
        const s = lugar(setas[0])
        verify(Math.abs(s.x - Tema.margem) <= 1 && s.y - vao[0] >= 4 && s.y - vao[0] <= 24, (quando || "") + " a seta não está no canto do vão: " + JSON.stringify(s) + " em " + vao)
        verify(s.x + s.w <= fundo.x || s.pe <= fundo.y, (quando || "") + " a seta está em cima da janelinha")
        return setas[0]
    }

    function eOpcao(i) { return /^(opcao|unidade)_/.test(i.objectName || "") }
    function dentroDe(i, qual) {
        for (let p = i; p; p = p.parent)
            if (qual(p)) return true
        return false
    }
    // Só as opções têm fundo, com as cores do tema; em volta e entre elas é preto, e o texto solto nele é branco (dono,
    // 30/12/2026). Devolve quantas estão à vista.
    // Nenhuma janelinha do vão tem cartão em volta: ficha, pergunta, formulário ou lista.
    function semCartao(j, img, recuo) {
        const fundo = lugar(j.background)
        for (const [x, y] of [[6, fundo.h / 2], [fundo.w - 6, fundo.h / 2], [fundo.w / 2, fundo.h - (recuo || 3)]])
            verify(preto(img, Math.round(fundo.x + x), Math.round(fundo.y + y)), "há um cartão em volta, em " + [x, y] + ": " + cor(img, Math.round(fundo.x + x), Math.round(fundo.y + y)))
    }
    function diretoNoPreto(j, img) {
        semCartao(j, img)
        const lista = todos(j.contentItem, i => i.flickableDirection !== undefined && todos(i, eOpcao).length > 0).pop(), beira = lugar(lista)
        const opcoes = todos(lista, i => eOpcao(i) && aVista(i) && lugar(i).y >= beira.y - 0.5 && lugar(i).pe <= beira.pe + 0.5)
        for (let n = 0; n < opcoes.length; ++n) {
            const l = lugar(opcoes[n]), certa = opcoes[n].checked ? Tema.atual : Tema.cartaoEscolha
            const vista = cor(img, Math.round(l.x + 9), Math.round(l.y + 9))
            verify([certa.r, certa.g, certa.b].every((v, k) => Math.abs(v * 255 - vista[k]) <= 3), "a opção " + opcoes[n].objectName + " não tem a cor do tema: " + vista + " e " + certa)
            const ao_lado = opcoes[n + 1] ? lugar(opcoes[n + 1]) : null
            if (ao_lado && Math.abs(ao_lado.y - l.y) < 1)
                // A sombra delas, no preto, não chega a se ver.
                verify(cor(img, Math.round((l.x + l.w + ao_lado.x) / 2), Math.round(l.y + l.h / 2)).every(v => v <= 6), "não é preto entre as opções " + opcoes[n].objectName)
        }
        // O que está escrito no próprio preto: o título, a explicação, o nome dos campos e a frase ao lado da caixa de marcar.
        const noPreto = i => !dentroDe(i, eOpcao) && (!dentroDe(i, p => p.entrada !== undefined || p.clicked !== undefined)
                                                      || dentroDe(i, p => p.entrada !== undefined && p.rotulo === i.text) || dentroDe(i, p => p.clicked !== undefined && p.indicator))
        const escritos = todos(j.background, i => i.font && i.text && aVista(i)).concat(todos(j.contentItem, i => i.font && i.text && i.color !== undefined && aVista(i) && noPreto(i)))
        verify(escritos.some(i => i.text === j.titulo), "sem o título")
        for (const i of escritos)
            verify(Qt.colorEqual(i.color, "white"), "não é branco no preto do abismo: " + i.text + ", " + i.color)
        return opcoes.length
    }
    // Fora do vão, a janelinha continua num cartão da cor do tema.
    function noCartao(j, img) {
        const l = lugar(j.background), vista = cor(img, Math.round(l.x + 12), Math.round(l.y + l.h / 2))
        verify([Tema.cartao.r, Tema.cartao.g, Tema.cartao.b].every((v, k) => Math.abs(v * 255 - vista[k]) <= 3), "sem o cartão da cor do tema: " + vista)
    }

    // ================================================================== Um campo da tela
    function abrirEstado(poucos) {
        naLoja()
        if (poucos)
            n.config = Object.assign(n.config, {ufs: ["PR", "RJ", "SP"]})
        ir("TelaConfiguracoes", {secao: "loja"})
        quieta()
        return campoCom("Estado")
    }
    function test_01_abre_embaixo_do_que_a_pessoa_tocou() {
        const c = abrirEstado(true), antes = imagem(), l = lugar(c)
        mouseClick(c, c.width / 2, c.height - 20)
        const j = abriuNoVao(), img = imagem(), vao = faixaPreta(img)
        guardar(img, "01b_estado_poucas_opcoes")
        const s = dentroDoVao(j, vao)
        compare(emVolta(antes, img, vao, l), 0, "a tela andou, com lugar de sobra")
        // E não responde.
        wait(200)
        const pedidos = Api.chamados.length
        for (const p of [[l.x + 40, l.pe - 20], [40, 40], [w.width / 2, vao[1] + 60]])
            mouseClick(raizDaJanela(), p[0], p[1])
        wait(60)
        compare(Api.chamados.slice(pedidos).map(p => p.cmd), [], "a tela respondeu")
        compare(abertas().length, 1)
        // A seta fecha; a tela volta exatamente como estava.
        mouseClick(s)
        fecharam()
        iguais(antes, 0, imagem(), 0, antes.height, "depois de fechar")
        // O Esc faz o mesmo que a seta.
        mouseClick(c, c.width / 2, c.height - 20)
        abriuNoVao()
        keyClick(Qt.Key_Escape)
        fecharam()
        compare(tela, pilha().currentItem)
    }
    // As 27 opções, direto no preto (dono, 30/12/2026): cada uma já é um pequeno cartão, e não há outro em volta delas.
    function test_02_as_opcoes_direto_no_preto() {
        const c = abrirEstado(), antes = imagem(), l0 = lugar(c)
        mouseClick(c, c.width / 2, c.height - 20)
        const j = abriuNoVao(), img = imagem(), vao = faixaPreta(img)
        guardar(img, "02_estado")
        dentroDoVao(j, vao)
        emVolta(antes, img, vao, l0)
        compare(diretoNoPreto(j, img), 28)
    }
    // Pelo teclado: embaixo do campo em que ela está, ainda que o último toque tenha sido noutro lugar.
    function test_03_pelo_teclado() {
        const c = abrirEstado()
        const outro = todos(tela, i => i.rotulo && i.focar && i !== c && aVista(i))[0]
        mouseClick(outro, outro.width / 2, outro.height - 20)
        keyClick(Qt.Key_Tab)
        const alvo = todos(c, i => i.activeFocusOnTab === true && aVista(i))[0]
        verify(alvo, "o campo não recebe o cursor pelo teclado")
        const antes = imagem()
        alvo.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        abriuNoVao()
        const img = imagem()
        emVolta(antes, img, faixaPreta(img), lugar(c))
    }

    // ================================================================== Uma de dentro da outra
    function test_04_a_de_dentro_toma_o_lugar_no_mesmo_vao() {
        naLoja()
        ir("TelaFinanceiro", {secao: "pagar"})
        quieta()
        const b = todos(tela, i => i.clicked !== undefined && i.down !== undefined && String(i.text).startsWith("Lançar") && aVista(i))[0]
        verify(b, "sem o botão: " + todos(tela, i => i.text && i.clicked && aVista(i)).map(i => i.text))
        const lb = lugar(b)
        mouseClick(b)
        const j = abriuNoVao()
        let img = imagem(), vao = faixaPreta(img)
        guardar(img, "03_lancar_conta")
        dentroDoVao(j, vao)
        semCartao(j, img)
        // Um botão do alto: o vão abre logo embaixo do cabeçalho, com o título da tela à vista.
        verify(vao[0] >= lb.pe && vao[0] < 160, "o vão não abriu embaixo do cabeçalho: " + JSON.stringify(lb) + " e " + vao)
        const descricao = todos(j.contentItem, i => i.rotulo === "Do que é")[0], categoria = todos(j.contentItem, i => i.rotulo === "Categoria")[0]
        mouseClick(descricao, descricao.width / 2, descricao.height - 20)
        for (const letra of "galpao") keyClick(letra)
        compare(descricao.texto, "galpao")
        for (const como of ["seta", "escolha"]) {
            mouseClick(categoria, categoria.width / 2, categoria.height - 20)
            const k = abriuNoVao(2)
            img = imagem()
            if (como === "seta") guardar(img, "04_categoria_no_mesmo_vao")
            const v2 = faixaPreta(img)
            compare(v2[0], vao[0], "o vão mudou de lugar")
            const s = dentroDoVao(k, v2, "na de dentro")
            diretoNoPreto(k, img)
            // A de antes não aparece: nem em volta, nem atrás.
            compare(todos(raizDaJanela(), i => i.objectName === "fundoDaJanelinha" && aVista(i)).length, 1, "janelinhas à vista")
            if (como === "seta") {
                mouseClick(s)
            } else {
                const o = todos(k.contentItem, i => i.text === "Energia" && aVista(i))[0]
                verify(o, "sem a opção: " + todos(k.contentItem, i => i.text && aVista(i)).map(i => i.text))
                mouseClick(o)
            }
            tryVerify(() => abertas().length === 1, 3000)
            quieta()
            verify(j.opened && aVista(j.background), "a de antes não voltou")
            compare(descricao.texto, "galpao")
            compare(faixaPreta(imagem())[0], vao[0])
            dentroDoVao(j, faixaPreta(imagem()), "de volta")
            semCartao(j, imagem())
        }
        compare(categoria.modelo[categoria.indice], "Energia")
    }

    // ================================================================== Conteúdo alto
    function test_05_conteudo_alto() {
        naLoja()
        ir("TelaPeca", {produtoId: "p1"})
        quieta()
        const c = todos(tela, i => i.rotulo === "Unidade" && aVista(i))[0]
        verify(c, "sem Unidade: " + todos(tela, i => typeof i.rotulo === "string" && aVista(i)).map(i => i.rotulo))
        const antes = imagem(), l = lugar(c)
        const abrir = todos(c, i => i.objectName === "campoUnidadeAcao" && aVista(i))[0]
        verify(abrir, "sem a seta que abre as unidades")
        mouseClick(abrir)
        const j = abriuNoVao(), img = imagem(), vao = faixaPreta(img)
        guardar(img, "05_unidade_conteudo_alto")
        dentroDoVao(j, vao)
        verify(vao[1] <= w.height, "o vão passou do pé: " + vao)
        const subiu = emVolta(antes, img, vao, l)
        console.log("ALTO", JSON.stringify(l), subiu, vao, j.height, j.implicitHeight)
        // Rola por dentro, e o fim do conteúdo se alcança.
        const lista = todos(j.contentItem, i => i.flickableDirection !== undefined && i.contentHeight > i.height + 1)[0]
        if (lista) {
            lista.contentY = lista.originY + lista.contentHeight - lista.height
            wait(60)
            guardar(imagem(), "05b_unidade_no_fim")
        }
        keyClick(Qt.Key_Escape)
        fecharam()
        iguais(antes, 0, imagem(), 0, antes.height, "depois de fechar")
    }

    // ================================================================== Os avisos no mesmo vão
    function test_06_receber_com_aviso() {
        naLoja()
        ir("TelaVender", {orcamentoId: "o1"})
        tryVerify(() => tela.carrinho.length === 4, 2000)
        quieta()
        const b = todos(tela, i => i.clicked !== undefined && i.down !== undefined && aVista(i) && String(i.text).startsWith("Receber"))[0]
        verify(b, "sem o Receber")
        mouseClick(b)
        const j = abriuNoVao()
        let vao = faixaPreta(imagem())
        guardar(imagem(), "06a_receber_sem_aviso")
        dentroDoVao(j, vao)
        ServicosDaTela.avisar("O estoque do cubo de roda chegou ao mínimo.", "info")
        tryVerify(() => pilulas().length === 1, 2000)
        quieta()
        const img = imagem()
        vao = faixaPreta(img)
        guardar(img, "06_receber_com_aviso")
        console.log("RECEBER", vao, j.height, j.implicitHeight, partida.sobe, JSON.stringify(lugar(b)))
        dentroDoVao(j, vao, "com o aviso")
        const p = lugar(pilulas()[0])
        verify(p.y >= lugar(j.background).pe && p.pe <= vao[1], "o aviso não está embaixo da janelinha: " + JSON.stringify(p) + " em " + vao)
        const concluir = todos(j.contentItem, i => String(i.text).startsWith("Concluir") && i.clicked !== undefined && aVista(i))[0]
        verify(concluir, "sem o botão de concluir")
        verify(lugar(concluir).pe <= lugar(j.background).pe, "o botão saiu da janelinha")
    }
    // Sair com a ficha mudada: a pergunta abre embaixo do cabeçalho, onde está a seta tocada. "Continuar" é a seta do vão.
    function test_07_pergunta() {
        naLoja()
        ir("TelaPeca", {produtoId: "p1"})
        quieta()
        const nome = campoCom("Nome da peça")
        mouseClick(nome, nome.width / 2, nome.height - 20)
        keyClick(Qt.Key_End)
        keyClick("x")
        const digitado = nome.texto
        verify(digitado.toLowerCase().endsWith("x"))
        const seta = todos(tela, i => i.objectName === "setaDeRetorno" && aVista(i))[0], daTela = lugar(seta)
        mouseClick(seta)
        const j = abriuNoVao(), img = imagem(), vao = faixaPreta(img)
        guardar(img, "07_pergunta")
        const s = dentroDoVao(j, vao)
        verify(vao[0] >= daTela.pe && vao[0] < 160, "o vão não abriu embaixo do cabeçalho: " + vao)
        mouseClick(s)
        fecharam()
        compare(nome.texto, digitado)
        compare(pilha().currentItem, tela)
    }
    // A senha do gerente, pelo caminho de quem apaga uma peça: a pergunta e, no mesmo vão, a senha.
    function test_08_senha_do_gerente() {
        naLoja()
        const de = w.estado
        w.estado = Object.assign({}, de, {usuario: {id: "u2", nome: "Bia", papel: "vendedor", gerente: false}})
        Api.respostas.permissao = () => ok({pode: true})
        Api.respostas.produto_apagar = {ok: false, campo: "gerente", erro: "Só o gerente pode: apagar uma peça."}
        ir("TelaPeca", {produtoId: "p1"})
        quieta()
        const lixeira = todos(tela, i => i.icone === "lixeira" && i.clicked !== undefined && aVista(i))[0]
        verify(lixeira, "sem a lixeira")
        mouseClick(lixeira)
        abriuNoVao()
        const v1 = faixaPreta(imagem())
        const sim = todos(deCima().contentItem, i => i.clicked !== undefined && i.down !== undefined && String(i.text).startsWith("Apagar") && aVista(i))[0]
        verify(sim, "sem o Apagar: " + todos(deCima().contentItem, i => i.text && aVista(i)).map(i => i.text))
        mouseClick(sim)
        tryVerify(() => abertas().length === 1 && deCima().titulo === "Senha do gerente" && deCima().opened, 3000, "sem a senha: " + abertas().map(j => j.titulo))
        quieta()
        const img = imagem(), vao = faixaPreta(img), j = deCima()
        guardar(img, "08_senha_do_gerente")
        w.estado = de
        dentroDoVao(j, vao)
        compare(vao[0], v1[0], "a senha abriu em outro lugar")
        // O cursor já está na senha: a pessoa digita sem tocar em nada.
        keyClick("1")
        verify(todos(j.contentItem, i => i.texto === "1").length > 0, "a senha não recebeu a tecla")
    }
    function test_09_modo_seguro_no_pe() {
        naLoja()
        ir("TelaConfiguracoes", {secao: "loja"})
        quieta()
        w.estado = Object.assign({}, w.estado, {modoSeguro: true})
        tryVerify(() => partida.presas().length === 1, 3000)
        quieta()
        const img = imagem(), vao = faixaPreta(img)
        guardar(img, "09_modo_seguro_no_pe")
        const pe = vao[1], s = todos(dosAvisos(), i => i.objectName === "setaDeRetorno" && aVista(i))[0]
        verify(s, "sem a seta no vão")
        const l = visto(s, 0, 0)
        verify(Math.abs(l.x - Tema.margem) <= 1 && l.y - vao[0] >= 4 && l.y - vao[0] <= 24, "a seta não está no canto do vão: " + l + " em " + vao)
        // Ela volta à tela de antes, e o vão fica: só sai resolvido.
        mouseClick(raizDaJanela(), l.x + s.width / 2, l.y + s.height / 2)
        tryVerify(() => pilha().currentItem !== tela && !pilha().busy, 3000, "a seta não voltou")
        verify(partida.aberto && partida.presas().length === 1, "o aviso do modo seguro saiu")
        w.estado = Object.assign({}, w.estado, {modoSeguro: false})
        verify(img.height - pe <= 3, "o vão não está encostado no pé: " + vao)
    }

    // ================================================================== As cores
    function test_10_nas_outras_cores_data() {
        const l = []
        for (const tema of ["dely", "dely_noite", "cerejeira", "cerejeira_noite"])
            for (const lista of ["Estado", "Unidade"])
                l.push({tag: tema + ", " + lista, tema: tema, lista: lista})
        return l
    }
    function test_10_nas_outras_cores(d) {
        let abrir
        if (d.lista === "Estado") {
            abrir = abrirEstado()
        } else {
            naLoja()
            ir("TelaPeca", {produtoId: "p1"})
            quieta()
            const c = campoCom("Unidade"), l = lugar(c)
            abrir = todos(c, i => i.objectName === "campoUnidadeAcao" && aVista(i))[0]
        }
        Tema.tema = d.tema
        wait(200)
        mouseClick(abrir, abrir.width / 2, d.lista === "Estado" ? abrir.height - 20 : abrir.height / 2)
        const j = abriuNoVao(), img = imagem()
        guardar(img, "10_" + d.lista.toLowerCase() + "_" + d.tema)
        dentroDoVao(j, faixaPreta(img))
        verify(diretoNoPreto(j, img) >= 10)
    }

    // ================================================================== Só avisos
    function test_11_so_avisos() {
        naLoja()
        ir("TelaConfiguracoes", {secao: "loja"})
        quieta()
        ServicosDaTela.avisar("Venda 1180 concluída.", "ok")
        tryVerify(() => pilulas().length === 1, 2000)
        quieta()
        const img = imagem(), vao = faixaPreta(img)
        guardar(img, "11_so_o_aviso")
        // Sem seta (dono, 30/12/2026): um clique em qualquer parte do vão fecha o que passa sozinho, e a tela fica onde está.
        compare(todos(dosAvisos(), i => i.objectName === "setaDeRetorno" && aVista(i)).length, 0, "seta no aviso temporário")
        mouseClick(raizDaJanela(), 30, vao[0] + 26)
        tryVerify(() => !partida.aberto, 3000, "o clique no vão não o fechou")
        quieta()
        compare(frases(), [])
        compare(tela, pilha().currentItem)
    }

    // A escolha aberta por uma janelinha que ainda está fechada: ela tem um lugar próprio na tela, e abre no vão como as outras.
    function test_15_a_escolha_de_uma_janelinha_fechada() {
        naLoja()
        ir("TelaConfiguracoes", {secao: "vendas"})
        quieta()
        const conferir = Array.from(tela.data).concat(Array.from(tela.resources)).find(i => i && i.objectName === "conferirPrecos")
        verify(conferir, "sem a janelinha dos preços")
        conferir.reaplicar([{numero: 1, nome: "Balcão", lucroPadrao: "100", lucroServico: "50"}, {numero: 2, nome: "Oficina", lucroPadrao: "80", lucroServico: ""}], () => {})
        const j = abriuNoVao(), img = imagem()
        guardar(img, "15_qual_tabela")
        compare(j.titulo, "Reaplicar qual tabela?")
        dentroDoVao(j, faixaPreta(img))
    }

    // ================================================================== O que se abre de dentro dela
    // Uma janelinha escrita do jeito mais simples: uma coluna, com os botões no fim.
    Component {
        id: umaSimples
        Painel {
            id: simples
            property int quantos: 12
            property int guardou: 0
            property string erro: ""
            titulo: "Janelinha de prova"
            width: Math.min(560, Tema.largura - 24)
            contentItem: ColumnLayout {
                spacing: 12
                Nota { text: "Começo do conteúdo"; Layout.fillWidth: true }
                Repeater {
                    model: simples.quantos
                    Campo { required property int index; rotulo: "Campo " + index; Layout.fillWidth: true }
                }
                Nota { text: "Fim do conteúdo"; Layout.fillWidth: true }
                TextoErro { text: simples.erro; Layout.fillWidth: true }
                RowLayout {
                    Layout.alignment: Qt.AlignRight
                    Botao { text: "Guardar"; onClicked: simples.guardou++ }
                }
            }
        }
    }
    Component {
        id: umaComListas
        Painel {
            id: comListas
            property var linhas: ["Uma", "Duas", "Três", "Quatro"]
            property var feitas: []
            titulo: "Janelinha de prova"
            width: Math.min(560, Tema.largura - 24)
            contentItem: ColumnLayout {
                spacing: 12
                MioloDaJanelinha {
                    ListaBase {
                        id: listaDaProva
                        Layout.fillWidth: true
                        Layout.preferredHeight: contentHeight
                        model: comListas.linhas
                        delegate: LinhaBase {
                            id: linhaDaProva
                            required property int index
                            required property var modelData
                            ordemDaLinha: index
                            nomeDaLinha: modelData
                            acoesDoMenu: ["Abrir", "Copiar", "Imprimir", "Mudar"].map(a => ({nome: a, fazer: () => comListas.feitas = comListas.feitas.concat([a + " " + modelData])}))
                            Text { text: linhaDaProva.modelData; font: linhaDaProva.letraDoNome; color: linhaDaProva.corDoNome }
                        }
                    }
                    Campo {
                        rotulo: "Marca"
                        sugestoes: ["Filtros A", "Filtros B", "Filtros C", "Filtros D", "Filtros E", "Filtros F", "Filtros G", "Filtros H"]
                        corretor: "guardar"
                        valorEnviado: d => d.marca
                        Layout.fillWidth: true
                    }
                }
                Botao { text: "Guardar"; Layout.alignment: Qt.AlignRight }
            }
        }
    }
    // Aberta de um campo da tela, com um aviso embaixo dela se `aviso`.
    function abrirDeProva(qual, com, aviso, t) {
        tamanho(1366, 768)
        ir("TelaConfiguracoes", {secao: "loja"})
        quieta()
        const c = campoCom("Estado")
        mouseClick(c, c.width / 2, c.height - 20)
        abriuNoVao()
        keyClick(Qt.Key_Escape)
        fecharam()
        if (t) tamanho(t[0], t[1])
        if (aviso)
            ServicosDaTela.avisar("O estoque do cubo de roda chegou ao mínimo.", "info")
        const j = qual.createObject(tela, com || {})
        j.open()
        return abriuNoVao()
    }
    function campoDela(j, rotulo) { return todos(j.contentItem, i => i.rotulo === rotulo && typeof i.focar === "function")[0] }
    function miolo(j) { return todos(j.contentItem, i => i.campoAVista !== undefined && i.contentHeight !== undefined)[0] }
    // Onde o que rola na tela de trás está.
    function rolagensDaTela() { return todos(tela, i => i.flickableDirection !== undefined && aVista(i)).map(i => Math.round(i.contentY)) }
    // Um item aberto por cima dela: a caixa dele, filha da camada das janelinhas.
    function caixaDe(item) {
        const camada = partida.camada
        let c = item
        while (c && c.parent !== camada) c = c.parent
        verify(c, "não está na camada das janelinhas")
        return c
    }
    // Inteiro no lugar da janelinha: abaixo do começo do vão e acima das pílulas, e em cima do cartão.
    function noLugarDela(j, item, quem) {
        const l = lugar(item), de = partida.corteAgora, ate = partida.corteAgora + partida.folhaAgora
        verify(l.w > 0 && l.h > 0 && l.y >= de && l.pe <= ate + 0.5 && l.x >= 0 && l.x + l.w <= w.width,
               quem + " saiu do lugar da janelinha: " + JSON.stringify(l) + " em " + de + " a " + ate)
        return l
    }

    function test_20_a_coluna_simples_rola_por_dentro_data() {
        return [{tag: "1366x768", t: [1366, 768]}, {tag: "1024x600", t: [1024, 600]}, {tag: "340x480", t: [340, 480]}]
    }
    function test_20_a_coluna_simples_rola_por_dentro(d) {
        naLoja()
        const j = abrirDeProva(umaSimples, {erro: "Falta um valor."}, true, d.t), img = imagem(), l = lugar(j.background)
        guardar(img, "20_coluna_simples_" + d.tag)
        const guardarDela = botaoCom(j.contentItem, "Guardar"), erro = todos(j.contentItem, i => i.text === "Falta um valor." && aVista(i))[0]
        verify(lugar(guardarDela).pe <= l.pe - 8, "o botão saiu do cartão: " + JSON.stringify(lugar(guardarDela)) + " em " + JSON.stringify(l))
        verify(lugar(erro).pe <= lugar(guardarDela).y && lugar(erro).y > l.y, "o erro não está em cima do botão")
        verify(l.pe <= partida.corteAgora + partida.folhaAgora, "ela passa por cima do aviso")
        mouseClick(guardarDela)
        compare(j.guardou, 1)
        // Na ordem em que foi escrita.
        const m = miolo(j)
        verify(m && m.contentHeight > m.height && m.height >= 90, "não rola por dentro: " + (m && [m.height, m.contentHeight]))
        const ordem = todos(m, i => i.text === "Começo do conteúdo" || i.text === "Fim do conteúdo" || String(i.rotulo).startsWith("Campo ")).filter(aVista)
            .map(i => ({nome: i.rotulo || i.text, y: i.mapToItem(m.contentItem, 0, 0).y})).sort((a, b) => a.y - b.y).map(i => i.nome)
        compare(ordem, ["Começo do conteúdo"].concat(Array.from({length: 12}, (_, i) => "Campo " + i), ["Fim do conteúdo"]))
        // A roda do mouse: em cima do conteúdo, ele rola; no preto, na tela em volta e já no fim, nada se mexe.
        const atras = JSON.stringify(rolagensDaTela()), meio = lugar(m)
        compare(m.contentY, 0)
        mouseWheel(raizDaJanela(), meio.x + meio.w / 2, meio.y + meio.h / 2, 0, -240)
        tryVerify(() => m.contentY > 0, 1000, "a roda não rolou o conteúdo")
        tryVerify(() => {
            mouseWheel(raizDaJanela(), meio.x + meio.w / 2, meio.y + meio.h / 2, 0, -240)
            return m.contentY >= m.contentHeight - m.height - 1
        }, 5000, "a roda não chega ao fim")
        const fim = todos(m, i => i.text === "Fim do conteúdo")[0]
        verify(lugar(fim).pe <= lugar(erro).y + 1, "o fim não aparece")
        for (const p of [[w.width - 5, partida.corteAgora + 60], [w.width / 2, 30], [meio.x + meio.w / 2, meio.y + meio.h / 2]])
            for (const passo of [-240, 240, -240]) mouseWheel(raizDaJanela(), p[0], p[1], 0, passo)
        wait(100)
        compare(JSON.stringify(rolagensDaTela()), atras, "a tela de trás rolou")
        // O Tab anda só nela, com o que ele pega inteiro à vista, e passa pela seta.
        let naSeta = 0
        const pegos = new Set()
        for (let i = 0; i < 40; ++i) {
            keyClick(Qt.Key_Tab)
            const f = w.activeFocusItem
            wait(1)
            let p = f
            while (p && p !== j.background.parent) p = p.parent
            verify(p, "o Tab saiu da janelinha: " + f)
            if (f.objectName === "setaDeRetorno" || f.parent.objectName === "setaDeRetorno") ++naSeta
            pegos.add(f)
        }
        verify(naSeta > 0, "o Tab não passa pela seta")
        verify(pegos.size >= 14, "o Tab só pega " + pegos.size)
        const ultimo = campoDela(j, "Campo 11")
        m.contentY = 0
        ultimo.focar()
        tryVerify(() => lugar(ultimo).pe <= lugar(m).pe + 1 && lugar(ultimo).y >= lugar(m).y - 1, 1000, "o campo do cursor ficou escondido")
        keyClick(Qt.Key_Escape)
        fecharam()
    }
    function test_21_as_sugestoes_data() {
        return [{tag: "1366x768", t: [1366, 768], em: "Filtros H"}, {tag: "1024x600", t: [1024, 600], em: "Filtros B"}, {tag: "340x480", t: [340, 480], em: "Filtros B"}]
    }
    function test_21_as_sugestoes(d) {
        naLoja()
        const j = abrirDeProva(umaComListas, {linhas: d.t[1] > 600 ? ["Uma", "Duas", "Três", "Quatro"] : ["Uma"]}, true, d.t), c = campoDela(j, "Marca")
        c.focar()
        tryVerify(() => lugar(c).pe <= lugar(miolo(j)).pe + 1, 1000, "o campo do cursor não está à vista")
        for (const letra of "filtros") keyClick(letra)
        const opcao = nome => todos(partida.camada, i => i.text === nome && i.clicked !== undefined && aVista(i))[0]
        tryVerify(() => opcao("Filtros A"), 2000, "as sugestões não abriram")
        wait(60)
        guardar(imagem(), "21_sugestoes_" + d.tag)
        const caixa = caixaDe(opcao("Filtros A")), l = noLugarDela(j, caixa, "a lista de sugestões"), campo = lugar(c.caixaDaLuz || c)
        verify(l.h >= 34, "não aparece nenhuma")
        const rola = todos(caixa, i => i.flickableDirection !== undefined)[0]
        verify(rola.clip || rola.contentHeight <= rola.height, "as que não couberam aparecem fora da lista")
        verify(l.y >= campo.pe - 1 || l.pe <= campo.y + 30, "a lista tapa o campo: " + JSON.stringify(l) + " e " + JSON.stringify(campo))
        // As setas do teclado chegam à última, que fica à vista; e o clique escolhe, sem fechar a janelinha.
        for (let i = 0; i < 8; ++i) keyClick(Qt.Key_Down)
        tryVerify(() => { const u = opcao("Filtros H"); return u && lugar(u).pe <= lugar(caixa).pe && lugar(u).y >= lugar(caixa).y }, 1000, "a última não aparece")
        const u = opcao(d.em) && lugar(opcao(d.em)).y >= lugar(caixa).y && lugar(opcao(d.em)).pe <= lugar(caixa).pe ? opcao(d.em) : opcao("Filtros H"), nome = u.text
        mouseClick(u)
        tryCompare(c, "texto", nome)
        verify(j.opened)
        // O Esc com a lista aberta só a fecha.
        c.texto = ""
        c.focar()
        for (const letra of "fil") keyClick(letra)
        tryVerify(() => opcao("Filtros A"), 2000)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !opcao("Filtros A"), 1000)
        verify(j.opened, "o Esc da lista fechou a janelinha")
    }
    function test_22_o_corretor_data() { return test_21_as_sugestoes_data() }
    function test_22_o_corretor(d) {
        naLoja()
        const j = abrirDeProva(umaComListas, {linhas: d.t[0] > 400 ? ["Uma"] : []}, true, d.t), c = campoDela(j, "Marca")
        PreferenciasCorretor.ligado = true
        c.focar()
        tryVerify(() => lugar(c).pe <= lugar(miolo(j)).pe + 1, 1000, "o campo do cursor não está à vista")
        for (const letra of "amortesedor") keyClick(letra)
        const corretor = todos(c, i => i.lista !== undefined && i.sublinhadas !== undefined)[0]
        verify(corretor, "sem o corretor no campo")
        wait(200)
        corretor.lista = ["amortecedor", "amortecedores", "amortecimento", "amortecer"].map(x => ({texto: x, inicio: 0, fim: 11}))
        tryVerify(() => todos(partida.camada, i => i.objectName === "corpoDoBalao" && aVista(i)).length === 1, 2000, "o balão não abriu")
        wait(60)
        guardar(imagem(), "22_corretor_" + d.tag)
        const balao = todos(partida.camada, i => i.objectName === "corpoDoBalao" && aVista(i))[0]
        noLugarDela(j, balao, "o balão do corretor")
        const primeira = todos(balao.parent.parent, i => i.objectName === "sugestao0" && aVista(i))[0]
        verify(primeira, "sem a primeira opção")
        mouseClick(primeira)
        tryCompare(c, "texto", "amortecedor")
        verify(j.opened)
        PreferenciasCorretor.ligado = false
    }
    function test_23_o_menu_da_linha_data() { return test_21_as_sugestoes_data() }
    function test_23_o_menu_da_linha(d) {
        naLoja()
        const j = abrirDeProva(umaComListas, {}, true, d.t), m = miolo(j), linha = todos(j.contentItem, i => i.nomeDaLinha === "Quatro")[0]
        // A última linha encostada no fim do que se vê: o menu não cabe embaixo dela.
        m.contentY = Math.max(0, Math.min(m.contentHeight - m.height, linha.mapToItem(m.contentItem, 0, 0).y + linha.height - m.height))
        wait(60)
        const pedidos = Api.chamados.length, atras = JSON.stringify(rolagensDaTela())
        const noMenu = nome => todos(partida.camada, i => i.text === nome && aVista(i))[0]
        for (const como of ["fora", "Esc", "escolhe"]) {
            mouseClick(linha, linha.width / 2, linha.height - 6, Qt.RightButton)
            tryVerify(() => noMenu("Mudar"), 2000, "o menu não abriu")
            wait(60)
            if (como === "fora") guardar(imagem(), "23_menu_da_linha_" + d.tag)
            noLugarDela(j, caixaDe(noMenu("Mudar")), "o menu da linha")
            if (como === "fora") mouseClick(raizDaJanela(), w.width - 4, partida.corteAgora + 40)
            else if (como === "Esc") keyClick(Qt.Key_Escape)
            else mouseClick(noMenu("Mudar"))
            tryVerify(() => !noMenu("Mudar"), 2000, "o menu não fechou: " + como)
            verify(j.opened, "a janelinha fechou junto com o menu: " + como)
            wait(450)
        }
        compare(j.feitas, ["Mudar Quatro"])
        // De tempo em tempo, o Rustinho confere o que a pessoa pode ver: isso não é a tela respondendo.
        compare(Api.chamados.slice(pedidos).map(p => p.cmd).filter(c => c !== "permissao" && !/^backup_(cofre|automatico)$/.test(c)), [], "a tela de trás respondeu")
        compare(JSON.stringify(rolagensDaTela()), atras, "a tela de trás rolou")
    }

    // ================================================================== Dar lugar a outra e voltar
    Component {
        id: umaComSenha
        Painel {
            id: comSenha
            readonly property alias bloco: blocoDaProva
            titulo: "Conferência de prova"
            width: Math.min(560, Tema.largura - 24)
            contentItem: ColumnLayout {
                spacing: 12
                Campo { rotulo: "Protocolo"; Layout.fillWidth: true }
                Campo { rotulo: "Observação"; Layout.fillWidth: true }
                BlocoDaSenha { id: blocoDaProva; Layout.fillWidth: true }
                Botao { text: "Registrar"; Layout.alignment: Qt.AlignRight }
            }
        }
    }
    function test_24_volta_com_o_que_foi_digitado() {
        naLoja()
        const j = abrirDeProva(umaComSenha)
        j.bloco.gerentesDaSenha = ["Ana", "Bia", "Caio", "Davi", "Eva", "Fábio", "Gil", "Hugo", "Iara"].map((n, i) => ({id: "g" + i, nome: n}))
        // Ela cresce, e o vão com ela: enquanto ele anda, nenhum clique vale (N6).
        quieta()
        for (const [rotulo, texto] of [["Protocolo", "135260001"], ["Observação", "conferida"], ["Senha do gerente", "1234"]]) {
            campoDela(j, rotulo).focar()
            for (const letra of texto) keyClick(letra)
        }
        const quem = todos(j.contentItem, i => i.objectName === "gerenteEscolhido")[0]
        for (const como of ["seta", "escolha"]) {
            mouseClick(quem, quem.width / 2, quem.height - 20)
            const k = abriuNoVao(2)
            if (como === "seta") mouseClick(dentroDoVao(k, faixaPreta(imagem())))
            else mouseClick(todos(k.contentItem, i => i.text === "Caio" && aVista(i))[0])
            tryVerify(() => abertas().length === 1, 3000)
            quieta()
            verify(aVista(j.background) && aVista(j.contentItem), "a de antes não voltou")
            compare([campoDela(j, "Protocolo").texto, campoDela(j, "Observação").texto], ["135260001", "conferida"])
        }
        compare(quem.modelo[quem.indice], "Caio")
    }
    // A consulta que some enquanto o computador trabalha (ConferirConsulta) e, por cima dela, outra janelinha.
    Component {
        id: umaConsulta
        Painel {
            id: consulta
            titulo: "Consulta de prova"
            ConferirConsulta { running: consulta.opened; proteger: [consulta] }
            contentItem: ColumnLayout { Nota { text: "Lucro do mês" } }
        }
    }
    function test_25_a_espera_com_outra_por_cima() {
        naLoja()
        const j = abrirDeProva(umaConsulta), texto = todos(j.contentItem, i => i.text === "Lucro do mês")[0]
        verify(aVista(texto) && aVista(j.background))
        const outra = umaSimples.createObject(tela, {quantos: 1})
        outra.open()
        abriuNoVao(2)
        verify(!aVista(texto) && !aVista(j.background), "a de baixo aparece")
        Api.consultasSuspensas = true
        wait(60)
        outra.close()
        tryVerify(() => abertas().length === 1, 2000)
        wait(100)
        verify(!aVista(texto) && !aVista(j.background), "a consulta aparece durante a espera")
        Api.consultasSuspensas = false
        tryVerify(() => aVista(texto) && aVista(j.background), 1000, "a consulta não volta depois da espera")
    }

    // ================================================================== A espera na frente do vão
    // O cartão da espera inteiro, na imagem: a cor dele nos cantos e no meio de cada lado, e o texto por cima.
    function esperaInteira(img, texto, quando) {
        const t = todos(raizDaJanela(), i => i.text === texto && aVista(i))[0]
        verify(t, quando + ": sem o texto da espera")
        let c = t
        while (c && (c.radius === undefined || c.height < 80)) c = c.parent
        verify(c, quando + ": sem o cartão da espera")
        const l = lugar(c)
        verify(l.x >= 0 && l.x + l.w <= w.width && l.y >= 0 && l.pe <= w.height, quando + ": o cartão saiu da janela: " + JSON.stringify(l))
        for (const fx of [0.05, 0.5, 0.95])
            for (const y of [l.y + 6, l.y + l.h / 2, l.pe - 6]) {
                const vista = cor(img, Math.round(l.x + l.w * fx), Math.round(y))
                // (A barra anda pelo cartão, e o texto passa pelo meio: basta não ser o preto do vão nem a tela.)
                verify(vista[0] + vista[1] + vista[2] > 60, quando + ": O_PRETO_COBRIU_A_ESPERA em " + [fx, Math.round(y)] + ", " + vista + ", cartão em " + JSON.stringify(l) + ", vão em " + [partida.corteAgora, partida.vao])
            }
        return l
    }
    // A janelinha fecha e, no mesmo toque, começa uma espera: ela aparece inteira desde o começo, e o vão, vazio, sai de trás dela.
    function test_26_a_espera_depois_da_janelinha_data() {
        const l = []
        for (const t of [[1366, 768], [1024, 600], [340, 480]])
            for (const com of ["nada", "aviso", "modo seguro"])
                l.push({tag: t.join("x") + ", com " + com, t: t, com: com})
        return l
    }
    function test_26_a_espera_depois_da_janelinha(d) {
        naLoja()
        const j = abrirDeProva(umaSimples, {}, d.com === "aviso", d.t)
        w.estado = Object.assign({}, w.estado, {modoSeguro: d.com === "modo seguro"})
        quieta()
        const texto = "Gravando os preços…"
        j.close()
        Api.esperaComecou(texto)
        const cartao = () => todos(raizDaJanela(), i => i.text === texto && aVista(i))[0]
        tryVerify(() => {
            const t = cartao()
            if (!t) return false
            let o = 1
            for (let i = t; i; i = i.parent) o *= i.opacity
            return o > 0.95
        }, 2000, "a espera não apareceu")
        const antes = esperaInteira(imagem(), texto, "ao aparecer")
        wait(500)
        const img = imagem()
        guardar(img, "26_espera_" + d.tag.replace(/, | /g, "_"))
        compare(esperaInteira(img, texto, "parada").y, antes.y, "a espera mudou de lugar")
        // Vazio, o vão fechou. Com o que ficou nele, tem só a altura disso: sem um pedaço preto a mais.
        compare(Math.round(partida.vao), Math.round(d.com === "nada" ? 0 : partida.altura), "SOBROU_PRETO")
        verify(d.com === "nada" || partida.vao > 0, "o que estava no vão saiu com a janelinha")
        // Um aviso que chega durante a espera não abre o vão por baixo dela.
        if (d.com === "nada") {
            ServicosDaTela.avisar("Preços gravados.", "ok")
            wait(400)
            compare(partida.vao, 0, "ABRIU_POR_BAIXO_DA_ESPERA")
        }
        Api.esperaTerminou()
        w.estado = Object.assign({}, w.estado, {modoSeguro: false})
        quieta()
    }
    // A espera que acaba num instante e volta a abrir uma janelinha (a conferência dos preços): o vão nem se mexe.
    function test_27_a_espera_de_um_instante() {
        naLoja()
        // O véu leva 220 ms para aparecer inteiro. Com o computador cheio, a volta pode passar disso: aí a espera não foi de um
        // instante, o vão pode mesmo fechar, e se tenta de novo. Sem nenhuma volta curta, a prova não aprova.
        for (let volta = 0; volta < 12; ++volta) {
            const j = abrirDeProva(umaSimples), de = [partida.corteAgora, partida.vao], inicio = Date.now()
            j.close()
            Api.esperaComecou("Conferindo os preços…")
            let menor = partida.vao
            for (let i = 0; i < 6; ++i) { wait(15); menor = Math.min(menor, partida.vao) }
            Api.esperaTerminou()
            j.open()
            const levou = Date.now() - inicio
            for (let i = 0; i < 10; ++i) { wait(15); menor = Math.min(menor, partida.vao) }
            if (levou < 200) {
                compare(menor, de[1], "o vão piscou")
                quieta()
                compare([partida.corteAgora, partida.vao], de)
                return
            }
            quieta()
            j.close()
            quieta()
        }
        fail("nenhuma das 12 voltas coube em 200 ms: o computador está cheio demais para esta prova")
    }
    // Durante a espera, a pessoa pede para fechar o Rustinho: a pergunta abre no vão e responde, e a espera volta quando ela sai.
    function test_28_a_pergunta_durante_a_espera_data() { return [{tag: "1366x768", t: [1366, 768]}, {tag: "340x480", t: [340, 480]}] }
    function test_28_a_pergunta_durante_a_espera(d) {
        naLoja()
        ir("TelaConfiguracoes", {secao: "loja"})
        quieta()
        tamanho(d.t[0], d.t[1])
        const texto = "Importando 12 arquivos…", aqui = pilha().currentItem
        Api.esperaComecou(texto)
        wait(500)
        esperaInteira(imagem(), texto, "sem o vão")
        w.confirmar("Há uma operação em andamento", "Você pode esperar terminar ou fechar o Rustinho agora.", "Fechar agora", () => {}, "perigo")
        tryVerify(() => abertas().length === 1 && deCima().opened, 2000)
        wait(700)
        const img = imagem(), l = lugar(deCima().background)
        guardar(img, "28_pergunta_na_espera_" + d.tag)
        verify(l.y >= 0 && l.pe <= w.height, "A_PERGUNTA_FICOU_FORA_DA_JANELA: " + JSON.stringify(l) + " em " + w.height)
        dentroDoVao(deCima(), faixaPreta(img))
        // Em 340 o brilho entra 16 pontos no vão e a folga é só 8. No pé da pergunta deve haver o mesmo brilho
        // de fora dela. Logo acima, preto puro. O fundo da pergunta precisa ser transparente nos dois tamanhos.
        compare(deCima().background.color.a, 0)
        if (d.t[0] === 340)
            compare(cor(img, w.width / 2, l.pe - 3), cor(img, 4, l.pe - 3))
        semCartao(deCima(), img, d.t[0] === 340 ? 10 : 3)
        keyClick(Qt.Key_Escape)
        tryVerify(() => abertas().length === 0, 2000, "o Esc não fechou a pergunta")
        wait(700)
        compare(partida.vao, 0, "SOBROU_PRETO")
        esperaInteira(imagem(), texto, "de volta")
        // E o teclado continua sem chegar à tela.
        keyClick(Qt.Key_Escape)
        wait(100)
        compare(pilha().currentItem, aqui, "O_ESC_CHEGOU_A_TELA_DURANTE_A_ESPERA")
        Api.esperaTerminou()
        quieta()
    }
    // "Fechar agora" numa pergunta: a tela de fechamento aparece inteira, sem o preto por cima, antes de o backup começar.
    function test_29_a_tela_de_fechamento_data() {
        return [{tag: "sozinha", com: false}, {tag: "com um aviso", com: true}, {tag: "340x480", com: true, t: [340, 480]}]
    }
    function test_29_a_tela_de_fechamento(d) {
        naLoja()
        const j = abrirDeProva(umaSimples, {}, d.com, d.t || [1366, 768]), texto = "Guardando o backup antes de fechar…"
        const fechando = todos(raizDaJanela(), i => i.text === texto)[0].parent
        j.close()
        fechando.visible = true
        wait(150)
        const img = imagem(), t = lugar(todos(raizDaJanela(), i => i.text === texto && aVista(i))[0])
        guardar(img, "29_fechando_" + d.tag.replace(/ /g, "_"))
        let pretos = 0
        for (let y = 4; y < img.height; y += 12)
            for (let x = 4; x < img.width; x += 24)
                if (preto(img, x, y)) ++pretos
        compare(pretos, 0, "O_PRETO_COBRIU_O_FECHAMENTO")
        verify(t.x >= 0 && t.x + t.w <= w.width, "a frase saiu da janela: " + JSON.stringify(t))
        verify(Math.abs(t.y + t.h / 2 - w.height / 2) < 90, "a frase saiu do meio: " + JSON.stringify(t))
        fechando.visible = false
        quieta()
    }

    function naGrandeENaMinima() {
        return [[1366, 768], [340, 480]].map(t => ({tag: t.join("x"), t: t}))
    }
    // A tela pode mudar, mas o código que só se vê uma vez continua até a pessoa confirmar.
    function test_30_codigo_na_troca_de_tela_data() { return naGrandeENaMinima() }
    function test_30_codigo_na_troca_de_tela(d) {
        naLoja()
        ir("TelaConfiguracoes", {secao: "loja"})
        tamanho(...d.t)
        Api.respostas.codigo_de_recuperacao_ver = ok({codigo: "PROVA"})
        Api.respostas.codigo_de_recuperacao_anotado = ok({})
        verify(w.mostrarCodigoDeRecuperacao())
        const j = abriuNoVao()
        try {
            verify(w.trocarPara("TelaInicio", {}))
            quieta()
            verify(j.opened && deCima() === j && w.temJanelinhaAberta, "O_CODIGO_SAIU_DO_REGISTRO")
            const b = botaoCom(j.contentItem, "Anotei")
            verify(b && b.enabled)
            noLugarDela(j, b, "Anotei")
            guardar(imagem(), "30_troca_" + d.tag)
            mouseClick(b)
            fecharam()
        } finally {
            if (j.opened) j.close()
        }
    }
    function test_31_abriu_pela_pilula_data() { return naGrandeENaMinima() }
    function test_31_abriu_pela_pilula(d) {
        naLoja()
        ir("TelaConfiguracoes", {secao: "loja"})
        tamanho(...d.t)
        const j = umaSimples.createObject(tela, {quantos: 1})
        w.avisar("Confira os dados.", "acao", {botao: "Ver", acao: () => j.open()})
        aberto()
        const topo = lugar(w.cabecalhoDe(tela))
        clicarOndeVe(botaoCom(pilulas()[0], "Ver"))
        abriuNoVao()
        guardar(imagem(), "31_pela_pilula_" + d.tag)
        compare(w.lugarDoVao.alto, 0, "A_PILULA_VIROU_LINHA_DA_TELA")
        compare(partida.corteAgora, Math.ceil(topo.pe) + 4, "NAO_ABRIU_SOB_O_CABECALHO")
        dentroDoVao(j, faixaPreta(imagem()))
    }
    function test_32_segundo_clique_ao_parar() {
        naLoja()
        ir("TelaConfiguracoes", {secao: "loja"})
        const j = umaSimples.createObject(tela, {quantos: 1})
        j.open()
        tryVerify(() => partida.aberto && partida.assentado, 2000)
        const botao = botaoCom(j.contentItem, "Guardar")
        mouseClick(botao)
        compare(j.guardou, 0, "GUARDOU_COM_O_SEGUNDO_CLIQUE")
        quieta()
        mouseClick(botao)
        compare(j.guardou, 1, "O_BOTAO_NAO_VOLTOU")
    }
    function test_33_aviso_alto_e_modo_seguro_data() { return naGrandeENaMinima() }
    function test_33_aviso_alto_e_modo_seguro(d) {
        naLoja()
        const j = abrirDeProva(umaComListas, {linhas: []}, false, d.t)
        w.estado = Object.assign({}, w.estado, {modoSeguro: true})
        w.avisar("Confira os dados desta peça antes de continuar. ".repeat(12), "erro")
        tryVerify(() => partida.presas().length === 1 && pilulas().length === 1)
        quieta()
        const p = pilulas()[0], fixa = partida.presas()[0]
        const lista = todos(dosAvisos(), i => i.objectName === "listaDosAvisos")[0]
        const fim = lugar(lista).pe
        verify(lugar(lista).y >= lugar(j.background).pe && fim <= lugar(fixa).y && lugar(fixa).pe <= w.height, "A_LISTA_COBRIU_O_MODO_SEGURO")
        verify(lugar(p).pe > fim, "o aviso de prova cabe inteiro")
        for (let i = 0; i < 16; ++i) mouseWheel(raizDaJanela(), w.width / 2, fim - 30, 0, -120)
        tryVerify(() => lugar(p).pe <= fim && lugar(p).pe > lugar(lista).y, 2000, "NAO_LEU_O_FIM")
        const c = campoDela(j, "Marca")
        c.focar()
        for (const letra of "fil") keyClick(letra)
        const opcao = () => todos(partida.camada, i => i.text === "Filtros A" && i.clicked !== undefined && aVista(i))[0]
        tryVerify(() => opcao(), 2000)
        quieta()
        guardar(imagem(), "33_sugestoes_" + d.tag)
        const sugestoes = noLugarDela(j, caixaDe(opcao()), "sugestões")
        const seta = lugar(todos(j.background, i => i.objectName === "setaDeRetorno" && aVista(i))[0])
        verify(sugestoes.x >= seta.x + seta.w || sugestoes.y >= seta.pe, "SUGESTOES_COBRIRAM_A_SETA")
        const guardarDados = noLugarDela(j, botaoCom(j.contentItem, "Guardar"), "Guardar")
        verify(sugestoes.pe <= guardarDados.y, "SUGESTOES_COBRIRAM_O_BOTAO")
        mouseClick(opcao())
        tryCompare(c, "texto", "Filtros A")
        verify(j.opened && lugar(fixa).y >= fim && lugar(fixa).pe <= w.height)
    }
    function test_34_seta_na_estreita() {
        naLoja()
        ir("TelaConfiguracoes", {secao: "loja"})
        tamanho(400, 700)
        w.estado = Object.assign({}, w.estado, {modoSeguro: true})
        w.avisar("Confira se todos os dados foram preenchidos antes de continuar.", "erro")
        aberto()
        const s = todos(dosAvisos(), i => i.objectName === "setaDeRetorno" && aVista(i))[0]
        const letras = todos(pilulas()[0], i => i.objectName === "fraseDoAviso")[0]
        verify(letras.lineCount === 2 && lugar(s).pe <= lugar(letras).y)
        guardar(imagem(), "34_seta_400")
    }

    // O título sobe para a linha da seta, e o conteúdo vem logo embaixo dos dois (dono, 30/12/2026), também na janela estreita.
    function test_35_titulo_na_linha_da_seta() {
        for (const [l, a] of [[1366, 768], [640, 700], [400, 700], [340, 480]]) {
            const c = abrirEstado()
            tamanho(l, a)
            c.forceActiveFocus()
            wait(400)
            mouseClick(c, c.width / 2, c.height - 20)
            tryVerify(() => abertas().length === 1 && deCima().opened && !partida.movendo, 3000)
            wait(80)
            const j = deCima(), quando = l + "x" + a
            const s = lugar(todos(raizDaJanela(), i => i.objectName === "setaDeRetorno" && aVista(i) && lugar(i).y >= partida.corteAgora)[0])
            const t = todos(raizDaJanela(), i => i.objectName === "tituloDoTopo" && i.text === j.titulo && aVista(i))[0]
            verify(j.titulo !== "" && t && !t.truncated, quando + " sem título")
            const linha = lugar(t).y + t.contentHeight / t.lineCount / 2
            verify(Math.abs(linha - (s.y + s.pe) / 2) <= 4, quando + " título fora da linha da seta: " + linha + " x " + JSON.stringify(s))
            verify(lugar(t).x >= s.x + s.w && lugar(t).x + t.contentWidth <= l, quando + " título em cima da seta ou para fora")
            guardar(imagem(), "35_titulo_" + quando)
            keyClick(Qt.Key_Escape)
            fecharam()
        }
        tamanho(1366, 768)
    }

    // ================================================================== O movimento
    // A janelinha não anda enquanto o vão se abre, e o vão cresce sem voltar atrás. Com o movimento reduzido, abre de uma vez.
    function test_12_o_movimento() {
        const c = abrirEstado()
        mouseClick(c, c.width / 2, c.height - 20)
        tryVerify(() => abertas().length === 1, 2000)
        let maior = 0
        const lugares = []
        for (let i = 0; i < 40 && (partida.movendo || i < 3); ++i) {
            verify(partida.vao >= maior, "o vão encolheu ao abrir")
            maior = partida.vao
            if (maior > 0) lugares.push(lugar(deCima().background).y - partida.corteAgora)
            wait(8)
        }
        verify(lugares.length > 0 && new Set(lugares).size === 1, "a janelinha andou: " + lugares)
        keyClick(Qt.Key_Escape)
        fecharam()
        Tema.modoMovimento = "ligado"
        mouseClick(c, c.width / 2, c.height - 20)
        tryVerify(() => abertas().length === 1, 2000)
        wait(40)
        verify(!partida.movendo && partida.vao > 0, "com o movimento reduzido, o vão ainda anda")
    }
    // A janela que fica baixa demais com ela aberta: vai para o meio, sem perder nada, e volta ao vão quando cabe.
    function test_14_a_janela_muda_de_tamanho() {
        naLoja()
        ir("TelaFinanceiro", {secao: "pagar"})
        quieta()
        mouseClick(todos(tela, i => i.clicked !== undefined && i.down !== undefined && String(i.text).startsWith("Lançar") && aVista(i))[0])
        const j = abriuNoVao()
        const descricao = todos(j.contentItem, i => i.rotulo === "Do que é")[0]
        descricao.texto = "Frete"
        for (const a of [600, 420, 768]) {
            tamanho(1366, a)
            wait(500)
            guardar(imagem(), "14_janela_com_" + a)
            const l = lugar(j.background)
            verify(j.opened && l.y >= 0 && l.pe <= a, "a janelinha saiu da janela: " + JSON.stringify(l) + " em " + a)
            compare(descricao.texto, "Frete")
            const lancar = lugar(todos(j.contentItem, i => i.text === "Lançar" && i.clicked !== undefined && aVista(i))[0])
            verify(lancar.pe <= l.pe && l.h > a * 0.6, "o conteúdo saiu do cartão: " + JSON.stringify(lancar) + " em " + JSON.stringify(l))
            if (a >= 428)
                dentroDoVao(j, faixaPreta(imagem()), "com " + a)
        }
    }
    // Sem o abismo (celular, janela baixa demais), a janelinha abre no meio, sobre o véu, com a seta dentro dela.
    function test_13_sem_o_vao() {
        const c = abrirEstado()
        w.abismoLigado = false
        wait(60)
        mouseClick(c, c.width / 2, c.height - 20)
        tryVerify(() => abertas().length === 1 && deCima().opened, 3000)
        wait(300)
        guardar(imagem(), "13_sem_o_vao")
        const j = deCima(), l = lugar(j.background)
        verify(Math.abs(l.x + l.w / 2 - w.width / 2) <= 1 && Math.abs(l.y + l.h / 2 - w.height / 2) <= 1, "não ficou no meio: " + JSON.stringify(l))
        // Ali não há preto: as opções continuam num cartão.
        noCartao(j, imagem())
        const s = todos(raizDaJanela(), i => i.objectName === "setaDeRetorno" && aVista(i) && lugar(i).x >= l.x && lugar(i).y >= l.y)[0]
        verify(s, "sem a seta na janelinha")
        mouseClick(s)
        tryVerify(() => abertas().length === 0, 3000)
    }
}
"""


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(AQUI.parents[1])
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    if fotos:
        os.makedirs(fotos, exist_ok=True)
    with TemporaryDirectory(prefix="rustinho-vao-") as pasta:
        try:
            os.environ["QML_IMPORT_PATH"] = partida_real.compilar(raiz, pasta)
        except partida_real.Inconclusivo as e:
            print(f"INCONCLUSIVO: {e}")
            return 2
        return bancada.rodar(raiz, CENA.replace("FOTOS", '"' + fotos + '"'), api=API, extras=dict(partida_real.TIPOS, Sistema=SISTEMA),
                             casos=[c if "::" in c else "JanelinhaNoVao::" + c for c in sys.argv[2:]], tempo=600)


if __name__ == "__main__":
    sys.exit(main())
