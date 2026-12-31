import QtQuick
import QtQuick.Layouts
import rustinho

// A aba "Pendências de identificação" da importação (024 T119, 02b §7.5 a §7.8): os itens das notas que o Rustinho não
// reconheceu, resolvidos um por um. Depois da lista, dois passos: Associar e Cadastrar a partir do XML; o descarte é uma
// janelinha. Nenhuma regra é daqui: quem acha as peças parecidas, propõe o nome, liga ou não o código e percebe que os
// cadastros mudaram é o núcleo, com as regras do assistente (TelaPendenciasXml). Os lotes e o "Desfazer" continuam lá.
Item {
    id: aba
    implicitHeight: corpo.implicitHeight

    // "lista", "associar" ou "cadastrar".
    property string passo: "lista"
    // A pendência aberta, como o núcleo a deu (xml_pendencia_abrir).
    property var aberta: null
    // O que a pessoa escreveu e ainda não valeu: { id: { item, campos: { nome: "…" }, motivo } }. Só o que ela mudou.
    property var digitados: ({})
    // O que acabou de ser feito, para quem está sem o abismo: ali o aviso fica atrás do véu da janelinha, e é aqui dentro que
    // se lê. Com o abismo (023), ele diz tudo, e nada se repete aqui.
    readonly property bool noAbismo: ServicosDaTela.abismoServe
    property string recado: ""
    // O que ela escreveu numa que já foi resolvida por fora e não tem mais onde valer: fica dito até ela abrir outra.
    property string semLugar: ""
    // As que foram para o gerente com algo escrito: o escrito fica guardado, e a tela diz isso uma vez só.
    property var _comOGerenteDito: ({})
    // O que as notas escolhidas ainda vão trazer para cá, dito pela prévia.
    property string daPrevia: ""
    property string erro: ""
    // Trabalho parado (04 §3.5): dispensar a pílula não tira a frase; só conferir de novo.
    property bool mudaram: false
    // Conferido, por onde for, o aviso perde o sentido. A janelinha que fecha também o leva: a próxima leitura já é nova.
    onMudaramChanged: if (!mudaram) ServicosDaTela.retirarAviso("cadastros_mudaram")
    Component.onDestruction: if (mudaram) ServicosDaTela.retirarAviso("cadastros_mudaram")
    readonly property string fraseVelha: "Os cadastros mudaram desde a conferência."
    // Uma decisão está indo para o núcleo.
    property bool agindo: false

    // ---- A lista, em páginas ----
    property var linhas: []
    property var _proxima: null
    property string _linhasDe: ""
    property bool buscaRecuperada: false
    property bool _doComeco: false
    property int total: 0
    property int comGerente: 0
    property bool lida: false
    property int _leitura: 0
    // De volta de um rascunho: a pendência que estava aberta, e em que passo.
    property var _reabrir: null
    property var _decisao: ({ dados: "", chave: "" })

    // O núcleo faz uma coisa de cada vez: quem usa a aba diz como esperar.
    property var quandoLivre: f => f()
    // Por que o núcleo está ocupado, para dizer a quem clicou e espera.
    property string esperando: ""
    readonly property bool temTexto: Object.keys(digitados).length > 0
    readonly property bool temOQueGuardar: temTexto || aberta !== null || _reabrir !== null
    readonly property alias campoDeBusca: busca
    readonly property bool apertada: Tema.fino && Tema.baixo
    // A altura que a janelinha tem para dar a esta aba.
    property real lugar: Infinity
    // Com pouca (a janela baixa, um aviso no mesmo vão), os recados e o que espera o gerente rolam com a lista, e os títulos das
    // colunas saem: ela não fica sem lugar.
    readonly property bool baixa: apertada || lugar < 285 + (mudaram ? 55 : 0) + (_temRecado ? 60 : 0)
    // Com menos que isto, falta à vista uma linha inteira ou um botão.
    readonly property real menorAltura: passo !== "lista" ? corpo.implicitHeight - miolo.implicitHeight + 120
        : quadro.visible ? corpo.implicitHeight - quadro.Layout.preferredHeight + lista.y + Tema.medida.linhaDupla + quadro.folga
        : soConferir ? corpo.implicitHeight : 0
    // Nela, com os cadastros mudados e o abismo aberto, só cabe o que falta fazer: a frase e o botão que confere. A lista, que
    // ficou velha, volta conferida.
    readonly property bool soConferir: apertada && mudaram && passo === "lista"

    signal mudou()
    signal resolveu()
    signal pediuAssistente(var parametros)

    function limpar() {
        _leitura++
        passo = "lista"
        aberta = null
        digitados = {}
        recado = ""
        semLugar = ""
        _comOGerenteDito = {}
        erro = ""
        mudaram = false
        agindo = false
        linhas = []
        _proxima = null
        _linhasDe = ""
        total = 0
        comGerente = 0
        lida = false
        _reabrir = null
        _decisao = { dados: "", chave: "" }
        busca.texto = ""
        esperaDaBusca.stop()
    }

    // ---- O que vai para o rascunho (nunca a senha) ----
    function retrato() {
        const qual = _reabrir || { id: aberta ? aberta.id : "", passo: passo }
        return { passo: qual.id ? qual.passo : "lista", aberta: qual.id,
                 digitados: Object.keys(digitados).sort().map(id => Object.assign({ id: id }, digitados[id])) }
    }
    function voltarAoRetrato(guardado) {
        const g = guardado && typeof guardado === "object" ? guardado : {}, texto = v => typeof v === "string" ? v : ""
        const lidos = {}
        for (const d of Array.isArray(g.digitados) ? g.digitados : []) {
            if (!d || texto(d.id) === "")
                continue
            const campos = {}
            for (const c of nomesDosCampos)
                if (d.campos && typeof d.campos[c] === "string")
                    campos[c] = d.campos[c]
            lidos[d.id] = { item: texto(d.item), campos: campos, motivo: texto(d.motivo) }
        }
        digitados = lidos
        _reabrir = texto(g.aberta) !== "" ? { id: g.aberta, passo: g.passo === "cadastrar" ? "cadastrar" : "associar" } : null
    }

    // ---- Ler a lista ----
    function ler(depois) {
        const vez = ++_leitura
        esperaDaBusca.stop()
        quandoLivre(() => { if (vez === aba._leitura) aba._lerAgora(depois) })
    }
    // Chegaram itens de uma importação: a lista volta ao começo, onde eles estão.
    function receber(oQueFoiFeito) {
        recado = oQueFoiFeito
        mudaram = false
        _doComeco = passo === "lista"
    }
    // O que aconteceu com a pendência que estava aberta. Na janela pequena, o recado daqui está no começo da lista: ela vai
    // até lá.
    function _dizer(frase, tipo, opcoes) {
        recado = frase
        _doComeco = baixa && !noAbismo
        ServicosDaTela.avisar(frase, tipo, opcoes)
    }
    function _pagina(texto, depoisDe) {
        const r = Api.chamar("xml_pendencias_pagina", { busca: texto, depoisDe: depoisDe, quantidade: 100 })
        if (!r.ok) {
            erro = r.erro
            return null
        }
        total = r.dados.total
        comGerente = r.dados.comGerente
        // As que o gerente escolhe em Diferenças entre caixas não são daqui: o pé da lista diz quantas são.
        return { proxima: r.dados.depoisDe, itens: r.dados.itens.filter(p => p.destino !== "gerente").map(p => ({
                     id: p.pendenciaId, item: p.noXml, codigo: p.codigoFornecedor, fornecedor: p.fornecedorNome, nota: p.numeroNfe })) }
    }
    function _lerAgora(depois) {
        const texto = busca.texto, outra = texto !== _linhasDe || _doComeco, soProcurou = lida && texto !== _linhasDe
        _doComeco = false
        // O pedaço que a pessoa já viu continua na lista.
        const ateOnde = outra ? 1 : Math.max(1, lista.currentIndex + 50)
        let itens = [], proxima = null
        erro = ""
        do {
            const p = _pagina(texto, proxima)
            if (!p) {
                if (_deLonge && !visible)
                    ServicosDaTela.avisar("Não deu para conferir os cadastros agora. Abra as Pendências de identificação e tente de novo.", "erro")
                _deLonge = false
                if (texto !== _linhasDe) {
                    if (lista.activeFocus && busca.visible)
                        busca.entrada.forceActiveFocus()
                    linhas = []
                    _proxima = null
                    lida = false
                }
                return
            }
            itens = itens.concat(p.itens)
            proxima = p.proxima
        } while (proxima && itens.length < ateOnde)
        lista.refazerNoLugar(() => {
            // Trocar as linhas faz o Qt escolher a atual de novo, e a lista andaria até ela, tirando da vista o recado de cima.
            lista._semRolar = true
            aba.linhas = itens
            lista._semRolar = false
        })
        _proxima = proxima
        _linhasDe = texto
        lida = true
        // O escrito numa que já não espera só sai com a pessoa vendo a lista, onde a tela diz isso: nunca com a aba escondida
        // (o "Continuar" dos Rascunhos na outra aba) nem a caminho da pendência que volta aberta.
        const largou = !soProcurou && visible && passo === "lista" && !_reabrir && _largarAsResolvidas()
        if (buscaRecuperada && !_reabrir) {
            if (lista.activeFocus && busca.visible)
                busca.entrada.forceActiveFocus()
            lista.currentIndex = -1
        } else if (outra || lista.currentIndex < 0 || (largou && baixa && !noAbismo)) {
            lista.positionViewAtBeginning()
            lista.irParaLinha(0, true)
        }
        const volta = _reabrir
        if (volta)
            _abrirAgora(volta.id, volta.passo)
        else if (depois)
            depois()
        Qt.callLater(_lerMais)
    }
    // O que ela escreveu numa que o assistente ou outro caixa já resolveu não espera para sempre, nem some calado. A que foi
    // para o gerente pode voltar: o escrito nela fica e, se ela voltar à lista e for de novo para o gerente, a tela diz de
    // novo. Devolve se havia o que dizer.
    function _largarAsResolvidas() {
        const daVez = [aberta ? aberta.id : "", _reabrir ? _reabrir.id : ""].concat(linhas.map(l => l.id)), foram = []
        for (const id of Object.keys(digitados)) {
            if (daVez.includes(id)) {
                _voltouParaCa(id)
                continue
            }
            const r = Api.chamar("xml_pendencia_abrir", { id: id })
            if (!r.ok || (r.dados && (r.dados.destino !== "gerente" || _comOGerenteDito[id])))
                continue
            foram.push(_porQueNaoEspera(digitados[id].item, !!r.dados, true))
            _naoEsperaPorAgora(id, !!r.dados)
        }
        if (foram.length === 0)
            return false
        semLugar = (semLugar === "" ? [] : [semLugar]).concat(foram).join("\n")
        for (const frase of foram)
            ServicosDaTela.avisar(frase, "acao")
        mudou()
        return true
    }
    // O resto vem quando a pessoa chega perto do fim. Com a lista andando, só no fim dela: refazer no meio a faria pular.
    function _lerMais() {
        if (!_proxima || passo !== "lista" || (lista.moving && !lista.atYEnd)
                || lista.contentHeight - (lista.contentY - lista.originY) - lista.height > 8 * Tema.medida.linhaDupla)
            return
        const vez = _leitura
        quandoLivre(() => {
            if (vez !== aba._leitura || !aba._proxima)
                return
            const p = aba._pagina(aba._linhasDe, aba._proxima)
            if (!p)
                return
            aba._proxima = p.proxima
            if (p.itens.length > 0)
                lista.refazerNoLugar(() => { aba.linhas = aba.linhas.concat(p.itens) })
            Qt.callLater(aba._lerMais)
        })
    }

    // ---- Um passo de cada vez ----
    // O clique ou o Enter de um passo não vale para o que apareceu no lugar dele.
    Timer {
        id: acabouDeTrocar
        interval: aba.folga
    }
    property int folga: 400
    readonly property bool podeAgir: !agindo && !acabouDeTrocar.running
    function irPara(qual) {
        passo = qual
        erro = ""
        _enterSegurado = false
        acabouDeTrocar.restart()
        mudou()
        Qt.callLater(focar)
    }
    // Devolve se havia um passo para voltar. O que ela escreveu fica, e volta com a pendência.
    function voltarUmPasso() {
        if (agindo)
            return true
        if (passo === "lista")
            return false
        if (passo === "associar")
            _fecharAPendencia()
        irPara(passo === "cadastrar" ? "associar" : "lista")
        return true
    }
    // O cursor sai antes das peças candidatas, que vão embora com ela.
    function _fecharAPendencia() {
        if (visible && passo !== "lista")
            aba.forceActiveFocus()
        aberta = null
        // Desfeita no assistente, ela pode voltar igual: a decisão de antes já não é esta.
        _decisao = { dados: "", chave: "" }
    }
    // Quem chegou à aba enquanto o núcleo estava ocupado pode já estar escrevendo na busca: a leitura não a tira de lá.
    function focarSeNaoEscreve() {
        if (!busca.entrada.activeFocus)
            focar()
    }
    function focar() {
        if (!visible)
            return
        if (passo === "cadastrar")
            nome.focarNoFim()
        else if (passo === "associar")
            (aberta && aberta.candidatos.length > 0 ? candidatas : usarXml).forceActiveFocus()
        else if (lista.count > 0 && !recadoNaLista && !buscaRecuperada)
            lista.forceActiveFocus()
        else
            (busca.visible ? busca.entrada : abrirAssistente).forceActiveFocus()
    }

    function abrir(linha) {
        if (!linha || !podeAgir || !lida || _linhasDe !== busca.texto)
            return
        const leitura = _leitura
        agindo = true
        quandoLivre(() => {
            aba.agindo = false
            if (leitura !== aba._leitura || aba._linhasDe !== busca.texto)
                return
            aba.semLugar = ""
            aba._abrirAgora(linha.id, "associar", linha.item)
        })
    }
    function _abrirAgora(id, noPasso, item) {
        const r = Api.chamar("xml_pendencia_abrir", { id: id })
        if (!r.ok) {
            erro = r.erro
            return
        }
        const escrito = digitados[id]
        _reabrir = null
        if (!r.dados || r.dados.destino === "gerente") {
            _naoEsperaMais(id, item || (escrito ? escrito.item : ""), !!r.dados)
            return
        }
        aberta = r.dados
        recado = ""
        _preencher()
        if (candidatas.count > 0)
            candidatas.irParaLinha(0, true)
        irPara(noPasso)
        pedirAoLaya()
    }
    // 025: as peças que o Laya acha parecidas entram depois das candidatas do Rustinho, se a pessoa ainda estiver nesta.
    LayaNaBusca { id: laya }
    function pedirAoLaya() {
        const id = aberta.id
        laya.sugerir(id, r => {
            if (!aberta || aberta.id !== id)
                return
            const novas = r.sugestoes.filter(p => !aberta.candidatos.some(c => c.id === p.id))
            if (novas.length > 0)
                aberta = Object.assign({}, aberta, { candidatos: aberta.candidatos.concat(novas) })
        })
    }
    // Outra pessoa a resolveu no meio, ou ela agora é do gerente. Nada é gravado de novo, e a pessoa segue.
    function _naoEsperaMais(id, item, doGerente) {
        const tinha = digitados[id] !== undefined
        _naoEsperaPorAgora(id, doGerente)
        _fecharAPendencia()
        _dizer(_porQueNaoEspera(item, doGerente, tinha), "acao")
        irPara("lista")
        ler(focar)
    }
    function _porQueNaoEspera(item, doGerente, tinhaTexto) {
        return (item ? "\"" + item + "\"" : "Este item")
               + (doGerente ? " agora espera uma escolha, em Diferenças entre caixas." : " já tinha sido resolvido.")
               + (!tinhaTexto ? "" : doGerente ? " O que você escreveu nele fica guardado, caso ele volte para cá."
                                               : " O que você escreveu nele não foi gravado.")
    }
    // A resolvida leva o escrito junto; o da que foi para o gerente fica guardado, e já foi dito.
    function _naoEsperaPorAgora(id, doGerente) {
        if (!doGerente) {
            digitados = Api.semChave(digitados, id)
        } else if (digitados[id] !== undefined) {
            const ditos = Object.assign({}, _comOGerenteDito)
            ditos[id] = true
            _comOGerenteDito = ditos
        }
    }
    function _voltouParaCa(id) {
        if (_comOGerenteDito[id])
            _comOGerenteDito = Api.semChave(_comOGerenteDito, id)
    }

    // ---- O que a pessoa escreve ----
    readonly property var nomesDosCampos: ["nome", "codigoFornecedor", "unidade", "codigoBarras"]
    function _preencher() {
        const d = digitados[aberta.id], v = Object.assign({}, aberta.proposta, d ? d.campos : {})
        nome.texto = v.nome
        codigo.texto = v.codigoFornecedor
        unidade.texto = v.unidade
        barras.texto = v.codigoBarras
        for (const c of [nome, codigo, unidade, barras])
            c.erro = ""
    }
    function _campos() {
        return { nome: nome.texto, codigoFornecedor: codigo.texto, unidade: unidade.texto, codigoBarras: barras.texto }
    }
    function _anotar(parte) {
        const antes = digitados[aberta.id] || { item: aberta.descricao, campos: {}, motivo: "" }
        const agora = Object.assign({}, antes, parte)
        const outros = Api.semChave(digitados, aberta.id)
        if (Object.keys(agora.campos).length > 0 || agora.motivo !== "")
            outros[aberta.id] = agora
        digitados = outros
        mudou()
    }
    function anotarCampos() {
        const agora = _campos(), campos = {}
        for (const c of nomesDosCampos)
            if (agora[c] !== aberta.proposta[c])
                campos[c] = agora[c]
        _anotar({ campos: campos })
    }

    // ---- Decidir: quem decide é o núcleo ----
    function associar(peca) {
        if (peca)
            _decidir({ acao: "ligar", produtoId: peca.id }, peca.nome)
    }
    function salvar() {
        _decidir(Object.assign({ acao: "nova", corrigir: true }, _campos()), nome.texto.trim())
    }
    function _decidir(decisao, nomeDaPeca) {
        if (!aberta || !podeAgir)
            return
        const dados = Object.assign({ id: aberta.id, impressao: aberta.impressao }, decisao)
        // A mesma decisão repetida leva a mesma chave: não vale por duas.
        if (JSON.stringify(dados) !== _decisao.dados)
            _decisao = { dados: JSON.stringify(dados), chave: Api.novaChave() }
        const chave = _decisao.chave
        erro = ""
        agindo = true
        quandoLivre(() => {
            const r = Api.gravar("xml_pendencia_resolver", dados, chave)
            aba.agindo = false
            if (r.ok)
                aba._feita(aba._oQueFoiFeito(dados, r.dados, nomeDaPeca))
            else
                aba._recusada(r)
        })
    }
    function _oQueFoiFeito(dados, feito, nomeDaPeca) {
        const daNota = aberta.codigoFornecedor, nova = dados.acao === "nova", cod = nova ? dados.codigoFornecedor.trim() : daNota
        const ligado = feito.ligacao === "ligado" || feito.ligacao === "ja_ligado"
        const semLigar = { codigo_nao_ligado: " serve a mais de uma peça e ficou sem ligar.",
                           codigo_de_outra_peca: " continua na outra peça.", nao_ligado: " ficou sem ligar.",
                           // O da nota, sem fornecedor, nunca se liga: só se diz do que ela escreveu.
                           sem_fornecedor: cod !== daNota ? " ficou sem ligar: esta nota não tem fornecedor no cadastro." : "" }[feito.ligacao]
        const solto = cod && semLigar ? " O código " + cod + semLigar : ""
        if (nova)
            return nomeDaPeca + " entrou em Peças." + solto
        return ligado && cod ? cod + " ligado a " + nomeDaPeca + "." + (feito.saiuDe ? " Antes, ele era de " + feito.saiuDe + "." : "")
                             : aberta.descricao + " é " + nomeDaPeca + "." + solto
    }
    function _feita(frase, opcoes) {
        digitados = Api.semChave(digitados, aberta.id)
        _fecharAPendencia()
        mudaram = false
        _dizer(frase, opcoes ? "acao" : "info", opcoes)
        irPara("lista")
        resolveu()
        ler(() => {
            if (aba.total === 0)
                ServicosDaTela.avisar("Todas as pendências foram resolvidas.", "info")
            aba.focar()
        })
    }
    function _recusada(r) {
        const campo = { nome: nome, codigoFornecedor: codigo, unidade: unidade, codigoBarras: barras }[r.campo]
        if (r.campo === "impressao") {
            mudaramOsCadastros()
        } else if (campo && passo === "cadastrar") {
            campo.erro = r.erro
            campo.focarSempre()
            _recusado = campo
            _mostrarORecusado()
        } else if (!_seJaNaoEspera()) {
            erro = r.erro
        }
    }
    // O campo recusado aparece inteiro, com o motivo embaixo dele, que só ganha altura um instante depois.
    property Item _recusado: null
    function _mostrarORecusado() {
        if (!_recusado || _recusado.erro === "")
            return
        const y = _recusado.mapToItem(miolo.contentItem, 0, 0).y, fim = y + _recusado.height + 8 - miolo.height
        miolo.contentY = Math.max(0, Math.min(Math.max(miolo.contentY, fim), y, miolo.contentHeight - miolo.height))
    }
    Connections {
        target: aba._recusado
        function onHeightChanged() { aba._mostrarORecusado() }
    }
    // A recusa pode ser porque ela já não espera mais: o núcleo diz.
    function _seJaNaoEspera() {
        const r = Api.chamar("xml_pendencia_abrir", { id: aberta.id })
        if (!r.ok || (r.dados && r.dados.destino !== "gerente"))
            return false
        _naoEsperaMais(aberta.id, aberta.descricao, !!r.dados)
        return true
    }

    // ---- Os cadastros mudaram ----
    function mudaramOsCadastros() {
        mudaram = true
        ServicosDaTela.avisar(fraseVelha, "acao", { botao: "Conferir de novo", acao: () => aba.conferirDeNovo(),
                                                   assunto: "cadastros_mudaram", parado: true })
        Qt.callLater(() => { if (aba.mudaram) botaoConferir.forceActiveFocus() })
    }
    // O botão do aviso pode ser apertado com esta aba fora da vista (na outra aba, ou no meio da navegação guiada): aí é
    // outro aviso que diz se deu certo.
    property bool _deLonge: false
    function conferirDeNovo() {
        if (!mudaram)
            return
        mudaram = false
        _deLonge = !visible
        const qual = aberta ? { id: aberta.id, passo: passo } : null
        ler(() => {
            if (aba._deLonge)
                ServicosDaTela.avisar("Cadastros conferidos. Abra as Pendências de identificação para continuar.", "ok")
            aba._deLonge = false
            if (qual && aba.aberta && aba.aberta.id === qual.id)
                aba._abrirAgora(qual.id, qual.passo, aba.aberta.descricao)
            else
                aba.focar()
        })
    }

    // ---- Descartar ----
    Loader {
        id: janelinhaDoDescarte
        active: false
        sourceComponent: DescartarPendencia {
            quandoLivre: aba.quandoLivre
            onMotivoMudou: texto => { if (aba.aberta) aba._anotar({ motivo: texto }) }
            onDescartou: aba._feita("Pendência descartada. O item continua na nota de compra.",
                                    { botao: "Abrir Compras", destino: { funcao: "TelaCompras" }, assunto: "pendencia_descartada" })
            onRecusou: if (aba.aberta && aba._seJaNaoEspera()) close()
        }
    }
    function descartar() {
        if (!aberta || !podeAgir)
            return
        janelinhaDoDescarte.active = true
        const escrito = digitados[aberta.id]
        janelinhaDoDescarte.item.abrirCom(aberta, escrito ? escrito.motivo : "")
    }
    // ---- Escolher outra peça ----
    Loader {
        id: escolherPeca
        active: false
        sourceComponent: EscolherPeca {
            id: escolha
            onEscolhida: id => aba.associar(escolha.itens.find(p => p.id === id))
        }
    }
    function escolherOutra() {
        if (!aberta || !podeAgir)
            return
        escolherPeca.active = true
        escolherPeca.item.abrirPorDescricao(aberta.descricao, aberta.descricao, aberta.id)
    }
    Loader {
        id: escolherUnidade
        active: false
        sourceComponent: EscolherUnidade {
            onEscolhida: sigla => {
                unidade.texto = sigla
                unidade.erro = ""
                aba.anotarCampos()
            }
        }
    }

    // ================================================================ a tela

    // O que acabou de ser feito e o que ainda vai chegar, em cima da lista ou, na janela pequena, dentro dela.
    Component {
        id: recados
        ColumnLayout {
            spacing: 8
            Text {
                objectName: "recadoDasPendencias"
                visible: text !== ""
                text: aba._soAqui
                textFormat: Text.PlainText
                color: Tema.tintaNo(palette.window)
                font: Tema.letra.corpo
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            Text {
                objectName: "motivosDasPendencias"
                visible: text !== ""
                text: aba.daPrevia
                textFormat: Text.PlainText
                color: Tema.tintaSuaveNo(palette.window)
                font: Tema.letra.apoio
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
        }
    }
    readonly property string _soAqui: noAbismo ? "" : [recado, semLugar].filter(x => x !== "").join("\n")
    readonly property bool _temRecado: _soAqui !== "" || daPrevia !== ""
    // A lista com o cursor rola até a linha dele, e o recado de cima dela sairia da vista: o cursor fica na busca, de onde
    // as setas também andam na lista.
    readonly property bool recadoNaLista: baixa && _temRecado
    readonly property string fraseDoGerente: comGerente === 1 ? "1 espera uma escolha, em Diferenças entre caixas."
                                                              : comGerente + " esperam uma escolha, em Diferenças entre caixas."

    // O Enter segurado não atravessa os campos até cadastrar. O campo age primeiro, e só depois a tecla chega aqui.
    property bool _enterSegurado: false
    function peloEnter(fazer) {
        if (!_enterSegurado)
            fazer()
    }
    function eEnter(e) { return e.key === Qt.Key_Return || e.key === Qt.Key_Enter }
    Keys.onReleased: e => {
        if (eEnter(e) && !e.isAutoRepeat)
            _enterSegurado = false
    }
    // As setas também andam na lista com o cursor na busca.
    Keys.onPressed: e => {
        if (eEnter(e))
            _enterSegurado = true
        const passo = { [Qt.Key_Down]: 1, [Qt.Key_Up]: -1, [Qt.Key_PageDown]: 5, [Qt.Key_PageUp]: -5 }[e.key]
        if (passo === undefined || aba.passo !== "lista" || !busca.entrada.activeFocus)
            return
        e.accepted = true
        lista.irParaLinha(Math.max(0, Math.min(lista.count - 1, lista.currentIndex + passo)))
    }
    ColumnLayout {
        id: corpo
        anchors.fill: parent
        spacing: aba.baixa ? 8 : 14

        Loader {
            active: aba.passo === "lista" && aba._temRecado && !aba.baixa
            visible: active
            sourceComponent: recados
            Layout.fillWidth: true
        }

        RowLayout {
            objectName: "cadastrosMudaram"
            visible: aba.mudaram
            spacing: 12
            Layout.fillWidth: true
            Text {
                objectName: "fraseDosCadastros"
                text: aba.fraseVelha
                textFormat: Text.PlainText
                color: Tema.tintaNo(palette.window)
                font: Tema.letra.corpo
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Botao {
                id: botaoConferir
                objectName: "conferirDeNovo"
                text: "Conferir de novo"
                tipo: "secundario"
                pequeno: true
                onClicked: aba.conferirDeNovo()
            }
        }

        // ---- A lista (P47) ----
        Campo {
            id: busca
            objectName: "buscaDasPendencias"
            visible: aba.passo === "lista" && (aba.total > 0 || texto !== "") && !aba.soConferir
            icone: "busca"
            dica: Tema.fino ? "Peça, código, fornecedor" : "Buscar por peça, código ou fornecedor"
            entrada.Accessible.name: "Buscar por peça, código ou fornecedor"
            Layout.fillWidth: true
            onEditado: esperaDaBusca.restart()
            // O Enter abre a linha do que está escrito, nunca a da busca de antes.
            onConfirmado: {
                if (aba._linhasDe === texto && !esperaDaBusca.running)
                    aba.abrir(aba.linhas[lista.currentIndex])
                else
                    aba.ler()
            }
            Timer {
                id: esperaDaBusca
                interval: 160
                onTriggered: aba.ler()
            }
        }
        SuperficieCartao {
            id: quadro
            objectName: "quadroDasPendencias"
            readonly property int linhasAVista: Math.max(3, Math.min(5, aba.total))
            readonly property int folga: aba.baixa ? 4 : 10
            visible: aba.passo === "lista" && aba.lida && !vazio.visible && !aba.soConferir
            radius: 14
            Layout.fillWidth: true
            Layout.fillHeight: true
            // Na menor janela, com um aviso junto, ela ainda cede: os botões ficam à vista.
            Layout.minimumHeight: lista.y + 40 + folga
            Layout.preferredHeight: lista.y + linhasAVista * Tema.medida.linhaDupla + folga
            Layout.maximumHeight: Layout.preferredHeight
            CabecalhoLista {
                id: cabecalho
                visible: !Tema.estreito && !aba.baixa
                width: parent.width
                raioDoQuadro: quadro.radius
                colunasDaLista: [{ titulo: "Item do XML" }, { titulo: "Fornecedor", largura: 230 }, { titulo: "Nota", largura: 110 }]
            }
            ListaBase {
                id: lista
                objectName: "listaDePendencias"
                y: cabecalho.visible ? cabecalho.height : quadro.folga
                width: parent.width
                height: parent.height - y - quadro.folga
                linhasPorPagina: 5
                cacheBuffer: 3 * Tema.medida.linhaDupla
                Accessible.name: "Itens que precisam de identificação"
                model: aba.linhas
                delegate: LinhaPendencia {
                    required property int index
                    required property var modelData
                    ordemDaLinha: index
                    pendencia: modelData
                    onAbriuLinha: aba.abrir(modelData)
                }
                header: Item {
                    width: ListView.view ? ListView.view.width : 0
                    height: dentro.active ? dentro.implicitHeight + 20 : 0
                    // O recado só sabe a própria altura depois de escrito: com a lista no começo, ele aparece inteiro.
                    onHeightChanged: {
                        const primeira = lista.itemAtIndex(0)
                        if (primeira && lista.contentY <= primeira.y + 1)
                            Qt.callLater(lista.positionViewAtBeginning)
                    }
                    Loader {
                        id: dentro
                        active: aba.recadoNaLista
                        x: 14
                        y: 6
                        width: parent.width - 28
                        sourceComponent: recados
                    }
                }
                footer: Column {
                    width: ListView.view ? ListView.view.width : 0
                    Text {
                        objectName: "comOGerenteNaLista"
                        visible: aba.baixa && aba.comGerente > 0
                        x: 14
                        width: parent.width - 28
                        topPadding: 12
                        text: aba.fraseDoGerente
                        textFormat: Text.PlainText
                        color: Tema.tintaSuaveNo(palette.window)
                        font: Tema.letra.apoio
                        wrapMode: Text.WordWrap
                    }
                    FolgaDoFim { objectName: "fimDeListaDePendencias" }
                }
                onContentYChanged: aba._lerMais()
                onMovingChanged: aba._lerMais()
            }
        }
        // Nada na lista: por que, e o que ainda vai chegar.
        ColumnLayout {
            id: vazio
            objectName: "semPendencias"
            readonly property bool nada: aba.lida && aba.linhas.length === 0 && !aba._proxima
            visible: aba.passo === "lista" && nada
            spacing: 10
            Layout.fillWidth: true
            Layout.fillHeight: true
            MioloDaJanelinha {
                Loader {
                    active: aba.recadoNaLista
                    visible: active
                    sourceComponent: recados
                    Layout.fillWidth: true
                }
                EstadoVazio {
                    objectName: "vazioDasPendencias"
                    titulo: aba._linhasDe !== "" ? "Nada encontrado" : "Nenhuma pendência"
                    texto: aba._linhasDe !== "" ? "Nenhum item tem \"" + aba._linhasDe + "\" na peça, no código ou no fornecedor."
                         : aba.comGerente > 0 || aba.daPrevia !== "" ? "" : "Tudo o que veio nos XMLs já virou peça."
                    Layout.fillWidth: true
                    Layout.topMargin: 14
                    Layout.bottomMargin: 14
                }
            }
        }
        Text {
            objectName: "comOGerente"
            // Com pouca altura, ela vem depois da última linha, dentro da lista.
            visible: aba.passo === "lista" && aba.comGerente > 0 && !(aba.baixa && quadro.visible) && !aba.soConferir
            text: aba.fraseDoGerente
            textFormat: Text.PlainText
            color: Tema.tintaSuaveNo(palette.window)
            font: Tema.letra.apoio
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }

        // ---- Associar (P48) e Cadastrar a partir do XML (P49) ----
        MioloDaJanelinha {
            id: miolo
            objectName: "rolagemDaPendencia"
            visible: aba.passo !== "lista"
            onContentHeightChanged: aba._mostrarORecusado()

            Rectangle {
                id: contexto
                objectName: "contextoDaPendencia"
                color: Tema.circulo
                palette.window: color
                radius: 14
                implicitHeight: oQueVeio.implicitHeight + 28
                Layout.fillWidth: true
                ColumnLayout {
                    id: oQueVeio
                    anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 18 }
                    spacing: 4
                    Text {
                        objectName: "deOndeVeio"
                        text: !aba.aberta ? "" : [aba.aberta.numeroNfe ? "NF " + aba.aberta.numeroNfe : "", aba.aberta.fornecedorNome,
                                                 aba.aberta.descricao].filter(x => !!x).join("  ·  ")
                        textFormat: Text.PlainText
                        color: Tema.tintaNo(contexto.color)
                        font.family: Tema.texto
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                    Text {
                        objectName: "porQueEspera"
                        visible: aba.passo === "associar"
                        text: !aba.aberta ? "" : aba.aberta.destino === "certeza" ? "O Rustinho achou a peça no cadastro. Falta você confirmar."
                              : aba.aberta.motivoTexto.replace(/\.$/, "") + "."
                        textFormat: Text.PlainText
                        color: Tema.tintaSuaveNo(contexto.color)
                        font: Tema.letra.apoio
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    Text {
                        objectName: "quantoVeio"
                        text: !aba.aberta ? "" : [aba.aberta.codigoFornecedor ? "Código " + aba.aberta.codigoFornecedor : "",
                                  (aba.aberta.quantidade + " " + aba.aberta.unidade).trim(),
                                  "R$ " + Tema.valor(aba.aberta.valorUnitario) + " cada"].filter(x => x !== "").join("  ·  ")
                        textFormat: Text.PlainText
                        color: Tema.tintaSuaveNo(contexto.color)
                        font: Tema.letra.apoio
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                }
            }

            Text {
                objectName: "tituloDasCandidatas"
                visible: aba.passo === "associar"
                text: aba.aberta && aba.aberta.candidatos.length > 0 ? "Peças candidatas no cadastro" : "Nenhuma peça parecida no cadastro."
                color: Tema.tintaNo(palette.window)
                font: Tema.letra.tituloCartao
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            SuperficieCartao {
                id: quadroDasCandidatas
                objectName: "quadroDasCandidatas"
                visible: aba.passo === "associar" && candidatas.count > 0
                radius: 14
                implicitHeight: candidatas.y + candidatas.contentHeight + 10
                Layout.fillWidth: true
                CabecalhoLista {
                    id: cabecalhoDasCandidatas
                    width: parent.width
                    raioDoQuadro: quadroDasCandidatas.radius
                    colunasDaLista: [{ titulo: "Código", largura: 110 }, { titulo: "Nome" }, { titulo: "Marca", largura: 130 },
                                     { titulo: "", largura: 60 }]
                }
                ListaBase {
                    id: candidatas
                    objectName: "listaDeCandidatas"
                    y: cabecalhoDasCandidatas.visible ? cabecalhoDasCandidatas.height : 10
                    width: parent.width
                    height: contentHeight
                    // São poucas: todas prontas, e quem rola é o miolo.
                    interactive: false
                    cacheBuffer: 2000
                    footer: null
                    Accessible.name: "Peças candidatas no cadastro"
                    model: aba.aberta ? aba.aberta.candidatos : []
                    delegate: LinhaCandidata {
                        required property int index
                        required property var modelData
                        ordemDaLinha: index
                        peca: modelData
                        onAbriuLinha: aba.associar(modelData)
                    }
                }
            }

            Campo {
                id: nome
                objectName: "nomeDaPecaNova"
                visible: aba.passo === "cadastrar"
                rotulo: "Nome da peça"
                entrada.Accessible.name: rotulo
                maximo: 120
                Layout.fillWidth: true
                onEditado: aba.anotarCampos()
                onConfirmado: aba.peloEnter(() => codigo.focar())
            }
            Linha {
                visible: aba.passo === "cadastrar"
                spacing: 14
                Layout.fillWidth: true
                Campo {
                    id: codigo
                    objectName: "codigoNoFornecedor"
                    rotulo: "Código no fornecedor"
                    entrada.Accessible.name: rotulo
                    maximo: 60
                    Layout.fillWidth: true
                    onEditado: aba.anotarCampos()
                    onConfirmado: aba.peloEnter(() => unidade.focar())
                }
                Campo {
                    id: unidade
                    objectName: "unidadeDaPecaNova"
                    rotulo: "Unidade"
                    entrada.Accessible.name: rotulo
                    maiusculas: true
                    maximo: 6
                    acao: "baixo"
                    Layout.preferredWidth: 150
                    onEditado: aba.anotarCampos()
                    onConfirmado: aba.peloEnter(() => barras.focar())
                    onAcionado: {
                        escolherUnidade.active = true
                        escolherUnidade.item.abrirCom(unidade.texto, "")
                    }
                }
            }
            // O código já é de uma peça do cadastro: o caminho é associar.
            Botao {
                objectName: "ePecaQueExiste"
                visible: aba.passo === "cadastrar" && codigo.erro !== ""
                text: "Escolher a peça que já existe"
                tipo: "secundario"
                pequeno: true
                onClicked: aba.escolherOutra()
            }
            Campo {
                id: barras
                objectName: "codigoDeBarrasDaPecaNova"
                visible: aba.passo === "cadastrar"
                rotulo: "Código de barras (GTIN, opcional)"
                entrada.Accessible.name: rotulo
                dica: "Sem GTIN"
                conferir: "gtin"
                maximo: 14
                Layout.fillWidth: true
                onEditado: aba.anotarCampos()
                onConfirmado: aba.peloEnter(() => aba.salvar())
            }
            Nota {
                objectName: "deOndeVemOResto"
                visible: aba.passo === "cadastrar"
                text: "NCM, CEST, origem e custo vêm do XML. O preço sai da tabela da loja."
                font.pixelSize: 14
                Layout.fillWidth: true
            }
        }

        Text {
            objectName: "esperandoAVez"
            visible: aba.agindo && aba.esperando !== ""
            text: aba.esperando
            textFormat: Text.PlainText
            color: Tema.tintaSuaveNo(palette.window)
            font: Tema.letra.apoio
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }
        TextoErro {
            objectName: "erroDasPendencias"
            text: aba.erro
        }

        Linha {
            visible: aba.passo === "lista"
            spacing: 10
            // Dois botões curtos cabem lado a lado também na janela estreita.
            colunasEstreito: 2
            Layout.fillWidth: true
            Layout.topMargin: aba.baixa ? 0 : 4
            Item { Layout.fillWidth: true }
            Botao {
                objectName: "tentarLerDeNovo"
                visible: aba.erro !== "" && !aba.lida
                text: "Tentar de novo"
                onClicked: aba.ler(aba.focar)
            }
            Botao {
                id: abrirAssistente
                objectName: "abrirAssistente"
                visible: aba.total + aba.comGerente > 0
                text: "Abrir assistente"
                tipo: "secundario"
                pequeno: aba.baixa
                onClicked: aba.pediuAssistente({})
            }
            Botao {
                objectName: "abrirPendencia"
                visible: aba.linhas.length > 0 && !aba.soConferir
                text: "Abrir pendência"
                pequeno: aba.baixa
                enabled: lista.currentIndex >= 0
                motivoDesabilitado: "Escolha um item da lista."
                onClicked: aba.abrir(aba.linhas[lista.currentIndex])
            }
        }
        Linha {
            visible: aba.passo === "associar"
            spacing: aba.apertada ? 8 : 10
            // Na janela pequena, dois em cima e o principal embaixo: sobra lugar para as peças.
            colunasEstreito: aba.apertada ? 2 : 1
            Layout.fillWidth: true
            Layout.topMargin: 4
            Item { Layout.fillWidth: true }
            Botao {
                objectName: "descartarItem"
                text: "Descartar"
                tipo: "perigoSuave"
                pequeno: aba.apertada
                onClicked: aba.descartar()
            }
            Botao {
                objectName: "escolherPecaExistente"
                text: aba.apertada ? "Escolher peça" : "Escolher peça existente"
                Accessible.name: "Escolher peça existente"
                tipo: "secundario"
                pequeno: aba.apertada
                onClicked: aba.escolherOutra()
            }
            Botao {
                id: usarXml
                objectName: "usarDadosDoXml"
                text: "Usar dados do XML"
                pequeno: aba.apertada
                Layout.columnSpan: aba.apertada ? 2 : 1
                onClicked: if (aba.podeAgir) aba.irPara("cadastrar")
            }
        }
        Linha {
            visible: aba.passo === "cadastrar"
            spacing: 10
            Layout.fillWidth: true
            Layout.topMargin: 4
            Item { Layout.fillWidth: true }
            Botao {
                objectName: "salvarPecaNova"
                text: "Salvar e cadastrar peça"
                icone: "check"
                onClicked: aba.salvar()
            }
        }
    }
}
