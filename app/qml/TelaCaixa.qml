import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Templates as T
import QtQuick.Layouts
import rustinho

// Caixa deste computador: abrir, sangria, suprimento, fechar e as vendas.
FocusScope {
    id: tela
    property var anotacao: null
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Caixa"
    // 016 T086 (dono, 10/12): aberta pelo "Receber" da venda com o caixa fechado (ServicosDaTela.guiar, "caixa.aberto"). O
    // troco fica destacado; abrir o caixa volta à venda; a seta (e o Esc) desiste e volta sem nada marcado.
    property var guia: null
    function aoEsc(daSeta) {
        if (tela.anterior || tela.noHistorico) {
            tela.voltarDaConsulta()
            return
        }
        const voltar = () => {
            // Uma guia já encerrada não prende a seta nem o Esc.
            if (guia && ServicosDaTela.guiaAtiva)
                ServicosDaTela.concluirGuia(false)
            else
                ServicosDaTela.voltar()
        }
        if (abertura.acompanhando) {
            if (abertura.temOQueGuardar()) {
                ServicosDaTela.confirmarDescarteOuAnotar("Descartar o troco?", "Anotar guarda o valor nos Rascunhos.",
                    () => abertura.descartar(() => { abertura.pararCampos(); voltar() }), () => abertura.gravarCampos(true))
                return
            }
            if (!abertura.gravarCampos(false))
                return
        }
        // Revisão 12, 2.2.B: a contagem pode ter mudado há menos de 600 ms.
        if (trabalhoDesativadoId !== "") {
            rascunho.guardar()
            ServicosDaTela.confirmarSaidaTrabalhoDesativado(
                rascunho.titulo(), voltar, rascunho.falhou)
            return
        }
        if (!alterado && rascunho.rascunhoId !== "")
            rascunho.guardar()
        if (alterado) {
            rascunho.guardar()
            if (rascunho.falhou) {
                ServicosDaTela.confirmarComManter(
                    "Voltar sem guardar a contagem?",
                    "Não foi possível guardar a contagem. Se voltar agora, as alterações serão perdidas.",
                    "Voltar sem guardar", voltar, "perigo", "Ficar nesta tela")
                return
            }
        }
        voltar()
    }
    // Como na TelaConfiguracoes: se a tela sair da pilha por outro caminho com a guia pendente, a guia acaba junto
    // A saída de uma tela antiga não pode encerrar a guia de outra janela.
    property int geracaoAoAbrir: -1
    Component.onCompleted: geracaoAoAbrir = ServicosDaTela.geracao
    Component.onDestruction: {
        if (guia && geracaoAoAbrir === ServicosDaTela.geracao)
            ServicosDaTela.abandonarGuia(guia)
    }
    function mostrarCampoDaGuia() {
        if (!guia || !ServicosDaTela.disponivel)
            return
        if (aberto) {
            ServicosDaTela.concluirGuia(true)
            return
        }
        if (foraDaGaveta) {
            ServicosDaTela.guiaOrientar("Este computador vende no caixa da loja (" + nomeDaGaveta
                                + "). Ele é aberto lá; use a seta para voltar.")
            return
        }
        // O que a pessoa já tinha escrito no pedido do vão.
        if (guia.levar) {
            trocoInicial.texto = guia.levar
            guia.levar = ""
        }
        const focar = () => { if (tela.guia) trocoInicial.focar() }
        if (ServicosDaTela.guiaDestacar(trocoInicial, rolagemDoResumo, focar) !== true)
            focar()
    }
    property string parte: "resumo"
    property var estado: null
    property var vendas: []
    readonly property var guardaDoPainel: abertura
    RascunhoDaTela {
        id: abertura
        janelinhaVinculada: trocoInicial
        comando: "caixa_abrir"
        ondeDescarta: "Abrir caixa"
        camposDoPainel: () => ({valor: trocoInicial.texto, computador: tela.computador, fechamento: tela.ultimoFechamento})
        temOQueGuardar: () => trocoInicial.texto.trim() !== ""
    }
    readonly property string computador: estado?.computadores?.find(c => c.eu)?.dispositivo || ""
    readonly property string ultimoFechamento: estado?.historico?.[0]?.id || ""
    function iniciarAbertura() {
        const rec = anotacao
        anotacao = null
        if (rec?.resumo.alvoId === "caixa_movimentar") {
            if (r?.sessao.id === rec.estado.sessao && ["sangria", "suprimento"].includes(rec.estado.tipo))
                movimento.abrirCom(rec.estado.tipo, rec)
            else
                ServicosDaTela.avisar("O caixa dessa anotação foi fechado ou está em outro computador. Confira a gaveta.", "info")
        }
        let troco = rec?.resumo.alvoId === "caixa_abrir" ? rec : null
        if (troco && (aberto || foraDaGaveta || troco.estado.computador !== computador || troco.estado.fechamento !== ultimoFechamento)) {
            ServicosDaTela.avisar(aberto ? "O caixa já está aberto. O troco não foi lançado de novo."
                                 : "A gaveta mudou. Confira o caixa antes de abrir.", "info")
            troco = null
        }
        if (!aberto && !foraDaGaveta && !abertura.acompanhando && abertura.prepararOperacao(troco)) {
            trocoInicial.texto = troco?.estado.valor || ""
            abertura.iniciarCampos()
        }
    }
    readonly property bool aberto: !!estado && estado.aberto
    readonly property var r: aberto ? estado.resumo : null
    // 016 T076 (D-T076): com o caixa da loja toda, este computador fora da gaveta (e sem caixa próprio ainda aberto)
    // não abre, não fecha e não faz sangria nem suprimento: só vende no caixa da gaveta.
    readonly property bool lojaToda: !!estado && !!estado.lojaToda
    readonly property bool foraDaGaveta: lojaToda && !estado.souGaveta && !aberto
    readonly property string nomeDaGaveta: lojaToda && estado.gaveta ? estado.gaveta.nome : ""

    // 016 T081 F1 (dono, 09/12, "nada se perde"): a contagem do fechamento (o dinheiro contado e as observações) fica
    // guardada nos Rascunhos enquanto a pessoa digita; se o Rustinho cair, o "Continuar" reabre o fechamento com ela.
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""
    readonly property bool rascunhoFalhou: rascunho.falhou || abertura.falhou
    readonly property bool alterado: contado.texto.trim() !== "" || obs.texto.trim() !== ""
    function guardarRascunhoAgora(anotar) {
        if (abertura.acompanhando)
            return abertura.gravarCampos(anotar)
        return rascunho.guardar(anotar)
    }
    AvisoDaEdicao { id: avisoDaEdicao; trabalho: rascunho }
    RascunhoDaTela {
        id: rascunho
        tipo: "caixa"
        ondeDescarta: "fechamento do caixa"
        desativadoId: tela.trabalhoDesativadoId
        alvo: function () { return fechar.sessaoDaContagem }
        titulo: function () { return tela.estado && tela.estado.caixa ? "Fechamento do " + tela.estado.caixa : "Fechamento do caixa" }
        retrato: function () { return { contado: contado.texto, obs: obs.texto, chave: fechar.chave } }
        temOQueGuardar: function () { return tela.alterado }
        chaveOperacao: function () { return fechar.chave }
    }
    Connections {
        target: contado
        function onTextoChanged() { rascunho.mudou() }
    }
    Connections {
        target: obs
        function onTextoChanged() { rascunho.mudou() }
    }
    // Do "Continuar" dos Rascunhos: com o mesmo caixa ainda aberto, o fechamento reabre com a contagem anotada; se
    // ele já foi fechado (em outro lugar), a contagem não serve mais e sai dos Rascunhos, com o aviso.
    // 016 T095 (análise 37, achado 5): "não é o caixa aberto aqui" não quer dizer "fechado". A contagem começada em
    // outro computador (ou na gaveta do caixa da loja) só sai dos Rascunhos quando o núcleo diz que aquele caixa foi
    // fechado; aberto lá, ela fica para fechar lá.
    function retomar() {
        const rec = rascunhoRecuperado
        rascunhoRecuperado = null
        rascunho.rascunhoId = rec.resumo ? (rec.resumo.id || "") : ""
        const est = rec.estado
        const alvo = rec.resumo ? (rec.resumo.alvoId || "") : ""
        if (!aberto || !r || r.sessao.id !== alvo) {
            if (rec.resumo && rec.resumo.caixaFechado) {
                ServicosDaTela.avisar("Este caixa já foi fechado. A contagem anotada saiu dos Rascunhos.", "info")
                rascunho.concluir()
            } else {
                // A contagem não é deste caixa: a tela não pode gravar por cima dela.
                ServicosDaTela.avisar("Esta contagem é de um caixa que continua aberto em outro computador. Ela fica nos Rascunhos para fechar lá.", "info")
            }
            // B7: a tela se desliga do trabalho do outro caixa; fechar o deste não o apaga.
            rascunho.rascunhoId = ""
            trabalhoDesativadoId = ""
            return
        }
        fechar.abrirCom(est)
        // Revisão 11, 2.2.B: o gerente conferindo a contagem de um usuário desativado: o retrato aberto é o ponto de
        // partida; só uma mudança dele conta como "não guardado" na saída.
        if (trabalhoDesativadoId !== "")
            rascunho.fixarInicioDesativado()
        rascunho.status = rec.resumo && rec.resumo.atualizadoTexto
                          ? "Rascunho retomado (" + rec.resumo.atualizadoTexto + ")" : "Rascunho retomado"
    }

    // A consulta de outro dia não altera a sessão nem a chave de quem está contando a gaveta.
    property bool noHistorico: false
    property var anterior: null
    property var vendasAnteriores: []
    readonly property var exibido: anterior || r
    readonly property var historico: (estado?.historico || []).filter(s => !!s.fechadoEm)
    readonly property bool operando: aberto && !anterior
    function lerVendas(id) {
        const v = Api.chamar("vendas_listar", {tipo: "venda", sessao: id, todas: true})
        if (!v.ok) {
            ServicosDaTela.avisar(v.erro, "erro", {botao:"Tentar de novo", acao:carregar})
            return null
        }
        return v.dados
    }
    function consultar(s, relendo) {
        const x = Api.chamar("caixa_resumo", {id:s.id})
        if (!x.ok) {
            ServicosDaTela.avisar(x.erro, "erro", {botao:"Tentar de novo", acao:() => consultar(s)})
            return
        }
        const itens = lerVendas(s.id)
        if (!itens) return
        anterior = Object.assign({}, x.dados, {observacoes:s.observacoes || ""})
        if (relendo)
            quadroVendas.lista.refazerNoLugar(() => vendasAnteriores = itens)
        else {
            vendasAnteriores = itens
            parte = "resumo"
            rolagemDoResumo.contentY = 0
        }
    }
    function voltarDaConsulta() {
        if (anterior) {
            anterior = null
            vendasAnteriores = []
            parte = "resumo"
        } else
            noHistorico = false
        if (noHistorico) anteriores.lista.forceActiveFocus()
        else if (aberto) linkHistorico.forceActiveFocus()
        else if (!foraDaGaveta) trocoInicial.focar()
    }
    function carregar() {
        const e = Api.chamar("caixa_estado", {historicoCompleto:true})
        if (!e.ok) {
            ServicosDaTela.avisar(e.erro, "erro", {botao:"Tentar de novo", acao:carregar})
            return
        }
        const mesma = r && r.sessao.id === e.dados.resumo?.sessao.id
        // A anotação do turno anterior continua ligada àquela gaveta, mesmo após uma atualização.
        if (abertura.acompanhando && (e.dados.aberto || (e.dados.lojaToda && !e.dados.souGaveta)
                || (e.dados.historico?.[0]?.id || "") !== ultimoFechamento)) {
            if (!abertura.gravarCampos(false))
                return
            if (abertura.temOQueGuardar())
                ServicosDaTela.avisar("O caixa mudou. O troco ficou nos Rascunhos.", "info")
            abertura.pararCampos()
            trocoInicial.texto = ""
        }
        anteriores.lista.refazerNoLugar(() => estado = e.dados)
        iniciarAbertura()
        if (aberto) {
            const itens = lerVendas(r.sessao.id)
            if (mesma && !anterior && itens)
                quadroVendas.lista.refazerNoLugar(() => vendas = itens)
            else if (itens || !mesma)
                vendas = itens || []
        } else {
            vendas = []
            if (!foraDaGaveta && !noHistorico && !anterior)
                Qt.callLater(() => trocoInicial.focar())
        }
        if (anterior) {
            const s = historico.find(h => h.id === anterior.sessao.id)
            if (s) consultar(s, true)
            else voltarDaConsulta()
        }
    }

    function imprimir(id, fechou) {
        Api.imprimir("caixa", id, x => {
            if (!x) return
            if (!x.ok)
                ServicosDaTela.avisar((fechou ? "O caixa foi fechado, mas não saiu na impressora. " : "") + x.erro,
                    "erro", {botao:"Imprimir de novo", acao:() => imprimir(id)})
        })
    }

    function hora(iso) {
        return Qt.formatDateTime(new Date(iso), "dd/MM 'às' HH:mm")
    }

    ColumnLayout {
        id: corpoCaixa
        anchors.fill: parent
        anchors.margins: Tema.medida.margem
        anchors.topMargin: Tema.medida.topo
        anchors.bottomMargin: Tema.e3
        spacing: Tema.e3

        Cabecalho {
            // OLHO-1: o botão do olho no Caixa (o saldo e os totais ficam discretos no atendimento).
            sensivel: true
            titulo: tela.anterior ? "Caixa de " + Qt.formatDateTime(new Date(tela.anterior.sessao.abertoEm), "dd/MM/yyyy, HH:mm") : "Caixa"
            subtitulo: tela.anterior ? tela.anterior.sessao.caixaNome + " · " + tela.hora(tela.anterior.sessao.abertoEm)
                       + " por " + tela.anterior.sessao.abertoPor + " · fechado " + tela.hora(tela.anterior.sessao.fechadoEm)
                       + " por " + tela.anterior.fechadoPor
                       : !tela.estado ? "" : tela.aberto
                       ? tela.estado.caixa + " · aberto " + tela.hora(tela.r.sessao.abertoEm) + " por " + tela.r.sessao.abertoPor
                       : tela.foraDaGaveta ? tela.estado.caixa + " · vende no caixa da loja (" + tela.nomeDaGaveta + ")"
                       : tela.estado.caixa + " · fechado"
            Layout.fillWidth: true
            Botao {
                visible: tela.operando
                text: "Sangria"
                tipo: "secundario"
                onClicked: movimento.abrirCom("sangria")
            }
            Botao {
                visible: tela.operando
                text: "Suprimento"
                icone: "mais"
                tipo: "secundario"
                onClicked: movimento.abrirCom("suprimento")
            }
            Botao {
                visible: !!tela.exibido
                text: tela.anterior ? "Imprimir" : "Imprimir parcial"
                tipo: "secundario"
                icone: "impressora"
                onClicked: tela.imprimir(tela.exibido.sessao.id)
            }
            Botao {
                visible: tela.operando
                text: "Fechar caixa"
                icone: "cadeado"
                onClicked: fechar.abrirCom()
            }
        }

        GridLayout {
            Layout.fillWidth: true
            columns: Tema.estreito ? 1 : 2
            rowSpacing: Tema.e1
            visible: !!tela.exibido || tela.historico.length > 0
            Pilulas {
                id: abas
                objectName: "abasDoCaixa"
                nome: "O que mostrar"
                visible: !!tela.exibido
                modelo: [{id:"resumo", nome:"Resumo"}, {id:"vendas", nome:"Vendas (" + quadroVendas.registros.length + ")"}]
                atual: tela.parte
                onEscolhido: id => {
                    if (!tela.anterior) tela.noHistorico = false
                    tela.parte = id
                }
            }
            ConsultaComissoes {
                acao: "caixa_comissoes"
                proteger: [corpoCaixa]
                pequeno: true
                Layout.alignment: Qt.AlignRight
                onAtualizar: {
                    if (!liberada) {
                        // Só o caixa aberto traz comissões no resumo. O fechado identifica o troco.
                        if (tela.aberto) tela.estado = null
                        tela.anterior = null
                        tela.vendasAnteriores = []
                    }
                    tela.carregar()
                }
            }
        }
        CaixasAnteriores {
            id: anteriores
            visible: tela.noHistorico && !tela.anterior
            sessoes: tela.historico
            Layout.fillHeight: true
            onConsultar: s => tela.consultar(s)
            onImprimir: id => tela.imprimir(id)
        }
        VendasDoCaixa {
            id: quadroVendas
            visible: !!tela.exibido && tela.parte === "vendas" && !anteriores.visible
            registros: tela.anterior ? tela.vendasAnteriores : tela.vendas
            varios: (tela.exibido?.porUsuario || []).length > 1
            Layout.fillWidth: true
            Layout.fillHeight: true
            onEscolheu: venda => ServicosDaTela.abrir("TelaVenda", {vendaId:venda.id})
        }
        Flickable {
            ArrastoLista {}
            id: rolagemDoResumo
            visible: !quadroVendas.visible && !anteriores.visible
            Layout.fillWidth: true
            Layout.fillHeight: true
            readonly property real folga: Math.min(Tema.medida.margem, Tema.sombraCartao.desfoque)
            Layout.leftMargin: -folga
            Layout.rightMargin: -folga
            clip: true
            contentWidth: width
            contentHeight: colunas.implicitHeight + Tema.e6
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            GridLayout {
                id: colunas
                x: rolagemDoResumo.folga
                width: rolagemDoResumo.width - 2 * x
                columns: Tema.estreito ? 1 : 2
                columnSpacing: Tema.medida.entreCartoes
                rowSpacing: Tema.medida.entreCartoes
                ColumnLayout {
                    Layout.alignment: Qt.AlignTop
                    Layout.fillWidth: true
                    Layout.preferredWidth: tela.exibido ? colunas.width * 0.45 : colunas.width / 2
                    spacing: Tema.e3
                    // 016 T076: fora da gaveta, no lugar de "Abrir o caixa", o caixa da loja (aberto ou ainda não).
                    Faixa {
                        objectName: "caixaDaLojaFora"
                        visible: tela.foraDaGaveta && !tela.anterior
                        titulo: "Caixa da loja"
                        corTitulo: tela.estado && tela.estado.caixaDaLoja ? Tema.verdeEscuro : Tema.tinta
                        Layout.fillWidth: true
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso { visible: tela.foraDaGaveta && !tela.estado.caixaDaLoja }
                            text: !tela.foraDaGaveta ? ""
                                  : tela.estado.caixaDaLoja
                                    ? "As vendas deste computador entram no caixa do " + tela.nomeDaGaveta + ", aberto "
                                      + tela.hora(tela.estado.caixaDaLoja.abertoEm) + " por " + tela.estado.caixaDaLoja.abertoPor
                                      + ". Abrir, fechar, sangria e suprimento são feitos lá."
                                    : "O caixa da loja ainda não foi aberto no " + tela.nomeDaGaveta
                                      + ". Assim que ele abrir lá e chegar aqui, este computador pode vender."
                            Layout.fillWidth: true
                        }
                    }

                    Faixa {
                        visible: !!tela.estado && !tela.exibido && !tela.foraDaGaveta
                        titulo: "Abrir o caixa"
                        enabled: abertura.acompanhando
                        corTitulo: Tema.verdeEscuro
                        Layout.fillWidth: true
                        Nota {
                            text: "Conte o dinheiro que está na gaveta para o troco e abra o caixa."
                            Layout.fillWidth: true
                        }
                        Campo {
                            id: trocoInicial
                            rotulo: "Troco na gaveta"
                            prefixo: "R$"
                            numerico: true
                            dica: "0,00"
                            Layout.fillWidth: true
                            onConfirmado: botaoAbrir.clicked()
                        }
                        Botao {
                            id: botaoAbrir
                            Layout.fillWidth: true
                            text: "Abrir caixa"
                            icone: "check"
                            onClicked: {
                                const pedidoComChave = abertura.pedido({valor: trocoInicial.texto})
                                if (!pedidoComChave) return
                                const x = Api.gravar("caixa_abrir", pedidoComChave)
                                if (x.ok) {
                                    abertura.operacaoFeita()
                                    trocoInicial.texto = ""
                                    tela.carregar()
                                    ServicosDaTela.avisar("Caixa aberto.", "ok")
                                    // 016 T086: veio do "Receber" da venda: volta para ela.
                                    if (tela.guia)
                                        ServicosDaTela.concluirGuia(true)
                                } else {
                                    trocoInicial.erro = x.erro
                                    trocoInicial.focar()
                                }
                            }
                        }
                    }

                    CaixaResumo {
                        visible: !!tela.exibido
                        dados: tela.exibido
                        fechado: !!tela.anterior
                        esquerda: true
                    }
                    LinkAcao {
                        id: linkHistorico
                        visible: tela.operando && !tela.guia && !tela.trabalhoDesativadoId
                        text: "Caixas anteriores"
                        onClicked: tela.noHistorico = true
                    }
                    // 016 T076 (D-T076): o caixa da loja toda. Ligar, trocar a gaveta ou desligar pede a senha do gerente.
                    Faixa {
                        objectName: "caixaDaLojaToda"
                        visible: !!tela.estado && !tela.anterior
                        titulo: "Caixa da loja toda"
                        espacamento: Tema.e2
                        Layout.fillWidth: true
                        Nota {
                            text: !tela.lojaToda
                                  ? "Desligado: cada computador tem o seu caixa. Ligado, a loja tem um caixa só: a gaveta fica num computador e os outros vendem nele."
                                  : tela.estado.souGaveta
                                    ? "Ligado: a gaveta fica neste computador. Os outros vendem no caixa daqui."
                                    : "Ligado: a gaveta fica no " + tela.nomeDaGaveta + "."
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                        }
                        Botao {
                            objectName: "mudarCaixaDaLoja"
                            text: tela.lojaToda ? "Mudar" : "Ligar"
                            tipo: "secundario"
                            onClicked: caixaDaLoja.abrirCom()
                        }
                    }
                }
                CaixaResumo {
                    visible: !!tela.exibido
                    dados: tela.exibido
                    fechado: !!tela.anterior
                    Layout.alignment: Qt.AlignTop
                    Layout.preferredWidth: colunas.width * 0.55
                }
                CaixasAnteriores {
                    visible: !tela.exibido && !tela.guia && !tela.trabalhoDesativadoId
                    breve: true
                    sessoes: tela.historico
                    Layout.alignment: Qt.AlignTop
                    Layout.preferredWidth: colunas.width / 2
                    onConsultar: s => tela.consultar(s)
                    onVerTodos: tela.noHistorico = true
                }
            }
        }
    }

    Painel {
        id: movimento
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: movimento.tipo === "sangria" ? "Sangria" : "Suprimento"
        tamanhoTitulo: Tema.letra.tituloJanelinha.pixelSize
        property string tipo: "sangria"
        property var contas: []
        property alias erro: valorMov.erro
        property string sessao: ""
        readonly property var guardaDoPainel: guardaMov
        RascunhoDaTela {
            id: guardaMov
            janelinhaVinculada: movimento
            comando: "caixa_movimentar"
            ondeDescarta: movimento.titulo
            camposDoPainel: () => ({tipo: movimento.tipo, valor: valorMov.texto, motivo: motivoMov.texto,
                                    conta: movimento.contas[contaMov.indice]?.id || "", sessao: movimento.sessao})
            temOQueGuardar: () => !!valorMov.texto.trim() || !!motivoMov.texto.trim() || contaMov.indice > 0
        }
        width: Math.min(Tema.medida.janelinha, Tema.largura - 2 * Tema.e3)
        voltarUmPasso: () => guardaMov.sairDoPainel()
        onAboutToHide: guardaMov.pararCampos()
        function abrirCom(t, rec) {
            const c = Api.chamar("contas_loja", {})
            if (!c.ok) {
                ServicosDaTela.avisar(c.erro, "erro")
                return
            }
            if (!guardaMov.prepararOperacao(rec))
                return
            const d = rec?.estado
            const indice = !d ? 0 : !d.conta ? c.dados.length : c.dados.findIndex(x => x.id === d.conta)
            if (indice < 0) {
                ServicosDaTela.avisar("A conta escolhida não está mais na lista. A anotação continua nos Rascunhos.", "info")
                return
            }
            sessao = tela.r.sessao.id
            tipo = t
            valorMov.texto = d?.valor || ""
            valorMov.erro = ""
            motivoMov.texto = d?.motivo || ""
            motivoMov.erro = ""
            contas = c.dados
            contaMov.indice = indice
            guardaMov.iniciarCampos()
            open()
            valorMov.focar()
        }
        contentItem: ColumnLayout {
            enabled: !guardaMov.desativadoId
            spacing: Tema.e3
            // Faltando altura (janela baixa, o vão dos avisos aberto), só o miolo rola: o botão fica sempre à vista.
            MioloDaJanelinha {
                campoAVista: true
                Nota {
                    text: movimento.tipo === "sangria" ? "Dinheiro que sai da gaveta (ex.: levar para o cofre ou o banco)."
                                                       : "Dinheiro que entra na gaveta (ex.: mais troco)."
                    Layout.fillWidth: true
                }
                Campo { id: valorMov; rotulo: "Valor"; prefixo: "R$"; numerico: true; Layout.fillWidth: true; onConfirmado: motivoMov.focar() }
                Campo { id: motivoMov; corretor: "caixa_movimentar"; valorEnviado: d => d.motivo; rotulo: "Motivo"; maximo: 120; Layout.fillWidth: true; onConfirmado: botaoMov.forceActiveFocus() }
                Selecao {
                    id: contaMov
                    visible: movimento.contas.length > 0
                    rotulo: movimento.tipo === "sangria" ? "O dinheiro vai para" : "O dinheiro vem de"
                    modelo: movimento.contas.map(c => c.nome).concat([movimento.tipo === "sangria" ? "Nenhuma conta (saiu da loja)" : "Nenhuma conta"])
                    Layout.fillWidth: true
                }
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                Botao {
                    id: botaoMov
                    text: "Confirmar"
                    icone: "check"
                    onClicked: {
                        const pedidoComChave = guardaMov.pedido(guardaMov.camposDoPainel())
                        if (!pedidoComChave) return
                        const x = Api.gravar("caixa_movimentar", pedidoComChave)
                        if (x.ok) {
                            guardaMov.operacaoFeita()
                            movimento.close()
                            tela.carregar()
                            ServicosDaTela.avisar(movimento.tipo === "sangria" ? "Sangria registrada." : "Suprimento registrado.", "ok")
                        } else if (x.campo === "motivo") {
                            motivoMov.erro = x.erro
                        } else {
                            valorMov.erro = x.erro
                        }
                    }
                }
            }
        }
    }

    // 016 T076: escolher o computador da gaveta (ou desligar). O núcleo pede a senha do gerente e recusa com o caixa
    // da loja aberto ou com um computador numa versão antiga; a recusa aparece embaixo da escolha.
    Painel {
        id: caixaDaLoja
        objectName: "painelCaixaDaLoja"
        titulo: "Caixa da loja toda"
        tamanhoTitulo: Tema.letra.tituloJanelinha.pixelSize
        width: Math.min(Tema.medida.janelinha, Tema.largura - 2 * Tema.e3)
        property var opcoes: []
        property string chave: ""
        function abrirCom() {
            chave = Api.novaChave()
            const lista = tela.estado ? tela.estado.computadores : []
            opcoes = [{ dispositivo: "", nome: "Desligado: cada computador com o seu caixa" }]
                     .concat(lista.map(c => ({ dispositivo: c.dispositivo,
                                               nome: "A gaveta no " + c.nome + (c.eu ? " (este computador)" : "")
                                                     + (c.pronto ? "" : " · versão antiga") })))
            const atual = tela.lojaToda ? tela.estado.gaveta.dispositivo : ""
            escolhaGaveta.indice = Math.max(0, opcoes.findIndex(o => o.dispositivo === atual))
            escolhaGaveta.erro = ""
            open()
        }
        contentItem: ColumnLayout {
            spacing: Tema.e3
            Nota {
                text: "Com o caixa da loja toda, só o computador da gaveta abre, fecha e faz sangria e suprimento. Os outros vendem, e o pagamento entra no caixa da gaveta. Dinheiro só entra e sai na gaveta. O fechamento mostra o que cada usuário vendeu."
                Layout.fillWidth: true
            }
            Selecao {
                id: escolhaGaveta
                rotulo: "Caixa da loja"
                modelo: caixaDaLoja.opcoes.map(o => o.nome)
                Layout.fillWidth: true
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                Botao {
                    objectName: "salvarCaixaDaLoja"
                    text: "Salvar"
                    icone: "check"
                    onClicked: {
                        escolhaGaveta.erro = ""
                        const o = caixaDaLoja.opcoes[escolhaGaveta.indice] || { dispositivo: "" }
                        ServicosDaTela.chamarGerente("caixa_loja_salvar", { gaveta: o.dispositivo }, r => {
                            if (!r.ok) {
                                escolhaGaveta.erro = r.erro
                                return
                            }
                            caixaDaLoja.close()
                            tela.carregar()
                            const t = r.dados.texto
                            ServicosDaTela.avisar(t.endsWith(".") ? t : t + ".", "ok")
                        }, caixaDaLoja.chave)
                    }
                }
            }
        }
    }

    // "Faltou R$ 1,50", "Faltou R$ 0,01"; "Faltaram R$ 0,50", "Faltaram R$ 2,00".
    function noSingular(centavos) {
        const c = Math.abs(centavos)
        return c === 1 || (c >= 100 && c < 200)
    }

    // Fechar
    Painel {
        id: fechar
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Fechar o caixa"
        tamanhoTitulo: Tema.letra.tituloJanelinha.pixelSize
        width: Math.min(Tema.medida.janelinha, Tema.largura - 2 * Tema.e3)
        property string chave: ""
        property string sessaoDaContagem: ""
        // `anotado`: o retrato do rascunho retomado. Sem ele, a contagem que ficou da última vez (a janelinha fechada
        // sem fechar o caixa) continua: ela está guardada nos Rascunhos (T081 F1).
        function abrirCom(anotado) {
            if (anotado || (!tela.alterado && tela.trabalhoDesativadoId === ""))
                sessaoDaContagem = tela.r ? tela.r.sessao.id : ""
            // R21: o esperado do momento (outra tela pode ter vendido desde a última leitura).
            tela.carregar()
            if (!tela.r || tela.r.sessao.id !== sessaoDaContagem) {
                ServicosDaTela.avisar("O caixa mudou. Volte e abra o caixa de novo para iniciar outra contagem.", "erro")
                return
            }
            contado.erro = ""
            if (anotado) {
                chave = typeof anotado.chave === "string" && anotado.chave !== "" ? anotado.chave : Api.novaChave()
                contado.texto = typeof anotado.contado === "string" ? anotado.contado : ""
                obs.texto = typeof anotado.obs === "string" ? anotado.obs : ""
            } else if (!tela.alterado && tela.trabalhoDesativadoId === "") {
                chave = Api.novaChave()
                contado.texto = ""
                obs.texto = ""
            }
            open()
            contado.focar()
        }
        // Revisão 12, 2.2.B: os campos continuam nesta tela até a pessoa confirmar a saída.
        // O aviso precisa aparecer mesmo depois de o painel fechar.
        onClosed: {
            if (tela.trabalhoDesativadoId !== "" || tela.alterado) {
                rascunho.guardar()
                if (rascunho.falhou && ServicosDaTela.disponivel) {
                    ServicosDaTela.avisar(
                        tela.trabalhoDesativadoId !== ""
                        ? "A contagem original continua guardada. Suas alterações estão nesta tela. Abra “Fechar caixa” para conferi-las."
                        : "Não foi possível guardar a contagem. Abra “Fechar caixa” para conferir o que você digitou.",
                        "erro")
                }
            }
        }
        contentItem: ColumnLayout {
            spacing: Tema.e3
            // Faltando altura (janela baixa, o vão dos avisos aberto), só o miolo rola: o botão fica sempre à vista.
            MioloDaJanelinha {
                campoAVista: true
                Nota {
                    text: "Conte o dinheiro da gaveta e digite o total. O Rustinho mostra a diferença e imprime o fechamento."
                    Layout.fillWidth: true
                }
                // R21 (DP-20, decisão do proprietário de 25/11/2026): conferência tradicional. O esperado na
                // gaveta aparece já, antes da contagem, e o olho do sigilo nunca o esconde (OLHO-1: o olho não
                // interfere no fechamento).
                Text {
                    objectName: "esperadoNoFechamento"
                    text: tela.r ? "Esperado na gaveta: R$ " + tela.r.esperado : ""
                    visible: text !== ""
                    color: Tema.tintaNo(palette.window)
                    textFormat: Text.PlainText
                    font: Tema.letra.numero
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
                // R8 (D-AUD-8): o Enter no valor passa para as observações; não fecha o caixa.
                Campo { id: contado; rotulo: "Dinheiro contado"; prefixo: "R$"; numerico: true; Layout.fillWidth: true; onConfirmado: obs.focar() }
                Timer {
                    id: conferirContagem
                    interval: 200
                    onTriggered: {
                        if (!fechar.visible || !contado.texto.trim()) return
                        const p = Api.chamar("caixa_fechar_previa", {valor:contado.texto})
                        conferencia.dados = p.ok ? p.dados : null
                    }
                }
                Connections {
                    target: contado
                    function onTextoChanged() {
                        conferencia.dados = null
                        conferirContagem.restart()
                    }
                }
                Nota {
                    id: conferencia
                    property var dados: null
                    text: !dados ? "" : dados.diferencaCentavos === 0 ? "Confere com o esperado."
                          : (dados.diferencaCentavos > 0 ? "Sobra de R$ " : "Falta de R$ ") + dados.diferenca.replace("-", "") + ". Confira a contagem."
                    color: dados?.diferencaCentavos === 0 ? Tema.verdeEscuroNo(palette.window) : Tema.douradoNo(palette.window)
                    Layout.fillWidth: true
                    Layout.minimumHeight: Tema.medida.alvo
                }
                AreaTexto { id: obs; corretor: "caixa_fechar"; valorEnviado: d => d.motivo; rotulo: "Observações"; Layout.fillWidth: true }
            }
            RowLayout {
                Layout.fillWidth: true
                Rotulo {
                    visible: tela.alterado && rascunho.status !== "" && rascunho.status !== avisoDaEdicao.dito
                    text: rascunho.status
                    color: rascunho.falhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                    Layout.alignment: Qt.AlignVCenter
                }
                Item { Layout.fillWidth: true }
                Botao {
                    id: botaoFechar
                    text: "Fechar e imprimir"
                    icone: "impressora"
                    // R8 (D-AUD-8, decisão do proprietário de 25/11/2026): fechar o caixa pede confirmação, com o
                    // contado e a diferença (a conta é a do núcleo, a mesma que o fechamento grava). O Enter não
                    // confirma a pergunta.
                    onClicked: {
                        contado.erro = ""
                        const p = Api.chamar("caixa_fechar_previa", { valor: contado.texto })
                        if (!p.ok) {
                            contado.erro = p.erro
                            return
                        }
                        const d = p.dados, um = tela.noSingular(d.diferencaCentavos)
                        const sessao = fechar.sessaoDaContagem
                        const dif = d.diferencaCentavos === 0 ? "O dinheiro bate."
                                  : (d.diferencaCentavos > 0 ? (um ? "Sobra" : "Sobram") : (um ? "Falta" : "Faltam")) + " R$ " + d.diferenca.replace("-", "") + "."
                        ServicosDaTela.confirmar("Fechar o caixa?",
                                              "Contado: R$ " + d.contado + ". Esperado na gaveta: R$ " + d.esperado + ". " + dif
                                              + " Depois de fechado, o caixa não reabre.",
                                              "Fechar o caixa", () => fechar.efetivar(sessao, d.esperado), "principal", false)
                    }
                }
            }
        }
        // O fechamento de fato, depois da confirmação (R8).
        function efetivar(sessao, esperado) {
            const x = Api.gravar("caixa_fechar", { valor: contado.texto, motivo: obs.texto,
                                                  sessaoConferida: sessao, esperadoConferido: esperado,
                                                  trabalhoId: tela.trabalhoDesativadoId || rascunho.rascunhoId }, fechar.chave)
            if (!x.ok) {
                if (x.campo === "esperadoConferido")
                    tela.carregar()
                contado.erro = x.erro
                return
            }
            // T081 F1: fechado o caixa, a contagem sai dos Rascunhos (e os campos se esvaziam, para não voltar).
            rascunho.concluir()
            // Revisão 11, 3.3: o próximo fechamento nesta tela é outro trabalho, não o do usuário desativado.
            tela.trabalhoDesativadoId = ""
            contado.texto = ""
            obs.texto = ""
            fechar.close()
            const d = x.dados.diferencaCentavos
            const valor = x.dados.diferenca.replace("-", ""), um = tela.noSingular(d)
            ServicosDaTela.avisar(d === 0 ? "Caixa fechado. O dinheiro bateu." :
                               "Caixa fechado. " + (d > 0 ? (um ? "Sobrou" : "Sobraram") : (um ? "Faltou" : "Faltaram")) + " R$ " + valor + " na gaveta.",
                               d === 0 ? "ok" : "info")
            tela.imprimir(x.dados.sessao.id, true)
            tela.carregar()
        }
    }

    StackView.onActivated: {
        if (ServicosDaTela.retornandoDeF11)
            return
        carregar()
        if (rascunhoRecuperado && rascunhoRecuperado.estado)
            retomar()
        if (guia)
            Qt.callLater(mostrarCampoDaGuia)
    }
}
