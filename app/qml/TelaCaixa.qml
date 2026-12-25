import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Templates as T
import QtQuick.Layouts
import rustinho

// Caixa deste computador: abrir, sangria, suprimento, fechar e as vendas.
FocusScope {
    id: tela
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Caixa"
    // 016 T086 (dono, 10/12): aberta pelo "Receber" da venda com o caixa fechado (janela.guiar, "caixa.aberto"). O
    // troco fica destacado; abrir o caixa volta à venda; a seta (e o Esc) desiste e volta sem nada marcado.
    property var guia: null
    function aoEsc(daSeta) {
        const voltar = () => {
            // Uma guia já encerrada não prende a seta nem o Esc.
            if (guia && janela.guiaAtiva)
                janela.concluirGuia(false)
            else
                janela.voltar()
        }
        // Revisão 12, 2.2.B: a contagem pode ter mudado há menos de 600 ms.
        if (trabalhoDesativadoId !== "") {
            rascunho.guardar()
            janela.confirmarSaidaTrabalhoDesativado(
                rascunho.titulo(), voltar, rascunho.falhou)
            return
        }
        if (!alterado && rascunho.rascunhoId !== "")
            rascunho.guardar()
        if (alterado) {
            rascunho.guardar()
            if (rascunho.falhou) {
                janela.confirmarComManter(
                    "Voltar sem guardar a contagem?",
                    "Não foi possível guardar a contagem. Se voltar agora, as alterações serão perdidas.",
                    "Voltar sem guardar", voltar, "perigo", "Ficar nesta tela")
                return
            }
        }
        voltar()
    }
    // Como na TelaConfiguracoes: se a tela sair da pilha por outro caminho com a guia pendente, a guia acaba junto
    // (sem isso o Receber da venda ficaria preso). Destruída, a tela já não tem "janela"; por isso fica guardada.
    property var janelaAoSair: null
    Component.onCompleted: janelaAoSair = janela
    Component.onDestruction: {
        if (guia && janelaAoSair)
            janelaAoSair.abandonarGuia(guia)
    }
    function mostrarCampoDaGuia() {
        if (!guia || !janela)
            return
        if (aberto) {
            janela.concluirGuia(true)
            return
        }
        if (foraDaGaveta) {
            janela.guiaOrientar("Este computador vende no caixa da loja (" + nomeDaGaveta
                                + "). Ele é aberto lá; use a seta para voltar.")
            return
        }
        const focar = () => { if (tela.guia) trocoInicial.focar() }
        if (janela.guiaDestacar(trocoInicial, rolagemDoResumo, focar) !== true)
            focar()
    }
    property string parte: "resumo"
    readonly property var janela: ApplicationWindow.window
    property var estado: null
    property var vendas: []
    // FALHA-04: chave de cada operação do caixa (abrir; o movimento e o
    // fechamento ganham chave nova ao abrir a janela deles).
    property string chaveAbrir: Api.novaChave()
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
    readonly property bool rascunhoFalhou: rascunho.falhou
    readonly property bool alterado: contado.texto.trim() !== "" || obs.texto.trim() !== ""
    function guardarRascunhoAgora(anotar) {
        return rascunho.guardar(anotar)
    }
    RascunhoDaTela {
        id: rascunho
        janela: tela.janela
        tipo: "caixa"
        ondeDescarta: "fechamento do caixa"
        desativadoId: tela.trabalhoDesativadoId
        alvo: function () { return tela.r ? tela.r.sessao.id : "" }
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
                janela.avisar("Este caixa já foi fechado. A contagem anotada saiu dos Rascunhos.", "info")
                rascunho.concluir()
            } else {
                // A contagem não é deste caixa: a tela não pode gravar por cima dela.
                janela.avisar("Esta contagem é de um caixa que continua aberto em outro computador. Ela fica nos Rascunhos para fechar lá.", "info")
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

    function carregar() {
        chaveAbrir = Api.novaChave()
        const e = Api.chamar("caixa_estado")
        if (!e.ok) {
            janela.avisar(e.erro, "erro")
            return
        }
        estado = e.dados
        if (aberto) {
            const v = Api.chamar("vendas_listar", { tipo: "venda", sessao: estado.resumo.sessao.id, limite: 500 })
            vendas = v.ok ? v.dados : []
        } else {
            vendas = []
            if (!foraDaGaveta)
                Qt.callLater(() => trocoInicial.focar())
        }
    }

    function imprimir(id) {
        const x = JSON.parse(Sistema.imprimir("caixa", id))
        if (!x.ok)
            janela.avisar(x.erro, "erro")
    }

    function hora(iso) {
        return Qt.formatDateTime(new Date(iso), "dd/MM 'às' HH:mm")
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.margem
        anchors.topMargin: Tema.margem - 12
        anchors.bottomMargin: 0
        spacing: 12

        Cabecalho {
            // OLHO-1: o botão do olho no Caixa (o saldo e os totais ficam discretos no atendimento).
            sensivel: true
            titulo: "Caixa"
            subtitulo: !tela.estado ? "" : tela.aberto
                       ? tela.estado.caixa + " · aberto " + tela.hora(tela.r.sessao.abertoEm) + " por " + tela.r.sessao.abertoPor
                       : tela.foraDaGaveta ? tela.estado.caixa + " · vende no caixa da loja (" + tela.nomeDaGaveta + ")"
                       : tela.estado.caixa + " · fechado"
            Layout.fillWidth: true
            Botao {
                visible: tela.aberto
                text: "Sangria"
                tipo: "secundario"
                onClicked: movimento.abrirCom("sangria")
            }
            Botao {
                visible: tela.aberto
                text: "Suprimento"
                tipo: "secundario"
                onClicked: movimento.abrirCom("suprimento")
            }
            Botao {
                visible: tela.aberto
                text: "Imprimir parcial"
                tipo: "discreto"
                onClicked: tela.imprimir(tela.r.sessao.id)
            }
            Botao {
                visible: tela.aberto
                text: "Fechar caixa"
                icone: "check"
                onClicked: fechar.abrirCom()
            }
        }

        // Celular: resumo e vendas em pílulas (uma parte de cada vez).
        Pilulas {
            nome: "O que mostrar"
            visible: Tema.estreito && tela.aberto
            modelo: [{ id: "resumo", nome: "Resumo" }, { id: "vendas", nome: "Vendas (" + tela.vendas.length + ")" }]
            atual: tela.parte
            onEscolhido: id => tela.parte = id
        }

        RowLayout {
            spacing: 18
            Layout.fillWidth: true
            Layout.fillHeight: true

            // ---------- Resumo ou abertura ----------
            Flickable {
                ArrastoLista {}
                id: rolagemDoResumo
                visible: !Tema.estreito || tela.parte === "resumo" || !tela.aberto
                Layout.fillWidth: Tema.estreito
                Layout.preferredWidth: Tema.estreito ? -1 : 400 + 2 * folga
                Layout.fillHeight: true
                // A área que rola corta o que passa dela: vai até onde chega a sombra dos cartões, dos dois lados.
                readonly property real folga: Math.min(Tema.margem, Tema.sombraCartao.desfoque)
                Layout.leftMargin: -folga
                Layout.rightMargin: -folga
                z: -1
                clip: true
                contentHeight: lado.implicitHeight + 20
                boundsBehavior: Flickable.StopAtBounds

                ColumnLayout {
                    id: lado
                    x: rolagemDoResumo.folga
                    width: rolagemDoResumo.width - 2 * rolagemDoResumo.folga
                    spacing: 14

                    // 016 T076: fora da gaveta, no lugar de "Abrir o caixa", o caixa da loja (aberto ou ainda não).
                    Faixa {
                        objectName: "caixaDaLojaFora"
                        visible: tela.foraDaGaveta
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
                        visible: !!tela.estado && !tela.aberto && !tela.foraDaGaveta
                        titulo: "Abrir o caixa"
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
                            text: "Abrir caixa"
                            icone: "check"
                            onClicked: {
                                const x = Api.gravar("caixa_abrir", { valor: trocoInicial.texto }, tela.chaveAbrir)
                                if (x.ok) {
                                    tela.carregar()
                                    tela.janela.avisar("Caixa aberto.", "ok")
                                    // 016 T086: veio do "Receber" da venda: volta para ela.
                                    if (tela.guia)
                                        tela.janela.concluirGuia(true)
                                } else {
                                    trocoInicial.erro = x.erro
                                }
                            }
                        }
                    }

                    Faixa {
                        visible: tela.aberto
                        titulo: "Dinheiro na gaveta"
                        corTitulo: Tema.verdeEscuro
                        Layout.fillWidth: true
                        Text {
                            // OLHO-1: o saldo fica discreto com o olho fechado. O fechamento do caixa
                            // (a janela "Fechar o caixa") não usa o olho.
                            text: tela.r ? "R$ " + Tema.valor(tela.r.esperado) : ""
                            textFormat: Text.PlainText
                            color: Tema.tinta
                            font.family: Tema.texto
                            font.weight: Font.Bold
                            font.pixelSize: 44
                        }
                        Nota {
                            text: "Troco inicial + vendas e crediário recebidos em dinheiro − troco dado + suprimentos − sangrias − devoluções em dinheiro."
                            font.pixelSize: 13
                            Layout.fillWidth: true
                        }
                    }

                    Faixa {
                        visible: tela.aberto
                        titulo: "Hoje neste caixa"
                        espacamento: 7
                        Layout.fillWidth: true
                        Repeater {
                            model: !tela.r ? [] : [["Troco inicial", "R$ " + tela.r.valorInicial],
                                                   ["Vendas (" + tela.r.vendas + ")", "R$ " + tela.r.totalVendido]]
                                                  .concat(tela.r.porForma.map(f => ["    " + f.nome, "R$ " + f.valor]))
                                                  .concat(tela.r.recebimentos > 0 ? [["Recebido do crediário (" + tela.r.recebimentos + ")", "R$ " + tela.r.totalRecebido]] : [])
                                                  .concat(tela.r.recebidoPorForma.map(f => ["    " + f.nome, "R$ " + f.valor]))
                                                  .concat([["Suprimentos", "R$ " + tela.r.suprimentos], ["Sangrias", "− R$ " + tela.r.sangrias]])
                                                  .concat(tela.r.devolvido !== "0,00" ? [["Devolvido a clientes", "− R$ " + tela.r.devolvido]] : [])
                                                  .concat([["Vendas canceladas", String(tela.r.canceladas)]])
                                                  // R14 (R-02): desfeitas depois do fechamento ou em outro computador; o dinheiro foi acertado na gaveta de quem desfez.
                                                  .concat(tela.r.desfeitasFora > 0 ? [["Desfeitas depois do fechamento ou em outro computador (esta gaveta não muda)", String(tela.r.desfeitasFora)]] : [])
                            delegate: RowLayout {
                                required property var modelData
                                Layout.fillWidth: true
                                Text {
                                    text: modelData[0]
                                    textFormat: Text.PlainText
                                    color: Tema.tintaSuave
                                    font.family: Tema.texto
                                    font.pixelSize: 15
                                    Layout.fillWidth: true
                                }
                                Text {
                                    // OLHO-1: os totais ficam discretos com o olho fechado.
                                    text: Tema.sigiloTexto(modelData[1])
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font.family: Tema.texto
                                    font.weight: Font.DemiBold
                                    font.pixelSize: 15
                                }
                            }
                        }
                    }

                    // 016 T076: as vendas por quem vendeu e em que computador (também no fechamento impresso).
                    Faixa {
                        objectName: "vendasPorUsuario"
                        visible: tela.aberto && tela.r.porUsuario.length > 0
                        titulo: "Vendas por usuário"
                        espacamento: 7
                        Layout.fillWidth: true
                        Repeater {
                            model: tela.r ? tela.r.porUsuario : []
                            delegate: RowLayout {
                                required property var modelData
                                Layout.fillWidth: true
                                Text {
                                    text: (modelData.usuario || "Sem usuário") + " · " + modelData.computador
                                          + " (" + modelData.vendas + (modelData.vendas === 1 ? " venda)" : " vendas)")
                                    textFormat: Text.PlainText
                                    color: Tema.tintaSuave
                                    font.family: Tema.texto
                                    font.pixelSize: 15
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: Tema.sigiloTexto("R$ " + modelData.total)
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font.family: Tema.texto
                                    font.weight: Font.DemiBold
                                    font.pixelSize: 15
                                }
                            }
                        }
                    }

                    Faixa {
                        visible: tela.aberto && tela.r.movimentos.length > 0
                        titulo: "Sangrias e suprimentos"
                        espacamento: 6
                        Layout.fillWidth: true
                        Repeater {
                            model: tela.r ? tela.r.movimentos : []
                            delegate: Rectangle {
                                id: faixaDaLista
                                required property var modelData
                                Layout.fillWidth: true
                                required property int index
                                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                                readonly property bool par: (index + 1) % 2 === 0
                                color: Tema.faixa(faixaDaLista.par)
                                palette.window: Tema.superficie(color)
                                radius: Tema.raioCampo
                                implicitHeight: conteudoDaFaixa.implicitHeight + 8
                                implicitWidth: conteudoDaFaixa.implicitWidth + 16
                                Nota {
                                    id: conteudoDaFaixa
                                    x: 8
                                    y: 4
                                    width: faixaDaLista.width - 16
                                    text: Qt.formatTime(new Date(modelData.quando), "HH:mm") + " · " + (modelData.tipo === "sangria" ? "Sangria" : "Suprimento")
                                          + " R$ " + Tema.valor(modelData.valor) + " · " + modelData.motivo + " · " + modelData.usuario
                                    font.pixelSize: 14
                                }
                            }
                        }
                    }

                    Faixa {
                        visible: !!tela.estado && !tela.aberto && tela.estado.historico.length > 0
                        titulo: "Caixas anteriores"
                        espacamento: 6
                        Layout.fillWidth: true
                        Repeater {
                            model: tela.estado ? tela.estado.historico.slice(0, 12) : []
                            delegate: Rectangle {
                                id: faixaDaLista2
                                required property var modelData
                                Layout.fillWidth: true
                                required property int index
                                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                                readonly property bool par: (index + 1) % 2 === 0
                                color: Tema.faixa(faixaDaLista2.par)
                                palette.window: Tema.superficie(color)
                                radius: Tema.raioCampo
                                implicitHeight: conteudoDaFaixa2.implicitHeight + 8
                                implicitWidth: conteudoDaFaixa2.implicitWidth + 16
                                RowLayout {
                                    id: conteudoDaFaixa2
                                    x: 8
                                    y: 4
                                    width: faixaDaLista2.width - 16
                                    Text {
                                        text: tela.hora(modelData.abertoEm) + " · " + modelData.abertoPor
                                        textFormat: Text.PlainText
                                        color: Tema.tintaDaFaixa(faixaDaLista2.par)
                                        font.family: Tema.texto
                                        font.pixelSize: 14
                                        Layout.fillWidth: true
                                    }
                                    Botao {
                                        text: "Imprimir"
                                        tipo: "discreto"
                                        altura: 30
                                        font.pixelSize: 13
                                        onClicked: tela.imprimir(modelData.id)
                                    }
                                }
                            }
                        }
                    }

                    // 016 T076 (D-T076): o caixa da loja toda. Ligar, trocar a gaveta ou desligar pede a senha do gerente.
                    Faixa {
                        objectName: "caixaDaLojaToda"
                        visible: !!tela.estado
                        titulo: "Caixa da loja toda"
                        espacamento: 8
                        Layout.fillWidth: true
                        Nota {
                            text: !tela.lojaToda
                                  ? "Desligado: cada computador tem o seu caixa. Ligado, a loja tem um caixa só: a gaveta fica num computador e os outros vendem nele."
                                  : tela.estado.souGaveta
                                    ? "Ligado: a gaveta fica neste computador. Os outros vendem no caixa daqui."
                                    : "Ligado: a gaveta fica no " + tela.nomeDaGaveta + "."
                            font.pixelSize: 14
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
            }

            // ---------- Vendas deste caixa ----------
            ColumnLayout {
                visible: !Tema.estreito || (tela.parte === "vendas" && tela.aberto)
                spacing: 8
                Layout.fillWidth: true
                Layout.fillHeight: true
                Rotulo { text: tela.aberto ? "Vendas deste caixa" : "" }
                ListView {
                    ArrastoLista {}
                    id: lista
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 6
                    model: tela.vendas
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar {}
                    delegate: LinhaVenda {
                        discreto: true
                        required property var modelData
                        required property int index
                        width: lista.width
                        item: modelData
                        indice: index
                        onAbrir: tela.janela.abrir("TelaVenda", { vendaId: modelData.id })
                    }
                    Nota {
                        anchors.centerIn: parent
                        visible: tela.aberto && tela.vendas.length === 0
                        text: "Nenhuma venda neste caixa ainda."
                        font.pixelSize: 16
                    }
                }
            }
        }
    }

    // Sangria / suprimento
    Painel {
        id: movimento
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: movimento.tipo === "sangria" ? "Sangria" : "Suprimento"
        tamanhoTitulo: 32
        // Como antes (o padrão do Popup): fecha também com um clique fora.
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        property string tipo: "sangria"
        property var contas: []
        property string chave: ""
        width: Math.min(480, Tema.largura - 24)
        function abrirCom(t) {
            chave = Api.novaChave()
            tipo = t
            valorMov.texto = ""
            valorMov.erro = ""
            motivoMov.texto = ""
            motivoMov.erro = ""
            const c = Api.chamar("contas_loja", {})
            contas = c.ok ? c.dados : []
            contaMov.indice = 0
            open()
            valorMov.focar()
        }
        contentItem: ColumnLayout {
            spacing: 14
            Nota {
                text: movimento.tipo === "sangria" ? "Dinheiro que sai da gaveta (ex.: levar para o cofre ou o banco)."
                                                   : "Dinheiro que entra na gaveta (ex.: mais troco)."
                Layout.fillWidth: true
            }
            Campo { id: valorMov; rotulo: "Valor"; prefixo: "R$"; numerico: true; Layout.fillWidth: true; onConfirmado: motivoMov.focar() }
            Campo { id: motivoMov; corretor: "caixa_movimentar"; valorEnviado: d => d.motivo; rotulo: "Motivo"; maximo: 120; Layout.fillWidth: true; onConfirmado: botaoMov.clicked() }
            Selecao {
                id: contaMov
                rotulo: movimento.tipo === "sangria" ? "O dinheiro vai para" : "O dinheiro vem de"
                modelo: movimento.contas.map(c => c.nome).concat([movimento.tipo === "sangria" ? "Nenhuma conta (saiu da loja)" : "Nenhuma conta"])
                Layout.fillWidth: true
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                Botao {
                    id: botaoMov
                    text: "Confirmar"
                    icone: "check"
                    onClicked: {
                        const x = Api.gravar("caixa_movimentar", { tipo: movimento.tipo, valor: valorMov.texto, motivo: motivoMov.texto,
                                                                conta: (movimento.contas[contaMov.indice] || {}).id || "" },
                                             movimento.chave)
                        if (x.ok) {
                            movimento.close()
                            tela.carregar()
                            tela.janela.avisar(movimento.tipo === "sangria" ? "Sangria registrada." : "Suprimento registrado.", "ok")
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
        tamanhoTitulo: 32
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        width: Math.min(520, Tema.largura - 24)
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
            spacing: 14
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
                        tela.janela.chamarGerente("caixa_loja_salvar", { gaveta: o.dispositivo }, r => {
                            if (!r.ok) {
                                escolhaGaveta.erro = r.erro
                                return
                            }
                            caixaDaLoja.close()
                            tela.carregar()
                            const t = r.dados.texto
                            tela.janela.avisar(t.endsWith(".") ? t : t + ".", "ok")
                        }, caixaDaLoja.chave)
                    }
                }
            }
        }
    }

    // Fechar
    Painel {
        id: fechar
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Fechar o caixa"
        tamanhoTitulo: 32
        // Como antes (o padrão do Popup): fecha também com um clique fora.
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        width: Math.min(520, Tema.largura - 24)
        property string chave: ""
        // `anotado`: o retrato do rascunho retomado. Sem ele, a contagem que ficou da última vez (a janelinha fechada
        // sem fechar o caixa) continua: ela está guardada nos Rascunhos (T081 F1).
        function abrirCom(anotado) {
            // R21: o esperado do momento (outra tela pode ter vendido desde a última leitura).
            tela.carregar()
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
                if (rascunho.falhou && tela.janela) {
                    tela.janela.avisar(
                        tela.trabalhoDesativadoId !== ""
                        ? "A contagem original continua guardada. Suas alterações estão nesta tela. Abra “Fechar caixa” para conferi-las."
                        : "Não foi possível guardar a contagem. Abra “Fechar caixa” para conferir o que você digitou.",
                        "info")
                }
            }
        }
        contentItem: ColumnLayout {
            spacing: 14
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
                color: Tema.roxo ? Tema.tintaNo(palette.window) : Tema.tinta
                textFormat: Text.PlainText
                font.family: Tema.serifa
                font.pixelSize: 20
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            // R8 (D-AUD-8): o Enter no valor passa para as observações; não fecha o caixa.
            Campo { id: contado; rotulo: "Dinheiro contado"; prefixo: "R$"; numerico: true; Layout.fillWidth: true; onConfirmado: obs.focar() }
            AreaTexto { id: obs; corretor: "caixa_fechar"; valorEnviado: d => d.motivo; rotulo: "Observações"; Layout.fillWidth: true }
            RowLayout {
                Layout.fillWidth: true
                Rotulo {
                    visible: tela.alterado && rascunho.status !== ""
                    text: rascunho.status
                    color: rascunho.falhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                    Layout.alignment: Qt.AlignVCenter
                }
                Item { Layout.fillWidth: true }
                Botao {
                    id: botaoFechar
                    text: "Fechar e imprimir"
                    icone: "check"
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
                        const d = p.dados
                        const dif = d.diferencaCentavos === 0 ? "O dinheiro bate."
                                  : (d.diferencaCentavos > 0 ? "Sobram R$ " : "Faltam R$ ") + d.diferenca.replace("-", "") + "."
                        tela.janela.confirmar("Fechar o caixa?",
                                              "Contado: R$ " + d.contado + ". Esperado na gaveta: R$ " + d.esperado + ". " + dif
                                              + " Depois de fechado, o caixa não reabre.",
                                              "Fechar o caixa", () => fechar.efetivar(), "principal", false)
                    }
                }
            }
        }
        // O fechamento de fato, depois da confirmação (R8).
        function efetivar() {
            const x = Api.gravar("caixa_fechar", { valor: contado.texto, motivo: obs.texto,
                                                  trabalhoId: tela.trabalhoDesativadoId || rascunho.rascunhoId }, fechar.chave)
            if (!x.ok) {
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
            const valor = x.dados.diferenca.replace("-", "")
            tela.janela.avisar(d === 0 ? "Caixa fechado. O dinheiro bateu." :
                               "Caixa fechado. " + (d > 0 ? "Sobraram R$ " : "Faltaram R$ ") + valor + " na gaveta.",
                               d === 0 ? "ok" : "info")
            tela.imprimir(x.dados.sessao.id)
            tela.carregar()
        }
    }

    StackView.onActivated: {
        if (janela && janela.retornandoDeF11)
            return
        carregar()
        if (rascunhoRecuperado && rascunhoRecuperado.estado)
            retomar()
        if (guia)
            Qt.callLater(mostrarCampoDaGuia)
    }
}
