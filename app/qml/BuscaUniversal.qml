import QtQuick
import rustinho

// Uma geração por edição. Cada lista publica sua resposta sem esperar as outras.
QtObject {
    id: motor
    required property string texto
    required property bool ativa
    property var menu: []
    readonly property var rotas: destinos.rotas(menu)
    property var atalhos: null
    readonly property var nomes: ({
        pecas:"Peças", oficina:"Oficina", compras:"Compras", fornecedores:"Fornecedores",
        clientes:"Clientes", orcamentos:"Orçamentos", vendas:"Vendas", encomendas:"Encomendas",
        receber:"Receber", devolucoes:"Devoluções", rascunhos:"Rascunhos", pagar:"A pagar", cheques:"Cheques",
        minimo:"No mínimo", sem:"Sem estoque"
    })
    // O compilador de QML pode ordenar as chaves de um mapa pelo nome.
    readonly property var listas: ["pecas","oficina","compras","fornecedores","clientes","orcamentos",
                                   "vendas","encomendas","receber","devolucoes","rascunhos","pagar","cheques"]
    property var ligadas: listas.slice(0, 4)
    readonly property var padrao: listas.concat(["minimo", "sem"])
    property var ordem: padrao.slice()
    property var filtros: []
    property bool emBlocos: false
    readonly property bool separar: emBlocos && filtros.length >= 2
    readonly property bool temTexto: texto.length >= 2
    readonly property bool mostrando: temTexto || filtros.length > 0
    readonly property var selecionados: ordem.filter(n => filtros.includes(n))
    readonly property var alvos: ordem.filter(n => {
        if (!filtros.length) return ligadas.includes(n)
        if (filtros.includes(n)) return separar || n === selecionados[0]
        return temTexto && ligadas.includes(n) && (n !== "pecas" || separar)
    })
    signal preferenciasMudaram()
    function titulo(n) {
        if (n === "irpara") return "Ir para"
        return filtros.includes(n) && !separar && filtros.length > 1 ? "No mínimo ou sem estoque" : nomes[n]
    }
    function filtrosPara(n) { return separar ? [n] : selecionados.slice() }
    function limparFiltros() {
        if (filtros.length) filtros = []
        emBlocos = false
    }
    function repor(e) {
        if (!e) return
        if (Array.isArray(e.ordem)) {
            const validas = e.ordem.filter((k,i,a) => padrao.includes(k) && a.indexOf(k) === i)
            ordem = validas.concat(padrao.filter(k => !validas.includes(k)))
        }
        if (Array.isArray(e.ligadas)) {
            const livre = ServicosDaTela.podeGerente("financeiro", false, true)
            ligadas = listas.filter(k => e.ligadas.includes(k) && (!financeiro(k) || livre))
        }
        limparFiltros()
    }
    function mover(de, para) {
        if (de === para || de < 0 || para < 0 || de >= ordem.length || para >= ordem.length) return
        const nova = ordem.slice()
        nova.splice(para, 0, nova.splice(de, 1)[0])
        ordem = nova
        preferenciasMudaram()
    }
    function ordemPadrao() {
        ordem = padrao.slice()
        preferenciasMudaram()
    }
    readonly property string prefixo: "inicio-" + Api.novaChave() + "-"
    readonly property bool cobrirFinanceiro: Tema.ocultarGrupo("financeiro")
    readonly property bool cobrirComuns: Tema.oculto
    property bool preparada: false
    property bool pedindo: false
    property bool confirmarAoReceber: false
    property bool exatoPendente: false
    property int geracao: 0
    property int rodadaFinanceira: 0
    property var faltam: []
    property var recebidos: ({})
    readonly property int pendentes: faltam.length
    property bool trocando: false
    readonly property var blocos: trocando ? [] : alvos.map(n => recebidos[n]).filter(b => b && b.itens.length)
    // A mudança de grupo aciona a conferência do olho. Não vincular a própria
    // conferência à lista que ela invalida ao vencer a autorização.
    property bool temFinanceiro: false
    readonly property DestinosBusca destinos: DestinosBusca {}
    readonly property LayaNaBusca laya: LayaNaBusca {}
    readonly property Timer pausa: Timer { interval: 65; onTriggered: motor.consultar() }
    readonly property Timer acesso: Timer {
        running: motor.ativa && motor.ligadas.some(motor.financeiro)
        repeat: true
        interval: 500
        onTriggered: motor.conferir()
    }

    function financeiro(n) { return n === "pagar" || n === "cheques" }
    function permitido() { return ServicosDaTela.podeGerente("financeiro", true, true) }
    function conferir() {
        if (ligadas.some(financeiro) && !permitido()) {
            ligadas = ligadas.filter(n => !financeiro(n))
            preferenciasMudaram()
            return false
        }
        return true
    }
    function iniciar() {
        if (ServicosDaTela.podeGerente("financeiro", false, true))
            ligadas = ligadas.concat(["pagar", "cheques"])
        preparada = true
        reiniciar()
    }
    function alternar(n) {
        if (!padrao.includes(n) || !ativa || pedindo) return
        if (!listas.includes(n)) {
            filtros = filtros.includes(n) ? filtros.filter(k => k !== n) : filtros.concat([n])
            if (filtros.length < 2) emBlocos = false
            return
        }
        if (ligadas.includes(n)) {
            ligadas = ligadas.filter(k => k !== n)
        } else if (!financeiro(n) || permitido()) {
            ligadas = ligadas.concat([n])
        } else {
            pedindo = true
            ServicosDaTela.comGerente("financeiro", () => {
                pedindo = false
                if (ativa && permitido() && !ligadas.includes(n)) {
                    ligadas = ligadas.concat([n])
                    preferenciasMudaram()
                }
            }, () => { pedindo = false })
            return
        }
        preferenciasMudaram()
    }
    function interromper() {
        ++geracao
        pausa.stop()
        for (const n of faltam) Api.esquecer(prefixo + n)
        if (exatoPendente) Api.esquecer(prefixo + "pecas")
        laya.largar()
        confirmarAoReceber = exatoPendente = false
        faltam = []
    }
    function reiniciar(mudouOlho, digitando) {
        if (!preparada) return
        interromper()
        if (mudouOlho !== true) temFinanceiro = false
        // Esconder já. Liberar as linhas da leitura anterior entre edições,
        // fora do quadro da tecla. Ao perder acesso, descartar imediatamente.
        // O sinal de texto pode chegar antes de o Qt atualizar os vínculos derivados.
        const pesquisar = texto.length >= 2 || filtros.length > 0
        trocando = !!digitando && ativa && pesquisar
        if (!trocando) recebidos = {}
        if (!trocando) atalhos = null
        if (!ativa || !pesquisar) return
        faltam = alvos.slice()
        pausa.restart()
    }
    function consultar() {
        if (!ativa || !conferir()) return
        if (trocando) {
            recebidos = {}
            atalhos = null
            trocando = false
        }
        for (const n of faltam.slice()) pedir(n, false)
        if (ativa && temTexto) {
            const itens = destinos.localizar(rotas, texto)
            if (itens.length) atalhos = {itens, total:itens.length}
        }
    }
    function pedir(n, somenteCodigo) {
        const visita = geracao
        const rodada = rodadaFinanceira
        const coberto = financeiro(n) ? cobrirFinanceiro : cobrirComuns
        const dados = {lista:n, busca:texto, limite:5, oculto:coberto, olho:Tema.geracaoOlho}
        if (filtros.includes(n)) {
            dados.lista = "pecas"
            dados.filtros = filtrosPara(n)
        }
        Api.consultar(prefixo + n, "busca_universal", dados, r => {
            if (visita !== geracao || !ativa) return
            if (financeiro(n) && (rodada !== rodadaFinanceira || (!coberto && cobrirFinanceiro))) return
            if (financeiro(n) && (!ligadas.includes(n) || !conferir())) return
            const d = r.ok && r.dados ? r.dados : {}
            if (somenteCodigo) {
                exatoPendente = false
                if (d.exato) abrir("pecas", {id:d.exato})
                else decidir()
                return
            }
            const itens = (d.itens || []).slice(0, 5)
            const b = {lista:n, total:d.total || itens.length, itens, exato:d.exato, data:d.data || ""}
            publicar(b)
            faltam = faltam.filter(k => k !== n)
            if (financeiro(n) && itens.length) temFinanceiro = true
            decidir()
            if (n === "pecas" && !b.exato && r.ok && ativa && visita === geracao) {
                laya.pedir(texto, false, resp => {
                    if (visita !== geracao || !ativa) return
                    const arrumados = laya.arrumar(itens, resp)
                    if (itens === arrumados) return
                    const linhas = arrumados.slice(0,5).map(p => p.titulo ? p : ({
                        id:p.id, titulo:p.nome, detalhe:p.marca || "", sugeridaPeloLaya:true
                    }))
                    publicar(Object.assign({}, b, {itens:linhas, total:b.total + arrumados.length - itens.length}))
                })
            }
        })
    }
    signal listaPronta(string lista, int quantidade)
    function publicar(b) {
        const copia = Object.assign({}, recebidos)
        copia[b.lista] = b
        recebidos = copia
        listaPronta(b.lista, b.total)
    }
    function confirmar() {
        if (!mostrando || !ativa || confirmarAoReceber) return
        confirmarAoReceber = true
        if (pausa.running) {
            pausa.stop()
            consultar()
        }
        if (!alvos.includes("pecas") && temTexto) {
            exatoPendente = true
            pedir("pecas", true)
        } else {
            decidir()
        }
    }
    function decidir() {
        if (!confirmarAoReceber || exatoPendente || faltam.includes("pecas")) return
        if (alvos.includes("pecas") && recebidos.pecas?.exato) {
            abrir("pecas", {id:recebidos.pecas.exato})
            return
        }
        for (const k of alvos) {
            if (faltam.includes(k)) return
            if (recebidos[k]?.itens.length) {
                abrir(k, null)
                return
            }
        }
        if (atalhos) abrir("irpara", atalhos.itens[0])
        confirmarAoReceber = false
    }
    function abrir(n, item) {
        confirmarAoReceber = false
        if (!ativa || (financeiro(n) && (!ligadas.includes(n) || !conferir()))) return
        if (n === "irpara") {
            if (!trocando && atalhos?.itens.includes(item)) destinos.irPara(rotas.find(o => o.id === item.id))
        } else if (filtros.includes(n)) destinos.abrir("pecas", texto, item, filtrosPara(n))
        else destinos.abrir(n, texto, item)
    }
    function atualizarFinanceiro() {
        if (!preparada || !ativa || !mostrando || pausa.running || !conferir()) return
        for (const k of alvos.filter(financeiro)) pedir(k, false)
    }
    onCobrirFinanceiroChanged: {
        if (!preparada || !ativa || !mostrando) return
        ++rodadaFinanceira
        if (cobrirFinanceiro) {
            // O próprio acerto da busca pode identificar um documento. Não conservar
            // nem o total, nem o nome acessível da linha durante a nova leitura.
            const copia = {}
            for (const n of Object.keys(recebidos))
                if (!financeiro(n)) copia[n] = recebidos[n]
            for (const n of alvos.filter(financeiro)) {
                Api.esquecer(prefixo + n)
                if (!faltam.includes(n)) faltam = faltam.concat([n])
            }
            recebidos = copia
        }
        Qt.callLater(atualizarFinanceiro)
    }
    onCobrirComunsChanged: reiniciar(true)
    onAlvosChanged: reiniciar()
    onTextoChanged: reiniciar(false, true)
    onAtivaChanged: {
        if (!preparada) return
        if (ativa) conferir()
        reiniciar()
    }
    Component.onDestruction: interromper()
}
