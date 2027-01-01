#!/usr/bin/env python3
"""023. Com um, dois e três avisos abertos, a tela que encolhe continua servindo: Vender, Usuários, Ordem, Painel e Entrar.

Com o Main e a tela partida de verdade, sem aviso e com um, dois e três:
- Vender com o carrinho cheio, em 1366×768 e a 125%: o total e o "Receber" sempre inteiros à vista, sem o corte passar por
  eles, e o clique cai no que se vê; o "Salvar como orçamento" também ou, se não couber, no fim do que rola; o Cliente e o
  desconto continuam ao alcance da roda; no recebimento, o troco e o "Concluir venda" não somem;
- Usuários: o "Salvar" inteiro e nunca por cima da ficha; o campo em uso continua à vista, e rolando se chega a todos;
- Ordem de serviço: o corte não parte o total nem o desconto do pé;
- Painel, Pagamentos: os números do alto nunca ficam embaixo das formas, e a última se alcança;
- Entrar: o nome e a senha não mudam de lugar enquanto couberem acima do corte, nem no meio do caminho;
- sem os avisos, tudo volta para onde estava.

Com RUSTINHO_FOTOS=<pasta>, grava as telas como a pessoa as vê.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_023_com_avisos.py [raiz] [caso...]
"""
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402
import partida_real  # noqa: E402
import qml_024_cortes as cortes  # noqa: E402

CASOS = r"""
    readonly property string fotos: FOTOS
    readonly property var fila: w ? w.avisosDoAbismo : null
    readonly property var partida: w ? w.telaPartida : null
    readonly property var recados: ["O valor não confere.", "Falta o preço do pivô.", "Confira a impressora."]
    readonly property var gente: ["Ana Souza", "Bruno", "Carla Dias", "Diego", "Elisa", "Fabio"]
    function ok(d) { return {ok: true, dados: d} }
    function raizDaJanela() { let r = w.contentItem; while (r.parent) r = r.parent; return r }
    // Parado de verdade: o aviso que se junta aos outros só começa a mexer no vão alguns quadros depois.
    function parado() {
        let antes = "", iguais = 0
        for (let k = 0; iguais < 4; ++k) {
            verify(k < 120, "o abismo não parou")
            wait(40)
            const agora = [partida.vao, partida.corteAgora, w.corteDosAvisos].join()
            iguais = agora === antes && !partida.movendo && !partida.descartando ? iguais + 1 : 0
            antes = agora
        }
        passar(30)
    }
    // Com `n` avisos, um depois do outro, como eles chegam. `aoAbrir`: chamada a cada quadro da abertura.
    function avisos(n, aoAbrir) {
        if (n === 0 || partida.pilulas().length > n) {
            fila.esvaziar()
            tryVerify(() => !partida.aberto, 3000, "o abismo não fechou")
            parado()
        }
        for (let i = partida.pilulas().length; i < n; ++i) {
            w.avisar(recados[i], "erro")
            for (let k = 0; aoAbrir && k < 12; ++k) { wait(16); aoAbrir() }
        }
        if (n)
            tryVerify(() => partida.aberto, 2000, "o abismo não abriu")
        parado()
        compare(partida.pilulas().length, n, "outro aviso no meio: " + partida.pilulas().map(p => p.texto))
    }
    function foto(nome) {
        if (fotos)
            grabImage(raizDaJanela()).save(fotos + "/" + nome + ".png")
    }
    function botao(nome) {
        const b = todos(t, i => i.text === nome && i.clicked && aVista(i))
        compare(b.length, 1, "um só botão " + nome)
        return b[0]
    }
    // Onde o item está: na página e como a pessoa vê, com o que está abaixo do corte descido pelo vão.
    function lugar(i) {
        const p = i.mapToItem(null, 0, 0)
        return {y: p.y, fim: p.y + i.height, visto: partida.visto(p.y)}
    }
    // "" se a pessoa vê o item inteiro: nada o recorta, ele não passa do fim da página e o corte não o parte.
    function defeito(i) {
        _recortes = new Map()
        const l = lugar(i), v = aparece(i), c = caixa(i), fim = t.mapToItem(null, 0, t.height).y
        if (v.w < c.w - 1 || v.h < c.h - 1 || l.y < -0.5 || l.fim > fim + 0.5)
            return "à vista " + Math.round(Math.max(0, Math.min(v.h, fim - v.y))) + " de " + Math.round(c.h) + ", de " + Math.round(l.y) + " a " + Math.round(l.fim) + ", com o fim em " + Math.round(fim)
        if (partida.aberto && l.y < partida.corteAgora - 0.5 && l.fim > partida.corteAgora + 0.5)
            return "partido em " + Math.round(partida.corteAgora) + ", de " + Math.round(l.y) + " a " + Math.round(l.fim)
        return ""
    }
    function inteiro(i, quem) { compare(defeito(i), "", quem) }
    function clicarOndeVe(i) {
        const p = i.mapToItem(null, i.width / 2, i.height / 2)
        mouseClick(raizDaJanela(), p.x, partida.visto(p.y))
    }
    function rolar(f, x, quanto) {
        for (let n = 0; n < 40; ++n) {
            mouseWheel(raizDaJanela(), x, f.mapToItem(null, 0, 40).y, 0, quanto)
            wait(12)
        }
        tryVerify(() => !f.moving && !f.flicking, 3000)
    }

    // A janela é a mesma. Ao abrir Vender, a busca que sai pode ser a do Painel do caso anterior.
    property var leiturasDaBusca: ({})
    function init() {
        Api.respostas.lembranca_ler = p => {
            const r = Api.lerLembranca(p, w.estado, null)
            if (p.tela.startsWith("busca/")) {
                compare(r.dados.de, w.estado.usuario.id)
                verify(!!r.dados.geracaoBusca)
                leiturasDaBusca[p.tela] = r.dados
            }
            return r
        }
        Api.respostas.lembranca_guardar = p => {
            const r = Api.guardarLembranca(p, w.estado)
            if (p.tela.startsWith("busca/")) {
                const lida = leiturasDaBusca[p.tela]
                verify(!!lida, "Busca sem leitura em " + p.tela)
                compare(p.de, lida.de)
                compare(p.geracaoBusca, lida.geracaoBusca)
                verify(r.ok && (p.estado === null ? r.dados?.apagado : r.dados?.guardado) === true,
                       "Gravação da busca sem confirmação em " + p.tela)
            }
            return r
        }
    }

    // ---- Vender ----
    function venderCheia(z) {
        cheio = true
        Tema.oculto = false
        w.abismoLigado = true
        avisos(0)
        abrir("TelaVender", {}, z)
        t.carrinho = Array.from({length: 12}, (_, i) => ({produtoId: "p" + i, quantidade: "12", preco: "", desconto: ""}))
        t.recalcular()
        // O rascunho se guarda sozinho, e a frase dele também sai no abismo: a conta dos avisos começa depois dela.
        tryVerify(() => partida.pilulas().some(p => p.texto.startsWith("Guardado")), 6000)
        avisos(0)
    }
    function total() { return todos(t, i => i.text === "R$ 209.960,00" && i.font && i.font.pixelSize > 20 && aVista(i))[0] }
    // `salvar`: com quantos avisos o "Salvar como orçamento" ainda fica preso embaixo, junto do "Receber".
    function test_vender_data() {
        return [["1366x768", 3], ["1366x697", 3], ["1093x614", 1], ["1280x540", 0], ["1920x1080", 3]].map(c => ({tag: c[0], z: c[0], salvar: c[1]}))
    }
    function test_vender(d) {
        venderCheia(d.z)
        const onde = () => [total(), botao("Receber"), botao("Salvar como orçamento")].map(i => Math.round(lugar(i).visto)).join()
        const antes = onde(), rolagem = findChild(t, "rolagemDoTotal")
        for (let n = 0; n <= 3; ++n) {
            avisos(n)
            foto("vender_" + d.z + "_" + n)
            const com = d.z + ", " + n + " avisos: "
            inteiro(total(), com + "o total")
            inteiro(botao("Receber"), com + "Receber")
            if (n <= d.salvar)
                inteiro(botao("Salvar como orçamento"), com + "Salvar")
            const cliente = todos(t, i => i.dica !== undefined && String(i.dica).startsWith("Nome, CPF") && aVista(i))[0]
            const desconto = todos(rolagem, i => i.prefixo !== undefined && i.entrada !== undefined && i.rotulo === "Desconto na venda" && aVista(i))[0]
            const x = cliente.mapToItem(null, cliente.width / 2, 0).x
            rolar(rolagem, x, -240)
            inteiro(n <= d.salvar ? desconto : botao("Salvar como orçamento"), com + "o último, no fim da rolagem")
            foto("vender_" + d.z + "_" + n + "_fim")
            rolar(rolagem, x, 240)
            compare(rolagem.contentY, 0)
            inteiro(total(), com + "de volta, o total")
            // O cliente e o desconto se alcançam com a roda, com quantos avisos houver.
            for (const campo of [cliente, desconto]) {
                for (let k = 0; k < 60 && defeito(campo.entrada) !== ""; ++k) {
                    mouseWheel(raizDaJanela(), x, rolagem.mapToItem(null, 0, 20).y, 0, -30)
                    wait(16)
                }
                inteiro(campo.entrada, com + campo.rotulo + campo.dica + ", com a roda")
            }
            rolar(rolagem, x, 240)
        }
        clicarOndeVe(botao("Receber"))
        tryCompare(ServicosDaTela.janelinhasAbertas, "length", 1, 2000, "o clique no Receber não abriu o recebimento")
        ServicosDaTela.janelinhasAbertas[0].close()
        tryCompare(ServicosDaTela.janelinhasAbertas, "length", 0, 2000)
        avisos(0)
        compare(onde(), antes, "sem os avisos, os botões voltam para o lugar")
    }
    // Na tela estreita, o pé da venda e a página "Cliente e desconto". Na janela baixa ficam dois avisos à vista: com três, o pé
    // não caberia nem acima nem abaixo do corte.
    function test_vender_estreita_data() {
        const l = []
        for (const z of ["400x800", "700x800", "1000x480", "1000x540", "1093x550"])
            for (const lado of [false, true])
                l.push({tag: z + (lado ? ", cliente e desconto" : ""), z: z, lado: lado})
        return l
    }
    function test_vender_estreita(d) {
        venderCheia(d.z)
        t.verLateral = d.lado
        for (let n = 0; n <= 3; ++n) {
            avisos(n)
            foto("estreita_" + d.tag.replace(/,? /g, "_") + "_" + n)
            inteiro(total(), n + " avisos: o total")
            inteiro(botao("Receber"), n + " avisos: Receber")
        }
    }
    // Quem está no desconto continua a vê-lo quando chega um aviso.
    function test_vender_no_desconto_data() { return ["1366x768", "1093x614"].map(z => ({tag: z, z: z})) }
    function test_vender_no_desconto(d) {
        venderCheia(d.z)
        const desconto = todos(t, i => i.entrada !== undefined && i.rotulo === "Desconto na venda" && aVista(i))[0]
        desconto.focar()
        for (let n = 1; n <= 3; ++n) {
            avisos(n)
            foto("desconto_" + d.z + "_" + n)
            verify(desconto.entrada.activeFocus)
            inteiro(desconto.entrada, d.z + ", " + n + " avisos: o desconto em uso")
            inteiro(botao("Receber"), d.z + ", " + n + " avisos: Receber")
        }
    }
    // O cursor num campo do carrinho que está em cima do corte: o vão desce para baixo do campo, e a coluna do total acompanha o
    // lugar verdadeiro dele. Com a lista em vários pontos, para o campo cair em cima do corte em cada tamanho.
    function test_vender_no_carrinho_data() { return ["1366x768", "1093x614", "1920x1080"].map(z => ({tag: z, z: z})) }
    function test_vender_no_carrinho(d) {
        venderCheia(d.z)
        const lista = findChild(t, "listaDoCarrinho")
        let desceu = 0
        for (const passo of [0, 14, 28, 42, 56]) {
            avisos(0)
            lista.contentY = lista.originY + passo
            passar(60)
            const campo = todos(lista, i => i.entrada !== undefined && i.focar && aVista(i))
                .find(i => lugar(i).y < w.corteNormal - 2 && lugar(i).fim > w.corteNormal + 2)
            if (!campo)
                continue
            campo.focar()
            passar(60)
            for (let n = 1; n <= 3; ++n) {
                avisos(n)
                foto("carrinho_" + d.z + "_" + passo + "_" + n)
                const com = d.z + ", lista em " + passo + ", " + n + " avisos, corte em " + Math.round(partida.corteAgora) + ": "
                verify(campo.entrada.activeFocus, com + "perdeu o cursor")
                inteiro(campo.entrada, com + "o campo em uso")
                inteiro(total(), com + "o total")
                inteiro(botao("Receber"), com + "Receber")
                const salvar = todos(t, i => i.text === "Salvar como orçamento" && i.clicked && aVista(i))[0]
                verify(!salvar || !defeito(salvar).startsWith("partido"), com + "Salvar " + (salvar ? defeito(salvar) : ""))
                if (partida.corteAgora > w.corteNormal + 4)
                    ++desceu
            }
        }
        verify(desceu > 0, "nenhum campo do carrinho empurrou o vão: a prova não mediu nada")
    }
    // Só o modo seguro: o vão fica no pé da janela e não parte a tela, que não se arruma em volta de corte nenhum.
    function test_vender_no_modo_seguro() {
        venderCheia("1366x768")
        const onde = () => [total(), botao("Receber")].map(i => Math.round(lugar(i).y))
        const folga = p => p[1] - p[0], antes = onde()
        w.estado = Object.assign({}, w.estado, {modoSeguro: true})
        tryVerify(() => partida.aberto, 3000)
        parado()
        foto("vender_modo_seguro")
        compare(folga(onde()), folga(antes), "um buraco entre o total e o Receber")
        inteiro(total(), "o total")
        inteiro(botao("Receber"), "Receber")
        w.estado = Object.assign({}, w.estado, {modoSeguro: false})
        avisos(0)
    }
    function test_troco_data() { return ["1366x768", "1093x614"].map(z => ({tag: z, z: z})) }
    function test_troco(d) {
        const de = Api.respostas.venda_calcular
        Api.respostas.venda_calcular = x => { const r = de(x); r.dados.falta = "0,00"; r.dados.troco = "1.040,00"; return r }
        venderCheia(d.z)
        t.abrirReceber()
        tryCompare(ServicosDaTela.janelinhasAbertas, "length", 1, 2000)
        // Direto no preto não há cartão em volta: a folga do pé é menor.
        const cartao = ServicosDaTela.janelinhasAbertas[0].background, folga = ServicosDaTela.janelinhasAbertas[0].noVao ? 8 : 12
        try {
            for (let n = 0; n <= 3; ++n) {
                fila.esvaziar()
                for (let i = 0; i < n; ++i)
                    w.avisar(recados[i], "erro")
                wait(700)
                parado()
                foto("troco_" + d.z + "_" + n)
                for (const texto of ["Troco R$ 1.040,00", "Concluir venda"]) {
                    const i = todos(raizDaJanela(), x => x.text === texto && x.font && aVista(x) && x.width > 0)[0]
                    verify(!!i, texto)
                    _recortes = new Map()
                    const v = aparece(i), c = caixa(i)
                    const fim = cartao.mapToItem(null, 0, cartao.height).y
                    verify(v.h >= c.h - 1 && v.w >= c.w - 1 && c.y + c.h <= fim - folga, d.z + ", " + n + " avisos: " + texto + " " + JSON.stringify([v, c]) + ", com o fim do cartão em " + fim)
                }
            }
        } finally {
            Api.respostas.venda_calcular = de
        }
    }

    // ---- Usuários ----
    function test_usuarios_data() { return ["1366x768", "1366x697", "1093x614", "400x800"].map(z => ({tag: z, z: z})) }
    function test_usuarios(d) {
        Api.respostas.usuarios_listar = ok(gente.map((n, i) => ({id: "u" + i, nome: n, ativo: true, gerente: i === 0, voce: i === 0, contasDeGerente: 0, ultimoAcesso: "2026-12-29T10:00:00"})))
        Api.respostas.gerentes_que_posso_criar = ok({quantos: 3})
        w.abismoLigado = true
        avisos(0)
        abrir("TelaUsuarios", {}, d.z)
        t.novo()
        passar(100)
        const rolagem = findChild(t, "rolagemDaFicha"), pe = findChild(t, "peDaFicha")
        const campos = todos(rolagem, i => i.entrada !== undefined && i.focar && aVista(i))
        compare(campos.map(c => c.rotulo || c.dica).join(), "Nome,Pelo menos 4 caracteres,Repita a senha")
        compare(partida.pilulas().length, 0, "aviso inesperado antes de medir o pé: " + partida.pilulas().map(p => p.texto))
        compare(t.corte, 0, "a ficha precisa estar inteira na medida inicial")
        const antes = lugar(pe).y
        for (const campo of campos) {
            avisos(0)
            campo.focar()
            passar(60)
            for (let n = 0; n <= 3; ++n) {
                avisos(n)
                const com = d.z + ", " + n + " avisos, em " + (campo.rotulo || campo.dica) + ": "
                foto("usuarios_" + d.z + "_" + campos.indexOf(campo) + "_" + n)
                inteiro(botao("Salvar"), com + "Salvar")
                verify(campo.entrada.activeFocus, com + "perdeu o cursor")
                inteiro(campo.entrada, com + "o campo em uso")
                for (const outro of campos)
                    verify(!defeito(outro.entrada).startsWith("partido"), com + (outro.rotulo || outro.dica) + " " + defeito(outro.entrada))
                const r = rolagem.mapToItem(null, 0, rolagem.height).y
                verify(r <= lugar(pe).y + 0.5, com + "o pé por cima da ficha, " + [r, lugar(pe).y])
            }
        }
        // Com os três avisos, a roda chega ao começo e ao fim da ficha.
        const f = rolagem.contentItem, x = campos[0].mapToItem(null, campos[0].width / 2, 0).x
        rolar(f, x, 240)
        inteiro(campos[0], d.z + ": o nome, no começo da ficha")
        rolar(f, x, -240)
        inteiro(campos[2], d.z + ": a senha repetida, no fim da ficha")
        avisos(0)
        compare(lugar(pe).y, antes, "sem os avisos, o pé volta para o lugar")
    }

    // ---- Ordem de serviço ----
    // O total e o desconto ficam presos no pé: o corte não os parte e, enquanto a página não rola, eles estão inteiros à vista.
    function test_ordem_data() { return ["1366x768", "1366x697", "1093x614", "1024x600", "1920x1080", "400x800"].map(z => ({tag: z, z: z})) }
    function test_ordem(d) {
        const itens = Array.from({length: 9}, (_, i) => ({id: "i" + i, tipo: i % 2 ? "servico" : "peca", produtoId: i % 2 ? "" : "p" + i, nome: "Item " + (i + 1), descricao: "Item " + (i + 1), quantidade: "2", preco: "150,00", desconto: ""}))
        const calculo = {itens: itens.map(i => ({nome: i.nome, codigo: "0142", total: "300,00", unidade: "UN"})), pecas: "1.500,00", servicos: "1.200,00", desconto: "0,00", total: "2.700,00"}
        Api.respostas.os_abrir = ok({id: "o1", situacao: "aprovada", atrasada: false, historico: [], numero: "12", clienteId: "c", cliente: "Ana", telefone: "", placa: "ABC1234", veiculo: "Fiat", km: "",
                                     defeito: "", diagnostico: "", observacoes: "", previsao: "", descontoTexto: "", mecanicoId: "", acertos: [], caixa: "Caixa 1", criadoEm: "hoje", criadoPor: "Ana",
                                     itens: itens, calculo: calculo})
        Api.respostas.os_calcular = ok(calculo)
        w.abismoLigado = true
        avisos(0)
        abrir("TelaOrdem", {osId: "o1", parte: "pecas"}, d.z)
        passar(200)
        const pagina = findChild(t, "rolagemDaOrdem"), soma = findChild(t, "totalDaOrdem"), pe = findChild(t, "peDaOs")
        const desconto = todos(pe, i => i.entrada !== undefined && i.rotulo === "Desconto")[0]
        compare(soma.text, "R$ 2.700,00")
        const antes = Math.round(lugar(soma).y)
        for (let n = 0; n <= 3; ++n) {
            avisos(n)
            foto("ordem_" + d.z + "_" + n)
            const com = d.z + ", " + n + " avisos" + (pagina.interactive ? ", com a página rolando: " : ": ")
            for (const [i, nome] of [[soma, "o total"], [desconto.entrada, "o desconto"]]) {
                if (pagina.interactive)
                    verify(!defeito(i).startsWith("partido"), com + nome + " " + defeito(i))
                else
                    inteiro(i, com + nome)
            }
        }
        avisos(0)
        compare(Math.round(lugar(soma).y), antes, "sem os avisos, o pé volta para o lugar")
    }

    // Sem itens, o convite e os atalhos de serviço continuam ao alcance da roda.
    function test_ordem_vazia_data() { return ["1366x768", "1280x720", "1366x697"].map(z => ({tag: z, z: z})) }
    function test_ordem_vazia(d) {
        const calculo = {itens: [], pecas: "0,00", servicos: "0,00", desconto: "0,00", total: "0,00"}
        Api.respostas.os_calcular = ok(calculo)
        w.abismoLigado = true
        avisos(0)
        abrir("TelaOrdem", {parte: "pecas"}, d.z)
        passar(200)
        const lista = findChild(t, "listaDeItensDaOs"), soma = findChild(t, "totalDaOrdem")
        verify(!findChild(t, "rolagemDaOrdem").interactive)
        for (let n = 0; n <= 3; ++n) {
            avisos(n)
            foto("ordem_vazia_" + d.z + "_" + n)
            const com = d.z + ", " + n + " avisos: "
            inteiro(soma, com + "o total")
            const x = lista.mapToItem(null, 30, 0).x
            for (const texto of ["Peças e mão de obra"].concat(t.servicosComuns.slice(0, 6).map(s => "+ " + s))) {
                const i = todos(lista, i => i.text === texto && i.font)[0]
                verify(!!i, com + texto)
                for (const para of [240, -240])
                    for (let k = 0; k < 40 && defeito(i) !== ""; ++k) {
                        mouseWheel(raizDaJanela(), x, partida.visto(lista.mapToItem(null, 0, Math.min(20, lista.height / 2)).y), 0, para / 8)
                        wait(16)
                    }
                inteiro(i, com + texto)
            }
            // No fim da rolagem, o último botão todo à vista, sem depender de parar a roda no meio de um passo.
            rolar(lista, x, -240)
            const ultimo = todos(lista, i => i.text === "+ " + t.servicosComuns[5] && i.clicked)[0]
            inteiro(ultimo, com + "último serviço no fim da lista")
        }
        avisos(0)
    }

    // ---- Painel, Pagamentos ----
    // Os três números do alto nunca ficam embaixo das formas, e a última forma se alcança com a roda.
    function test_pagamentos_data() {
        const l = []
        for (const z of ["1366x768", "1024x600", "400x800"])
            for (const formas of [3, 7])
                l.push({tag: z + ", " + formas + " formas", z: z, formas: formas})
        return l
    }
    function test_pagamentos(d) {
        const nomes = ["Dinheiro", "Pix", "Débito", "Crédito", "Crediário", "Cheque", "Convênio"].slice(0, d.formas)
        Api.respostas.painel_pagamentos = ok({total: "128.450,00", vendas: 312, naHora: "98.450,00", naHoraParte: "77%", depois: "30.000,00", depoisParte: "23%",
                                              itens: nomes.map((n, i) => ({nome: n, valor: "1" + i + ".450,00", detalhe: i + 2 + " vendas", parte: 0.9 - i / 10, peso: 0.9 - i / 10}))})
        w.abismoLigado = true
        avisos(0)
        abrir("TelaPainel", {secao: "pagamentos"}, d.z)
        passar(200)
        const texto = (de, nome) => todos(de, i => i.text === nome && i.font && i.visible)[0]
        for (let n = 0; n <= 3; ++n) {
            avisos(n)
            foto("pagamentos_" + d.z + "_" + d.formas + "_" + n)
            const com = d.tag + ", " + n + " avisos: "
            const numeros = texto(t, "Entra depois"), titulo = texto(t, "Formas de pagamento"), ultima = texto(t, d.formas === 3 ? "Cartão de débito" : nomes[nomes.length - 1])
            verify(numeros && titulo && ultima, com + "falta um pedaço da seção")
            let cartao = numeros
            while (cartao && cartao.rotulo !== "Entra depois") cartao = cartao.parent
            const fim = cartao.mapToItem(null, 0, cartao.height).y, comeco = titulo.mapToItem(null, 0, 0).y
            verify(fim <= comeco + 0.5, com + "os números embaixo das formas, " + [Math.round(fim), Math.round(comeco)])
            const f = findChild(t, "rolagemDosPagamentos")
            if (!f) {
                inteiro(ultima, com + "a última forma, numa seção que não rola")
                continue
            }
            const x = f.mapToItem(null, f.width / 2, 0).x
            rolar(f, x, -240)
            verify(defeito(ultima) === "" || defeito(ultima).startsWith("partido"), com + "a última forma fora da vista no fim da rolagem: " + defeito(ultima))
            // O corte não sai do lugar: se ele cai na última forma, um passo de volta da roda a mostra inteira.
            for (let k = 0; k < 2 && defeito(ultima); ++k) {
                mouseWheel(raizDaJanela(), x, f.mapToItem(null, 0, 40).y, 0, 120)
                tryVerify(() => !f.moving && !f.flicking, 3000)
                passar(60)
            }
            inteiro(ultima, com + "a última forma, perto do fim da rolagem")
            rolar(f, x, 240)
        }
        avisos(0)
    }

    // ---- Entrar ----
    // `avisos`: até quantos o nome e a senha cabem sem sair do lugar.
    function test_entrar_data() {
        return [["1920x1080", 1, 3], ["1920x1080", 6, 3], ["1366x768", 1, 2], ["400x800", 1, 3]].map(c => ({tag: c[0] + " " + c[1], z: c[0], quantos: c[1], avisos: c[2]}))
    }
    function test_entrar(d) {
        Api.respostas.usuarios_entrada = ok(gente.slice(0, d.quantos).map((n, i) => ({id: "u" + i, nome: n})))
        w.abismoLigado = true
        avisos(0)
        abrir("TelaEntrar", {}, d.z)
        t.escolher(0)
        passar(400)
        const nome = todos(t, i => i.text === gente[0] && aVista(i))[0].parent, senha = todos(t, i => i.rotulo === "Senha de Ana Souza" && aVista(i))[0]
        verify(senha.entrada.activeFocus)
        const antes = [nome, senha].map(i => lugar(i).y).join()
        const noLugar = () => compare([nome, senha].map(i => lugar(i).y).join(), antes, "o nome e a senha saíram do lugar")
        for (let n = 1; n <= d.avisos; ++n) {
            avisos(n, noLugar)
            foto("entrar_" + d.z + "_" + d.quantos + "_" + n)
            noLugar()
            inteiro(nome, d.z + ", " + n + " avisos: o nome")
            inteiro(senha.entrada, d.z + ", " + n + " avisos: a senha")
            // Quem está acima do corte é visto no mesmo lugar.
            for (const i of [nome, senha])
                if (lugar(i).fim <= partida.corteAgora)
                    compare(lugar(i).visto, lugar(i).y)
        }
        avisos(3)
        inteiro(senha.entrada, d.z + ", 3 avisos: a senha")
        avisos(0)
        tryVerify(() => [nome, senha].map(i => lugar(i).y).join() === antes, 1000, "sem os avisos, tudo volta para o lugar")
    }
"""


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(AQUI.parents[1])
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    if fotos:
        os.makedirs(fotos, exist_ok=True)
    with TemporaryDirectory(prefix="rustinho-023-") as pasta:
        try:
            os.environ["QML_IMPORT_PATH"] = partida_real.compilar(raiz, pasta)
        except partida_real.Inconclusivo as e:
            print(f"INCONCLUSIVO: {e}")
            return 2
        def rodar(casos, escala, fotos=""):
            cena = cortes.cena(CASOS.replace("FOTOS", '"' + fotos + '"', 1)).replace('name: "Cortes024"', 'name: "ComAvisos023"')
            return bancada.rodar(raiz, cena, api=cortes.API, extras=partida_real.TIPOS, casos=["ComAvisos023::" + c for c in casos], escala=escala, tempo=300)
        codigo = rodar(sys.argv[2:], "1", fotos)
        # A janela de 1366×768 no monitor a 125%: a mesma conta, com meio ponto de tela no caminho.
        return codigo or (0 if sys.argv[2:] else rodar([c + ":1093x614" for c in ("test_vender", "test_vender_no_desconto", "test_troco", "test_usuarios")], "1.25"))


if __name__ == "__main__":
    sys.exit(main())
