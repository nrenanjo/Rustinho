import QtQuick
import rustinho

// R8. Uma lembrança por tela lógica. Os campos do Loader podem desaparecer a cada troca.
// Só a saída da pilha e o encerramento normal da sessão dão fim à lembrança.
LembrancaDaTela {
    id: memoria
    repetirSeFalhar: true
    consultar: () => _entrada()?.inputMethodComposing ? null : ServicosDaTela.lerBuscas(nomeDaTela, pessoaDaVisita)
    readonly property var daLoja: ServicosDaTela.estado
    property bool _comAlvo: false
    property var _retomarVista: null
    property bool _escolheu: false
    property bool textoReposto: false
    signal buscaReposta()

    // Se já houve edição, agora() tem a vez e completa só as outras buscas.
    Timer {
        interval: 600
        repeat: true
        running: memoria.lida && !memoria._sabeDeQuem && !memoria._espera.running && !memoria._porEnviar.length
        onTriggered: memoria.terminarLeitura()
    }

    function terminarLeitura() {
        if (_porEnviar.length) {
            despachar()
            return _sabeDeQuem
        }
        if (!_sabeDeQuem) {
            if (_espera.running)
                agora()
            else if (ler(_escolheu) && campoDaBusca && chave && !_comAlvo
                     && (_escolheu || !_retomarVista || !_retomarVista()))
                buscaReposta()
        }
        return _sabeDeQuem
    }

    property var textos: ({})
    property var vistas: ({})
    // A seção e a pílula de um atalho só viram preferência na primeira escolha ou edição.
    property var vistaPendente: ({})
    function confirmarVista() {
        Object.assign(vistas, vistaPendente)
        vistaPendente = {}
        _comAlvo = false
    }
    property string chave: ""

    property string pessoaDaVisita: ""
    // A mesma tela pode abrir outra vez por cima do F11. O núcleo tem uma linha por pessoa e tela.
    // A primeira visita mantém o formato original. As demais ficam em ordem na mesma gravação.
    // A primeira guarda a linha lida até as outras visitas poderem ler também.
    property var porRetomar: null
    // Se alguém saiu antes da leitura, só as visitas que ficaram podem voltar.
    property int _limitePendente: 0
    property var _editadas: ({})
    readonly property string donaDaBusca: _de || pessoaDaVisita
    function visitas() {
        return ServicosDaTela.visitasDeBusca(nomeDaTela, donaDaBusca).filter(b => b._sessaoInicial === _sessaoInicial)
    }

    function parte(salva) {
        if (!salva)
            return { textos: textos, vistas: vistas }
        // O rascunho antigo só preenche lacunas. Uma edição, inclusive apagar, sempre vence.
        return { textos: Object.assign({}, textos, salva.textos, _editadas),
                 vistas: _escolheu || Object.keys(_editadas).length
                         ? Object.assign({}, salva.vistas, vistas) : Object.assign({}, salva.vistas || vistas) }
    }

    retrato: () => {
        const abertas = visitas()
        const salvas = abertas[0]?.porRetomar || []
        const partes = abertas.map((b, i) => {
            const p = b.parte(!b._sabeDeQuem && salvas[i])
            return Object.keys(p.textos).length ? p : {}
        })
        const primeira = partes.shift() || {}
        const outras = partes.concat(salvas.slice(abertas.length))
        if (outras.length)
            primeira.sobrepostas = outras
        return primeira
    }

    function destaVisita(estado) {
        const abertas = visitas()
        const base = abertas[0]
        if (base.porRetomar === null) {
            const partes = [estado].concat(Array.isArray(estado.sobrepostas) ? estado.sobrepostas : [])
            if (base._limitePendente)
                partes.splice(base._limitePendente)
            base.porRetomar = partes
        }
        // sair() já retirou as visitas encerradas, mesmo se o disco ainda trouxer a posição antiga.
        return parte(base.porRetomar[abertas.indexOf(memoria)] || {})
    }
    aplicar: estado => completar(estado)
    completar: estado => {
        const minha = destaVisita(estado)
        textos = minha.textos
        vistas = minha.vistas
        if (!campoDaBusca || !chave || _comAlvo)
            return
        const texto = typeof textos[chave] === "string" ? textos[chave] : ""
        if (campoDaBusca.texto === texto)
            return
        textoReposto = texto !== ""
        const lendo = voltando
        _voltando = true
        campoDaBusca.texto = texto
        _voltando = lendo
        if (!lendo) {
            _porSelecionar = texto !== ""
            _selecionar()
            buscaReposta()
        }
    }

    function reporSecao(secao, automatica) {
        if (!secao || typeof secao.retomarBuscas !== "function")
            return
        const anterior = chave
        if (!_escolheu)
            secao.retomarBuscas(memoria, false)
        if (chave === anterior)
            secao.carregar(automatica)
    }

    function iniciarBalcao(campo, opcao, anterior, recuperado, desativadoId, comAlvo, buscaInicial) {
        const antigo = recuperado?.estado?.busca
        const texto = typeof antigo === "string" ? antigo : ""
        // Conferir o rascunho de outra pessoa não abre nem limpa a busca de quem confere.
        if (desativadoId || (recuperado && (!recuperado.resumo?.usuarioId
                || recuperado.resumo.usuarioId !== ServicosDaTela.idDaPessoa()))) {
            campo.texto = comAlvo ? "" : texto
            textoReposto = campo.texto !== ""
            return
        }
        iniciar(anterior)
        mostrar(campo, "balcao", opcao, comAlvo, texto, buscaInicial)
    }

    function iniciar(anterior) {
        pessoaDaVisita = ServicosDaTela.idDaPessoa()
        _sessaoInicial = daLoja.geracaoBusca || ""
        if (anterior && (anterior.de !== pessoaDaVisita || anterior.geracao !== _sessaoInicial))
            anterior = null
        if (anterior)
            _limitePendente = anterior.limite || 0
        ServicosDaTela.registrarBuscas(memoria, true)
        ler()
        pessoaDaVisita = _de || pessoaDaVisita
        if (anterior && anterior.de === pessoaDaVisita) {
            _porEnviar = anterior.fila
            _pendentes = anterior.pedidos
            _pedidoEdicao = anterior.ultimoPedido
            _enviada = anterior.enviada
            _editadas = anterior.editadas || {}
            textos = Object.assign({}, anterior.textos, textos, _editadas)
            vistas = Object.assign({}, vistas, anterior.vistas)
            if (_limitePendente)
                _ultimo = ""
            agora()
        }
    }

    // A outra metade recebe também o que ainda não pôde ir para o disco.
    // Só chamar dentro da ação confirmada, no momento do replace.
    function passar(props) {
        const entrega = { de: pessoaDaVisita, geracao: _sessaoInicial,
            textos, vistas, editadas: _editadas,
            fila: _porEnviar, pedidos: _pendentes, ultimoPedido: _pedidoEdicao, enviada: _enviada,
            limite: falhou ? (porRetomar?.length || _limitePendente) : 0 }
        _pendentes = {}
        sair(true)
        return Object.assign({}, props || {}, {buscasAnteriores: entrega})
    }

    function ultima(grupo, permitidas, padrao, trocar) {
        if (!_sabeDeQuem && trocar)
            _retomarVista = () => {
                const nova = ultima(grupo, permitidas, padrao)
                if (nova !== padrao)
                    trocar(nova)
                return nova !== padrao
            }
        return permitidas.includes(vistas[grupo]) ? vistas[grupo] : padrao
    }

    // Repor antes da consulta da lista, sem disparar editado, Enter ou seleção de um resultado.
    function mostrar(campo, grupo, opcao, comAlvo, antigo, buscaInicial) {
        const nova = grupo + "/" + opcao
        if (!lida || (campoDaBusca === campo && chave === nova))
            return false
        // T120. “Ver todos” traz a busca sem substituir a lembrança guardada.
        // Até uma edição local, a leitura atrasada também respeita esse destino.
        const trouxeBusca = typeof buscaInicial === "string" && buscaInicial !== ""
        comAlvo = comAlvo || trouxeBusca
        const guardada = textos[nova]
        const texto = trouxeBusca ? buscaInicial : comAlvo ? "" : typeof guardada === "string" ? guardada : (antigo || "")
        const mudouTexto = campo.texto !== texto
        textoReposto = texto !== ""
        _voltando = true
        if (chave !== "")
            _escolheu = true
        _comAlvo = !!comAlvo
        chave = nova
        vistaPendente[grupo] = opcao
        if (!comAlvo)
            confirmarVista()
        campoDaBusca = campo
        campo.texto = texto
        if (!comAlvo && antigo && typeof guardada !== "string")
            textos[nova] = campo.texto
        _voltando = false
        _porSelecionar = texto !== ""
        _selecionar()
        if (!comAlvo)
            agora()
        return mudouTexto
    }

    // A tecla vai inteira para uma fila exclusiva do banco. Cada resposta
    // confirma só sua edição, nunca a de uma visita ou sessão posterior.
    property string _enviada: ""
    property var _pendentes: ({})
    property var _porEnviar: []
    property string _sessaoInicial: ""
    Timer {
        interval: 250
        repeat: true
        running: memoria.lida && memoria._porEnviar.length > 0
        onTriggered: memoria.despachar()
    }

    // F11 e a mudança de pílula não devem regravar no caminho síncrono
    // uma edição que já está com o gravador ou aguardando a ponte.
    antesDeGuardar: () => {
        const base = visitas()[0] || memoria
        if (typeof Sistema.guardar_busca !== "function" || (!base._porEnviar.length && !base._pedidoEdicao))
            return false
        const fila = base._porEnviar
        const ultima = fila.length ? fila[fila.length-1].texto : base._enviada
        if (JSON.stringify(retrato()) !== ultima)
            guardarEdicao()
        else
            base.despachar()
        return true
    }

    function guardarEdicao() {
        if (!lida || !pessoaDaVisita)
            return
        if (typeof Sistema.guardar_busca !== "function")
            return agora()
        _espera.stop()
        // As visitas sobrepostas (F11) compartilham uma linha no disco.
        // A primeira continua viva até a última sair e guarda a ordem de todas.
        const base = visitas()[0] || memoria
        const texto = JSON.stringify(retrato())
        base._porEnviar = base._porEnviar.concat([{texto, completar: !base._sabeDeQuem || !_sabeDeQuem}])
        _ultimo = ""
        base._ultimo = ""
        base.despachar()
    }

    function despachar() {
        if (!lida || !_porEnviar.length || pessoaDaVisita !== ServicosDaTela.idDaPessoa()
                || (_sessaoInicial && _sessaoInicial !== daLoja.geracaoBusca))
            return
        if (!_sabeDeQuem) {
            const dados = _perguntar()
            if (!_sabeDeQuem)
                return
            if (dados.estado)
                completar(dados.estado)
        }
        if (!_geracaoBusca || (_sessaoInicial && _geracaoBusca !== _sessaoInicial)
                || _de !== pessoaDaVisita)
            return
        const salvas = visitas()[0]?.porRetomar || []
        while (_porEnviar.length) {
            const proxima = _porEnviar[0]
            let estado = JSON.parse(proxima.texto)
            if (proxima.completar) {
                // Quando a leitura chegou tarde, preservar as outras pílulas
                // sem substituir a edição correspondente a esta tecla.
                const partes = [estado].concat(estado.sobrepostas || [])
                for (let i = 0; i < salvas.length; ++i) {
                    if (!partes[i])
                        partes.push({})
                    const parte = partes[i]
                    parte.textos = Object.assign({}, salvas[i].textos, parte.textos)
                    parte.vistas = Object.assign({}, salvas[i].vistas, parte.vistas)
                }
                if (partes.length > 1)
                    estado.sobrepostas = partes.slice(1)
            }
            const dados = {tela: nomeDaTela, de: _de, estado, geracaoBusca: _geracaoBusca}
            const n = Sistema.guardar_busca(JSON.stringify(dados))
            if (!n)
                return
            _pendentes[n] = true
            _pedidoEdicao = n
            _enviada = JSON.stringify(estado)
            _porEnviar = _porEnviar.slice(1)
        }
    }

    Connections {
        target: Sistema
        ignoreUnknownSignals: true
        function onMemorizou(pedido, ok, ms) {
            if (!memoria._pendentes[pedido])
                return
            const restantes = {}
            const confirmado = String(pedido)
            for (const id of Object.keys(memoria._pendentes))
                if (id !== confirmado)
                    restantes[id] = true
            memoria._pendentes = restantes
            if (ServicosDaTela.textosDaTela)
                console.info("TESTE_BUSCA_DISCO:" + Date.now() + ":" + ms + ":" + pedido + ":" + ok)
            if (!memoria.lida || memoria._de !== memoria.pessoaDaVisita || memoria._de !== ServicosDaTela.idDaPessoa())
                return
            if (!ok) {
                memoria.falhou = true
                memoria._avisarFalha(false)
                if (pedido === memoria._pedidoEdicao && !memoria._porEnviar.length) {
                    memoria._pedidoEdicao = 0
                    memoria._porEnviar = [{texto: memoria._enviada, completar: false}]
                }
            } else if (pedido === memoria._pedidoEdicao) {
                memoria._pedidoEdicao = 0
                memoria._ultimo = memoria._enviada
                memoria.falhou = false
            }
        }
    }

    Connections {
        target: memoria.campoDaBusca ? memoria.campoDaBusca.entrada : null
        function onTextChanged() {
            if (!memoria.lida || memoria.voltando || !memoria.campoDaBusca)
                return
            memoria._porSelecionar = false
            memoria.textoReposto = false
            if (!memoria._sabeDeQuem)
                memoria._ultimo = ""
            if (memoria.chave !== "") {
                if (memoria._comAlvo)
                    memoria.confirmarVista()
                const copia = Object.assign({}, memoria.textos)
                copia[memoria.chave] = memoria.campoDaBusca.texto
                memoria._editadas[memoria.chave] = copia[memoria.chave]
                memoria.textos = copia
            }
            memoria.guardarEdicao()
        }
    }

    function sair(jaLimpou) {
        if (!lida)
            return
        _espera.stop()
        _pedidoEdicao = 0
        _porEnviar = []
        _lida = false
        ServicosDaTela.registrarBuscas(memoria, false)
        if (jaLimpou || !pessoaDaVisita)
            return
        const abertas = visitas()
        if (abertas.length) {
            const topo = abertas[abertas.length - 1]
            const base = abertas[0]
            if (base.porRetomar !== null)
                base.porRetomar = base.porRetomar.slice(0, abertas.length)
            else if (!base._limitePendente || abertas.length < base._limitePendente)
                base._limitePendente = abertas.length
            // O último retrato do topo pode ser igual ao dele antes de a outra visita abrir.
            topo._ultimo = ""
            topo.agora()
            return
        }
        // A limpeza fica pendente para o dono da busca. Na entrada vale o motivo da saída.
        if (!ServicosDaTela.limparBusca(nomeDaTela, pessoaDaVisita, _geracaoBusca || _sessaoInicial) && pessoaDaVisita === ServicosDaTela.idDaPessoa())
            ServicosDaTela.avisar("Não deu para limpar a busca. Ela pode voltar quando você abrir a tela.", "erro")
    }

    Connections {
        target: Api
        ignoreUnknownSignals: true
        function onSaidaConfirmada() { memoria.sair(true) }
    }
    Connections {
        target: Qt.application
        function onAboutToQuit() { memoria.sair() }
    }
}
