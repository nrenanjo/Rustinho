#!/usr/bin/env python3
"""As listas abertas se põem em dia sozinhas (24/12: a pílula já acesa deixou de recarregar, e era o único jeito).

A pagar, Cheques, Encomendas, Mais vendidos e o Histórico das Configurações, com a tela aberta e sem ninguém tocar em nada:
- o que mudou em outro caixa aparece em até 20 segundos, e a lista fica na mesma linha em que a pessoa estava;
- sem mudança, nada se refaz; sem resposta do núcleo, a lista fica como estava, sem recado;
- a busca que a pessoa está digitando não é interrompida; fora da vista, a tela não pergunta nada;
- logo depois da troca, por 0,4 s, o clique não vale: a linha embaixo do ponteiro pode ser outra (decisão 2c);
- a pergunta aberta sobre uma linha (Repassar, Desfazer, Chegou, Entregar, Cancelar) continua valendo para aquele registro,
  com o que a pessoa escreveu, mesmo que a linha saia da tela: a lista refeita, ou a janela que encolhe;
- com uma janelinha aberta, a lista espera; fechada, ela se põe em dia;
- o cursor do teclado fica no mesmo botão do mesmo registro, e em registro nenhum se aquele saiu da lista.
Com a senha do gerente digitada para CONSULTAR (o Financeiro, o Histórico), cada leitura dá à consulta mais 15 minutos: a
conferência sozinha não pode ser uma leitura, senão a consulta nunca acaba com a tela parada. Só confere quem lê sem a senha;
com a tela parada 16 minutos, a consulta acabou, e o que era do gerente sai da tela (ConferirConsulta: a pergunta de cada
segundo vai com `semRenovar`). O código também é conferido: cada `EmDia` que pergunta uma leitura do gerente
diz qual é (`acao`), a mesma que o núcleo exige, e uma leitura livre não lê com `pode_ler` (que renova a consulta).
A lista do Google Drive se refaz quando um backup daqui acaba de ir para lá. Ao voltar à parte do Backup, nada é buscado (sem
internet, a busca seguraria a janela): aparecem os backups deste computador, e tocar no Google Drive busca de novo.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_listas_em_dia.py [raiz] [caso...]
"""
import re
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parent / "bancada024")]
import bancada  # noqa: E402
import qml_024_configuracoes as configuracoes  # noqa: E402
import qml_024_cortes as cortes  # noqa: E402

COMUM = """
    // Quem confere de tempos em tempos: o relógio de verdade da tela, só mais rápido.
    function relogio(raizItem, comando) {
        const emDia = todosDe(raizItem, i => i.comando === comando && typeof i.conferir === "function")[0]
        verify(emDia, "EM_DIA: ninguém confere se " + comando + " mudou")
        const r = Array.from(emDia.resources).filter(x => x.objectName === "emDia")[0]
        compare(r.interval, 20000)
        verify(r.repeat)
        return r
    }
    function todosDe(item, achar, lista) {
        lista = lista || []
        if (achar(item)) lista.push(item)
        for (const f of item.children) todosDe(f, achar, lista)
        return lista
    }
    function pedidos(comando) { return Api.chamados.filter(c => c.cmd === comando).length }
    // Deixa passar umas conferências.
    function passarOTempo(r, comando) {
        const antes = pedidos(comando)
        r.interval = 30
        tryVerify(() => pedidos(comando) >= antes + 3, 3000, "não conferiu")
        r.interval = 20000
    }

    // ---- A senha do gerente digitada para consultar ----
    // O núcleo de mentira faz como o de verdade (servico/api.rs, `consulta_aberta` e LIBERACAO; o contrato está no
    // nucleo/src/testes_consulta.rs, em_dia_nao_renova_a_consulta_do_gerente): a senha vale 15 minutos sem uso, e cada leitura
    // (a da lista, ou a `permissao` com "consulta") dá mais 15. A `permissao` sem "consulta" só diz se a pessoa lê sem a senha
    // (é gerente, ou a loja deixou). Com `semRenovar`, a `permissao` e as leituras do Financeiro respondem sem dar mais tempo;
    // nas outras leituras, o núcleo não olha para ele. O relógio do núcleo é de mentira: cada conferência da tela leva 20
    // segundos dele.
    property var gerente: null
    readonly property var financeiro: ["pagar_painel", "cheques_painel"]
    function consultaAberta(semRenovar) {
        if (gerente.livre) return true
        if (gerente.agora >= gerente.ate) return false
        if (!semRenovar) gerente.ate = gerente.agora + 15 * 60000
        return true
    }
    function comSenhaDoGerente(comandos) {
        gerente = {agora: 0, ate: 15 * 60000, livre: false, antes: {permissao: Api.respostas.permissao, estado: w.estado}}
        for (const c of comandos) {
            const ler = Api.respostas[c]
            gerente.antes[c] = ler
            Api.respostas[c] = d => consultaAberta(financeiro.includes(c) && !!d && d.semRenovar === true) ? ler(d) : {ok: false, campo: "gerente", erro: "Só o gerente pode. Peça para o gerente digitar a senha."}
        }
        Api.respostas.permissao = d => ({ok: true, dados: {pode: gerente.livre || (!!(d && d.consulta) && consultaAberta(d.semRenovar === true)), gerente: false}})
        w.estado = {usuario: {id: "u2", nome: "Bia Lima", papel: "vendedor", gerente: false}, loja: "Loja Teste Auto Peças", caixa: "Caixa 1"}
    }
    function semSenhaDoGerente() {
        for (const c of Object.keys(gerente.antes))
            if (c !== "estado") Api.respostas[c] = gerente.antes[c]
        w.estado = gerente.antes.estado
    }
    // A tela parada 16 minutos: 48 conferências, cada uma com 20 segundos a mais no relógio do núcleo. Acabada a consulta, a
    // lista sai da tela e ninguém mais confere: o que se queria ver já aconteceu.
    function telaParada(relogios, comandos) {
        const conferiu = () => Api.chamados.filter(c => comandos.includes(c.cmd) || (c.cmd === "permissao" && !(c.dados && c.dados.consulta))).length
        for (let k = 0; k < 48; ++k) {
            const antes = conferiu()
            gerente.agora += 20000
            if (gerente.agora >= gerente.ate) break
            for (const r of relogios) r.interval = 30
            tryVerify(() => conferiu() > antes, 3000, "não conferiu")
            for (const r of relogios) r.interval = 20000
        }
        verify(gerente.agora >= gerente.ate, "CONSULTA: com a tela parada 16 minutos, a senha do gerente continuou valendo (até o minuto "
               + Math.round(gerente.ate / 60000) + ")")
    }
"""

LISTAS = COMUM + """
    readonly property var onde: ({
        "A pagar": {tela: "TelaFinanceiro", secao: "pagar", comando: "pagar_painel", campo: "parcelas", lista: "listaAPagar", id: "id"},
        "Cheques": {tela: "TelaFinanceiro", secao: "cheques", comando: "cheques_painel", campo: "cheques", lista: "listaDeCheques", id: "id"},
        "Encomendas": {tela: "TelaEstoque", secao: "encomendas", comando: "encomendas_painel", campo: "encomendas", lista: "listaDoEstoque", id: "id"},
        "Mais vendidos": {tela: "TelaEstoque", secao: "vendidos", comando: "estoque_mais_vendidos", campo: "itens", lista: "listaDoEstoque", id: "produtoId"}
    })
    property var gravadas: []
    property bool fora: false
    function preparar(caso) {
        const o = onde[caso], ch = i => ({id: "h" + i, cliente: "Marina Souza", clienteId: "c1", emitente: "Marina Souza", banco: "Itaú", numero: "00" + i, valor: "1.250,00", bomPara: "10/01/2027",
                                         situacao: "carteira", nomeSituacao: "Em carteira", podeDepositar: true, atrasado: false, diasPara: 3, conta: "", situacaoEm: "", observacoes: "", vendaId: ""})
        const modelo = caso === "Cheques" ? [ch(0)] : lote[{"A pagar": "pagar", "Encomendas": "encomendas", "Mais vendidos": "vendidos"}[caso]]
        gravadas = []
        for (let i = 0; i < 40; ++i)
            gravadas.push(Object.assign({}, modelo[i % modelo.length], {[o.id]: "k" + i}))
        const totais = {total: "128.450,00", vencido: "31.200,00", venceHoje: "1.250,00", vence7Dias: "12.450,00", aPedir: 12, pedidas: 48, chegaram: 7, semAviso: 3, dias: 30, lucro: "342.310,00", pecas: 1250,
                        curvaA: 120, curvaB: 90, curvaC: 40, resultados: true, emCarteira: "1.250,00", quantosEmCarteira: 40, bonsAteHoje: "0,00", proximos30Dias: "1.250,00", devolvidos: "0,00"}
        fora = false
        // Antes de cada pergunta sobre um cheque, a tela confere os usos dele (cheques/conferencia.rs, `previa`): aqui, nenhum
        // repetido.
        const usos = id => ({ok: true, dados: {usos: [], versao: "v1", situacao: gravadas.filter(x => x.id === id)[0].situacao, novaConferencia: false}})
        Api.respostas[o.comando] = d => fora ? {ok: false, erro: "Só o gerente pode ver o financeiro."} : d && d.conferirId ? usos(d.conferirId) : ({ok: true, dados: JSON.parse(JSON.stringify(Object.assign({}, totais, {[o.campo]: gravadas})))})
        return o
    }
    function linhas(l) { return Array.from(l.contentItem.children).filter(i => (i.item || i.modelData) !== undefined && i.height > 20).map(i => ({i: i, d: i.item || i.modelData})) }
    function lugares(l, id) {
        const r = {}
        for (const x of linhas(l))
            if (x.i.y + x.i.height > l.contentY && x.i.y < l.contentY + l.height)
                r[x.d[id]] = Math.round(x.i.y - l.contentY)
        return r
    }
    function test_em_dia_data() {
        const r = []
        for (const k of Object.keys(onde))
            for (const z of ["1280x760", "400x800"])
                r.push({tag: k + " " + z, caso: k, z: z})
        return r
    }
    function test_em_dia(d) {
        const o = preparar(d.caso)
        abrir(o.tela, {secao: o.secao}, d.z)
        // A janela muda de tamanho um pouco depois (no computador ocupado, até depois da espera do `abrir`), e com o topo mudando
        // de lugar a lista volta ao começo: a pessoa só rola com a tela pronta.
        tryCompare(Tema, "largura", Number(d.z.split("x")[0]))
        wait(200)
        const l = todos(t, i => i.objectName === o.lista && aVista(i))[0], r = relogio(t, o.comando)
        compare(l.count, 40)
        verify(r.running, "a tela à vista não confere")
        l.positionViewAtIndex(20, ListView.Beginning)
        l.contentY += 15
        wait(100)
        const antes = lugares(l, o.id), chave = Object.keys(antes)[0], mesmo = linhas(l)[0].i
        verify(l.contentY > l.originY + 100)

        // Sem mudança, ninguém se refaz: as linhas são as mesmas.
        passarOTempo(r, o.comando)
        verify(linhas(l).some(x => x.i === mesmo), "REFEZ a lista sem nada ter mudado")

        // Sem resposta, fica como estava, e sem recado.
        w.avisosDoAbismo.esvaziar() // o que a prova de antes deixou
        fora = true
        passarOTempo(r, o.comando)
        compare(l.count, 40, "a lista sumiu")
        verify(!w.avisosDoAbismo.ativo, "RECADO que ninguém pediu")
        fora = false

        // Em outro caixa: uma linha nova no começo, e uma do começo saiu.
        gravadas = [Object.assign({}, gravadas[0], {[o.id]: "nova"})].concat(gravadas.filter(x => x[o.id] !== "k3"), [Object.assign({}, gravadas[1], {[o.id]: "ultima"})])
        passarOTempo(r, o.comando)
        compare(l.count, 41, "EM_DIA: a mudança do outro caixa não apareceu")
        l.forceLayout()
        const agora = lugares(l, o.id)
        for (const k of Object.keys(antes))
            verify(Math.abs(agora[k] - antes[k]) <= 1, "LUGAR: a linha " + k + " foi de " + antes[k] + " para " + agora[k])

        // Por 0,4 s o clique não vale, e depois volta a valer.
        const cobre = todosDe(l, i => i.acceptedButtons === Qt.AllButtons && i.pressedButtons !== undefined && i.parent === l && i.z === 10)[0]
        verify(cobre, "nada segura o clique")
        gravadas = gravadas.slice(1)
        r.interval = 30
        tryVerify(() => l.count === 40, 3000)
        r.interval = 20000
        verify(cobre.visible, "CLIQUE: a linha trocada aceita o clique de quem mirava na outra")
        compare([Math.round(cobre.width), Math.round(cobre.height)].join(), [Math.round(l.width), Math.round(l.height)].join())
        tryVerify(() => !cobre.visible, 1000, "o clique não voltou a valer")

        // Fora da vista, não pergunta nada; de volta, está em dia na hora.
        w.abrir("TelaRascunhos", {})
        tryVerify(() => !r.running, 2000, "confere com a tela escondida")
        gravadas = gravadas.slice(0, 39)
        w.voltar()
        tryVerify(() => l.count === 39, 2000, "VOLTA: a lista não se pôs em dia")
        verify(r.running)
    }
    // A senha do gerente digitada para quem não é gerente ver o Financeiro: com a tela parada, a conferência não a deixa valendo.
    function test_consulta_do_gerente_data() { return [{tag: "A pagar"}, {tag: "Cheques"}] }
    function test_consulta_do_gerente(d) {
        const o = preparar(d.tag)
        comSenhaDoGerente([o.comando])
        try {
            abrir(o.tela, {secao: o.secao}, "1280x760")
            tryCompare(Tema, "largura", 1280)
            const l = todos(t, i => i.objectName === o.lista && aVista(i))[0], r = relogio(t, o.comando)
            compare(l.count, 40, "com a senha do gerente, a lista não apareceu")
            w.avisosDoAbismo.esvaziar() // o que a prova de antes deixou
            verify(r.running, "a tela à vista não confere")
            telaParada([r], [o.comando])
            tryCompare(l, "count", 0, 4000, "CONSULTA: acabada a senha do gerente, a lista continuou na tela")
            verify(!w.avisosDoAbismo.ativo, "RECADO que ninguém pediu")
            // Quem lê sem a senha (a loja deixou o Financeiro para todos) vê a lista em dia, sozinha.
            gerente.livre = true
            abrir(o.tela, {secao: o.secao}, "1280x760")
            const livre = todos(t, i => i.objectName === o.lista && aVista(i))[0], s = relogio(t, o.comando)
            compare(livre.count, 40)
            gravadas = gravadas.slice(1)
            passarOTempo(s, o.comando)
            compare(livre.count, 39, "EM_DIA: quem lê sem a senha não viu a mudança do outro caixa")
        } finally {
            semSenhaDoGerente()
        }
    }

    // O clique de quem já vê a tela parada: enquanto um recado entra ou sai, as telas mudam de lugar, e o programa descarta o
    // clique de propósito (N6: Main.cliqueDescartado). O recado de um teste ainda saía no seguinte: aqui ele sai antes.
    // Parada de verdade: umas vezes seguidas no mesmo lugar, com o pé da lista dentro da janela. Trocando de tamanho, os quadros
    // demoram no computador ocupado, a lista ainda tem a altura de antes, e uma linha "à vista" ficava fora da janela.
    // O laço é próprio: o `tryVerify` pergunta de novo depois do "sim", e a conta das vezes seguidas recomeçava.
    function parada(l) {
        const recado = todos(w.contentItem, i => typeof i.enfileirar === "function" && i.ativo !== undefined)[0]
        while (recado.ativo) recado.sair("teste")
        tryVerify(() => Tema.largura === w.width && Tema.altura === w.height && !w.descartandoClique, 3000, "as telas não pararam")
        let antes = "", iguais = 0
        for (const ate = Date.now() + 15000; iguais < 5 && Date.now() < ate; ) {
            waitForRendering(l, 100)
            const agora = [t.height, l.height, l.contentY].concat(textos(t).map(i => { const c = caixa(i); return Math.round(c.x) + "," + Math.round(c.y) })).join(";")
            iguais = agora === antes && l.mapToItem(null, 0, l.height).y <= w.height + 1 && !w.descartandoClique ? iguais + 1 : 0
            antes = agora
        }
        verify(iguais >= 5, "a tela não para")
    }
    function clicar(i) {
        tryVerify(() => !w.descartandoClique, 3000, "as telas não pararam")
        mouseClick(i)
    }

    // ---- A pergunta aberta sobre uma linha ----
    function janelinha() { const j = ServicosDaTela.janelinhasAbertas; return j.length ? j[j.length - 1] : null }
    function linhaDe(l, id) {
        for (let n = 0; n < l.count; ++n) {
            const i = l.itemAtIndex(n)
            if (i && (i.item || i.modelData).id === id) return i
        }
        return null
    }
    function test_pergunta_aberta_data() {
        const perguntas = {
            "Repassar": {caso: "Cheques", situacao: "carteira", pedido: "cheque_repassar", escrever: "Fornecedor"},
            "Desfazer a devolução": {caso: "Cheques", situacao: "devolvido", botao: "Desfazer", pedido: "cheque_desfazer"},
            "Devolver à carteira": {caso: "Cheques", situacao: "depositado", botao: "Desfazer", pedido: "cheque_desfazer"},
            "Chegou": {caso: "Encomendas", situacao: "pedida", pedido: "encomenda_chegou"},
            "Entregar": {caso: "Encomendas", situacao: "chegou", pedido: "encomenda_entregar"},
            "Cancelar encomenda": {caso: "Encomendas", situacao: "aberta", pedido: "encomenda_cancelar", escrever: "Desistiu"}
        }
        const r = []
        for (const k of Object.keys(perguntas))
            for (const como of ["outro caixa", "a lista se refaz", "a janela encolhe"])
                r.push(Object.assign({tag: k + ", " + como, confirmar: k, como: como}, perguntas[k]))
        return r
    }
    function test_pergunta_aberta(d) {
        const o = preparar(d.caso), feitos = []
        gravadas = gravadas.map(x => Object.assign({}, x, {situacao: d.situacao, podeEntregar: true, podeVender: false}))
        Api.respostas[d.pedido] = x => { feitos.push(x); return {ok: true, dados: {}} }
        abrir(o.tela, {secao: o.secao}, "1280x1400")
        const l = todos(t, i => i.objectName === o.lista && aVista(i))[0], r = relogio(t, o.comando)
        parada(l)
        const secao = todos(t, i => i.linhaEscolhida !== undefined && typeof i.carregar === "function")[0]
        // A última linha inteira à vista, com os botões dela. Pela lista, e não pelos filhos dela: a linha que ainda nasce, para
        // depois do pé, passa um instante no começo de tudo.
        let n = 0
        while (l.itemAtIndex(n + 1) && l.itemAtIndex(n + 1).y + l.itemAtIndex(n + 1).height <= l.contentY + l.height) ++n
        verify(n > 5, "poucas linhas à vista: " + n)
        const alvo = l.itemAtIndex(n), id = (alvo.item || alvo.modelData).id
        const entregarComSaldo = d.confirmar === "Entregar" && alvo.modelData.pagamento === "falta" && alvo.modelData.clienteId
        secao.linhaEscolhida = id
        parada(l)
        const botao = todos(alvo, i => i.text === (d.botao || d.confirmar) && typeof i.clicked === "function" && aVista(i))[0]
        verify(botao, "sem o botão")
        verify(botao.mapToItem(null, 0, botao.height).y <= w.height, "o botão está fora da janela")
        clicar(botao)
        tryVerify(() => janelinha() !== null && janelinha().opened, 2000, "a pergunta não abriu")
        wait(300)
        for (const letra of d.escrever || "") keyClick(letra)
        const pergunta = janelinha(), antes = l.count
        gravadas = [Object.assign({}, gravadas[0], {id: "nova"})].concat(gravadas)
        if (d.como === "outro caixa") {
            // Com a pergunta aberta, ninguém confere nem troca as linhas.
            const pedidosAntes = pedidos(o.comando)
            r.interval = 30
            wait(300)
            r.interval = 20000
            compare(pedidos(o.comando), pedidosAntes, "conferiu com a pergunta aberta")
            compare(l.count, antes)
        } else if (d.como === "a lista se refaz") {
            secao.carregar()
            tryCompare(l, "count", antes + 1)
        } else {
            w.width = 1280; w.height = 560
            tryCompare(Tema, "altura", 560)
            tryVerify(() => linhaDe(l, id) === null, 2000, "a linha continua criada: a prova não prova nada")
        }
        wait(200)
        verify(janelinha() === pergunta && pergunta.opened, "a pergunta fechou sozinha")
        if (entregarComSaldo)
            verify(todos(pergunta.contentItem, i => i.text === "Receber antes" && typeof i.clicked === "function").length === 1)
        const texto = entregarComSaldo ? "Entregar mesmo assim" : d.confirmar
        const confirmar = todos(pergunta.contentItem, i => i.text === texto && typeof i.clicked === "function")[0]
        verify(confirmar, "sem o botão de confirmar")
        clicar(confirmar)
        tryVerify(() => feitos.length > 0, 1500, "PERGUNTA: o botão não fez nada")
        compare(feitos.length, 1)
        compare(feitos[0].id, id, "PERGUNTA: valeu para outro registro")
        if (d.escrever)
            compare(feitos[0].motivo, d.escrever, "PERGUNTA: o que foi escrito se perdeu")
        tryVerify(() => janelinha() === null, 2000, "a pergunta não fechou")
        tryCompare(l, "count", antes + 1)
    }
    // A pessoa desiste da pergunta: a lista, que esperava, se põe em dia.
    function test_pergunta_fechada() {
        const o = preparar("Cheques")
        abrir(o.tela, {secao: o.secao}, "1280x760")
        const l = todos(t, i => i.objectName === o.lista && aVista(i))[0], r = relogio(t, o.comando)
        parada(l)
        clicar(todos(l.itemAtIndex(1), i => i.text === "Depositar" && typeof i.clicked === "function")[0])
        tryVerify(() => janelinha() !== null && janelinha().opened, 2000)
        gravadas = gravadas.slice(1)
        r.interval = 30
        wait(300)
        compare(l.count, 40, "trocou as linhas com a janelinha aberta")
        janelinha().close()
        tryCompare(l, "count", 39, 2000, "fechada a janelinha, a lista não se pôs em dia")
        r.interval = 20000
    }

    // ---- O cursor do teclado ----
    // Em que registro, e em que botão, está o cursor.
    function cursor(l) {
        for (const x of linhas(l)) {
            const b = todos(x.i, i => i.activeFocus && i !== x.i)
            if (b.length || x.i.activeFocus)
                return x.d.id + ":" + b.map(i => i.text).join()
        }
        return ""
    }
    function test_cursor_data() {
        const r = []
        for (const z of ["1280x760", "400x800"])
            for (const [caso, botao] of [["Encomendas", ""], ["Encomendas", "Chegou"], ["Cheques", "Depositar"], ["A pagar", "Pagar"]])
                r.push({tag: caso + " " + (botao || "a linha") + " " + z, caso: caso, botao: botao, z: z})
        return r
    }
    function test_cursor(d) {
        const o = preparar(d.caso)
        gravadas = gravadas.map(x => Object.assign({}, x, {situacao: {"Encomendas": "pedida", "Cheques": "carteira", "A pagar": "aberta"}[d.caso]}))
        abrir(o.tela, {secao: o.secao}, d.z)
        tryCompare(Tema, "largura", Number(d.z.split("x")[0]))
        wait(200)
        const l = todos(t, i => i.objectName === o.lista && aVista(i))[0], r = relogio(t, o.comando)
        l.positionViewAtIndex(20, ListView.Beginning)
        wait(100)
        const linha = l.itemAtIndex(21), alvo = d.botao === "" ? linha : todos(linha, i => i.text === d.botao && typeof i.clicked === "function" && aVista(i))[0]
        verify(alvo, "sem o botão " + d.botao)
        alvo.forceActiveFocus(Qt.TabFocusReason)
        const antes = cursor(l), secao = todos(t, i => i.linhaEscolhida !== undefined && typeof i.carregar === "function")[0]
        compare(antes, "k21:" + d.botao)
        const escolhida = secao ? secao.linhaEscolhida : "", y = lugares(l, "id").k21
        // Em outro caixa: uma linha nova no começo.
        gravadas = [Object.assign({}, gravadas[0], {id: "nova"})].concat(gravadas)
        passarOTempo(r, o.comando)
        compare(l.count, 41)
        compare(cursor(l), antes, "CURSOR: foi para outro registro")
        compare(secao ? secao.linhaEscolhida : "", escolhida, "CURSOR: outra linha se deu por escolhida")
        compare(lugares(l, "id").k21, y, "CURSOR: a lista andou")
        if (d.botao !== "") {
            const vezes = [], b = w.activeFocusItem
            b.clicked.connect(() => vezes.push(1))
            tryVerify(() => !todosDe(l, i => i.acceptedButtons === Qt.AllButtons && i.pressedButtons !== undefined && i.parent === l && i.z === 10)[0].visible, 1000)
            keyClick(Qt.Key_Space)
            compare(vezes.length, 1, "CURSOR: o botão não responde ao teclado")
            if (janelinha()) {
                janelinha().close()
                tryVerify(() => janelinha() === null, 2000)
                wait(300)
                alvoDeNovo(l, "k21", d.botao).forceActiveFocus(Qt.TabFocusReason)
            }
        }
        // O registro saiu da lista: o cursor não fica em outro.
        if (cursor(l) === "")
            return
        gravadas = gravadas.filter(x => x.id !== "k21")
        passarOTempo(r, o.comando)
        compare(l.count, 40)
        compare(cursor(l), "", "CURSOR: num registro que não é o dele")
    }
    function alvoDeNovo(l, id, texto) { return todos(linhaDe(l, id), i => i.text === texto && typeof i.clicked === "function")[0] }
    // Quem está digitando na busca não é interrompido: a letra ainda não procurada fica, e o cursor também.
    function test_digitando() {
        const o = preparar("Mais vendidos")
        abrir(o.tela, {secao: o.secao}, "400x800")
        const r = relogio(t, o.comando), busca = todos(t, i => i.entrada !== undefined && i.dica !== undefined && i.dica.startsWith("Procurar") && aVista(i))[0]
        busca.focar()
        tryVerify(() => busca.entrada.activeFocus, 1000)
        r.interval = 20
        for (const letra of "pastilha") {
            gravadas = gravadas.slice(1)
            keyClick(letra)
            wait(30)
        }
        r.interval = 20000
        compare(busca.texto, "pastilha", "BUSCA: uma letra se perdeu")
        tryVerify(() => busca.entrada.activeFocus, 1000, "o cursor saiu da busca")
        tryVerify(() => Api.chamados.filter(c => c.cmd === o.comando).pop().dados.texto === "pastilha", 2000)
    }
"""

CONFIGURACOES = COMUM + """
    // O Histórico: o que a loja faz aparece na lista aberta.
    function test_historico() {
        const registro = i => ({quando: "24/12/2026 10:" + (10 + i % 50), usuario: "Ana", caixa: "Caixa 2", descricao: "vendeu a peça " + i, detalhes: [], entidade: "venda", entidadeId: "v" + i})
        let feitos = [0, 1, 2].map(registro), trocas = {caixas: [], encerradas: []}
        Api.respostas.auditoria_listar = () => ({ok: true, dados: copia(feitos)})
        Api.respostas.troca_historico = () => ({ok: true, dados: copia(trocas)})
        n.backup.drive = false
        abrir("historico")
        tryCompare(t, "secao", "historico")
        const r = relogio(t, "auditoria_listar"), s = relogio(t, "troca_historico")
        verify(r.running && s.running)
        compare(t.auditoria.length, 3)
        feitos = [registro(7)].concat(feitos)
        passarOTempo(r, "auditoria_listar")
        compare(t.auditoria.length, 4, "EM_DIA: o que foi feito em outro caixa não apareceu no Histórico")
        verify(naTela(i => i.text !== undefined && String(i.text).indexOf("vendeu a peça 7") >= 0), "a linha nova não está na tela")
        trocas = {caixas: [], encerradas: [{oQue: "Venda 9", lado: "recebida", caixa: "Caixa 2", textoMotivo: "faltou", criadoEm: "24/12", estado: "resolvida", encerradaEm: "24/12", tentativas: 0}]}
        passarOTempo(s, "troca_historico")
        compare(t.historicoTroca.encerradas.length, 1, "EM_DIA: a troca encerrada não apareceu")
        // Em outra parte das Configurações, ninguém pergunta.
        t.secao = "loja"
        tryVerify(() => !r.running && !s.running, 1000)
        compare(avisos(), "")
    }

    // O Histórico aberto com a senha do gerente (Configurações › Simultaneidade): com a tela parada, a senha não fica valendo.
    function test_historico_com_a_senha_do_gerente() {
        const registro = i => ({quando: "24/12/2026 10:" + (10 + i % 50), usuario: "Ana", caixa: "Caixa 2", descricao: "vendeu a peça " + i, detalhes: [], entidade: "venda", entidadeId: "v" + i})
        Api.respostas.auditoria_listar = () => ({ok: true, dados: [0, 1, 2].map(registro)})
        Api.respostas.troca_historico = () => ({ok: true, dados: {caixas: [], encerradas: []}})
        n.gerente = false
        n.backup.drive = false
        comSenhaDoGerente(["auditoria_listar", "troca_historico"])
        abrir("historico")
        tryCompare(t, "secao", "historico")
        compare(t.auditoria.length, 3, "com a senha do gerente, o Histórico não apareceu")
        const r = relogio(t, "auditoria_listar"), s = relogio(t, "troca_historico")
        verify(r.running && s.running)
        telaParada([r, s], ["auditoria_listar", "troca_historico"])
        // Acabada a consulta, o Histórico sai da tela sozinho, sem esperar que alguém mexa nela.
        const lidos = pedidos("auditoria_listar") + pedidos("troca_historico")
        tryVerify(() => pilha().currentItem !== t || t.secao !== "historico" && t.auditoria.length === 0 && t.historicoTroca === null,
                  4000, "CONSULTA: acabada a senha do gerente, o Histórico continuou na tela")
        compare(pedidos("auditoria_listar") + pedidos("troca_historico"), lidos, "CONSULTA: leu o Histórico depois de a senha acabar")
    }

    // A lista do Google Drive.
    function comDrive() {
        const c = i => ({nome: "rustinho-" + i, caminho: "", quando: "2" + i + "/12/2026 18:00", caixa: "caixa1", tamanho: 4096, temSenha: false, antes: false, nuvem: true})
        n.backup = Object.assign(n.backup, {rclone: true, drive: true, driveNaVersao: true, nuvem: true, protecao: null})
        n.naNuvem = [c(1)]
        n.semInternet = false
        Api.respostas.backup_nuvem_lista = () => n.semInternet ? {ok: false, erro: "Sem internet agora."} : {ok: true, dados: copia(n.naNuvem)}
        abrir("backup")
        const b = procurar(t, i => i.buscarNuvem !== undefined)
        b.buscarNuvem()
        tryCompare(b, "buscandoNuvem", false)
        compare(b.onde + b.nuvem.length, "nuvem1")
        n.outra = c(2)
        return b
    }
    function test_drive_depois_do_backup() {
        const b = comDrive()
        n.backup.ocupado = true
        b.carregar()
        n.naNuvem = [n.outra].concat(n.naNuvem)
        n.backup.ocupado = false
        tryVerify(() => avisos().indexOf("Backup feito e conferido.") >= 0, 4000)
        tryVerify(() => b.nuvem.length === 2, 1000, "DRIVE: o backup que acabou de ir para lá não está na lista")
        compare(b.onde, "nuvem")
    }
    function test_drive_ao_voltar() {
        const b = comDrive()
        n.backup.lista = [n.outra]
        // Com um ajuste por salvar, a parte do Backup continua montada enquanto a pessoa olha outra.
        editar("Horário do backup", "19:00")
        t.secao = "loja"
        tryVerify(() => !b.visible, 1000)
        n.naNuvem = [n.outra].concat(n.naNuvem)
        // De volta, a internet não é procurada: sem ela, a janela ficaria parada só por a pessoa voltar. À vista, os deste computador.
        const antes = avisos(), buscas = pedidos("backup_nuvem_lista")
        t.secao = "backup"
        tryVerify(() => b.visible, 1000)
        wait(200)
        compare(pedidos("backup_nuvem_lista"), buscas, "DRIVE: voltar à tela foi buscar na internet")
        compare(b.onde + b.b.lista.length + avisos(), "computador1" + antes, "DRIVE: de volta ao Backup, a lista é a de antes")
        compare(campo("Horário do backup").texto, "19:00")
        // Tocar no Google Drive busca de novo.
        const pilulas = todosDe(t, i => i.nome === "Onde o backup está guardado")[0]
        pilulas.escolhido("nuvem")
        tryVerify(() => b.onde === "nuvem" && b.nuvem.length === 2, 2000, "DRIVE: tocar no Google Drive não trouxe a lista de agora")
    }
"""


def conferir_o_codigo(raiz):
    """Cada `EmDia` das telas, conferido com o núcleo. Um comando `ConsultaDoGerente("a")` pede `acao: "a"` no `EmDia` (sem ela,
    a conferência sozinha renovaria a senha do gerente digitada para consultar); um comando de leitura livre não pode ler com
    `pode_ler` (que também a renova). Devolve a lista do que está errado."""
    classes, corpos = {}, {}
    for f in sorted((raiz / "nucleo/src").rglob("*.rs")):
        texto = f.read_text(encoding="utf-8")
        for m in re.finditer(r'Comando \{ nome: "(\w+)", classe: Classe::(\w+)(?:\("(\w+)"\))?, funcao: (\w+) \}', texto):
            classes[m[1]] = (m[2], m[3])
            corpo = re.search(r"\n(\s*)fn " + m[4] + r"\(.*?\n\1\}\n", texto, re.S)
            corpos[m[1]] = corpo[0] if corpo else None
        if f.name == "api.rs":
            for m in re.finditer(r'\("(\w+)", Classe::(\w+)(?:\("(\w+)"\))?\)', texto):
                classes.setdefault(m[1], (m[2], m[3]))
    erros, vistos = [], 0
    for f in sorted((raiz / "app/qml").glob("*.qml")):
        texto = f.read_text(encoding="utf-8")
        for m in re.finditer(r"\bEmDia \{", texto):
            fundo, i = 0, m.end() - 1
            while True:
                fundo += {"{": 1, "}": -1}.get(texto[i], 0)
                if fundo == 0:
                    break
                i += 1
            bloco, linha = texto[m.start():i], texto.count("\n", 0, m.start()) + 1
            onde = f"{f.name}:{linha}"
            comando = re.search(r'\n\s*comando: "(\w+)"', bloco)
            acao = re.search(r'\n\s*acao: "(\w+)"', bloco)
            vistos += 1
            if not comando:
                erros.append(f"{onde}: o EmDia não diz, com um texto, o comando que confere")
                continue
            classe = classes.get(comando[1])
            if not classe:
                erros.append(f"{onde}: o comando {comando[1]} não está no núcleo")
            elif classe[0] in ("ConsultaDoGerente", "Gerente"):
                if not acao or acao[1] != classe[1]:
                    erros.append(f"{onde}: {comando[1]} é leitura do gerente ({classe[1]}), e o EmDia tem acao: "
                                 f"{acao[1] if acao else 'nenhuma'}; com a senha digitada para consultar, ele a renovaria sozinho")
            elif corpos.get(comando[1]) is None or "pode_ler(" in corpos[comando[1]]:
                erros.append(f"{onde}: não achei a função de {comando[1]}, ou ela lê com pode_ler (renova a senha do gerente)")
    if vistos < 6:
        erros.append(f"só {vistos} EmDia nas telas (eram 6): a conferência do código não os achou")
    return erros


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    casos = sys.argv[2:]
    codigo = 0
    if erros := conferir_o_codigo(raiz):
        print("\n".join("✘ CODIGO: " + e for e in erros))
        codigo = 1
    else:
        print("✔ cada EmDia que lê o que é do gerente diz a parte dele (acao), e nenhum renova a senha do gerente sozinho")
    if a := [c for c in casos if "function " + c.split(":")[0] + "(" in LISTAS] or not casos:
        # As gravações do gerente passam pelo `comResumo` do Api.
        api = cortes.API.rstrip()[:-1] + "    function comResumo(cmd, dados) { return dados }\n}\n"
        codigo |= bancada.rodar(raiz, cortes.cena(LISTAS), api=api, casos=["Cortes024::" + c for c in a] if casos else ())
    if a := [c for c in casos if "function " + c.split(":")[0] + "(" in CONFIGURACOES] or not casos:
        cena = configuracoes.CENA
        cena = cena[:cena.index("    // ------", cena.index("function disse("))] + CONFIGURACOES + "\n}\n"
        codigo |= bancada.rodar(raiz, cena, api=configuracoes.API, extras={"Sistema": configuracoes.SISTEMA},
                                casos=["Configuracoes024::" + c for c in a] if casos else ())
    raise SystemExit(codigo)
