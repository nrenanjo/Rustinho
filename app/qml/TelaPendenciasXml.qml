import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// 016 T038 (R1.1–R1.31; contrato_telas.md §1 a §8 e §11): o assistente das pendências de identificação do XML.
// Uma tela só, com cinco páginas: a triagem (três montes), Peças novas (a tabela), Escolhas (uma de cada vez), o Fim e
// "Ver o que foi feito" (os lotes, com o Desfazer). O núcleo decide os montes (`xml_triagem`) e grava cada lote
// (`xml_lote_aplicar`); a tela só mostra, junta as decisões e guarda o trabalho no motor de recuperação (D6).
//
// M-43: a tabela de Peças novas tem no máximo 400 linhas no modelo. As linhas vêm em páginas de 200
// (`xml_pendencias_pagina`) para uma lista em memória (só ids e textos curtos); o modelo é uma janela que desliza.
// As marcas e os nomes ficam em dicionários por id, fora do modelo: "Cadastrar" manda o filtro inteiro com as
// desmarcadas e os nomes (M-27d), e não os ids da página visível.
FocusScope {
    id: tela
    objectName: "telaPendenciasXml"
    readonly property var janela: ApplicationWindow.window
    readonly property string nomeNaNavegacao: "Pendências de identificação"
    focus: true

    // Quem abre: a nota (o selo e a compra), o fornecedor, um lote para ver (os avisos do Início) e o trabalho
    // guardado (o "Continuar" do Início).
    property string chaveNfe: ""
    property string fornecedorDocumento: ""
    property string verLote: ""
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""

    // "triagem" | "novas" | "escolhas" | "fim" | "lote"
    property string pagina: "triagem"
    // "carregando" | "pronto" | "vazio" | "velha" | "falha" | "gravando"
    property string estado: "carregando"
    property string textoGravando: ""
    property var refazer: null
    property bool abertoNoLote: false

    property var tri: null
    property var dic: ({})
    property var nomesFornecedor: ({})
    property string filtroFornecedor: fornecedorDocumento
    property var certezasLote: null
    property string avisoRestaurado: ""

    // A sessão (o Fim e a barra "M de N resolvidas").
    property int totalInicial: -1
    property int associadas: 0
    property int cadastradas: 0
    property int escolhidas: 0
    property int descartadas: 0
    property int destravadas: 0
    property int destravadasProntas: 0
    property int precoAberto: 0
    property var pecasCriadas: []
    property var lotesDaSessao: ({})
    property var pulados: ({})

    // Peças novas: a lista inteira (ids) e os textos de cada linha; as decisões por id.
    property var ordemNovas: []
    property var infoNovas: ({})
    property bool soOlhar: false
    property var desmarcadas: ({})
    property var nomes: ({})
    property var descartes: ({})
    property var ligacoes: ({})
    property var problemasServidor: ({})
    property var problemasLocais: ({})
    property int versao: 0
    property int inicioJanela: 0
    readonly property int tamanhoJanela: 400
    property string chaveNovas: Api.novaChave()

    // Escolhas.
    property int indiceEscolha: 0
    property int opcaoMarcada: -1
    property var buscada: null
    property string erroEscolha: ""
    property bool fazerNosIguais: false
    property var fichas: ({})
    property string chaveEscolhas: Api.novaChave()

    // Ver o que foi feito.
    property var lotes: []
    property string loteAberto: ""
    property var itensDoLote: []
    property var textoDoLote: ({})
    property bool variosCaixas: false

    property bool verPrecoAberto: false
    property var listaPrecoAberto: []

    // O despejo dos testes lê esta linha (`MODELO:`). É função, chamada só pelo despejo: como propriedade, a ligação
    // seria refeita a cada quadro da rolagem (a delegadosParaTeste lê o contentY), com as contagens da lista inteira
    // (T039, parecer 2, I1).
    function modeloParaTeste() {
        const c = contagemNovas()
        return pagina + ":" + modeloNovas.count + "|" + vistaNovas().length + "|" + c.marcadas + "|" + c.mudados + "|"
               + c.desmarcadas + "|" + versao + "|" + delegadosParaTeste()
    }
    // E-01e (T039 I2): os delegados vivos da lista das novas e os que estão à vista ("vivos|à vista").
    function delegadosParaTeste() {
        const l = listaNovas
        if (!l || !l.contentItem)
            return "0|0"
        void l.contentY
        void l.height
        const filhos = l.contentItem.children
        let vivos = 0, vista = 0
        for (let i = 0; i < filhos.length; i++) {
            const d = filhos[i]
            if (!d || !d.visible || d.height <= 0)
                continue
            vivos++
            if (d.y + d.height > l.contentY && d.y < l.contentY + l.height)
                vista++
        }
        return vivos + "|" + vista
    }

    // ------------------------------------------------------------------ textos e contas pequenas

    function pl(n, um, varios) { return n === 1 ? um : varios }
    function dinheiro(v) {
        if (v === undefined || v === null || String(v) === "")
            return ""
        return Tema.oculto ? "R$ •••" : "R$ " + String(v).replace(".", ",")
    }
    function compacto(t) { return String(t || "").toLowerCase().replace(/[^0-9a-zà-ú]/g, "") }
    function filtro() {
        const f = {}
        if (chaveNfe !== "")
            f.chaveNfe = chaveNfe
        if (filtroFornecedor !== "")
            f.fornecedorDocumento = filtroFornecedor
        return f
    }
    // `mapa` deixa explícito, em quem desenha, que o texto depende dos nomes (o vínculo refaz quando eles chegam).
    // ESCP (T024c da Beta): a janelinha "Qual é a peça?" mostra "Na nota: <descrição>  ·  cód. <código do fornecedor>".
    function referenciaDe(id) {
        const p = dic[id] || {}
        const d = p.descricao || (infoNovas[id] ? infoNovas[id].noXml : "") || ""
        const cod = p.codigoFornecedor || ""
        return d + (cod !== "" ? "  ·  cód. " + cod : "")
    }
    // ESCP (T024c da Beta): a busca abre com a primeira palavra da descrição (com mais de 2 letras), como na compra;
    // com a descrição inteira da nota, a lista quase sempre vinha vazia.
    function primeiraPalavra(texto) {
        const p = String(texto || "").split(" ").filter(x => x.length > 2)
        return p.length > 0 ? p[0].toLowerCase() : ""
    }
    function nomeDoFornecedor(doc, mapa) { return (mapa || nomesFornecedor)[chaveDoc(doc)] || doc || "" }
    // A lista das pendências traz o documento escrito ("11.222.333/0001-81") e a triagem, só os caracteres
    // ("11222333000181"): a chave dos nomes fica só com letras e números (o CNPJ pode ter letras).
    function chaveDoc(doc) { return String(doc || "").replace(/[^0-9A-Za-z]/g, "").toUpperCase() }
    function horaDe(q) {
        const d = new Date(q)
        return isNaN(d.getTime()) ? String(q || "") : Qt.formatDateTime(d, "dd/MM") + " às " + Qt.formatDateTime(d, "HH:mm")
    }
    function falhaDoSistema(r) {
        const e = String(r.erro || "")
        return e === "" || e.indexOf("Não deu certo agora") === 0 || e.indexOf("suporte") >= 0
    }
    function mostrarFalha(r, depois) {
        console.warn("Rustinho: pendências de identificação: " + (r && r.erro ? r.erro : "sem resposta"))
        refazer = depois
        estado = "falha"
    }
    function contagem() { return tri ? tri.contagem : { certezas: 0, novas: 0, escolhas: 0, gerente: 0 } }
    function restantes() { const c = contagem(); return c.novas + c.escolhas + c.gerente }
    function resolvidas() { return Math.max(0, totalInicial - restantes()) }

    // ------------------------------------------------------------------ o trabalho guardado (D6)

    RascunhoDaTela {
        id: rascunho
        janela: tela.janela
        tipo: "pendencias_xml"
        ondeDescarta: "pendências de identificação"
        desativadoId: tela.trabalhoDesativadoId
        alvo: function () { return "assistente" }
        titulo: function () { return "Pendências de identificação" }
        retrato: function () {
            return {
                pagina: tela.pagina === "lote" ? "triagem" : tela.pagina,
                // O fornecedor filtrado que já acabou não volta como filtro: na volta, o trabalho é o dos outros.
                filtroFornecedor: tela.tri && tela.restantes() === 0 ? "" : tela.filtroFornecedor,
                chaveNfe: tela.chaveNfe,
                desmarcadas: tela.desmarcadas, nomes: tela.nomes, descartes: tela.descartes,
                ligacoes: tela.ligacoes, pulados: tela.pulados, indiceEscolha: tela.indiceEscolha,
                totalInicial: tela.totalInicial, associadas: tela.associadas, cadastradas: tela.cadastradas,
                escolhidas: tela.escolhidas, descartadas: tela.descartadas, destravadas: tela.destravadas,
                destravadasProntas: tela.destravadasProntas, precoAberto: tela.precoAberto,
                pecasCriadas: tela.pecasCriadas, lotesDaSessao: tela.lotesDaSessao
            }
        }
        temOQueGuardar: function () {
            return Object.keys(tela.desmarcadas).length + Object.keys(tela.nomes).filter(tela.nomeMudado).length
                   + Object.keys(tela.descartes).length + Object.keys(tela.ligacoes).length
                   + Object.keys(tela.pulados).length + tela.associadas + tela.cadastradas + tela.escolhidas
                   + tela.descartadas > 0
        }
        chaveOperacao: function () { return "" }
        Component.onCompleted: espera.interval = 2000
    }
    function mudou() {
        versao++
        avisoRestaurado = ""
        rascunho.mudou()
    }
    // Com o filtro de um fornecedor, a triagem só conta as linhas dele: as decisões guardadas das linhas de outro
    // fornecedor (ainda pendentes, no `dic`) seguram o trabalho guardado até elas acabarem (T039, parecer 2, I4).
    function decisoesForaDoFiltro() {
        if (filtroFornecedor === "")
            return false
        for (const dicio of [desmarcadas, nomes, descartes, ligacoes])
            for (const k of Object.keys(dicio))
                if (!infoNovas[k] && dic[k])
                    return true
        return false
    }
    function trabalhoAcabou() { return restantes() === 0 && !decisoesForaDoFiltro() }
    readonly property bool rascunhoFalhou: rascunho.falhou
    function guardarRascunhoAgora() {
        guardarAgora()
        return !rascunhoFalhou
    }
    function guardarAgora() {
        if (tri && trabalhoAcabou()) {
            rascunho.espera.stop()
            rascunho.falhou = false
            rascunho.status = ""
            return
        }
        rascunho.guardar(false)
    }
    function restaurar(rec) {
        const e = rec.estado || {}
        if (rec.resumo && rec.resumo.id)
            rascunho.rascunhoId = rec.resumo.id
        filtroFornecedor = e.filtroFornecedor || filtroFornecedor
        if (e.chaveNfe)
            chaveNfe = e.chaveNfe
        desmarcadas = e.desmarcadas || {}
        nomes = e.nomes || {}
        descartes = e.descartes || {}
        ligacoes = e.ligacoes || {}
        pulados = e.pulados || {}
        indiceEscolha = e.indiceEscolha || 0
        totalInicial = e.totalInicial !== undefined ? e.totalInicial : -1
        associadas = e.associadas || 0
        cadastradas = e.cadastradas || 0
        escolhidas = e.escolhidas || 0
        descartadas = e.descartadas || 0
        destravadas = e.destravadas || 0
        destravadasProntas = e.destravadasProntas || 0
        precoAberto = e.precoAberto || 0
        pecasCriadas = e.pecasCriadas || []
        lotesDaSessao = e.lotesDaSessao || {}
        const hora = String((rec.resumo && rec.resumo.atualizadoTexto) || "").match(/(\d{1,2}:\d{2})(?!.*\d{1,2}:\d{2})/)
        avisoRestaurado = "Você tinha um trabalho em andamento aqui, guardado às " + (hora ? hora[1] : "")
                          + ". Ele continua de onde parou."
        return e.pagina || "triagem"
    }

    // ------------------------------------------------------------------ carregar

    function carregar(paginaDepois) {
        estado = "carregando"
        Qt.callLater(() => carregarAgora(paginaDepois || pagina))
    }
    function carregarAgora(paginaDepois) {
        let r = Api.chamar("xml_triagem", filtro())
        if (!r.ok)
            return mostrarFalha(r, () => carregar(paginaDepois))
        // As certezas: o Rustinho associa sozinho, num lote que pode ser desfeito (R1.3). Só com certezas.
        if (r.dados.contagem.certezas > 0) {
            const t0 = r.dados
            let feito = null
            janela.chamarGerente("xml_lote_aplicar", { tipo: "certezas", filtro: filtro(), desmarcadas: [],
                                                      impressao: t0.impressao }, rc => { feito = rc }, Api.novaChave())
            if (feito && feito.ok) {
                associadas += feito.dados.ligadas + feito.dados.irmas
                somarDestravadas(feito.dados)
                anotarLote(feito.dados, { associadas: feito.dados.ligadas + feito.dados.irmas })
            } else if (feito && !feito.ok && !falhaDoSistema(feito)) {
                console.warn("Rustinho: certezas: " + feito.erro)
            }
            if (totalInicial < 0)
                totalInicial = t0.itens.length
            r = Api.chamar("xml_triagem", filtro())
            if (!r.ok)
                return mostrarFalha(r, () => carregar(paginaDepois))
        }
        // Os nomes dos fornecedores vêm antes da triagem: os botões "Por fornecedor" e o filtro
        // nascem quando a triagem chega e precisam achar o nome já pronto (não o CNPJ).
        const l = Api.chamar("xml_pendencias_listar")
        if (!l.ok)
            return mostrarFalha(l, () => carregar(paginaDepois))
        const d = {}
        const nf = Object.assign({}, nomesFornecedor)
        for (const p of l.dados) {
            d[p.id] = p
            if (p.fornecedorDocumento)
                nf[chaveDoc(p.fornecedorDocumento)] = p.fornecedorNome || p.fornecedorDocumento
        }
        dic = d
        nomesFornecedor = nf

        tri = r.dados
        if (totalInicial < 0)
            totalInicial = tri.itens.length
        totalInicial = Math.max(totalInicial, restantes())

        if (!carregarNovas())
            return
        carregarCertezas()
        variosCaixas = (() => { const s = Api.chamar("sync_ler"); return s.ok && s.dados && (s.dados.pares || []).length > 0 })()
        estado = tri.itens.length === 0 && !certezasLote ? "vazio" : "pronto"
        if (trabalhoAcabou() && rascunho.rascunhoId !== "")
            rascunho.concluir()
        if (paginaDepois === "novas" && contagem().novas === 0)
            paginaDepois = restantes() === 0 && resolvidas() > 0 ? "fim" : "triagem"
        if (paginaDepois === "escolhas" && escolhas().length === 0)
            paginaDepois = restantes() === 0 && resolvidas() > 0 ? "fim" : "triagem"
        if (paginaDepois === "escolhas" && indiceEscolha >= escolhas().length)
            indiceEscolha = Math.max(0, escolhas().length - 1)
        irPara(paginaDepois, true)
        recalcularProblemas()
        versao++
    }
    function carregarNovas() {
        const ordem = []
        const info = {}
        let depois = null
        for (let volta = 0; volta < 1000; volta++) {
            const pedido = Object.assign({}, filtro(), { destino: "nova", depoisDe: depois, quantidade: 200 })
            const r = Api.chamar("xml_pendencias_pagina", pedido)
            if (!r.ok) {
                mostrarFalha(r, () => carregar())
                return false
            }
            for (const it of r.dados.itens) {
                ordem.push(it.pendenciaId)
                info[it.pendenciaId] = it
            }
            depois = r.dados.depoisDe
            if (!depois)
                break
        }
        ordemNovas = ordem
        infoNovas = info
        // A sobra de uma linha que já não existe (outra pessoa resolveu) sai das decisões. Uma linha só fora do
        // filtro de fornecedor continua pendente (está no `dic`): a decisão dela fica guardada para quando o
        // filtro voltar (T039 C1).
        for (const dicio of [desmarcadas, nomes, descartes, ligacoes])
            for (const k of Object.keys(dicio))
                if (!info[k] && !dic[k])
                    delete dicio[k]
        problemasServidor = {}
        montarJanela(Math.min(inicioJanela, Math.max(0, vistaNovas().length - tamanhoJanela)))
        return true
    }
    function carregarCertezas() {
        certezasLote = null
        const r = Api.chamar("xml_lote_listar")
        if (!r.ok)
            return
        lotes = r.dados
        const l = r.dados.find(x => x.tipo === "certezas" && x.estado === "feito")
        if (!l)
            return
        const it = Api.chamar("xml_lote_itens", { lote: l.id })
        if (!it.ok)
            return
        let g = 0, c = 0
        for (const x of it.dados) {
            if (x.caminho === "gtin") g++
            else if (x.caminho === "codigo_fornecedor") c++
        }
        certezasLote = { id: l.id, total: it.dados.length, gtin: g, codigo: c }
    }
    function somarDestravadas(d) {
        destravadas += d.destravadas || 0
        destravadasProntas += d.destravadasProntas || 0
    }
    // 016 T039 (M4, D-T039-fim): o que cada lote desta sessão somou nos números do Fim, para o "Desfazer" descontar.
    // Sem isso, o Fim afirmava "7 cadastradas" quando 5 tinham sido desfeitas na mesma sessão.
    function anotarLote(d, conta) {
        if (!d || !d.loteId)
            return
        const l = Object.assign({ associadas: 0, cadastradas: 0, escolhidas: 0, descartadas: 0 }, conta)
        l.precoAberto = d.precoAberto || 0
        l.destravadas = d.destravadas || 0
        l.destravadasProntas = d.destravadasProntas || 0
        l.pecas = d.pecasCriadas || []
        const n = Object.assign({}, lotesDaSessao)
        n[d.loteId] = l
        lotesDaSessao = n
    }
    function descontarLote(id) {
        const l = lotesDaSessao[id]
        if (!l)
            return
        const menos = (a, b) => Math.max(0, a - (b || 0))
        associadas = menos(associadas, l.associadas)
        cadastradas = menos(cadastradas, l.cadastradas)
        escolhidas = menos(escolhidas, l.escolhidas)
        descartadas = menos(descartadas, l.descartadas)
        precoAberto = menos(precoAberto, l.precoAberto)
        destravadas = menos(destravadas, l.destravadas)
        destravadasProntas = menos(destravadasProntas, l.destravadasProntas)
        pecasCriadas = pecasCriadas.filter(p => l.pecas.indexOf(p) < 0)
        const n = Object.assign({}, lotesDaSessao)
        delete n[id]
        lotesDaSessao = n
    }

    // ------------------------------------------------------------------ navegação

    function irPara(p, semGuardar) {
        if (p === "escolhas") {
            opcaoMarcada = -1
            buscada = null
            erroEscolha = ""
            fazerNosIguais = false
            prepararEscolha()
        }
        if (p === "lote")
            abrirLotes()
        pagina = p
        if (!semGuardar)
            guardarAgora()
        Qt.callLater(() => focarInicio())
    }
    function focarInicio() {
        if (pagina === "novas" && modeloNovas.count > 0)
            focarLinha(inicioJanela, "caixa")
        else
            tela.forceActiveFocus()
    }
    function sairDoAssistente() {
        guardarAgora()
        if (rascunho.falhou)
            janela.confirmar("Alterações não guardadas",
                "Se sair agora, as últimas alterações serão perdidas.",
                "Sair sem guardar", () => janela.voltar(), "perigo")
        else
            janela.voltar()
    }
    function aoEsc(daSeta) {
        if (painelAcoes.opened || painelGrupo.opened || escolherPeca.opened)
            return true
        if (pagina === "lote" && loteAberto !== "") {
            // T039 M6: aberto pelo "Ver a lista" do Início, a seta e o Esc voltam ao Início de uma vez.
            if (abertoNoLote) {
                sairDoAssistente()
                return true
            }
            loteAberto = ""
            return true
        }
        if (pagina !== "triagem" && !(pagina === "lote" && abertoNoLote)) {
            if (pagina === "fim" && restantes() === 0) {
                sairDoAssistente()
                return true
            }
            irPara("triagem")
            return true
        }
        sairDoAssistente()
        return true
    }
    // As escolhas pelo teclado: 1, 2 e 3 marcam; o Enter avança. Pelo Keys da tela (e não por Shortcut), para o
    // Enter num botão focado continuar sendo o clique dele e o número digitado na busca não marcar opção.
    Keys.onPressed: event => {
        if (pagina !== "escolhas" || estado !== "pronto" || event.modifiers & (Qt.ControlModifier | Qt.AltModifier))
            return
        if (event.key >= Qt.Key_1 && event.key <= Qt.Key_9) {
            marcarOpcao(event.key - Qt.Key_1)
            event.accepted = true
        } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            proxima()
            event.accepted = true
        }
    }

    Component.onCompleted: {
        let inicio = "triagem"
        if (verLote !== "") {
            abertoNoLote = true
            inicio = "lote"
        }
        let rec = rascunhoRecuperado
        rascunhoRecuperado = null
        if (!rec && trabalhoDesativadoId === "" && verLote === "") {
            const a = Api.chamar("trabalho_abrir", { tipo: "pendencias_xml", alvoId: "assistente" })
            if (a.ok && a.dados && a.dados.estado)
                rec = a.dados
        }
        if (rec && rec.estado && trabalhoDesativadoId === "") {
            const p = restaurar(rec)
            if (verLote === "")
                inicio = p
        }
        if (verLote !== "")
            loteAberto = verLote
        carregar(inicio)
    }
    Component.onDestruction: {
        if (rascunho.espera.running)
            rascunho.guardar(false)
    }

    // ------------------------------------------------------------------ Peças novas: a janela e as decisões

    ListModel { id: modeloNovas }

    function vistaNovas() {
        void versao
        if (!soOlhar)
            return ordemNovas
        return ordemNovas.filter(id => infoNovas[id] && infoNovas[id].valeConferir)
    }
    function montarJanela(inicio) {
        const v = vistaNovas()
        inicio = Math.max(0, Math.min(inicio, Math.max(0, v.length - tamanhoJanela)))
        inicioJanela = inicio
        modeloNovas.clear()
        const fim = Math.min(v.length, inicio + tamanhoJanela)
        for (let i = inicio; i < fim; i++)
            modeloNovas.append({ pid: v[i], posicao: i })
    }
    // Desliza a janela de 200 em 200 quando a rolagem chega perto da borda (rolagem direta, sem animação).
    function deslizar(paraFrente) {
        const v = vistaNovas()
        const visivel = listaNovas.indexAt(10, listaNovas.contentY + 10)
        const absoluto = inicioJanela + Math.max(0, visivel)
        if (paraFrente && inicioJanela + modeloNovas.count < v.length)
            montarJanela(inicioJanela + 200)
        else if (!paraFrente && inicioJanela > 0)
            montarJanela(inicioJanela - 200)
        else
            return
        listaNovas.positionViewAtIndex(Math.max(0, absoluto - inicioJanela), ListView.Beginning)
    }
    // O filtro das Peças novas, pelas pílulas ou pela lista de escolha (D-T039-filtros).
    function escolherFiltroNovas(id) {
        if (id === "olhar") {
            soOlhar = !soOlhar
            versao++
            montarJanela(0)
            return
        }
        soOlhar = false
        const doc = id.indexOf("f:") === 0 ? id.slice(2) : ""
        if (doc !== filtroFornecedor) {
            filtroFornecedor = doc
            inicioJanela = 0
            carregar("novas")
        } else {
            montarJanela(0)
        }
    }
    function focarLinha(posicao, onde) {
        const v = vistaNovas()
        if (posicao >= v.length) {
            if (botaoCadastrar.visible) {
                botaoCadastrar.forceActiveFocus()
                return
            }
            // T039 M5: sem nenhuma marcada, o Cadastrar some. O foco vai ao "Deixar para depois", que continua à
            // vista (parecer 2, M2: ficar na última linha prendia o Tab antes dele).
            if (botaoDepois !== tela && botaoDepois.visible) {
                botaoDepois.forceActiveFocus()
                return
            }
            posicao = v.length - 1
        }
        if (posicao < 0) {
            filtrosNovas.forceActiveFocus()
            return
        }
        if (posicao < inicioJanela || posicao >= inicioJanela + modeloNovas.count)
            montarJanela(posicao - 100)
        const i = posicao - inicioJanela
        listaNovas.positionViewAtIndex(i, ListView.Contain)
        listaNovas.currentIndex = i
        const d = listaNovas.itemAtIndex(i)
        if (d)
            (onde === "nome" ? d.campoNome : d.caixa).forceActiveFocus()
        else
            Qt.callLater(() => { const e = listaNovas ? listaNovas.itemAtIndex(i) : null; if (e) (onde === "nome" ? e.campoNome : e.caixa).forceActiveFocus() })
    }

    function nomeDe(id) {
        void versao
        if (nomes[id] !== undefined)
            return nomes[id]
        return infoNovas[id] ? infoNovas[id].nomeProposto : ""
    }
    function marcada(id) { void versao; return !desmarcadas[id] }
    function estaDescartada(id) { void versao; return !!descartes[id] }
    function ligacaoDe(id) { void versao; return ligacoes[id] || null }
    function textoLote(id) { void versao; return textoDoLote[id] || "" }
    function alternar(id) {
        if (desmarcadas[id])
            delete desmarcadas[id]
        else
            desmarcadas[id] = true
        recalcularProblemas()
        mudou()
    }
    // Espaço nas pontas não é nome mudado: não conta, não guarda rascunho e não vai no lote.
    function nomeMudado(id) {
        return nomes[id] !== undefined && (!infoNovas[id] || nomes[id].trim() !== infoNovas[id].nomeProposto.trim())
    }
    // O texto fica como a pessoa digitou: o campo mostra `nomeDe`, e tirar daqui o espaço do fim apagaria a tecla
    // ("FILTRO A" virava "FILTROA").
    function mudarNome(id, texto) {
        if (infoNovas[id] && texto === infoNovas[id].nomeProposto)
            delete nomes[id]
        else
            nomes[id] = texto
        delete problemasServidor[id]
        recalcularProblemas()
        mudou()
    }
    function descartar(id) {
        delete ligacoes[id]
        descartes[id] = true
        recalcularProblemas()
        mudou()
    }
    function ligar(id, produtoId) {
        const r = Api.chamar("produto_abrir", { id: produtoId })
        delete descartes[id]
        ligacoes[id] = { produtoId: produtoId, codigo: r.ok ? r.dados.codigo : "", nome: r.ok ? r.dados.nome : "" }
        delete problemasServidor[id]
        recalcularProblemas()
        mudou()
    }
    function voltarAtras(id) {
        delete descartes[id]
        delete ligacoes[id]
        recalcularProblemas()
        mudou()
    }
    // D29: o nome vazio e duas marcadas com o mesmo nome, antes de gravar (o núcleo confere de novo).
    function recalcularProblemas() {
        const p = {}
        const porNome = {}
        for (const id of ordemNovas) {
            if (desmarcadas[id] || descartes[id] || ligacoes[id])
                continue
            const n = String(nomes[id] !== undefined ? nomes[id] : (infoNovas[id] ? infoNovas[id].nomeProposto : "")).trim()
            if (n === "") {
                p[id] = "Escreva um nome para esta peça."
                continue
            }
            const k = compacto(n)
            if (porNome[k] !== undefined) {
                const outro = porNome[k]
                p[id] = "Esta linha e a de " + n + " parecem a mesma peça. Desmarque uma ou escolha 'Já existe'."
                p[outro] = "Esta linha e a de " + n + " parecem a mesma peça. Desmarque uma ou escolha 'Já existe'."
            } else {
                porNome[k] = id
            }
        }
        problemasLocais = p
    }
    function problemaDe(id) {
        void versao
        if (desmarcadas[id])
            return ""
        return problemasServidor[id] || problemasLocais[id] || ""
    }
    function contagemNovas() {
        void versao
        let marcadas = 0, mudados = 0, desm = 0, desc = 0, problemas = 0, primeiro = -1
        for (let i = 0; i < ordemNovas.length; i++) {
            const id = ordemNovas[i]
            if (desmarcadas[id]) {
                desm++
                continue
            }
            marcadas++
            if (nomeMudado(id))
                mudados++
            if (descartes[id])
                desc++
            if (problemasServidor[id] || problemasLocais[id]) {
                problemas++
                if (primeiro < 0)
                    primeiro = i
            }
        }
        return { marcadas: marcadas, mudados: mudados, desmarcadas: desm, descartes: desc, problemas: problemas,
                 primeiro: primeiro }
    }
    function valeConferir() {
        let n = 0
        for (const id of ordemNovas)
            if (infoNovas[id] && infoNovas[id].valeConferir)
                n++
        return n
    }
    function irAoPrimeiroProblema() {
        const c = contagemNovas()
        if (c.primeiro < 0)
            return
        if (soOlhar) {
            soOlhar = false
            versao++
        }
        focarLinha(c.primeiro, "nome")
    }

    function cadastrar() {
        if (estado === "gravando" || pagina !== "novas")
            return
        const c = contagemNovas()
        if (c.problemas > 0)
            return irAoPrimeiroProblema()
        if (c.marcadas === 0)
            return
        // Só as decisões das linhas deste filtro vão no lote; as de outro fornecedor ficam guardadas (T039 C1).
        const doFiltro = k => !!infoNovas[k]
        // Linha desmarcada não vai: o descarte dela pediria a senha do gerente sem descartar nada (T039 M7).
        const vai = k => doFiltro(k) && !desmarcadas[k]
        const lig = {}
        for (const k of Object.keys(ligacoes).filter(vai))
            lig[k] = ligacoes[k].produtoId
        const nm = {}
        for (const k of Object.keys(nomes).filter(k => doFiltro(k) && nomeMudado(k)))
            nm[k] = nomes[k]
        // T039 parecer 2, M9: a linha desmarcada não foi cadastrada e continua pendente; a marca dela fica, para
        // que não volte marcada e o próximo Cadastrar não grave o que a pessoa decidiu deixar de fora.
        const enviadas = Object.keys(infoNovas).filter(k => !desmarcadas[k])
        const pedido = {
            tipo: "novas", filtro: filtro(), desmarcadas: Object.keys(desmarcadas).filter(doFiltro), nomes: nm,
            descartes: Object.keys(descartes).filter(vai), ligacoes: lig, novas: [], reativar: [], impressao: tri.impressao
        }
        const n = c.marcadas - c.descartes - Object.keys(lig).length
        estado = "gravando"
        textoGravando = pl(n, "Cadastrando 1 peça…", "Cadastrando " + n + " peças…")
        const chave = chaveNovas
        janela.chamarGerenteDemorado("xml_lote_aplicar", pedido, textoGravando, r => {
            // T039 M1: na falha do sistema a chave fica, e o "Tentar de novo" é reconhecido como o mesmo pedido (I-3).
            if (r.ok || !falhaDoSistema(r))
                chaveNovas = Api.novaChave()
            estado = "pronto"
            if (!r.ok)
                return tratarErroDoLote(r, () => cadastrar())
            cadastradas += r.dados.criadas
            escolhidas += r.dados.ligadas
            descartadas += r.dados.descartadas
            precoAberto += r.dados.precoAberto
            pecasCriadas = pecasCriadas.concat(r.dados.pecasCriadas || [])
            somarDestravadas(r.dados)
            anotarLote(r.dados, { cadastradas: r.dados.criadas, escolhidas: r.dados.ligadas,
                                  descartadas: r.dados.descartadas })
            const tirar = d => { const n = Object.assign({}, d); for (const k of enviadas) delete n[k]; return n }
            desmarcadas = tirar(desmarcadas)
            nomes = tirar(nomes)
            descartes = tirar(descartes)
            ligacoes = tirar(ligacoes)
            carregar("novas")
        }, chave)
    }
    function tratarErroDoLote(r, repetir) {
        const campo = String(r.campo || "")
        if (campo.indexOf("linha:") === 0) {
            const id = campo.slice(6)
            if (pagina === "novas") {
                problemasServidor[id] = r.erro
                versao++
                const i = vistaNovas().indexOf(id)
                if (i >= 0)
                    focarLinha(i, "nome")
            } else {
                erroEscolha = r.erro
            }
            return
        }
        if (campo === "impressao") {
            estado = "velha"
            return
        }
        if (campo === "gerente")
            return  // a pessoa fechou o pedido da senha: nada foi gravado, o trabalho continua na tela
        if (falhaDoSistema(r))
            return mostrarFalha(r, repetir)
        if (pagina === "escolhas")
            erroEscolha = r.erro
        else
            janela.avisar(r.erro, "erro")
    }

    // ------------------------------------------------------------------ Escolhas

    function escolhas() {
        void versao
        if (!tri)
            return []
        return tri.itens.filter(x => x.destino === "escolha")
    }
    function itemEscolha() {
        const e = escolhas()
        return e.length > 0 && indiceEscolha < e.length ? e[indiceEscolha] : null
    }
    function ficha(id) {
        if (!id)
            return null
        if (fichas[id] === undefined) {
            const r = Api.chamar("produto_abrir", { id: id })
            fichas[id] = r.ok ? r.dados : null
        }
        return fichas[id]
    }
    // A triagem manda as candidatas como os ids das peças (texto); o código e o nome vêm da ficha de cada uma.
    function idDe(c) {
        return typeof c === "string" ? c : (c && c.id ? c.id : "")
    }
    function candidatas(it) {
        return ((it && it.candidatos) || []).map(c => {
            const id = idDe(c)
            const f = ficha(id)
            return { id: id, codigo: f ? f.codigo : "", nome: f ? f.nome : "" }
        })
    }
    // Os códigos de barras do XML chegam da lista de pendências como { gtin, tipo, origem } (a GtinFicha do núcleo,
    // `importar::gtins_para_ficha`); `codigo` fica de reserva para o formato do XML cru (GtinXml).
    function codigosDeBarras(gtins) {
        return (gtins || []).map(g => (g && typeof g === "object") ? (g.gtin || g.codigo || "") : String(g))
                            .filter(x => x !== "")
    }
    function prepararEscolha() {
        const it = itemEscolha()
        if (it && it.motivo === "peca_desativada" && it.candidatos && it.candidatos.length > 0)
            ficha(idDe(it.candidatos[0]))
    }
    function pergunta(motivo, juntada) {
        switch (motivo) {
        case "possivel_duplicata_descricao": return "Já existe uma peça com a mesma descrição. É a mesma?"
        case "gtin_ambiguo": return "Este código de barras está em mais de uma peça. Qual é esta?"
        case "fornecedor_ambiguo": return "O código do fornecedor está ligado a mais de uma peça. Qual delas?"
        case "codigo_ambiguo": return "O código do fornecedor bate com o código original de mais de uma peça. Qual é?"
        case "codigo_original": return "O código do fornecedor bate com o código original desta peça. É ela?"
        case "conflito_gtin_fornecedor": return "O código de barras aponta para uma peça e o código do fornecedor para outra. Qual vale?"
        case "peca_desativada":
            return juntada ? "A peça achada foi juntada com outra. Ligar à peça que ficou?"
                           : "A peça achada está desativada. O que fazer?"
        case "codigo_repetido": return "O fornecedor usou o mesmo código em peças com descrições diferentes. Qual é esta?"
        case "codigo_de_outra_peca": return "Este código já é de outra peça da loja, com outra descrição. É a mesma?"
        case "codigo_so_de_simbolos":
        case "codigo_fraco_sem_gtin": return "Código do fornecedor curto demais e sem código de barras. Confira antes."
        case "peca_pelo_gtin": return "O código de barras achou esta peça. É ela?"
        default: return "Este item precisa da sua escolha. Qual é a peça?"
        }
    }
    readonly property string textoDescarte: "Este item não vira peça e não volta a aparecer aqui. Na nota de compra ele continua: para ela poder entrar no estoque, marque o item como 'Não lançar' em Compras."
    readonly property string textoBusca: "Abre a busca. A seta de voltar traz você de volta para esta escolha."
    readonly property string textoE5: "Este item não tem código do fornecedor. Se ele vier de novo numa nota, o Rustinho vai perguntar outra vez."

    // As opções do contrato (§4), cada uma com a consequência e o que vai no lote.
    function opcoesDe(it) {
        if (!it)
            return []
        const p = dic[it.pendenciaId] || {}
        const cf = p.codigoFornecedor || ""
        const cand = candidatas(it)
        const c0 = cand.length > 0 ? cand[0] : null
        const e5 = cf === "" ? " " + textoE5 : ""
        const ligarEm = (c, texto) => ({ titulo: "", consequencia: texto + e5, acao: "ligar", produtoId: c.id })
        const busca = (titulo, texto) => ({ titulo: titulo, consequencia: (texto || textoBusca) + e5, acao: "buscar" })
        const nova = (titulo, texto) => ({ titulo: titulo, consequencia: texto, acao: "nova" })
        const fora = { titulo: "Não é peça de revenda", consequencia: textoDescarte, acao: "descartar" }
        const umaPorCandidata = texto => cand.map(c => Object.assign(ligarEm(c, texto(c)), { titulo: c.codigo + " · " + c.nome }))
        switch (it.motivo) {
        case "possivel_duplicata_descricao":
            return [c0 ? Object.assign(ligarEm(c0, "O código " + cf + " deste fornecedor passa a apontar para a peça " + c0.codigo + ". Nada é duplicado."), { titulo: "É a mesma peça" })
                       : busca("É a mesma peça"),
                    nova("É outra peça", "Cadastra uma peça nova com os dados do XML. Use um nome diferente, para as duas não se confundirem na busca."),
                    fora]
        case "gtin_ambiguo":
            return umaPorCandidata(c => "Este item passa a apontar para a peça " + c.codigo + ".")
                   .concat([nova("Nenhuma: é peça nova", "Cadastra com os dados do XML. O código de barras não é ligado, porque já está em outras peças.")])
        case "fornecedor_ambiguo":
            return umaPorCandidata(c => "Este item passa a apontar para a peça " + c.codigo + ".")
                   .concat([nova("Nenhuma: é peça nova", "Cadastra com os dados do XML. O código " + cf + " não é ligado. Se vier de novo, o Rustinho pergunta outra vez.")])
        case "codigo_ambiguo":
            return umaPorCandidata(c => "Este item passa a apontar para a peça " + c.codigo + ". O código " + cf + " não é ligado, porque bate com mais de uma peça. Se vier de novo, o Rustinho pergunta outra vez.")
                   .concat([nova("Nenhuma: é peça nova", "Cadastra com os dados do XML, sem ligar o código. Se vier de novo, o Rustinho pergunta outra vez.")])
        case "codigo_original":
            return [c0 ? Object.assign(ligarEm(c0, "O código " + cf + " deste fornecedor passa a apontar para ela."), { titulo: "É esta peça" }) : busca("É esta peça"),
                    busca("Escolher outra peça"),
                    nova("Cadastrar como nova", "Cadastra com os dados do XML.")]
        case "conflito_gtin_fornecedor": {
            const a = cand.length > 0 ? cand[0] : null
            const b = cand.length > 1 ? cand[1] : null
            const r = []
            if (a)
                r.push(Object.assign(ligarEm(a, "O código " + cf + " da " + nomeDoFornecedor(p.fornecedorDocumento) + " sai da peça "
                                              + (b ? b.codigo : "") + " e passa para a " + a.codigo + "."), { titulo: "Vale o código de barras" }))
            if (b)
                r.push(Object.assign(ligarEm(b, "O código de barras fica onde está. Se isso se repetir, o Rustinho pergunta de novo."), { titulo: "Vale o código do fornecedor" }))
            r.push(nova("Nenhuma: é peça nova", "Cadastra com os dados do XML, sem ligar nenhum dos dois códigos. Se vier de novo, o Rustinho pergunta outra vez."))
            return r
        }
        case "peca_desativada": {
            const f = c0 ? ficha(c0.id) : null
            if (f && f.juntadaCom) {
                const raiz = ficha(f.juntadaCom)
                const cod = raiz ? raiz.codigo : ""
                return [{ titulo: "Ligar à peça que ficou", consequencia: "Este item passa a apontar para a peça " + cod + ", que recebeu a juntada." + e5,
                          acao: "ligar", produtoId: f.juntadaCom },
                        busca("Escolher outra peça"),
                        nova("Cadastrar como nova", "Cadastra com os dados do XML.")]
            }
            const r = []
            if (c0)
                r.push({ titulo: "Reativar a peça", consequencia: "Ela volta para a busca e para a venda, com todo o histórico dela." + e5,
                         acao: "reativar", produtoId: c0.id })
            r.push(busca("Escolher outra peça"))
            r.push(nova("Cadastrar como nova", "A desativada continua desativada. Vale conferir se não vira duplicata."))
            return r
        }
        case "codigo_repetido":
            return [busca("Escolher a peça", "Abre a busca. Este item passa a apontar para a peça escolhida; o código, por ser repetido, não é ligado."),
                    nova("Cadastrar como nova", "Cadastra com os dados do XML. O código não é ligado, porque o fornecedor o usa em mais de uma peça. Se vier de novo, o Rustinho pergunta outra vez."),
                    fora]
        case "codigo_de_outra_peca":
            return [c0 ? Object.assign(ligarEm(c0, "Este item passa a apontar para a peça " + c0.codigo + "."), { titulo: "É a mesma peça" }) : busca("É a mesma peça"),
                    nova("É outra peça", "Cadastra uma peça nova. O código " + cf + " continua na peça " + (c0 ? c0.codigo : "") + ". Se vier de novo, o Rustinho pergunta outra vez."),
                    fora]
        case "codigo_so_de_simbolos":
        case "codigo_fraco_sem_gtin":
            return [busca("Escolher a peça", "Liga este item à peça escolhida."),
                    nova("Cadastrar como nova", "Cadastra com os dados do XML."),
                    fora]
        case "peca_pelo_gtin":
            return [c0 ? Object.assign(ligarEm(c0, "O código " + cf + " deste fornecedor passa a apontar para ela."), { titulo: "É esta peça" }) : busca("É esta peça"),
                    busca("Escolher outra peça"),
                    nova("Cadastrar como nova", "Cadastra com os dados do XML.")]
        default:
            return [busca("Escolher a peça", "Liga este item à peça escolhida."),
                    nova("Cadastrar como nova", "Cadastra com os dados do XML."),
                    fora]
        }
    }
    function marcarOpcao(i) {
        const ops = opcoesDe(itemEscolha())
        if (i < 0 || i >= ops.length)
            return
        opcaoMarcada = i
        erroEscolha = ""
        if (ops[i].acao === "buscar") {
            const it = itemEscolha()
            const p = dic[it.pendenciaId] || {}
            escolherPeca.paraEscolha = true
            escolherPeca.pid = it.pendenciaId
            escolherPeca.abrirCom(referenciaDe(it.pendenciaId), primeiraPalavra(p.descricao))
        }
    }
    // Os iguais: o mesmo motivo, o mesmo fornecedor, as mesmas candidatas e as mesmas ações, ainda sem decisão
    // (R1.9, D13). Sem o fornecedor na chave, "Fazer nos N" ligava o código de outro fornecedor sem ele ser visto
    // (T039 I1).
    function fornecedorDe(x) { return chaveDoc((dic[x.pendenciaId] || {}).fornecedorDocumento || "") }
    function iguais() {
        const it = itemEscolha()
        if (!it)
            return []
        const chave = c => (c.candidatos || []).map(x => idDe(x)).sort().join(",")
        const acoes = c => opcoesDe(c).map(o => o.acao + ":" + (o.produtoId || "")).join(",")
        const k = chave(it)
        const f = fornecedorDe(it)
        const a = acoes(it)
        return escolhas().filter(x => x.pendenciaId !== it.pendenciaId && x.motivo === it.motivo && chave(x) === k
                                      && fornecedorDe(x) === f && acoes(x) === a && !pulados[x.pendenciaId])
    }
    function proxima() {
        const it = itemEscolha()
        if (!it)
            return
        if (opcaoMarcada < 0) {
            erroEscolha = "Escolha uma opção (1, 2 ou 3)"
            return
        }
        const op = opcoesDe(it)[opcaoMarcada]
        if (op.acao === "buscar" && !buscada) {
            marcarOpcao(opcaoMarcada)
            return
        }
        const outros = iguais()
        if (fazerNosIguais && outros.length > 0) {
            painelGrupo.outros = outros
            painelGrupo.open()
            return
        }
        gravarEscolha([it.pendenciaId])
    }
    function gravarEscolha(ids) {
        const op = opcoesDe(itemEscolha())[opcaoMarcada]
        const pedido = { tipo: "escolhas", filtro: filtro(), desmarcadas: [], nomes: {}, descartes: [], ligacoes: {},
                         novas: [], reativar: [], impressao: tri.impressao }
        for (const id of ids) {
            if (op.acao === "descartar")
                pedido.descartes.push(id)
            else if (op.acao === "nova")
                pedido.novas.push(id)
            else
                pedido.ligacoes[id] = op.acao === "buscar" ? buscada.produtoId : op.produtoId
            if (op.acao === "reativar")
                pedido.reativar.push(id)
        }
        estado = "gravando"
        const chave = chaveEscolhas
        janela.chamarGerente("xml_lote_aplicar", pedido, r => {
            if (r.ok || !falhaDoSistema(r))
                chaveEscolhas = Api.novaChave()
            estado = "pronto"
            if (!r.ok)
                return tratarErroDoLote(r, () => gravarEscolha(ids))
            escolhidas += r.dados.ligadas + r.dados.criadas + r.dados.irmas
            descartadas += r.dados.descartadas
            precoAberto += r.dados.precoAberto
            pecasCriadas = pecasCriadas.concat(r.dados.pecasCriadas || [])
            somarDestravadas(r.dados)
            anotarLote(r.dados, { escolhidas: r.dados.ligadas + r.dados.criadas + r.dados.irmas,
                                  descartadas: r.dados.descartadas })
            for (const id of ids)
                delete pulados[id]
            const ultima = indiceEscolha >= escolhas().length - 1
            carregar("escolhas")
            Qt.callLater(() => {
                if (estado !== "pronto")
                    return
                if (ultima || escolhas().length === 0 || indiceEscolha >= escolhas().length)
                    irPara("fim")
                else
                    irPara("escolhas")
            })
        }, chave)
    }
    function pular() {
        const it = itemEscolha()
        if (!it)
            return
        pulados[it.pendenciaId] = true
        mudou()
        if (indiceEscolha >= escolhas().length - 1)
            return irPara("fim")
        indiceEscolha++
        irPara("escolhas")
    }
    function anterior() {
        if (indiceEscolha <= 0)
            return
        indiceEscolha--
        irPara("escolhas")
    }
    function compara(a, b) {
        const x = String(a || "").trim()
        const y = String(b || "").trim()
        if (x === "" || y === "")
            return "não informado"
        return compacto(x) === compacto(y) ? "igual" : "diferente"
    }
    // Um item do XML pode trazer mais de um código de barras: basta um deles bater com o da ficha (T039 I5).
    function comparaCodigos(lista, b) {
        const y = String(b || "").trim()
        if ((lista || []).length === 0 || y === "")
            return "não informado"
        return lista.some(x => compacto(x) === compacto(y)) ? "igual" : "diferente"
    }

    // ------------------------------------------------------------------ Ver o que foi feito e Desfazer

    function nomeDoTipo(t) {
        return t === "certezas" ? "Associação automática" : t === "novas" ? "Peças novas" : "Escolhas"
    }
    function abrirLotes() {
        const r = Api.chamar("xml_lote_listar")
        if (r.ok)
            lotes = r.dados
        if (loteAberto !== "")
            abrirItens(loteAberto)
    }
    function abrirItens(id) {
        const r = Api.chamar("xml_lote_itens", { lote: id })
        itensDoLote = r.ok ? r.dados : []
        loteAberto = id
    }
    function caminhoTexto(c) {
        return c === "gtin" ? "pelo código de barras" : c === "codigo_fornecedor" ? "pelo código do fornecedor"
             : c === "escolhida" ? "escolhida por você" : c === "nova" ? "peça nova" : c === "descartada" ? "descartada" : ""
    }
    function excecaoTexto(r) {
        if (r === "sem_codigo")
            return textoE5
        if (r === "codigo_nao_ligado")
            return "O código não foi ligado. Se vier de novo, o Rustinho pergunta outra vez."
        if (r === "codigo_de_outra_peca")
            return "O código continua na outra peça. Se vier de novo, o Rustinho pergunta outra vez."
        return ""
    }
    function textoDesfazer(itens) {
        let criadas = 0, ligacoes = 0, descarte = 0
        for (const x of itens) {
            if (x.acao === "criar") criadas++
            else if (x.acao === "ligar") ligacoes++
            else if (x.acao === "descartar") descarte++
        }
        const partes = []
        if (criadas > 0)
            partes.push(pl(criadas, "1 peça criada será ", criadas + " peças criadas serão ")
                        + (variosCaixas ? pl(criadas, "desativada (ela já pode estar em outro caixa)", "desativadas (elas já podem estar em outro caixa)")
                                        : pl(criadas, "apagada", "apagadas")))
        if (ligacoes > 0)
            partes.push(pl(ligacoes, "1 ligação volta a ser como era", ligacoes + " ligações voltam a ser como eram"))
        partes.push(pl(itens.length, "o item volta para as pendências", "os " + itens.length + " itens voltam para as pendências"))
        let t = partes.length > 1 ? partes.slice(0, -1).join(", ") + " e " + partes[partes.length - 1] : partes[0]
        t = t.charAt(0).toUpperCase() + t.slice(1) + "."
        if (descarte > 0)
            t += " Os itens descartados voltam a ser perguntados."
        return t
    }
    function desfazer(id) {
        const r = Api.chamar("xml_lote_itens", { lote: id })
        const itens = r.ok ? r.dados : []
        janela.confirmarComManter("Desfazer este lote?", textoDesfazer(itens), "Desfazer", () => {
            janela.chamarGerente("xml_lote_desfazer", { lote: id }, d => {
                if (!d.ok) {
                    if (d.campo === "gerente")
                        return
                    if (falhaDoSistema(d))
                        return mostrarFalha(d, () => desfazer(id))
                    textoDoLote[id] = d.erro
                    versao++
                    return
                }
                // Desfeito agora ou já por outra pessoa, o lote não conta mais no Fim desta sessão (M4).
                descontarLote(id)
                if (d.dados.jaDesfeito) {
                    textoDoLote[id] = "Desfeito por " + d.dados.desfeitoPor + " em " + horaDe(d.dados.desfeitoEm) + "."
                    versao++
                    abrirLotes()
                    return
                }
                janela.avisar("Lote desfeito. Os itens voltaram para as pendências.", "sucesso")
                textoDoLote[id] = ""
                abrirLotes()
                carregar(pagina)
            }, Api.novaChave())
        }, "perigo", "Manter")
    }

    function abrirPrecoAberto() {
        const l = []
        for (const id of pecasCriadas) {
            // T039 M3: a ficha é lida de novo a cada vez; a peça pode ter ganhado preço na ficha dela.
            delete fichas[id]
            const f = ficha(id)
            // A marca da própria peça (o núcleo a liga quando o XML veio sem custo): o custo da ficha não serve,
            // porque a peça recém-criada volta com o custo vazio (o custo nasce das compras) e todas entravam aqui.
            if (f && f.precoAberto)
                l.push({ id: id, codigo: f.codigo, nome: f.nome })
        }
        listaPrecoAberto = l
        verPrecoAberto = true
    }

    // ------------------------------------------------------------------ atalhos

    readonly property bool ativa: tela.StackView.status === StackView.Active
    // T039 M3: de volta da ficha de uma peça, a lista do preço aberto é refeita.
    onAtivaChanged: if (ativa && verPrecoAberto) abrirPrecoAberto()
    Shortcut {
        sequences: ["Ctrl+Return", "Ctrl+Enter"]
        enabled: tela.ativa && tela.pagina === "novas" && tela.estado === "pronto"
        onActivated: tela.cadastrar()
    }
    // T039 M2: durante a gravação, os atalhos não mexem na página.
    Shortcut { sequence: "Alt+Left"; enabled: tela.ativa && tela.pagina === "escolhas" && tela.estado === "pronto"; onActivated: tela.anterior() }
    Shortcut { sequence: "Alt+P"; enabled: tela.ativa && tela.pagina === "escolhas" && tela.estado === "pronto"; onActivated: tela.pular() }

    // ------------------------------------------------------------------ o desenho

    Rectangle { anchors.fill: parent; color: Tema.fundo }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        Cabecalho {
            id: cabecalho
            Layout.fillWidth: true
            sensivel: true
            titulo: tela.pagina === "novas" ? tela.pl(tela.contagem().novas, "1 peça nova", tela.contagem().novas + " peças novas")
                  : tela.pagina === "lote" ? "O que foi feito neste computador"
                  : "Pendências de identificação"
            // A seta vai pelo caminho do Cabecalho (janela.retornar(true) → tela.aoEsc(true)), o mesmo do Esc. Um
            // onVoltar aqui somaria ao dele: a seta voltava duas páginas (D-T038-seta).
            Rotulo {
                objectName: "guardadoAs"
                visible: rascunho.status !== ""
                text: rascunho.status
                color: rascunho.falhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: 6
            }
        }

        Rotulo {
            objectName: "rotuloDaPagina"
            Layout.leftMargin: Tema.margem
            Layout.rightMargin: Tema.margem
            Layout.fillWidth: true
            text: tela.pagina === "triagem" ? "PEÇAS"
                : tela.pagina === "escolhas" ? "PENDÊNCIAS DE IDENTIFICAÇÃO · ESCOLHA " + (tela.indiceEscolha + 1) + " DE " + tela.escolhas().length
                : "PENDÊNCIAS DE IDENTIFICAÇÃO"
            wrapMode: Text.WordWrap
        }

        // O trabalho guardado volta na página em que parou (a triagem, as novas ou as escolhas): a frase fica acima
        // das páginas, para aparecer em qualquer uma, até a pessoa mexer de novo (mudou()).
        Nota {
            objectName: "avisoRestaurado"
            readonly property bool ehAviso: true
            ProtecaoAviso {}
            visible: tela.avisoRestaurado !== ""
            Layout.leftMargin: Tema.margem
            Layout.rightMargin: Tema.margem
            Layout.topMargin: 6
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: tela.avisoRestaurado
        }

        // Estados que valem para a tela toda (§7).
        Faixa {
            objectName: "faixaEstado"
            Layout.fillWidth: true
            Layout.margins: Tema.margem
            visible: tela.estado === "velha" || tela.estado === "falha"
            Nota {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: tela.estado === "velha" ? "Os cadastros mudaram desde a conferência. Confira de novo."
                                              : "Não deu para terminar agora. Nada foi gravado. Tente de novo em instantes."
            }
            Botao {
                objectName: "botaoEstado"
                text: tela.estado === "velha" ? "Conferir de novo" : "Tentar de novo"
                onClicked: {
                    if (tela.estado === "velha") {
                        tela.carregar(tela.pagina)
                    } else {
                        const f = tela.refazer
                        tela.estado = "pronto"
                        if (f) f()
                        else tela.carregar(tela.pagina)
                    }
                }
            }
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            // Carregando (a triagem e o gravar): a seta continua viva.
            ColumnLayout {
                anchors.centerIn: parent
                visible: tela.estado === "carregando" || tela.estado === "gravando"
                BusyIndicator {
                    Layout.alignment: Qt.AlignHCenter
                    running: !Tema.movimentoReduzido && parent.visible
                    visible: !Tema.movimentoReduzido
                }
                Nota {
                    objectName: "textoCarregando"
                    Layout.alignment: Qt.AlignHCenter
                    text: tela.estado === "gravando" && tela.textoGravando !== "" ? tela.textoGravando : "Separando os itens…"
                }
            }

            // Vazio: centrado na área toda.
            ColumnLayout {
                objectName: "estadoVazio"
                anchors.centerIn: parent
                width: Math.min(parent.width - 2 * Tema.margem, 520)
                visible: tela.estado === "vazio" && tela.pagina === "triagem"
                spacing: 14
                Titulo {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    text: tela.filtroFornecedor !== "" ? "Nenhum item deste fornecedor neste monte."
                                                       : "Nenhum item de XML esperando. Tudo organizado."
                }
                // Sem botão de texto para voltar (D-V1 e V-5: só a seta volta); no filtro, "Ver todos" (D-T038-vazio).
                Botao {
                    objectName: "botaoVazio"
                    Layout.alignment: Qt.AlignHCenter
                    visible: tela.filtroFornecedor !== ""
                    text: "Ver todos"
                    onClicked: {
                        tela.filtroFornecedor = ""
                        tela.carregar("triagem")
                    }
                }
            }

            Loader {
                anchors.fill: parent
                active: tela.estado !== "carregando" && !(tela.estado === "vazio" && tela.pagina === "triagem")
                visible: active && tela.estado !== "gravando"
                sourceComponent: tela.pagina === "novas" ? paginaNovas
                               : tela.pagina === "escolhas" ? paginaEscolhas
                               : tela.pagina === "fim" ? paginaFim
                               : tela.pagina === "lote" ? paginaLote
                               : paginaTriagem
            }
        }
    }

    // ================================================================== Triagem

    Component {
        id: paginaTriagem
        Flickable {
            ArrastoLista {}
            id: rolagemTri
            objectName: "rolagemTriagem"
            // T039, parecer 2: o Tab que chega ao "Ver o que foi feito" (abaixo da lista dos fornecedores) rola até ele.
            SeguirFoco { rolagem: rolagemTri }
            // 016 T038 (D20, caso D): depois do conteúdo, só a folga do fim (antes sobrava margem e meia).
            contentHeight: colTri.y + colTri.implicitHeight + Tema.margem
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            FolgaDoFim { objectName: "fimDeRolagemTriagem"; y: colTri.y + colTri.implicitHeight }
            ColumnLayout {
                id: colTri
                x: Tema.margem
                y: Tema.margem / 2
                width: parent.width - 2 * Tema.margem
                spacing: 14

                Titulo {
                    objectName: "fraseTriagem"
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    readonly property int n: tela.totalInicial
                    text: tela.chaveNfe !== ""
                          ? tela.pl(n, "1 item desta nota esperando virar peça.", n + " itens desta nota esperando virar peça.")
                          : tela.pl(n, "1 item de XML esperando virar peça. O Rustinho já separou tudo em três montes.",
                                    n + " itens de XML esperando virar peça. O Rustinho já separou tudo em três montes.")
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4
                    ProgressBar {
                        Layout.fillWidth: true
                        from: 0
                        to: Math.max(1, tela.totalInicial)
                        value: tela.resolvidas()
                    }
                    Rotulo {
                        objectName: "barraResolvidas"
                        text: tela.resolvidas() + " de " + tela.totalInicial + " resolvidas"
                    }
                }
                Botao {
                    objectName: "filtroFornecedorAtivo"
                    visible: tela.filtroFornecedor !== ""
                    tipo: "secundario"
                    text: "Só " + tela.nomeDoFornecedor(tela.filtroFornecedor, tela.nomesFornecedor) + " ✕"
                    onClicked: { tela.filtroFornecedor = ""; tela.carregar("triagem") }
                }

                GridLayout {
                    objectName: "cartoes"
                    Layout.fillWidth: true
                    columns: Tema.estreito ? 1 : 3
                    columnSpacing: 14
                    rowSpacing: 14

                    Faixa {
                        objectName: "cartaoCertezas"
                        visible: !!tela.certezasLote && tela.certezasLote.total > 0
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignTop
                        Layout.preferredWidth: 1
                        titulo: "FEITO PELO RUSTINHO"
                        Titulo {
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            readonly property int n: tela.certezasLote ? tela.certezasLote.total : 0
                            text: tela.pl(n, "1 já associada", n + " já associadas")
                        }
                        Nota {
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: "O código de barras ou o código do fornecedor batia com uma peça só. Não havia outra escolha, então o Rustinho associou."
                        }
                        Rotulo {
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: {
                                const c = tela.certezasLote
                                if (!c) return ""
                                const p = []
                                if (c.gtin > 0) p.push(c.gtin + " pelo código de barras")
                                if (c.codigo > 0) p.push(c.codigo + " pelo código do fornecedor")
                                return p.join(" · ")
                            }
                        }
                        Flow {
                            Layout.fillWidth: true
                            spacing: 8
                            Botao {
                                objectName: "botaoVerCertezas"
                                tipo: "secundario"
                                text: "Ver a lista"
                                onClicked: { tela.loteAberto = tela.certezasLote.id; tela.abertoNoLote = false; tela.irPara("lote") }
                            }
                            Botao {
                                objectName: "botaoDesfazerCertezas"
                                tipo: "discreto"
                                text: "Desfazer"
                                onClicked: tela.desfazer(tela.certezasLote.id)
                            }
                        }
                    }

                    Faixa {
                        objectName: "cartaoNovas"
                        visible: tela.contagem().novas > 0
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignTop
                        Layout.preferredWidth: 1
                        titulo: "SEU PRÓXIMO PASSO"
                        Titulo {
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            readonly property int n: tela.contagem().novas
                            text: tela.pl(n, "1 peça nova", n + " peças novas")
                        }
                        Nota {
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: "Não existem no cadastro. NCM, CEST, origem e custo já vêm do XML. Você só confere os nomes numa tabela e cadastra todas de uma vez."
                        }
                        Rotulo {
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: {
                                void tela.versao
                                const v = tela.valeConferir()
                                const ok = tela.ordemNovas.length - v
                                const p = []
                                if (v > 0) p.push(tela.pl(v, "1 nome merece um olhar", v + " nomes merecem um olhar"))
                                if (ok > 0) p.push(tela.pl(ok, "1 parece pronto", ok + " parecem prontos"))
                                return p.join(" · ")
                            }
                        }
                        Botao {
                            objectName: "botaoRevisarNovas"
                            text: "Revisar e cadastrar →"
                            onClicked: tela.irPara("novas")
                        }
                    }

                    Faixa {
                        objectName: "cartaoEscolhas"
                        visible: tela.contagem().escolhas > 0
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignTop
                        Layout.preferredWidth: 1
                        titulo: tela.contagem().novas > 0 ? "DEPOIS" : "SEU PRÓXIMO PASSO"
                        Titulo {
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            readonly property int n: tela.contagem().escolhas
                            text: tela.pl(n, "1 precisa da sua escolha", n + " precisam da sua escolha")
                        }
                        Nota {
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: "Aqui há mais de um caminho. O Rustinho não decide por você: mostra as opções lado a lado e diz o que acontece em cada uma."
                        }
                        Botao {
                            objectName: "botaoComecarEscolhas"
                            text: "Começar →"
                            onClicked: { tela.indiceEscolha = 0; tela.irPara("escolhas") }
                        }
                    }
                }

                // Por fornecedor.
                Faixa {
                    objectName: "porFornecedor"
                    Layout.fillWidth: true
                    visible: tela.filtroFornecedor === "" && Object.keys(tela.tri ? tela.tri.porFornecedor : {}).length > 1
                    titulo: "POR FORNECEDOR · TOQUE PARA TRABALHAR SÓ NELE"
                    Repeater {
                        model: Object.keys(tela.tri ? tela.tri.porFornecedor : {})
                        delegate: Botao {
                            required property var modelData
                            required property int index
                            objectName: "fornecedor" + index
                            tipo: "discreto"
                            readonly property var c: tela.tri.porFornecedor[modelData]
                            text: tela.nomeDoFornecedor(modelData, tela.nomesFornecedor) + " · " + (c.novas + c.escolhas + c.gerente)
                            onClicked: { tela.filtroFornecedor = modelData; tela.carregar("triagem") }
                        }
                    }
                }

                // Por motivo.
                Faixa {
                    objectName: "porMotivo"
                    Layout.fillWidth: true
                    visible: tela.contagem().escolhas > 0
                    titulo: "AS " + tela.contagem().escolhas + " ESCOLHAS, POR MOTIVO"
                    Repeater {
                        model: {
                            const m = {}
                            for (const x of tela.escolhas())
                                m[x.motivo] = (m[x.motivo] || 0) + 1
                            return Object.keys(m).map(k => ({ motivo: k, n: m[k] }))
                        }
                        delegate: Nota {
                            required property var modelData
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: modelData.n + " · " + tela.pergunta(modelData.motivo, false)
                        }
                    }
                }

                // O gerente.
                Faixa {
                    id: faixaGerente
                    readonly property bool ehAviso: true
                    ProtecaoAviso { parent: faixaGerente }
                    objectName: "linhaGerente"
                    Layout.fillWidth: true
                    visible: tela.contagem().gerente > 0
                    readonly property int n: tela.contagem().gerente
                    readonly property bool pode: visible && tela.janela.podeGerente("simultaneidade", true)
                    Nota {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: faixaGerente.n === 1 ? "1 espera o gerente, em Diferenças entre caixas."
                                                   : faixaGerente.n + " esperam o gerente, em Diferenças entre caixas."
                    }
                    Botao {
                        objectName: "botaoDiferencas"
                        visible: faixaGerente.pode
                        tipo: "secundario"
                        text: "Abrir Diferenças entre caixas →"
                        onClicked: tela.janela.guiar("requisito:pecas.disputa", "", () => tela.carregar("triagem"))
                    }
                    Rotulo {
                        visible: !faixaGerente.pode
                        text: "Para isto, chame um gerente."
                    }
                }

                Botao {
                    objectName: "botaoVerFeito"
                    visible: tela.lotes.length > 0
                    tipo: "discreto"
                    text: "Ver o que foi feito"
                    onClicked: { tela.loteAberto = ""; tela.abertoNoLote = false; tela.irPara("lote") }
                }

                Nota {
                    objectName: "rodapeTriagem"
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "Pode parar quando quiser: o que você já fez fica guardado. Nada aqui mexe em estoque, preço de peça que já existe ou nota de compra."
                }
            }
        }
    }

    // ================================================================== Peças novas

    property Item filtrosNovas: tela
    property Item listaNovas: null
    property Item botaoCadastrar: tela
    property Item botaoDepois: tela

    Component {
        id: paginaNovas
        ColumnLayout {
            id: colNovas
            // 016 T038 (D20, caso F; D-T038-rodape): a lista encosta na barra presa, sem o espaço entre as duas; o
            // espaço de 8 entre as outras partes vem do Layout.topMargin de cada uma.
            spacing: 0
            // 016 T038 (D-T038-baixa): na janela mais baixa (340 × 480) o topo, as pílulas e a barra tomavam a altura
            // toda: a lista ficava com altura zero e o botão de cadastrar saía cortado (t038j). Ali as duas notas de
            // ajuda saem, e a lista e os botões cabem.
            readonly property bool baixa: Tema.altura < 500
            // As pílulas numa linha só (a soma das larguras, que não depende da largura do Flow) cabem?
            readonly property bool filtrosApertados: pilulas._soma > width - 2 * Tema.margem
            Component.onCompleted: {
                tela.listaNovas = lista
                tela.botaoCadastrar = cadastrarBotao
                tela.botaoDepois = depoisBotao
                tela.filtrosNovas = Qt.binding(() => colNovas.filtrosApertados ? seletorFiltro.combo : pilulas)
            }
            Component.onDestruction: tela.listaNovas = null

            Nota {
                visible: !colNovas.baixa
                Layout.fillWidth: true
                Layout.leftMargin: Tema.margem
                Layout.rightMargin: Tema.margem
                wrapMode: Text.WordWrap
                text: "Confira só os nomes. NCM, CEST, origem e custo vêm do XML e já estão preenchidos. A tecla Tab passa pela caixa de marcar e pelo nome de cada linha; o Espaço marca ou desmarca."
            }
            // 016 T039 (I4, D-T039-filtros): quando as pílulas não cabem numa linha (muitos fornecedores ou a janela
            // estreita), elas empilhavam e a tabela ficava sem altura. Aí o mesmo filtro vira uma lista de escolha
            // (a Selecao, a janelinha de cartões das listas comuns, T072): uma linha só, nada cortado.
            Selecao {
                id: seletorFiltro
                objectName: "seletorFiltrosNovas"
                visible: colNovas.filtrosApertados
                rotulo: "Mostrar"
                tituloDaEscolha: "Mostrar quais peças"
                Layout.topMargin: 8
                Layout.leftMargin: Tema.margem
                Layout.rightMargin: Tema.margem
                Layout.fillWidth: true
                modelo: pilulas.modelo.map(o => o.nome)
                indice: seletorFiltro.doAtual()
                function doAtual() { return Math.max(0, pilulas.modelo.findIndex(o => o.id === pilulas.atual)) }
                onEscolhido: {
                    const id = pilulas.modelo[indice] ? pilulas.modelo[indice].id : ""
                    // Na lista, escolher de novo o "olhar" já escolhido não o desliga (a pílula alterna; a lista, não).
                    if (!(id === "olhar" && tela.soOlhar))
                        tela.escolherFiltroNovas(id)
                    // A escolha do ComboBox desfaz a ligação do índice; ela volta a seguir o filtro da tela.
                    indice = Qt.binding(() => seletorFiltro.doAtual())
                }
            }
            Pilulas {
                id: pilulas
                objectName: "filtrosNovas"
                visible: !colNovas.filtrosApertados
                Layout.topMargin: 8
                Layout.leftMargin: Tema.margem
                Layout.rightMargin: Tema.margem
                Layout.fillWidth: true
                pequenas: true
                modelo: {
                    void tela.versao
                    const m = [{ id: "", nome: "Todos" }]
                    if (tela.tri)
                        for (const d of Object.keys(tela.tri.porFornecedor))
                            if (tela.tri.porFornecedor[d].novas > 0)
                                m.push({ id: "f:" + d, nome: tela.nomeDoFornecedor(d, tela.nomesFornecedor) })
                    const v = tela.valeConferir()
                    if (v > 0)
                        m.push({ id: "olhar", nome: tela.pl(v, "Só o que merece um olhar", "Só os " + v + " que merecem um olhar") })
                    return m
                }
                atual: tela.soOlhar ? "olhar" : tela.filtroFornecedor !== "" ? "f:" + tela.filtroFornecedor : ""
                onEscolhido: id => tela.escolherFiltroNovas(id)
            }

            // O cabeçalho da tabela (só na janela larga; na estreita, cada linha é um cartão).
            RowLayout {
                visible: !Tema.estreito
                Layout.topMargin: 8
                Layout.leftMargin: Tema.margem + 40
                Layout.rightMargin: Tema.margem + 48
                Layout.fillWidth: true
                spacing: 8
                Rotulo { text: "Nome da peça"; Layout.fillWidth: true }
                Rotulo { text: "Código original"; Layout.preferredWidth: 110 }
                Rotulo { text: "Fornecedor · código dele"; Layout.preferredWidth: 170 }
                Rotulo { text: "NCM"; Layout.preferredWidth: 80 }
                Rotulo { text: "CEST"; Layout.preferredWidth: 70 }
                Rotulo { text: "Un."; Layout.preferredWidth: 40 }
                Rotulo { text: "Custo"; Layout.preferredWidth: 80 }
            }

            ListView {
                ArrastoLista {}
                id: lista
                objectName: "listaNovas"
                Layout.topMargin: 8
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                model: modeloNovas
                boundsBehavior: Flickable.StopAtBounds
                highlightMoveDuration: Tema.duracaoPosicao(120)
                ScrollBar.vertical: ScrollBar {}
                onAtYEndChanged: if (atYEnd && count > 0) Qt.callLater(() => tela.deslizar(true))
                onAtYBeginningChanged: if (atYBeginning && tela.inicioJanela > 0) Qt.callLater(() => tela.deslizar(false))
                footer: FolgaDoFim { objectName: "fimDeListaNovas" }
                delegate: Rectangle {
                    id: linha
                    required property string pid
                    required property int posicao
                    required property int index
                    readonly property var info: tela.infoNovas[pid] || ({})
                    readonly property var p: tela.dic[pid] || ({})
                    readonly property bool marcadaAqui: tela.marcada(pid)
                    readonly property bool descartada: tela.estaDescartada(pid)
                    readonly property var ligada: tela.ligacaoDe(pid)
                    readonly property string problema: tela.problemaDe(pid)
                    property alias caixa: caixa
                    property alias campoNome: campoNome
                    width: ListView.view.width
                    height: grade.implicitHeight + 16
                    // V-6: a faixa do tema (no Planeta Roxo, as faixas roxas e o texto invertido pela palette.window).
                    color: Tema.faixa(index % 2 === 1)
                    palette.window: color

                    GridLayout {
                        id: grade
                        x: Tema.margem
                        y: 8
                        width: parent.width - 2 * Tema.margem
                        columns: Tema.estreito ? 2 : 3
                        columnSpacing: 8
                        rowSpacing: 4

                        Marcar {
                            id: caixa
                            objectName: "caixaLinha" + linha.posicao
                            Layout.alignment: Qt.AlignTop
                            checked: linha.marcadaAqui
                            onToggled: tela.alternar(linha.pid)
                            Keys.onTabPressed: event => { campoNome.forceActiveFocus(); event.accepted = true }
                            Keys.onBacktabPressed: event => { tela.focarLinha(linha.posicao - 1, "nome"); event.accepted = true }
                            Keys.onReturnPressed: event => { tela.abrirAcoes(linha.pid); event.accepted = true }
                            Keys.onEnterPressed: event => { tela.abrirAcoes(linha.pid); event.accepted = true }
                            // Ao trocar a linha atual, a ListView dá o foco à raiz da linha (um Rectangle) e o tira
                            // da caixa clicada; o foco volta para ela (sem isso o clique de mouse deixava o foco perdido).
                            onActiveFocusChanged: if (activeFocus && lista.currentIndex !== linha.index) { lista.currentIndex = linha.index; caixa.forceActiveFocus() }
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            TextField {
                                id: campoNome
                                objectName: "nomeLinha" + linha.posicao
                                Layout.fillWidth: true
                                text: tela.nomeDe(linha.pid)
                                enabled: !linha.descartada && !linha.ligada
                                font.strikeout: linha.descartada
                                font.family: Tema.texto
                                color: Tema.tinta
                                selectByMouse: true
                                background: Rectangle {
                                    color: Tema.papel
                                    radius: Tema.raioCampo
                                    border.width: campoNome.activeFocus ? 2 : 1
                                    border.color: linha.problema !== "" ? Tema.vermelho : campoNome.activeFocus ? Tema.principal : Tema.bordaCartao
                                }
                                onTextEdited: tela.mudarNome(linha.pid, text)
                                Keys.onTabPressed: event => { tela.focarLinha(linha.posicao + 1, "caixa"); event.accepted = true }
                                Keys.onBacktabPressed: event => { caixa.forceActiveFocus(); event.accepted = true }
                                Keys.onReturnPressed: event => { tela.abrirAcoes(linha.pid); event.accepted = true }
                                Keys.onEnterPressed: event => { tela.abrirAcoes(linha.pid); event.accepted = true }
                                // O mesmo da caixa: o nome clicado fica com o foco depois de virar a linha atual.
                                onActiveFocusChanged: if (activeFocus && lista.currentIndex !== linha.index) { lista.currentIndex = linha.index; campoNome.forceActiveFocus() }
                            }
                            Nota {
                                visible: !!linha.info.noXml && linha.info.noXml !== tela.nomeDe(linha.pid)
                                Layout.fillWidth: true
                                wrapMode: Text.WordWrap
                                text: "no XML: " + (linha.info.noXml || "")
                            }
                            Nota {
                                readonly property bool ehAviso: true
                                ProtecaoAviso {}
                                visible: !!linha.info.valeConferir
                                text: "nome abreviado: vale conferir"
                            }
                            Nota {
                                readonly property bool ehAviso: true
                                ProtecaoAviso {}
                                objectName: "problemaLinha" + linha.posicao
                                visible: linha.problema !== ""
                                Layout.fillWidth: true
                                wrapMode: Text.WordWrap
                                color: Tema.vermelhoNo(linha.color)
                                text: linha.problema
                            }
                            RowLayout {
                                visible: linha.descartada || !!linha.ligada
                                Layout.fillWidth: true
                                Nota {
                                    readonly property bool ehAviso: true
                                    ProtecaoAviso { visible: !!linha.descartada }
                                    Layout.fillWidth: true
                                    wrapMode: Text.WordWrap
                                    text: linha.descartada
                                          ? "Será descartada. Ela não vira peça; na nota de compra, marque 'Não lançar' em Compras."
                                          : linha.ligada ? "Será ligada a " + linha.ligada.codigo + " · " + linha.ligada.nome : ""
                                }
                                Botao {
                                    tipo: "discreto"
                                    text: "Voltar atrás"
                                    onClicked: tela.voltarAtras(linha.pid)
                                }
                            }
                            // Na janela estreita, os dados vão por baixo do nome, sem rolar para o lado.
                            // Cada texto fica na largura da linha e quebra quando não cabe (um nome de fornecedor
                            // comprido saía cortado na borda em 340 × 480; T039, parecer 2, I3).
                            Flow {
                                id: dadosEstreitos
                                visible: Tema.estreito
                                Layout.fillWidth: true
                                spacing: 10
                                Rotulo {
                                    width: Math.min(implicitWidth, dadosEstreitos.width); wrapMode: Text.WrapAnywhere
                                    text: "Código original: " + (linha.info.codigoOriginal || "—")
                                }
                                Rotulo {
                                    objectName: Tema.estreito ? "fornecedorLinha" + linha.posicao : ""
                                    width: Math.min(implicitWidth, dadosEstreitos.width); wrapMode: Text.Wrap
                                    text: tela.nomeDoFornecedor(linha.p.fornecedorDocumento) + " · " + (linha.p.codigoFornecedor || "—")
                                }
                                Rotulo {
                                    width: Math.min(implicitWidth, dadosEstreitos.width); wrapMode: Text.Wrap
                                    text: "NCM " + (linha.p.ncm || "—") + " · CEST " + (linha.p.cest || "—")
                                }
                                Rotulo { text: "Un. " + (linha.p.unidade || "—") }
                                Rotulo { objectName: "custoLinha" + linha.posicao; text: "Custo " + tela.dinheiro(linha.p.valorUnitario) }
                            }
                        }

                        RowLayout {
                            visible: !Tema.estreito
                            Layout.alignment: Qt.AlignTop
                            spacing: 8
                            Rotulo { text: linha.info.codigoOriginal || "—"; Layout.preferredWidth: 110; elide: Text.ElideRight }
                            Rotulo {
                                text: tela.nomeDoFornecedor(linha.p.fornecedorDocumento) + " · " + (linha.p.codigoFornecedor || "—")
                                Layout.preferredWidth: 170
                                wrapMode: Text.WrapAnywhere
                            }
                            Rotulo { text: linha.p.ncm || "—"; Layout.preferredWidth: 80 }
                            Rotulo { text: linha.p.cest || "—"; Layout.preferredWidth: 70 }
                            Rotulo { text: linha.p.unidade || "—"; Layout.preferredWidth: 40 }
                            Rotulo {
                                objectName: Tema.estreito ? "" : "custoLinha" + linha.posicao
                                text: tela.dinheiro(linha.p.valorUnitario)
                                Layout.preferredWidth: 80
                            }
                            Botao {
                                tipo: "discreto"
                                text: "…"
                                onClicked: tela.abrirAcoes(linha.pid)
                            }
                        }
                        Botao {
                            visible: Tema.estreito
                            Layout.columnSpan: 2
                            tipo: "discreto"
                            text: "…"
                            onClicked: tela.abrirAcoes(linha.pid)
                        }
                    }
                }
            }

            // A barra de baixo, presa.
            Item {
                objectName: "barraNovas"
                Layout.fillWidth: true
                implicitHeight: barra.implicitHeight + 10 + Tema.margem
                SuperficieCartao {
                    objectName: "barraNovasCartao"
                    anchors.fill: parent
                    anchors.bottomMargin: Tema.alturaSombraCartao
                    ColumnLayout {
                        id: barra
                        x: Tema.margem
                        y: 10
                        width: parent.width - 2 * Tema.margem
                        spacing: 6
                        readonly property var c: tela.contagemNovas()
                        Rotulo {
                            objectName: "contagemNovas"
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: {
                                const c = barra.c
                                const p = [tela.pl(c.marcadas, "1 marcada", c.marcadas + " marcadas")]
                                if (c.mudados > 0)
                                    p.push(tela.pl(c.mudados, "1 nome mudado por você", c.mudados + " nomes mudados por você"))
                                return p.join(" · ")
                            }
                        }
                        Nota {
                            visible: !colNovas.baixa
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: "Cada peça nasce com o código do fornecedor ligado a ela. Na próxima nota, o Rustinho já reconhece sozinho."
                        }
                        Nota {
                            objectName: "avisoDescarte"
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            visible: barra.c.descartes > 0 && !(tela.janela.estado.usuario && tela.janela.estado.usuario.gerente)
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: tela.pl(barra.c.descartes, "Para descartar 1 item, um gerente precisa confirmar.",
                                          "Para descartar " + barra.c.descartes + " itens, um gerente precisa confirmar.")
                        }
                        Flow {
                            Layout.fillWidth: true
                            spacing: 8
                            layoutDirection: Qt.RightToLeft
                            Botao {
                                id: cadastrarBotao
                                objectName: "botaoCadastrar"
                                visible: barra.c.marcadas > 0
                                text: barra.c.problemas > 0
                                      ? tela.pl(barra.c.problemas, "Falta conferir 1 linha", "Falta conferir " + barra.c.problemas + " linhas")
                                      : tela.pl(barra.c.marcadas, "Cadastrar a peça", "Cadastrar as " + barra.c.marcadas + " peças")
                                onClicked: tela.cadastrar()
                            }
                            Botao {
                                id: depoisBotao
                                objectName: "botaoDepois"
                                tipo: "secundario"
                                text: "Deixar para depois"
                                onClicked: tela.irPara("triagem")
                            }
                        }
                    }
                }
            }
        }
    }

    function abrirAcoes(pid) {
        painelAcoes.pid = pid
        painelAcoes.open()
    }
    Painel {
        id: painelAcoes
        property string pid: ""
        titulo: "Não é peça nova?"
        contentItem: ColumnLayout {
            spacing: 10
            Botao {
                objectName: "acaoJaExiste"
                Layout.fillWidth: true
                tipo: "secundario"
                text: "Já existe: escolher a peça"
                onClicked: {
                    const id = painelAcoes.pid
                    const p = tela.dic[id] || {}
                    painelAcoes.close()
                    escolherPeca.paraEscolha = false
                    escolherPeca.pid = id
                    escolherPeca.abrirCom(tela.referenciaDe(id),
                                          tela.primeiraPalavra(p.descricao || (tela.infoNovas[id] ? tela.infoNovas[id].noXml : "")))
                }
            }
            Botao {
                objectName: "acaoDescartar"
                Layout.fillWidth: true
                tipo: "perigo"
                text: "Não é peça de revenda: descartar"
                onClicked: { tela.descartar(painelAcoes.pid); painelAcoes.close() }
            }
        }
    }
    EscolherPeca {
        id: escolherPeca
        property bool paraEscolha: false
        // A pendência da busca. A `referencia` é o texto "Na nota: …" que a janelinha mostra (ESCP, T024c).
        property string pid: ""
        onEscolhida: produtoId => {
            if (paraEscolha) {
                const f = tela.ficha(produtoId)
                tela.buscada = { produtoId: produtoId, codigo: f ? f.codigo : "", nome: f ? f.nome : "" }
            } else {
                tela.ligar(pid, produtoId)
            }
            close()
        }
    }

    // ================================================================== Escolhas

    Component {
        id: paginaEscolhas
        ColumnLayout {
            id: pagEsc
            spacing: 0
            readonly property var it: tela.itemEscolha()
            readonly property var p: it ? (tela.dic[it.pendenciaId] || {}) : ({})
            readonly property var ops: tela.opcoesDe(it)
            readonly property var outros: tela.iguais()

            Flickable {
                ArrastoLista { id: arrastoLista3 }
                Layout.fillWidth: true
                Layout.fillHeight: true
                contentHeight: colEsc.implicitHeight + Tema.margem
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                ColumnLayout {
                    id: colEsc
                    x: Tema.margem
                    width: parent.width - 2 * Tema.margem
                    spacing: 12
                    ProgressBar {
                        Layout.fillWidth: true
                        from: 0
                        to: Math.max(1, tela.escolhas().length)
                        value: tela.indiceEscolha + 1
                    }
                    Titulo {
                        objectName: "perguntaEscolha"
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: {
                            const i = pagEsc.it
                            if (!i) return ""
                            const c0 = i.candidatos && i.candidatos.length ? tela.ficha(tela.idDe(i.candidatos[0])) : null
                            return tela.pergunta(i.motivo, i.motivo === "peca_desativada" && !!c0 && !!c0.juntadaCom)
                        }
                    }
                    Faixa {
                        objectName: "veioNoXml"
                        Layout.fillWidth: true
                        titulo: "O QUE VEIO NO XML"
                        readonly property var p: pagEsc.p
                        Titulo { Layout.fillWidth: true; wrapMode: Text.WordWrap; text: pagEsc.p.descricao || "" }
                        Flow {
                            Layout.fillWidth: true
                            spacing: 14
                            Rotulo { text: "Fornecedor: " + tela.nomeDoFornecedor(pagEsc.p.fornecedorDocumento) }
                            Rotulo { text: "Nota: " + (pagEsc.p.numeroNfe || "—") }
                            Rotulo { text: "Código no fornecedor: " + (pagEsc.p.codigoFornecedor || "—") }
                            Rotulo { text: "Código de barras: " + (tela.codigosDeBarras(pagEsc.p.gtins).join(", ") || "—") }
                            Rotulo { text: "NCM · CEST: " + (pagEsc.p.ncm || "—") + " · " + (pagEsc.p.cest || "—") }
                            Rotulo {
                                objectName: "valorEscolha"
                                text: "Quantidade · valor: " + (pagEsc.p.quantidade || "—") + " · " + tela.dinheiro(pagEsc.p.valorUnitario)
                            }
                        }
                    }
                    // As candidatas, com o que compara (sempre em texto junto da cor).
                    Repeater {
                        model: pagEsc.it ? tela.candidatas(pagEsc.it) : []
                        delegate: Faixa {
                            id: cand
                            required property var modelData
                            Layout.fillWidth: true
                            readonly property var f: tela.ficha(modelData.id)
                            readonly property var px: tela.dic[tela.itemEscolha() ? tela.itemEscolha().pendenciaId : ""] || ({})
                            titulo: modelData.codigo !== "" ? modelData.codigo + " · " + modelData.nome : "Peça não encontrada"
                            Flow {
                                Layout.fillWidth: true
                                spacing: 14
                                Repeater {
                                    model: [
                                        { r: "Código de barras", v: tela.comparaCodigos(tela.codigosDeBarras(cand.px.gtins), cand.f ? cand.f.codigoBarras : "") },
                                        { r: "NCM", v: tela.compara(cand.px.ncm, cand.f ? cand.f.ncm : "") },
                                        { r: "Unidade", v: tela.compara(cand.px.unidade, cand.f ? cand.f.unidade : "") }
                                    ]
                                    delegate: Rotulo {
                                        required property var modelData
                                        text: modelData.r + ": " + modelData.v
                                        color: modelData.v === "igual" ? Tema.verdeEscuroNo(palette.window)
                                             : modelData.v === "diferente" ? Tema.vermelhoNo(palette.window) : Tema.apagadoNo(palette.window)
                                    }
                                }
                            }
                        }
                    }
                    GridLayout {
                        objectName: "opcoesEscolha"
                        Layout.fillWidth: true
                        columns: Tema.estreito ? 1 : Math.max(1, Math.min(3, pagEsc.ops.length))
                        columnSpacing: 10
                        rowSpacing: 10
                        Repeater {
                            model: pagEsc.ops
                            delegate: SuperficieCartao {
                                id: opcao
                                required property var modelData
                                required property int index
                                objectName: "opcao" + (index + 1)
                                readonly property bool marcadaAqui: tela.opcaoMarcada === index
                                Layout.fillWidth: true
                                Layout.alignment: Qt.AlignTop
                                Layout.preferredWidth: 1
                                implicitHeight: colOp.implicitHeight + 24
                                radius: Tema.raio
                                color: marcadaAqui ? Tema.cartaoDestaque : Tema.cartao
                                focoDoCartao: activeFocus
                                activeFocusOnTab: true
                                Keys.onSpacePressed: tela.marcarOpcao(index)
                                MouseArea {
                                    PointHandler { onGrabChanged: (t, p) => arrastoLista3.observar(t, p) }
                                    anchors.fill: parent; onClicked: tela.marcarOpcao(opcao.index)
                                }
                                ColumnLayout {
                                    id: colOp
                                    x: 12
                                    y: 12
                                    width: parent.width - 24
                                    spacing: 6
                                    Titulo {
                                        Layout.fillWidth: true
                                        wrapMode: Text.WordWrap
                                        text: (opcao.index + 1) + "  " + opcao.modelData.titulo + (opcao.marcadaAqui ? "  ✓" : "")
                                    }
                                    Nota {
                                        Layout.fillWidth: true
                                        wrapMode: Text.WordWrap
                                        text: opcao.modelData.consequencia
                                    }
                                    Rotulo {
                                        visible: opcao.modelData.acao === "buscar" && opcao.marcadaAqui && !!tela.buscada
                                        Layout.fillWidth: true
                                        wrapMode: Text.WordWrap
                                        text: tela.buscada ? "→ " + tela.buscada.codigo + " · " + tela.buscada.nome : ""
                                    }
                                }
                            }
                        }
                    }
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        objectName: "erroEscolha"
                        visible: tela.erroEscolha !== ""
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        color: Tema.vermelhoNo(Tema.fundo)
                        text: tela.erroEscolha
                    }
                }
            }

            Item {
                objectName: "barraEscolhas"
                Layout.fillWidth: true
                implicitHeight: barraE.implicitHeight + 20
                SuperficieCartao {
                    objectName: "barraEscolhasCartao"
                    anchors.fill: parent
                    anchors.bottomMargin: Tema.alturaSombraCartao
                    ColumnLayout {
                        id: barraE
                        x: Tema.margem
                        y: 10
                        width: parent.width - 2 * Tema.margem
                        spacing: 6
                        Nota {
                            visible: pagEsc.outros.length === 0
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: "Teclas 1, 2 e 3 escolhem. Enter vai para a próxima. Nada é gravado antes de você avançar."
                        }
                        Marcar {
                            objectName: "fazerNosIguais"
                            visible: pagEsc.outros.length > 0
                            readonly property int n: pagEsc.outros.length
                            text: n === 1 ? "Fazer o mesmo no outro igual" : "Fazer o mesmo nos outros " + n + " iguais"
                            checked: tela.fazerNosIguais
                            onToggled: tela.fazerNosIguais = checked
                        }
                        Flow {
                            Layout.fillWidth: true
                            spacing: 8
                            layoutDirection: Qt.RightToLeft
                            Botao {
                                objectName: "botaoProxima"
                                text: tela.indiceEscolha >= tela.escolhas().length - 1 ? "Concluir →" : "Próxima →"
                                onClicked: tela.proxima()
                            }
                            Botao {
                                objectName: "botaoPular"
                                tipo: "secundario"
                                text: "Pular por enquanto"
                                onClicked: tela.pular()
                            }
                            Botao {
                                objectName: "botaoAnterior"
                                visible: tela.indiceEscolha > 0
                                tipo: "discreto"
                                text: "Anterior"
                                onClicked: tela.anterior()
                            }
                        }
                    }
                }
            }
        }
    }

    Painel {
        id: painelGrupo
        property var outros: []
        titulo: outros.length === 1 ? "Fazer o mesmo neste?" : "Fazer o mesmo nestes " + outros.length + "?"
        contentItem: ColumnLayout {
            spacing: 10
            Repeater {
                model: painelGrupo.outros.slice(0, 30)
                delegate: Nota {
                    required property var modelData
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    readonly property var p: tela.dic[modelData.pendenciaId] || ({})
                    text: (p.descricao || "") + " · " + tela.nomeDoFornecedor(p.fornecedorDocumento) + " · " + (p.codigoFornecedor || "")
                }
            }
            Nota {
                visible: painelGrupo.outros.length > 30
                text: "e mais " + (painelGrupo.outros.length - 30)
            }
            Flow {
                Layout.fillWidth: true
                spacing: 8
                Botao {
                    objectName: "botaoFazerNosN"
                    text: "Fazer nos " + (painelGrupo.outros.length + 1)
                    onClicked: {
                        const ids = [tela.itemEscolha().pendenciaId].concat(painelGrupo.outros.map(x => x.pendenciaId))
                        painelGrupo.close()
                        tela.gravarEscolha(ids)
                    }
                }
                Botao {
                    objectName: "botaoSoNeste"
                    tipo: "secundario"
                    text: "Só neste"
                    onClicked: {
                        painelGrupo.close()
                        tela.gravarEscolha([tela.itemEscolha().pendenciaId])
                    }
                }
            }
        }
    }

    // ================================================================== Fim

    Component {
        id: paginaFim
        Flickable {
            ArrastoLista {}
            id: rolagemFim
            SeguirFoco { rolagem: rolagemFim }
            contentHeight: colFim.implicitHeight + 2 * Tema.margem
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            ColumnLayout {
                id: colFim
                x: Tema.margem
                y: Tema.margem / 2
                width: parent.width - 2 * Tema.margem
                spacing: 14
                readonly property int feitas: tela.resolvidas()
                readonly property int total: tela.totalInicial
                readonly property int gerente: tela.contagem().gerente
                readonly property int puladas: Object.keys(tela.pulados).length

                Titulo {
                    objectName: "tituloFim"
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: colFim.feitas >= colFim.total
                          ? tela.pl(colFim.total, "Pronto: a pendência foi resolvida.", "Pronto: as " + colFim.total + " pendências foram resolvidas.")
                          : "Pronto: " + colFim.feitas + " das " + colFim.total + " pendências " + tela.pl(colFim.feitas, "foi resolvida.", "foram resolvidas.")
                }
                Nota {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: {
                        let t = "Nada aqui mexeu em estoque, preço de peça que já existia ou nota de compra."
                        if (colFim.gerente > 0)
                            t += tela.pl(colFim.gerente, " A que falta espera o gerente.", " As " + colFim.gerente + " que faltam esperam o gerente.")
                        if (colFim.puladas > 0)
                            t += tela.pl(colFim.puladas, " 1 você pulou e continua em Pendências de identificação.",
                                         " " + colFim.puladas + " você pulou e continuam em Pendências de identificação.")
                        return t
                    }
                }
                GridLayout {
                    objectName: "numerosFim"
                    Layout.fillWidth: true
                    columns: Tema.estreito ? 1 : 5
                    columnSpacing: 10
                    rowSpacing: 6
                    Repeater {
                        model: [
                            { n: tela.associadas, um: " associada pelo Rustinho", varios: " associadas pelo Rustinho" },
                            { n: tela.cadastradas, um: " cadastrada em lote", varios: " cadastradas em lote" },
                            { n: tela.escolhidas, um: " escolhida por você", varios: " escolhidas por você" },
                            { n: colFim.gerente, um: " espera o gerente", varios: " esperam o gerente" },
                            { n: tela.descartadas, um: " descartada", varios: " descartadas" }
                        ].filter(x => x.n > 0)
                        delegate: Titulo {
                            required property var modelData
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: modelData.n + (modelData.n === 1 ? modelData.um : modelData.varios)
                        }
                    }
                }

                Faixa {
                    id: faixaDestravou
                    objectName: "destravou"
                    Layout.fillWidth: true
                    titulo: "O QUE ISSO DESTRAVOU"
                    readonly property int prontas: tela.destravadasProntas
                    readonly property int esperam: Math.max(0, tela.destravadas - tela.destravadasProntas)
                    Titulo {
                        visible: faixaDestravou.prontas > 0
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: tela.pl(faixaDestravou.prontas, "1 nota de compra já pode entrar no estoque.", faixaDestravou.prontas + " notas de compra já podem entrar no estoque.")
                    }
                    Nota {
                        visible: faixaDestravou.prontas > 0
                        text: tela.pl(faixaDestravou.prontas, "Estava parada esperando estas peças.", "Estavam paradas esperando estas peças.")
                    }
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: faixaDestravou.esperam > 0
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: tela.pl(faixaDestravou.esperam, "1 nota já tem todas as peças, mas espera a conferência da autorização da nota para entrar no estoque.",
                                      faixaDestravou.esperam + " notas já têm todas as peças, mas esperam a conferência da autorização da nota para entrar no estoque.")
                    }
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: tela.descartadas > 0
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: "Os itens descartados continuam na nota de compra. Marque-os como 'Não lançar' em Compras."
                    }
                    Botao {
                        objectName: "botaoAbrirCompras"
                        visible: faixaDestravou.prontas > 0 || tela.descartadas > 0
                        tipo: "secundario"
                        text: "Abrir Compras →"
                        onClicked: { tela.guardarAgora(); tela.janela.abrir("TelaCompras", { filtro: "prontas" }) }
                    }
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso { visible: tela.precoAberto > 0 }
                        visible: tela.cadastradas > 0
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: "As peças novas já nasceram com preço: o custo do XML mais o lucro padrão da tabela Revenda."
                              + (tela.precoAberto > 0
                                 ? tela.pl(tela.precoAberto, " 1 delas veio sem custo e ficou com preço aberto: o preço é dado na hora da venda.",
                                           " " + tela.precoAberto + " delas vieram sem custo e ficaram com preço aberto: o preço é dado na hora da venda.")
                                 : "")
                    }
                    Botao {
                        objectName: "botaoPrecoAberto"
                        visible: tela.precoAberto > 0
                        tipo: "discreto"
                        text: "Ver as peças com preço aberto →"
                        onClicked: tela.abrirPrecoAberto()
                    }
                    Repeater {
                        model: tela.verPrecoAberto ? tela.listaPrecoAberto : []
                        delegate: Botao {
                            required property var modelData
                            tipo: "discreto"
                            text: modelData.codigo + " · " + modelData.nome
                            onClicked: { tela.guardarAgora(); tela.janela.abrir("TelaPeca", { produtoId: modelData.id }) }
                        }
                    }
                    Titulo { visible: tela.lotes.length > 0; text: "Mudou de ideia?" }
                    Nota {
                        visible: tela.lotes.length > 0
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: "Cada lote pode ser desfeito neste computador enquanto nenhuma peça dele for vendida, comprada ou alterada."
                    }
                    Botao {
                        objectName: "botaoVerFeitoFim"
                        visible: tela.lotes.length > 0
                        tipo: "secundario"
                        text: "Ver o que foi feito"
                        onClicked: { tela.loteAberto = ""; tela.abertoNoLote = false; tela.irPara("lote") }
                    }
                }
            }
        }
    }

    // ================================================================== Ver o que foi feito

    Component {
        id: paginaLote
        ListView {
            ArrastoLista {}
            objectName: "listaLotes"
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            footer: FolgaDoFim { objectName: "fimDeListaLotes" }
            header: ColumnLayout {
                width: ListView.view.width
                Nota {
                    visible: tela.loteAberto === "" && tela.lotes.length === 0
                    Layout.margins: Tema.margem
                    text: "Nenhum lote feito neste computador."
                }
                RowLayout {
                    id: cabLote
                    visible: tela.loteAberto !== ""
                    Layout.leftMargin: Tema.margem
                    Layout.rightMargin: Tema.margem
                    Layout.fillWidth: true
                    readonly property var l: tela.lotes.find(x => x.id === tela.loteAberto) || null
                    Titulo {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: cabLote.l ? tela.nomeDoTipo(cabLote.l.tipo) + " · " + tela.pl(cabLote.l.itens, "1 item", cabLote.l.itens + " itens")
                                         + " · " + cabLote.l.usuario + " · " + tela.horaDe(cabLote.l.quando)
                                         // Como na lista: depois do "Desfazer", o cabeçalho diz que o lote foi desfeito.
                                         + (cabLote.l.estado === "desfeito" ? " · desfeito" : "") : ""
                    }
                    Botao {
                        objectName: "botaoDesfazerLote"
                        visible: !!cabLote.l && cabLote.l.estado === "feito"
                        tipo: "perigo"
                        text: "Desfazer"
                        onClicked: tela.desfazer(tela.loteAberto)
                    }
                }
                Nota {
                    objectName: "textoDoLote"
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    visible: tela.loteAberto !== "" && text !== ""
                    Layout.leftMargin: Tema.margem
                    Layout.rightMargin: Tema.margem
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    color: Tema.vermelhoNo(Tema.fundo)
                    text: tela.textoLote(tela.loteAberto)
                }
            }
            model: tela.loteAberto === "" ? tela.lotes : tela.itensDoLote
            delegate: Rectangle {
                id: linhaLote
                required property var modelData
                required property int index
                width: ListView.view.width
                height: colL.implicitHeight + 16
                // V-6: a faixa do tema.
                color: Tema.faixa(index % 2 === 1)
                palette.window: color
                readonly property bool eLote: tela.loteAberto === ""
                ColumnLayout {
                    id: colL
                    x: Tema.margem
                    y: 8
                    width: parent.width - 2 * Tema.margem
                    RowLayout {
                        visible: linhaLote.eLote
                        Layout.fillWidth: true
                        Botao {
                            objectName: "lote" + linhaLote.index
                            Layout.fillWidth: true
                            tipo: "discreto"
                            text: !linhaLote.eLote ? "" : tela.nomeDoTipo(linhaLote.modelData.tipo) + " · "
                                  + tela.pl(linhaLote.modelData.itens, "1 item", linhaLote.modelData.itens + " itens") + " · "
                                  + linhaLote.modelData.usuario + " · " + tela.horaDe(linhaLote.modelData.quando)
                                  + (linhaLote.modelData.estado === "desfeito" ? " · desfeito" : "")
                            onClicked: tela.abrirItens(linhaLote.modelData.id)
                        }
                    }
                    Nota {
                        visible: !linhaLote.eLote
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: {
                            if (linhaLote.eLote)
                                return ""
                            const x = linhaLote.modelData
                            const f = x.produtoId ? tela.ficha(x.produtoId) : null
                            const destino = x.acao === "descartar" ? "" : " → " + (f ? f.codigo + " · " : "") + (x.produtoNome || "")
                            return (x.descricao || "") + " · " + (x.fornecedor || "") + " · " + (x.codigoFornecedor || "") + destino
                                   + " · " + tela.caminhoTexto(x.caminho)
                        }
                    }
                    Rotulo {
                        visible: !linhaLote.eLote && text !== ""
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: linhaLote.eLote ? "" : tela.excecaoTexto(linhaLote.modelData.resultado)
                    }
                }
            }
        }
    }
}
