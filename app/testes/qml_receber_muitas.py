#!/usr/bin/env python3
"""O Receber com qualquer quantidade de parcelas (dívida da componentes-sobras, 24/12).

A lista cria só as linhas à vista e mais um pouco, com 30 parcelas ou com 1.500, e ninguém sente:
- a tela abre e rola igual, e cada linha já nasce com a altura certa (subindo a lista, nada pula);
- a barra arrastada até o fim, a tecla Fim e a roda chegam ao último pagamento, inteiro; do fim, a barra volta ao começo;
- estreitar a janela, receber uma parcela ou mostrar as pagas não tira a pessoa do lugar;
- o Tab passa de linha em linha, também pelas que ainda não existiam;
- a pergunta aberta sobre uma parcela ou um pagamento (Tirar, Estornar) continua valendo se a janela encolhe e a linha sai da tela;
- o número da parcela ("2/14") aparece sempre, com qualquer descrição, e o "R$" nunca se separa do valor no alto da conta;
- a janelinha do pagamento, com 1.500 parcelas para quitar, também não cria uma linha para cada.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_receber_muitas.py [raiz] [caso...]
     Com --medir, mostra as linhas criadas e os tempos com 30, 300 e 1.500 parcelas (não aprova nem reprova o tempo).
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import bancada  # noqa: E402
import qml_024_cortes as cortes  # noqa: E402

CASOS = """
    property var parcelas_: []
    property var pagamentos_: []
    // Parcelas de alturas diferentes: descrições curtas e compridas, com e sem juros, pagas em parte, vencidas e em aberto.
    function parcelas(n) {
        const r = []
        for (let i = 0; i < n; ++i)
            r.push(Object.assign({}, lote.parcelas[i % 14], {id: "k" + i, vendaId: "v" + i, parcela: (i + 1) + "/" + n, juros: i % 4 ? "" : "38,20",
                                                             situacao: i % 5 ? lote.parcelas[i % 14].situacao : "aberta"}))
        return r
    }
    function pagamentos(n) {
        const r = []
        for (let i = 0; i < n; ++i)
            r.push(Object.assign({}, lote.recebimentos[i % 3], {id: "r" + i, numero: i}))
        return r
    }
    property var _antes: null
    function conta(n, m, tamanho) {
        cheio = true
        Tema.oculto = false
        parcelas_ = parcelas(n)
        pagamentos_ = pagamentos(m)
        // A janela é compartilhada entre casos. A visita anterior pode encerrar a busca.
        Api.respostas.lembranca_ler = {ok:true, dados:{de:"u1", estado:null}}
        Api.respostas.lembranca_guardar = d => ({ok:true, dados:{apagado:d.estado === null}})
        if (!_antes)
            _antes = Api.respostas.receber_cliente
        Api.respostas.receber_cliente = d => {
            const r = _antes()
            r.dados.clienteId = d.id
            r.dados.parcelas = d.todas ? parcelas_ : parcelas_.filter(p => p.situacao !== "paga")
            r.dados.recebimentos = pagamentos_
            return r
        }
        Api.respostas.receber_calcular = d => ({ok: true, dados: {saldo: "12.450,00", jurosSugerido: "0,00", juros: "0,00", desconto: "0,00", total: "12.450,00", recebido: "12.450,00", troco: "0,00",
            continuaDevendo: "0,00", cheques: null, erro: "", abates: parcelas_.map(p => ({contaId: p.id, descricao: p.descricao, parcela: p.parcela, vencimento: p.vencimento, valor: p.valor, resta: "0,00"}))}})
        abrir("TelaReceber", {}, tamanho)
        t.abrirCliente("c0")
        waitForRendering(lista_())
        // Na janela baixa, a tela inteira também rola: a lista fica à vista.
        const pagina = findChild(t, "rolagemDaTelaReceber")
        pagina.contentY = Math.max(0, pagina.contentHeight - pagina.height)
        wait(50)
        return lista_()
    }
    function lista_() { return findChild(t, t.pagamentos ? "listaDePagamentos" : "listaDeParcelas") }
    function verPagamentos() {
        t.verPagamentos(true)
        wait(150)
        return lista_()
    }
    // Fora a que ainda está nascendo, depois do que está à vista (o Qt põe na lista antes de ela ter o que mostrar).
    function linhas() { return Array.from(lista_().contentItem.children).filter(i => i.modelData !== undefined && i.item !== null || i.item !== undefined && i.marcar !== undefined) }
    function dado(i) { return i.modelData !== undefined ? i.modelData : i.item }
    function linha(id) { return linhas().filter(i => dado(i).id === id)[0] || null }
    function barra() { return lista_().children.filter(i => i.position !== undefined && i.size !== undefined && i.orientation === Qt.Vertical)[0] }
    // Onde a linha está, contada do alto da lista.
    function lugar(id) { const i = linha(id); return i ? Math.round(i.y - lista_().contentY) : "não existe" }
    // A primeira linha que começa à vista: é dela para baixo que a pessoa está lendo. Na lista mais baixa que uma linha, a que aparece.
    // A que acabou de nascer e a lista ainda não pôs no lugar não conta.
    function primeira() {
        const l = lista_(), vistas = linhas().filter(i => (i.index === undefined || l.itemAtIndex(i.index) === i) && i.y + i.height > l.contentY && i.y < l.contentY + l.height).sort((a, b) => a.y - b.y)
        const i = vistas.filter(i => i.y >= l.contentY - 0.5)[0] || vistas[0]
        return dado(i).id
    }
    // A última linha da conta, inteira à vista, sem nada depois dela que não se alcance.
    function conferirFim(oque) {
        const l = lista_(), id = t.pagamentos ? pagamentos_[pagamentos_.length - 1].id : parcelas_[parcelas_.length - 1].id
        const u = linha(id)
        verify(!!u, oque + ": a última linha (" + id + ") não chegou; no fim está " + linhas().map(i => dado(i).id || "título"))
        const y = u.y - l.contentY
        // A linha mais alta que a lista, da janela mínima, mostra o pé dela.
        verify((y >= -0.5 || u.height > l.height) && y + u.height <= l.height + 0.5, oque + ": a última linha está de " + y + " a " + (y + u.height) + " em " + l.height)
        verify(l.originY + l.contentHeight - l.contentY - l.height <= 1.5, oque + ": ainda falta rolar " + (l.originY + l.contentHeight - l.contentY - l.height))
        verify(y + u.height >= l.height - 40, oque + ": sobrou um vazio embaixo da última linha")
    }
    // Arrasta a barra com o mouse, de onde ela está até `ate` (de 0 a 1, ou além da ponta).
    // `passos` 1: de uma vez só, como quem joga a barra para o fim.
    function arrastarBarra(ate, passos = 6) {
        tryVerify(() => !w.descartandoCliqueNoMovimento && !w.descidaAnimando, 2000,
                  "a janela não parou para arrastar a barra")
        const b = barra(), x = b.width / 2, y = Math.max(1, Math.min(b.height - 2, (b.position + b.size / 2) * b.height)), fim = ate * b.height
        mousePress(b, x, y)
        verify(b.pressed, "a barra não pegou o mouse para " + ate + " em " + b.mapToItem(null, x, y)
               + " barra " + b.width + "x" + b.height + " posição " + b.position + " tamanho " + b.size
               + " visível " + b.visible + " ativa " + b.enabled + " descarte " + w.descartandoClique)
        for (let k = 1; k <= passos; ++k) {
            mouseMove(b, x, y + (fim - y) * k / passos)
            wait(16)
        }
        wait(60)
        mouseRelease(b, x, fim)
        wait(60)
    }

    // Joga a barra até a ponta e solta no mesmo instante: o último movimento dela é o de soltar.
    function jogarBarra(ate) {
        tryVerify(() => !w.descartandoCliqueNoMovimento && !w.descidaAnimando, 2000, "a janela não parou para jogar a barra")
        const b = barra(), x = b.width / 2, y = Math.max(1, Math.min(b.height - 2, (b.position + b.size / 2) * b.height))
        mousePress(b, x, y)
        mouseMove(b, x, ate * b.height)
        mouseRelease(b, x, ate * b.height)
        wait(60)
    }
    function test_soltar_no_fim_data() {
        return [["400x800", 30], ["340x580", 30], ["400x800", 1500], ["1366x768", 300]].map(([z, n]) => ({tag: z + " " + n, z: z, n: n}))
    }
    function test_soltar_no_fim(d) {
        const l = conta(d.n, 0, d.z)
        for (let k = 0; k < 3; ++k) {
            jogarBarra(1.3)
            conferirFim("BARRA solta " + k)
            jogarBarra(-0.3)
            compare(primeira(), "k0", "BARRA solta em cima")
        }
        // Apertar a barra sem a mover não leva a lista a lugar nenhum. (Na comprida, um ponto da barra vale várias linhas, e o
        // próprio Qt já acerta a posição no ponto.)
        if (d.n > 30)
            return
        l.contentY = l.originY + 10
        wait(60)
        const onde = () => l.contentY - l.originY, y = onde(), b = barra(), meio = (b.position + b.size / 2) * b.height
        mousePress(b, b.width / 2, meio)
        mouseRelease(b, b.width / 2, meio)
        wait(60)
        fuzzyCompare(onde(), y, 1.5, "BARRA só apertada: a lista andou")
    }

    // ---- quantas linhas existem ----
    // O que cabe à vista, mais a folga da lista em cima e embaixo, na menor altura de uma linha.
    function teto() { const l = lista_(); return Math.ceil((l.height + 2 * 320) / (46 + l.spacing)) + 2 }
    function test_linhas_criadas_data() {
        return ["400x800", "340x580", "1000x700", "1366x768"].map(z => ({tag: z, z: z}))
    }
    function test_linhas_criadas(d) {
        const visto = []
        for (const n of [30, 1500]) {
            const l = conta(n, n, d.z)
            wait(1200)
            verify(linhas().length > 0, "nenhuma linha")
            verify(linhas().length <= teto(), "LINHAS: " + linhas().length + " criadas com " + n + " parcelas; à vista cabem " + teto())
            visto.push(linhas().length)
            l.contentY = l.originY + (l.contentHeight - l.height) / 2
            wait(300)
            verify(linhas().length <= teto(), "LINHAS no meio: " + linhas().length)
        }
        verify(Math.abs(visto[0] - visto[1]) <= 1, "LINHAS dependem do total: " + visto)
    }
    function test_aviso_da_entrada_sem_nome_do_cliente() {
        conta(4, 0, "1000x700")
        t.abrirPagamento()
        const j = janelinhas(t).find(d => d.calc !== undefined && d.avisoRascunho !== undefined)
        tryVerify(() => j.opened, 3000)
        const nome = t.conta.nome
        verify(nome.length > 0 && j.titulo.includes(nome))
        verify(w.trocarPara("TelaEntrar"))
        verify(!w.recadoDasPerguntas.includes(nome), "nome do cliente no aviso da entrada")
        verify(w.recadoDasPerguntas.includes("Receber"))
    }
    function test_sem_recebimento_no_primeiro_quadro_da_entrada() {
        conta(4, 0, "1000x700")
        t.abrirPagamento()
        const j = janelinhas(t).find(d => d.calc !== undefined && d.avisoRascunho !== undefined)
        tryVerify(() => j.opened, 3000)
        verify(w.trocarPara("TelaEntrar"))
        verify(!j.visible, "o recebimento ficou sobre a tela de entrada")
    }
    // A janelinha do pagamento diz para onde vai o dinheiro, parcela por parcela, e também só cria as que aparecem.
    function test_quitar_tudo() {
        conta(1500, 0, "1000x700")
        t.abrirPagamento()
        const j = janelinhas(t).find(d => d.calc !== undefined && d.avisoRascunho !== undefined)
        tryVerify(() => j.opened, 3000)
        const rolagem = todos(j.contentItem, i => i.objectName === "rolagemDoReceber")[0]
        const abates = () => todos(j.contentItem, i => i.text !== undefined && String(i.text).indexOf("→ quitada") > 0 && aVista(i))
        tryVerify(() => abates().length > 0, 1000, "ABATES: nenhum")
        verify(abates().length < 90, "ABATES: " + abates().length + " linhas criadas")
        verify(abates().some(i => i.text.indexOf(" 1/1500 ") > 0), "ABATES: a primeira não está")
        for (let k = 0; k < 8; ++k) {
            rolagem.contentY = rolagem.contentHeight - rolagem.height
            wait(30)
        }
        verify(abates().some(i => i.text.indexOf(" 1500/1500 ") > 0), "ABATES: rolando até o fim, a última não está")
        verify(abates().length < 90, "ABATES no fim: " + abates().length + " linhas criadas")
        // As que estão à vista, uma embaixo da outra, sem buraco.
        const ys = abates().map(i => i.mapToItem(rolagem.contentItem, 0, 0).y).filter(y => y > rolagem.contentY - 20 && y < rolagem.contentY + rolagem.height).sort((a, b) => a - b)
        verify(ys.length > 4, "ABATES: só " + ys.length + " à vista no fim")
        for (let k = 1; k < ys.length; ++k)
            verify(ys[k] - ys[k - 1] >= 14 && ys[k] - ys[k - 1] < 40, "ABATES: vão de " + (ys[k] - ys[k - 1]) + " entre duas linhas")
        j.close()
        tryVerify(() => !j.visible, 2000)
    }

    // ---- a altura de cada linha ----
    function test_nasce_com_a_altura() {
        const c = Qt.createQmlObject("import rustinho; import QtQuick; Component { LinhaParcela {} }", w.contentItem)
        for (const largura of [320, 376, 470, 620, 1300])
            for (const p of parcelas(20)) {
                const l = c.createObject(w.contentItem, {width: largura, item: p})
                const nasceu = l.implicitHeight
                wait(30)
                compare(nasceu, l.implicitHeight, "ALTURA: a linha " + p.parcela + " nasceu com outra altura, em " + largura)
                l.destroy()
            }
        c.destroy()
    }
    // Subindo e descendo devagar, cada passo anda exatamente o que se rolou.
    function test_rolar_sem_pulo_data() { return ["400x800", "1366x768"].map(z => ({tag: z, z: z})) }
    function test_rolar_sem_pulo(d) {
        const l = conta(1500, 3, d.z)
        for (const [nome, onde, passo] of [["subindo do meio", 0.5, -40], ["descendo do meio", 0.5, 40], ["subindo do fim", 1, -40]]) {
            l.contentY = l.originY + (l.contentHeight - l.height) * onde
            wait(200)
            for (let k = 0; k < 40; ++k) {
                const id = primeira(), y = linha(id).y - l.contentY
                l.contentY += passo
                wait(16)
                const i = linha(id)
                verify(!!i, "PULO " + nome + ": a linha sumiu")
                fuzzyCompare(i.y - l.contentY, y - passo, 1, "PULO " + nome + ", no passo " + k)
            }
        }
    }

    // ---- chegar ao fim ----
    function test_ate_o_fim_data() {
        const r = []
        for (const z of ["400x800", "340x580", "760x700", "1366x768"])
            for (const [n, m] of [[1500, 3], [1500, 40], [300, 0], [30, 3]])
                r.push({tag: z + " " + n + "+" + m, z: z, n: n, m: m})
        return r
    }
    function test_ate_o_fim(d) {
        const l = conta(d.n, d.m, d.z)
        for (let k = 0; k < 2; ++k) {
            arrastarBarra(1.3)
            conferirFim("BARRA " + k)
            wait(200)
            conferirFim("BARRA depois " + k)
            arrastarBarra(0.5)
            const meio = dado(linhas().sort((a, b) => a.y - b.y)[0]).id
            verify(/^k/.test(meio) || d.n < 50, "MEIO: a barra no meio mostra " + meio)
            arrastarBarra(-0.3)
            compare(primeira(), "k0", "TOPO")
            fuzzyCompare(linha("k0").y, l.contentY, 1, "TOPO: a primeira linha inteira")
        }
        for (const ate of [1, 0.995, 1.3]) {
            arrastarBarra(ate, 1)
            conferirFim("BARRA de uma vez até " + ate)
            arrastarBarra(-0.3, 1)
            compare(primeira(), "k0", "TOPO de uma vez")
        }
        l.forceActiveFocus()
        keyClick(Qt.Key_End)
        conferirFim("FIM")
        keyClick(Qt.Key_Home)
        compare(primeira(), "k0", "INICIO")
        keyClick(Qt.Key_PageDown)
        verify(l.contentY > l.originY + l.height / 2, "PAGE DOWN")
        keyClick(Qt.Key_PageUp)
        compare(primeira(), "k0", "PAGE UP")
        // Perto do fim pela barra, e o resto pela roda.
        arrastarBarra(0.97)
        for (let k = 0; k < 400 && l.contentY < l.originY + l.contentHeight - l.height - 1; ++k) {
            mouseWheel(l, l.width / 2, l.height / 2, 0, -240)
            wait(16)
        }
        tryVerify(() => !l.moving, 3000)
        conferirFim("RODA")
        if (d.m) {
            const p = verPagamentos()
            if (p.contentHeight > p.height) {
                arrastarBarra(1.3)
                conferirFim("BARRA dos pagamentos")
                arrastarBarra(-0.3)
                p.forceActiveFocus()
                keyClick(Qt.Key_End)
                conferirFim("FIM dos pagamentos")
            } else
                verify(linha("r" + (d.m-1)).y + linha("r" + (d.m-1)).height <= p.height)
        }
    }

    // ---- continuar no lugar ----
    function noMeio(l) {
        l.contentY = l.originY + (l.contentHeight - l.height) * 0.4
        wait(200)
        // Com linhas prontas também em cima da primeira à vista.
        for (let k = 0; k < 12; ++k) {
            l.contentY += 37
            wait(16)
        }
        wait(200)
    }
    function test_mudar_a_largura() {
        const l = conta(1500, 3, "1366x768")
        noMeio(l)
        for (const [largura, altura] of [[1000, 768], [600, 768], [400, 768], [360, 700], [820, 700], [1366, 768], [380, 640]])
            mudarALargura(largura, altura, "")
    }
    function mudarALargura(largura, altura, oque) {
        const id = primeira(), y = lugar(id), n = parcelas_.findIndex(p => p.id === id)
        // Na lista mais baixa que uma linha, a que aparecia ou a que vinha logo embaixo.
        const ficam = y >= 0 || n < 0 || n + 1 === parcelas_.length ? [id] : [id, parcelas_[n + 1].id].filter(k => linha(k)), onde = ficam.map(lugar)
        const certo = () => ficam.some((k, n) => Math.abs(lugar(k) - onde[n]) <= 1)
        w.width = largura
        w.height = altura
        // A tela acompanha a janela em mais de um passo, e no computador ocupado cada passo demora: vale onde a lista assenta, com
        // tudo parado por 400 ms.
        const l = lista_(), retrato = () => [Tema.largura, l.width, l.height, l.contentY, l.originY, l.contentHeight, linhas().map(i => i.y + "+" + i.height)].join()
        let antes = "", paradas = 0
        for (let k = 0; k < 200 && paradas < 8; ++k) {
            wait(50)
            const agora = retrato()
            paradas = Tema.largura === largura && agora === antes ? paradas + 1 : 0
            antes = agora
        }
        compare(paradas, 8, "LARGURA " + largura + oque + ": a tela não assentou")
        verify(certo(), "LARGURA " + largura + oque + ": " + id + " estava em " + y + " e foi para " + lugar(id))
    }
    // Logo depois de rolar, e com a janela passando de larga a estreita: as linhas mudam de altura e a lista as arruma antes de
    // saber da largura nova.
    function test_mudar_a_largura_depois_de_rolar() {
        const l = conta(1500, 3, "1000x700")
        noMeio(l)
        let n = 0
        for (const pulo of [-900, 1400, -650, -1250, 700, -300, 1100, -1480, 450, -820, 260, -1100])
            for (const largura of [400, 1000, 360, 1366, 340, 1000]) {
                l.contentY += pulo + 7 * n
                wait([0, 5, 20][n % 3])
                if (n % 2 === 0) {
                    const i = l.itemAtIndex(l.indexAt(1, l.contentY + 10))
                    if (i)
                        l.contentY = i.y
                }
                wait(120)
                mudarALargura(largura, 700, " (" + (++n) + ", depois de rolar " + pulo + ")")
            }
    }
    function test_receber_uma_parcela_data() { return [{tag: "a primeira à vista", qual: 0}, {tag: "outra à vista", qual: 1}, {tag: "a cortada no alto", qual: -1}] }
    function test_receber_uma_parcela(d) {
        const l = conta(1500, 3, "1000x700")
        noMeio(l)
        const id = primeira(), n = parcelas_.findIndex(p => p.id === id), y = lugar(id)
        t.marcar(parcelas_[n + d.qual].id, true)
        const paga = parcelas_[n + d.qual].id, fica = d.qual === 0 ? parcelas_[n + 1].id : id
        parcelas_ = parcelas_.map(p => p.id === paga ? Object.assign({}, p, {situacao: "paga"}) : p)
        pagamentos_ = [Object.assign({}, pagamentos_[0], {id: "novo", numero: 900})].concat(pagamentos_)
        t.atualizarTudo()
        wait(200)
        compare(linha(paga), null, "RECEBER: a parcela paga saiu")
        verify(Math.abs(lugar(fica) - y) <= 1, "RECEBER: " + fica + " devia estar em " + y + " e está em " + lugar(fica))
        compare(t.marcadas.length, 0)
        // Mostrar as pagas também não tira a pessoa do lugar, e a paga volta ao lugar dela.
        const antes = primeira(), onde = lugar(antes)
        t.todas = true
        t.carregarConta()
        wait(200)
        verify(Math.abs(lugar(antes) - onde) <= 1, "MOSTRAR PAGAS: " + antes + " estava em " + onde + " e foi para " + lugar(antes))
        t.todas = false
        t.carregarConta()
        wait(200)
        verify(Math.abs(lugar(antes) - onde) <= 1, "ESCONDER PAGAS: " + antes + " estava em " + onde + " e foi para " + lugar(antes))
        // A conta de outro cliente começa do alto.
        t.abrirCliente("c1")
        wait(200)
        compare(primeira(), "k0", "OUTRO_CLIENTE")
        fuzzyCompare(l.contentY, l.originY, 1, "OUTRO_CLIENTE")
    }
    // O cursor na lista não tira a pessoa do lugar, e a tecla logo depois de a conta se refazer vale: a linha de cima que ainda
    // acerta o lugar não a traz de volta.
    function test_tecla_logo_depois() {
        const l = conta(1500, 3, "1000x700")
        noMeio(l)
        compare(linha("k0"), null, "CURSOR: a primeira linha existe sem estar perto do que está à vista")
        const id = primeira(), alto = lugar(id)
        l.forceActiveFocus()
        compare(lugar(id), alto, "CURSOR: a lista que recebe o cursor saiu do lugar")
        t.carregarConta()
        compare(lugar(id), alto, "CURSOR: a conta que se refaz com o cursor na lista saiu do lugar")
        const y = l.contentY
        keyClick(Qt.Key_PageDown)
        const foi = l.contentY
        verify(foi > y + l.height / 2, "PAGE DOWN: foi de " + y + " a " + foi)
        // Pela lista: a linha de antes de a conta se refazer ainda não foi embora de todo.
        l.itemAtIndex(parcelas_.findIndex(p => p.id === id)).y += 1
        wait(100)
        verify(Math.abs(l.contentY - foi) <= 1.5, "TECLA: a lista voltou de " + foi + " para " + l.contentY)
    }
    // No fim da lista, o pagamento que entra e a parcela que sai deixam a pessoa nos pagamentos.
    function test_receber_no_fim() {
        conta(1500, 40, "1000x700")
        const l = verPagamentos()
        l.forceActiveFocus()
        keyClick(Qt.Key_End)
        const y = lugar("r39")
        parcelas_ = parcelas_.slice(1)
        t.atualizarTudo()
        wait(200)
        verify(Math.abs(lugar("r39") - y) <= 1, "RECEBER_NO_FIM: o último pagamento estava em " + y + " e foi para " + lugar("r39"))
        parcelas_ = []
        t.atualizarTudo()
        wait(200)
        keyClick(Qt.Key_End)
        conferirFim("SEM_PARCELAS")
        keyClick(Qt.Key_Home)
        wait(100)
        t.verPagamentos(false)
        wait(100)
        const nada = todos(t, i => i.text === "Nada em aberto." && aVista(i)), titulo = todos(t, i => String(i.text).toLowerCase() === "pagamentos" && aVista(i))
        compare(nada.length + " " + titulo.length, "1 1", "SEM_PARCELAS: o recado e o título")
        verify(nada[0].mapToItem(l, 0, nada[0].height).y <= titulo[0].mapToItem(l, 0, 0).y, "SEM_PARCELAS: o recado por cima dos pagamentos")
    }

    // ---- o teclado ----
    // O Tab entra na caixa de cada parcela e nos botões de cada pagamento, na ordem, e a linha dele está sempre à vista.
    function test_tab_de_linha_em_linha() {
        const parcelas = conta(60, 2, "1366x768")
        for (const l of [parcelas, findChild(t,"listaDePagamentos")]) {
        if (l !== parcelas) verPagamentos()
        const daLinha = () => { for (let i = w.activeFocusItem; i; i = i.parent) if (i.parent === l.contentItem) return i; return null }
        const primeiraCaixa = l === parcelas ? todos(linha("k0"), i => i.checked !== undefined && i.toggled !== undefined)[0]
                                             : todos(linha("r0"), i => i.text === "Recibo" && i.clicked)[0]
        primeiraCaixa.forceActiveFocus(Qt.TabFocusReason)
        const vistas = []
        for (let k = 0; k < 200 && daLinha(); ++k) {
            const i = daLinha(), id = dado(i).id
            if (vistas[vistas.length - 1] !== id)
                vistas.push(id)
            const y = i.y - l.contentY
            verify(y + i.height > 20 && y < l.height - 20, "TAB: a linha " + id + " ficou fora da vista (" + Math.round(y) + ")")
            keyClick(Qt.Key_Tab)
            wait(5)
        }
        const esperadas = (l === parcelas ? parcelas_ : pagamentos_).map(p => p.id)
        compare(vistas.join(" "), esperadas.join(" "), "TAB")
        // E volta, na ordem contrária.
        const ultimo = todos(linha(esperadas[esperadas.length - 1]), i => i.activeFocusOnTab && aVista(i))[0]
        ultimo.forceActiveFocus(Qt.TabFocusReason)
        const volta = []
        for (let k = 0; k < 200 && daLinha(); ++k) {
            const id = dado(daLinha()).id
            if (volta[volta.length - 1] !== id)
                volta.push(id)
            keyClick(Qt.Key_Backtab)
            wait(5)
        }
        compare(volta.join(" "), esperadas.reverse().join(" "), "SHIFT_TAB")
        }
    }

    // ---- o que se lê ----
    // O número da parcela aparece sempre, inteiro, e num texto só com a descrição.
    function test_numero_da_parcela_data() { return ["340x580", "360x720", "400x800", "760x700", "1000x700", "1366x768"].map(z => ({tag: z, z: z})) }
    function test_numero_da_parcela(d) {
        const l = conta(14, 0, d.z)
        for (let volta = 0; volta < 6; ++volta) {
            const aVistaAgora = linhas().filter(i => i.y < l.contentY + l.height && i.y + i.height > l.contentY).reduce((s, i) => s + i.height + l.spacing, 0)
            verify(aVistaAgora >= l.height - l.spacing - 1, "há um pedaço da lista sem linha: " + aVistaAgora + " de " + l.height)
            for (const i of linhas()) {
                const p = dado(i), x = todos(i, x => x.text !== undefined && x.truncated !== undefined && x.text.replace(/\\s+/g, " ").endsWith(" · " + p.parcela) && x.visible)
                compare(x.length, 1, "NUMERO_DA_PARCELA " + p.parcela + " em " + d.z + ": " + todos(i, x => x.text !== undefined && x.truncated !== undefined).map(x => x.text + (x.truncated ? " (cortado)" : "")).join(" | "))
                // A linha pode ainda estar nascendo (a lista cria aos poucos): o texto só se mede quando ela termina.
                tryCompare(x[0], "truncated", false, 1000, "NUMERO_DA_PARCELA cortado: " + x[0].text)
                verify(x[0].contentWidth <= x[0].width + 0.5 && x[0].lineCount <= 2, "NUMERO_DA_PARCELA passa da linha: " + x[0].text)
                const texto = x[0].text.replace(/\\s+/g, " ")
                verify(texto.indexOf(p.descricao.slice(0, 5)) === 0, "a descrição sumiu: " + texto)
                // Só encurta quando não cabe: a descrição inteira, nestas linhas, seria cortada.
                if (texto !== p.descricao + " · " + p.parcela) {
                    verify(texto.indexOf("…") > 0, "encurtou sem dizer: " + texto)
                    const cheio = Qt.createQmlObject("import QtQuick; Text { visible: false; elide: Text.ElideRight }", i)
                    cheio.font = x[0].font; cheio.wrapMode = x[0].wrapMode; cheio.maximumLineCount = x[0].maximumLineCount; cheio.width = x[0].width
                    cheio.text = p.descricao + "\\u00a0\\u00a0·  " + p.parcela
                    verify(cheio.truncated, "encurtou à toa: " + texto)
                    // E usa o lugar que tem: com as letras que faltam, mais umas poucas já não caberiam.
                    cheio.text = p.descricao.slice(0, texto.indexOf("…") + 6) + "…\\u00a0\\u00a0·  " + p.parcela
                    verify(cheio.truncated, "encurtou demais: " + texto)
                    cheio.destroy()
                }
            }
            l.contentY = Math.min(l.originY + l.contentHeight - l.height, l.contentY + l.height)
            wait(50)
        }
    }
    // O pagamento também: a data, a forma, o caixa e o motivo do estorno inteiros, o valor e os botões na mesma altura e sem
    // nada por cima de nada.
    function test_pagamento_inteiro_data() { return ["340x580", "360x720", "400x800", "760x700", "1000x700", "1366x768"].map(z => ({tag: z, z: z})) }
    function test_pagamento_inteiro(d) {
        conta(30, 3, d.z)
        const l = verPagamentos()
        l.forceActiveFocus()
        for (let k = 0; k < 3; ++k) {
            l.positionViewAtIndex(l.count - 3 + k, ListView.Beginning)
            wait(50)
            const p = pagamentos_[k], i = linha(p.id), textos = todos(i, x => x.text !== undefined && x.truncated !== undefined && x.visible && x.text !== "")
            verify(textos.length >= 3, "PAGAMENTO " + k)
            const cortados = textos.filter(x => x.truncated || x.contentWidth > x.width + 0.5)
            compare(cortados.map(x => x.text).join(" | "), "", "PAGAMENTO cortado em " + d.z)
            verify(textos.every(x => x.lineCount <= 3), "PAGAMENTO espremido em " + d.z + ": " + textos.map(x => x.lineCount).join())
            const tudo = textos.map(x => x.text.replace(/\\s+/g, " ")).join(" | ")
            for (const parte of [p.quando, p.forma, p.caixa + " nº " + p.numero, "R$ " + p.valor, "Recibo"].concat(p.estornado ? ["ESTORNADO: " + p.motivoEstorno] : [], p.estornavel ? ["Estornar"] : []))
                verify(tudo.indexOf(parte) >= 0, "PAGAMENTO sem " + JSON.stringify(parte) + ": " + tudo)
            const caixas = textos.map(x => { const q = x.mapToItem(i, 0, 0); return {t: x.text, x: q.x, y: q.y, w: x.width, h: x.height} })
            for (const a of caixas) {
                verify(a.x >= 0 && a.y >= 0 && a.x + a.w <= i.width + 0.5 && a.y + a.h <= i.height + 0.5, "PAGAMENTO: " + a.t + " sai da linha")
                for (const b of caixas)
                    verify(a === b || a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "PAGAMENTO: " + a.t + " por cima de " + b.t)
            }
            const meio = t => { const c = caixas.filter(c => c.t === t)[0]; return c.y + c.h / 2 }
            if (l.width < Tema.medida.janelinhaMaxima)
                verify(meio("R$ " + p.valor) < meio("Recibo"), "valor antes das ações")
            else fuzzyCompare(meio("R$ " + p.valor), meio("Recibo"), 1.5, "PAGAMENTO: o valor e o Recibo desencontrados")
        }
    }
    // Com a pergunta aberta, a janela encolhe, e a linha que perguntou deixa de existir: a resposta vale do mesmo jeito.
    function test_pergunta_e_a_janela_encolhe_data() {
        const r = []
        for (const [de, ate] of [["1366x1080", "1366x520"], ["420x1500", "420x640"]])
            for (const oque of ["Tirar", "Estornar"])
                r.push({tag: oque + " " + de + " para " + ate, oque: oque, de: de, ate: ate})
        return r
    }
    function test_pergunta_e_a_janela_encolhe(d) {
        const feitos = [], tirar = d.oque === "Tirar", parcelas = conta(tirar ? 60 : 0, tirar ? 0 : 60, d.de)
        const l = tirar ? parcelas : verPagamentos()
        // Tirar só existe para dívida manual sem nenhum recebimento.
        parcelas_ = parcelas_.map(p => Object.assign({}, p, {situacao: "aberta", manual: true, vendaId: "", pago: "0,00", saldo: p.valor}))
        pagamentos_ = pagamentos_.map(p => Object.assign({}, p, {estornado: false, estornavel: true}))
        Api.respostas[tirar ? "conta_cancelar" : "recebimento_estornar"] = x => { feitos.push(x); return {ok: true, dados: {}} }
        t.carregarConta()
        tryVerify(() => Tema.altura === w.height && t.height <= w.height && !w.descartandoClique, 3000)
        waitForRendering(l)
        wait(200)
        const vistas = linhas().filter(i => dado(i).id !== undefined && i.y >= l.contentY && i.y + i.height <= l.contentY + l.height && i.mapToItem(null, 0, i.height).y <= w.height).sort((a, b) => a.y - b.y)
        const alvo = vistas[vistas.length - 1], id = dado(alvo).id
        verify(vistas.length > 4, "poucas linhas à vista: " + vistas.length)
        const botao = todos(alvo, i => i.text === d.oque && typeof i.clicked === "function" && aVista(i))[0]
        verify(botao, "sem o botão " + d.oque + " em " + id + " pago " + dado(alvo).pago
               + " situação " + dado(alvo).situacao + " manual " + dado(alvo).manual)
        mouseClick(botao)
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 1 && ServicosDaTela.janelinhasAbertas[0].opened, 2000, "a pergunta não abriu")
        const pergunta = ServicosDaTela.janelinhasAbertas[0]
        wait(300)
        for (const letra of "Engano") keyClick(letra)
        w.width = Number(d.ate.split("x")[0]); w.height = Number(d.ate.split("x")[1])
        // A trave mantém a linha atual viva mesmo fora da vista. Tirar a trave força a destruição que queremos provar.
        l.currentIndex = -1
        l.positionViewAtEnd()
        tryVerify(() => linha(id) === null, 3000, "a linha continua criada: a prova não prova nada, " +
                  id + " em " + lugar(id) + " para lista de " + l.height + " e folga de " + l.cacheBuffer)
        wait(200)
        verify(pergunta.opened)
        mouseClick(todos(pergunta.contentItem, i => i.text === d.oque && typeof i.clicked === "function")[0])
        tryVerify(() => feitos.length > 0, 1500, "PERGUNTA: o botão não fez nada")
        compare(feitos.length + " " + feitos[0].id + " " + feitos[0].motivo, "1 " + id + " Engano")
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 0, 2000, "a pergunta não fechou")
    }
    // O número da parcela aparece sempre, inteiro, com qualquer descrição, também com palavras maiores que a linha.
    Component { id: comFim; TextoComFim { font.pixelSize: 15; font.weight: Font.DemiBold; font.family: Tema.texto; maximumLineCount: 2 } }
    function test_fim_sempre() {
        const x = createTemporaryObject(comFim, w.contentItem, {width: 200}), a = "A".repeat(39), longa = "Pneumáticosextraordinariamentecompridos"
        const conferir = (comeco, fim, largura, quebra) => {
            x.comeco = comeco; x.fim = fim; x.wrapMode = quebra; x.width = largura
            x.forceLayout()
            const como = " em " + largura + ": " + JSON.stringify(x.text)
            verify(x.text.endsWith(fim) && !x.truncated, "FIM: o número sumiu" + como)
            verify(x.lineCount <= (quebra === Text.NoWrap ? 1 : 2) && x.contentWidth <= largura + 0.5, "FIM: passou do lugar" + como)
            // E o que cabe aparece inteiro: só se encurta quando falta lugar.
            if (x.text.indexOf("…") >= 0) {
                const inteiro = createTemporaryObject(comFim, w.contentItem, {comeco: comeco + x.separador + fim, wrapMode: quebra, width: largura})
                verify(inteiro.truncated || inteiro.text.indexOf("…") >= 0, "FIM: encurtou sem precisar" + como)
                inteiro.destroy()
            }
        }
        // Os três em que o Qt quebra a linha antes do que as medidas das palavras diziam.
        conferir("oficina do " + longa + " Dívida Venda · R$ - " + a, "45/1539", 353, Text.Wrap)
        conferir("- nº Dívida " + a + " - kit/embreagem R$ José José", "3/1132", 393, Text.Wrap)
        conferir("caderninho " + longa + " R$ 1.250,00 amortecedor-dianteiro-esquerdo", "38/281", 362, Text.Wrap)
        const palavras = ["Venda", "Dívida", "do", "caderninho", "R$", "1.250,00", "amortecedor-dianteiro-esquerdo", "kit/embreagem", longa, "—", "(2)", "nº", "-", "·", "José", a, "W".repeat(60), "10-20/30-40", "fff!", "\\u{1F697}\\u{1F697}"]
        let semente = 7
        const r = n => { semente = (semente * 48271) % 2147483647; return semente % n }
        for (let k = 0; k < 500; ++k)
            conferir(Array.from({length: 1 + r(14)}, () => palavras[r(palavras.length)]).join(r(9) === 0 ? "  " : " "), (1 + r(48)) + "/" + (48 + r(1500)), 110 + r(310), r(4) ? Text.Wrap : Text.NoWrap)
    }
    // Como os roteiros de tela acham a parcela (telas_receber_guia_t088, telas_receber_tela_altura): um texto só, "Caderno · 1/1",
    // de um TextoComFim, com a caixinha de marcar 12 à esquerda dele e 30 de largura.
    function test_titulo_para_quem_le_data() { return ["400x800", "1366x768"].map(z => ({tag: z, z: z})) }
    function test_titulo_para_quem_le(d) {
        const l = conta(1, 0, d.z)
        parcelas_ = [Object.assign({}, parcelas_[0], {descricao: "Caderno", parcela: "1/1"})]
        t.carregarConta()
        tryVerify(() => !w.descartandoClique && !w.descidaAnimando && !w.conferindoLinhaDoToque, 3000)
        waitForRendering(l)
        const x = todos(l, i => String(i).startsWith("TextoComFim") && i.visible)
        compare(x.length, 1)
        compare(x[0].text.replace(/\\s+/g, " ").trim(), "Caderno · 1/1")
        const p = x[0].mapToItem(l, 0, 0)
        compare(t.marcadas.length, 0)
        mouseClick(l, p.x - 12 - 15, p.y + x[0].height / 2)
        tryVerify(() => t.marcadas.length === 1, 1000, "a caixinha não está à esquerda do título")
        compare(t.marcadas[0], parcelas_[0].id)
    }
    // "limite R$ 15.000,00 (livre R$ 2.550,00)" no alto da conta: a linha nunca quebra entre o "R$" e o valor.
    function test_limite_no_alto_data() { return ["340x580", "360x720", "400x800", "760x700", "1000x700"].map(z => ({tag: z, z: z})) }
    function test_limite_no_alto(d) {
        conta(3, 0, d.z)
        const x = todos(t, i => i.text !== undefined && i.truncated !== undefined && String(i.text).indexOf("limite") >= 0 && aVista(i))
        compare(x.length, 1, "o limite no alto da conta")
        verify(x[0].text.indexOf("R$\\u00a015.000,00") > 0 && x[0].text.indexOf("R$\\u00a02.550,00") > 0, "R$_SOLTO: " + JSON.stringify(x[0].text))
        compare(x[0].truncated, false, "cortado: " + x[0].text)
        compare(x[0].text.replace(/\\s+/g, " "), "(11) 98888-7777 · 123.456.789-09 · limite R$ 15.000,00 (livre R$ 2.550,00) · convênio: vence dia 10")
    }
"""

MEDIR = """
    function test_zz_medir() {
        const n = @N@
        cheio = true
        let ps = parcelas(n), antes = Api.respostas.receber_cliente
        Api.respostas.receber_cliente = () => { const r = antes(); r.dados.parcelas = ps; return r }
        Tema.oculto = false
        abrir("TelaReceber", {}, "@Z@")
        const t0 = Date.now()
        t.abrirCliente("c0")
        const chamada = Date.now() - t0
        waitForRendering(lista_())
        const desenhou = Date.now() - t0
        const l = lista_()
        let batidas = 0, pior = 0, ultima = Date.now()
        const fim = ultima + 4000
        while (Date.now() < fim) {
            wait(16)
            const a = Date.now()
            pior = Math.max(pior, a - ultima)
            ultima = a
            ++batidas
        }
        const criadas = linhas().length
        let piorRolando = 0
        const t1 = Date.now()
        for (let k = 0; k < 60; ++k) {
            const a = Date.now()
            l.contentY = Math.min(l.originY + l.contentHeight - l.height, l.contentY + 60)
            waitForRendering(l, 1000)
            piorRolando = Math.max(piorRolando, Date.now() - a)
        }
        console.log("MEDIDA", n, "linhas", criadas, "chamada", chamada, "desenhou", desenhou, "batidas4s", batidas, "pior", pior, "rolar60", Date.now() - t1, "piorQuadro", piorRolando)
    }
"""


if __name__ == "__main__":
    argumentos = [a for a in sys.argv[1:] if a != "--medir"]
    raiz = Path(argumentos[0]) if argumentos else Path(__file__).resolve().parents[2]
    if "--medir" in sys.argv:
        for n in (argumentos[1:] or ["30", "300", "1500"]):
            bancada.rodar(raiz, cortes.cena(CASOS + MEDIR.replace("@N@", n).replace("@Z@", "400x800")), casos=["Cortes024::test_zz_medir"], tempo=600)
        raise SystemExit(0)
    # As gravações do gerente passam pelo `comResumo` do Api.
    api = bancada.API.rstrip()[:-1] + "    function comResumo(cmd, dados) { return dados }\n}\n"
    api = api.rstrip()[:-1] + "    signal conferirConsultas()\n}\n"
    sistema = bancada.SISTEMA.rstrip()[:-1] + "    signal salvou(int pedido, string resposta)\n    function ocupado() { return false }\n}\n"
    codigo = bancada.rodar(raiz, cortes.cena(CASOS), api=api, extras={"Sistema": sistema},
                           casos=["Cortes024::" + c for c in argumentos[1:]], tempo=900)
    # O roteiro da guia do Receber acha a linha da parcela pelo tipo do título: ninguém mais o usa.
    donos = [f.stem for f in sorted((raiz / "app/qml").glob("*.qml")) if "TextoComFim {" in f.read_text(encoding="utf-8")]
    if donos != ["LinhaParcela"]:
        print(f"REPROVADO: TextoComFim usado em {donos}: telas_receber_guia_t088 conta com ele só na LinhaParcela")
        codigo = codigo or 1
    raise SystemExit(codigo)
