import QtQuick
import rustinho

// R8. Uma lembrança por tela lógica. Os campos do Loader podem desaparecer a cada troca.
// Só a saída da pilha e o encerramento normal da sessão dão fim à lembrança.
LembrancaDaTela {
    id: memoria
    repetirSeFalhar: true
    consultar: () => _entrada()?.inputMethodComposing ? null : ServicosDaTela.lerBuscas(nomeDaTela, pessoaDaVisita)
    property bool _comAlvo: false
    property var _retomarVista: null
    property bool _escolheu: false
    property bool textoReposto: false
    signal buscaReposta()

    // Se já houve edição, agora() tem a vez e completa só as outras buscas.
    Timer {
        interval: 600
        repeat: true
        running: memoria.lida && !memoria._sabeDeQuem && !memoria._espera.running
        onTriggered: memoria.terminarLeitura()
    }

    function terminarLeitura() {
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
        return ServicosDaTela.visitasDeBusca(nomeDaTela, donaDaBusca)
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

    function iniciarBalcao(campo, opcao, anterior, recuperado, desativadoId, comAlvo) {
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
        mostrar(campo, "balcao", opcao, comAlvo, texto)
    }

    function iniciar(anterior) {
        pessoaDaVisita = ServicosDaTela.idDaPessoa()
        if (anterior?.de === pessoaDaVisita)
            _limitePendente = anterior.limite || 0
        ServicosDaTela.registrarBuscas(memoria, true)
        ler()
        pessoaDaVisita = _de || pessoaDaVisita
        if (anterior && anterior.de === pessoaDaVisita) {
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
        sair(true)
        return Object.assign({}, props || {}, {
            buscasAnteriores: { de: pessoaDaVisita, textos: textos, vistas: vistas, editadas: _editadas,
                                limite: falhou ? (porRetomar?.length || _limitePendente) : 0 }
        })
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
    function mostrar(campo, grupo, opcao, comAlvo, antigo) {
        const nova = grupo + "/" + opcao
        if (!lida || (campoDaBusca === campo && chave === nova))
            return false
        const guardada = textos[nova]
        const texto = comAlvo ? "" : typeof guardada === "string" ? guardada : (antigo || "")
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
            memoria.agora()
        }
    }

    function sair(jaLimpou) {
        if (!lida)
            return
        _espera.stop()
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
        if (!ServicosDaTela.limparBusca(nomeDaTela, pessoaDaVisita) && pessoaDaVisita === ServicosDaTela.idDaPessoa())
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
