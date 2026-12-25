import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Cheques recebidos: em carteira (por "bom para"), depositar, repassar,
// devolvido.
FocusScope {
    id: secao
    // H16 (7.2, técnica DP-26): a linha tocada fica escolhida e mostra as ações
    // que antes só apareciam com o mouse em cima (no toque não há "em cima").
    property string linhaEscolhida: ""
    readonly property var janela: ApplicationWindow.window
    property var painel: null
    property string quais: "carteira"
    property var contas: []
    property bool buscou: false

    function carregar() {
        const r = Api.chamar("cheques_painel", { texto: busca.texto, quais: quais })
        if (r.ok)
            painel = r.dados
        const c = Api.chamar("contas_loja", {})
        if (c.ok)
            contas = c.dados
        buscou = true
    }
    // As perguntas sobre um cheque nascem aqui, e não na linha: a linha pode sair da tela (a lista se pôs em dia, a janela mudou
    // de tamanho) antes da resposta, e a resposta tem de valer do mesmo jeito.
    function repassar(ch) {
        motivo.perguntar("Repassar o cheque nº " + ch.numero + "?", "R$ " + ch.valor + ". Ex.: pagou o fornecedor com ele.", "Repassar",
                         (m, pronto) => janela.chamarGerente("cheque_repassar", { id: ch.id, motivo: m }, pronto), "Para quem", "principal")
    }
    // D-09: a senha da consulta do Financeiro não vale para desfazer.
    // R19 (DP-18): no cheque devolvido, desfaz a devolução; é sempre do gerente (o núcleo confere).
    function desfazer(ch) {
        const devolvido = ch.situacao === "devolvido"
        janela.confirmar(devolvido ? "Desfazer a devolução do cheque?" : "Devolver o cheque à carteira?",
                         devolvido ? "O cheque nº " + ch.numero
                                     + (ch.conta !== "" ? " volta a ficar depositado em " + ch.conta + ", e a saída da conta é estornada."
                                                        : " volta a ficar em carteira.")
                                     + " Se a devolução lançou uma dívida no Receber, ela é cancelada. Só o gerente pode."
                                   : "O cheque nº " + ch.numero + " volta a ficar em carteira.",
                         devolvido ? "Desfazer a devolução" : "Devolver à carteira", () => janela.chamarGerente("cheque_desfazer", { id: ch.id }, r => {
                             // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                             if (!r.ok && !janela.oferecerReferencia(r, null))
                                 janela.avisar(r.erro, "erro")
                             carregar()
                         }))
    }
    function aoEsc() {
        if (busca.texto !== "") {
            busca.texto = ""
            carregar()
            return true
        }
        return false
    }

    Timer { id: espera; interval: 200; onTriggered: secao.carregar() }

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        Linha {
            // T042: por cima da linha da barra de pesquisa logo abaixo: o halo da barra passa atrás, não por cima.
            z: 1
            colunasEstreito: 2
            spacing: 12
            Layout.fillWidth: true
            CartaoNumero {
                rotulo: "Em carteira"
                valor: secao.painel ? secao.painel.emCarteira : ""
                nota: secao.painel ? secao.painel.quantosEmCarteira + (secao.painel.quantosEmCarteira === 1 ? " cheque" : " cheques") : ""
            }
            CartaoNumero {
                rotulo: "Pode depositar"
                valor: secao.painel ? secao.painel.bonsAteHoje : ""
                corValor: Tema.verdeEscuro
            }
            CartaoNumero {
                rotulo: "Próximos 30 dias"
                valor: secao.painel ? secao.painel.proximos30Dias : ""
            }
            CartaoNumero {
                rotulo: "Devolvidos"
                valor: secao.painel ? secao.painel.devolvidos : ""
                cor: Tema.cartaoDestaque
                corValor: secao.painel && secao.painel.devolvidos !== "0,00" ? Tema.vermelho : Tema.tinta
            }
        }

        // T056 (pedido do proprietário, 20/11/2026, com Orçamentos como
        // referência): os filtros numa linha própria; embaixo, a busca na
        // largura toda.
        Pilulas {
            nome: "Quais cheques mostrar"
            pequenas: true
            modelo: [{ id: "carteira", nome: "Em carteira" }, { id: "todos", nome: "Todos" }]
            atual: secao.quais
            onEscolhido: id => {
                secao.quais = id
                secao.carregar()
            }
        }
        Campo {
            id: busca
            icone: "busca"
            altura: 46
            tamanhoFonte: 16
            dica: "Procurar: número, quem assinou, cliente ou banco"
            Layout.fillWidth: true
            onEditado: espera.restart()
        }

        ListView {
            ArrastoLista {}
            id: lista
            objectName: "listaDeCheques"
            // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
            footer: FolgaDoFim { objectName: "fimDeListaDeCheques" }
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6
            model: secao.painel ? secao.painel.cheques : []
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            LugarDaLista { id: lugar; lista: lista; comTab: false }
            EmDia {
                ativo: secao.visible
                comando: "cheques_painel"
                acao: "financeiro"
                dados: ({ texto: busca.texto, quais: secao.quais })
                mostrado: secao.painel
                lista: lista
                esperar: espera.running
                onMudou: lugar.refazer(() => secao.carregar())
            }
            delegate: Rectangle {
                id: linha
                required property var modelData
                required property int index
                readonly property var ch: modelData
                width: lista.width
                // Celular: os botões vão para uma linha embaixo.
                implicitHeight: Tema.estreito ? 62 + (acoesCh.width > 0 ? acoesCh.height + 10 : 0) : 64
                radius: Tema.raio
                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                readonly property bool par: (index + 1) % 2 === 0
                color: Tema.faixa(linha.par)
                palette.window: Tema.superficie(color)
                readonly property string chip: ch.situacao !== "carteira" ? ch.nomeSituacao
                                               : ch.atrasado ? "Passou do dia"
                                               : ch.podeDepositar ? "Pode depositar"
                                               : ch.diasPara === 1 ? "Amanhã" : "Em " + ch.diasPara + " dias"
                readonly property color corChip: ch.situacao === "devolvido" || ch.atrasado ? Tema.rosa
                                                 : ch.podeDepositar || ch.situacao === "depositado" ? Tema.verde : Tema.papel
                HoverHandler { id: sobreLinha }
                PressaoLinha { id: pressaoLinha1 }
                TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) secao.linhaEscolhida = linha.ch.id } }
                // R11 (D-AUD-9) e decisão 5 do proprietário (25/11/2026): a linha é alcançável pelo teclado. Com o Tab,
                // ela fica escolhida e os botões dela aparecem (e seguem no Tab); a marca lateral mostra onde está o foco.
                activeFocusOnTab: true
                onActiveFocusChanged: {
                    if (activeFocus) {
                        secao.linhaEscolhida = linha.ch.id
                        ListView.view.positionViewAtIndex(linha.index, ListView.Contain)
                    }
                }
                Rectangle {
                    visible: parent.activeFocus
                    anchors.left: parent.left
                    anchors.leftMargin: 3
                    anchors.verticalCenter: parent.verticalCenter
                    radius: 2
                    width: 3
                    height: parent.height * 0.6
                    color: Tema.tintaNo(parent.color)
                }
                RowLayout {
                    id: conteudoCh
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    height: Tema.estreito ? 62 : 64
                    anchors.leftMargin: Tema.estreito ? 14 : 18
                    anchors.rightMargin: 12
                    spacing: Tema.estreito ? 10 : 14
                    ColumnLayout {
                        visible: !Tema.estreito
                        spacing: 0
                        Layout.preferredWidth: 96
                        Text {
                            text: linha.ch.bomPara
                            textFormat: Text.PlainText
                            color: linha.ch.atrasado ? Tema.vermelhoDaFaixa(linha.par) : Tema.tintaDaFaixa(linha.par)
                            font.family: Tema.texto
                            font.weight: Font.DemiBold
                            font.pixelSize: 15
                        }
                        Text {
                            text: "bom para"
                            color: Tema.tintaSuaveDaFaixa(linha.par)
                            font.family: Tema.texto
                            font.pixelSize: 12
                        }
                    }
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        Text {
                            text: "Nº " + linha.ch.numero + "  ·  " + (linha.ch.emitente || "sem nome")
                            textFormat: Text.PlainText
                            color: Tema.tintaDaFaixa(linha.par)
                            font.family: Tema.titulo
                            font.weight: Font.Bold
                            font.pixelSize: 20
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                        Text {
                            text: [Tema.estreito ? "bom para " + linha.ch.bomPara : "", Tema.estreito ? linha.chip : "",
                                   linha.ch.banco, linha.ch.cliente && linha.ch.cliente !== linha.ch.emitente ? "cliente " + linha.ch.cliente : "",
                                   linha.ch.conta ? "em " + linha.ch.conta : "", linha.ch.situacaoEm, linha.ch.observacoes].filter(x => !!x).join("  ·  ")
                            textFormat: Text.PlainText
                            visible: text !== ""
                            color: Tema.tintaSuaveDaFaixa(linha.par)
                            font.family: Tema.serifa
                            font.italic: true
                            font.pixelSize: 13
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }
                    Chip {
                        visible: !Tema.estreito
                        texto: linha.chip
                        color: linha.corChip
                        corTexto: linha.ch.situacao === "devolvido" || linha.ch.atrasado ? Tema.vermelho : Tema.tinta
                    }
                    Text {
                        text: "R$ " + linha.ch.valor
                        textFormat: Text.PlainText
                        color: Tema.tintaDaFaixa(linha.par)
                        font.family: Tema.texto
                        font.weight: Font.Bold
                        font.pixelSize: 17
                        horizontalAlignment: Text.AlignRight
                        Layout.preferredWidth: Tema.estreito ? -1 : 110
                    }
                    Item {
                        visible: !Tema.estreito
                        Layout.preferredWidth: 300
                        implicitHeight: 36
                    }
                }
                // Botões: no computador, à direita; no celular, embaixo.
                Row {
                    id: acoesCh
                    spacing: 4
                    layoutDirection: Tema.estreito ? Qt.LeftToRight : Qt.RightToLeft
                    x: Tema.estreito ? 14 : linha.width - 12 - width
                    y: Tema.estreito ? 62 : (64 - height) / 2
                        Botao {
                            visible: linha.ch.situacao === "carteira"
                            text: "Depositar"
                            tipo: "secundario"
                            altura: 36
                            onClicked: deposito.abrirCom(linha.ch)
                        }
                        Botao {
                            visible: (linha.ch.situacao === "carteira" || linha.ch.situacao === "depositado") && (sobreLinha.hovered || Tema.celular || secao.linhaEscolhida === linha.ch.id)
                            text: "Devolvido"
                            tipo: "discreto"
                            altura: 36
                            onClicked: devolucao.abrirCom(linha.ch)
                        }
                        Botao {
                            visible: linha.ch.situacao === "carteira" && (sobreLinha.hovered || Tema.celular || secao.linhaEscolhida === linha.ch.id)
                            text: "Repassar"
                            tipo: "discreto"
                            altura: 36
                            onClicked: secao.repassar(linha.ch)
                        }
                        Botao {
                            visible: (linha.ch.situacao === "depositado" || linha.ch.situacao === "repassado" || linha.ch.situacao === "devolvido") && (sobreLinha.hovered || Tema.celular || secao.linhaEscolhida === linha.ch.id)
                            text: "Desfazer"
                            tipo: "discreto"
                            altura: 36
                            onClicked: secao.desfazer(linha.ch)
                        }
                }
            }
            ColumnLayout {
                anchors.centerIn: parent
                width: Math.min(parent.width - 40, 620)
                visible: secao.buscou && lista.count === 0
                spacing: 8
                Titulo {
                    text: busca.texto !== "" ? "Nada encontrado" : "Nenhum cheque em carteira"
                    font.pixelSize: 30
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
                Nota {
                    visible: busca.texto === ""
                    text: "Cheque recebido na venda ou no crediário (forma “Cheque”) aparece aqui até ser depositado."
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
            }
        }
    }

    // ---------- Depositar ----------
    Painel {
        id: deposito
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: deposito.cheque ? "Depositar o nº " + deposito.cheque.numero : ""
        property var cheque: null
        property string erro: ""
        readonly property var bancos: secao.contas
        width: Math.min(500, Tema.largura - 24)
        function abrirCom(c) {
            cheque = c
            erro = ""
            const i = bancos.findIndex(x => x.tipo === "banco")
            conta.indice = i >= 0 ? i : 0
            open()
        }
        function salvar() {
            const c = bancos[conta.indice]
            secao.janela.chamarGerente("cheque_depositar", { id: cheque.id, conta: c ? c.id : "" }, r => {
                if (!r.ok) {
                    erro = r.erro
                    // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                    secao.janela.oferecerReferencia(r, deposito)
                    return
                }
                close()
                janela.avisar("Cheque depositado.", "ok")
                secao.carregar()
            })
        }
        contentItem: ColumnLayout {
            spacing: 12
            Nota {
                text: deposito.cheque ? "R$ " + deposito.cheque.valor + " · bom para " + deposito.cheque.bomPara
                                        + (deposito.cheque.diasPara > 0 ? " (ainda faltam " + deposito.cheque.diasPara + " dias)" : "") : ""
                font.pixelSize: 15
                Layout.fillWidth: true
            }
            Selecao { id: conta; rotulo: "Em qual conta"; modelo: deposito.bancos.map(c => c.nome); Layout.fillWidth: true }
            TextoErro { text: deposito.erro }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { text: "Depositar"; icone: "check"; onClicked: deposito.salvar() }
            }
        }
    }

    // ---------- Devolvido ----------
    Painel {
        id: devolucao
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: devolucao.cheque ? "Cheque nº " + devolucao.cheque.numero + " devolvido" : ""
        property var cheque: null
        property string erro: ""
        width: Math.min(520, Tema.largura - 24)
        function abrirCom(c) {
            cheque = c
            erro = ""
            dMotivo.texto = ""
            divida.checked = c.clienteId !== ""
            open()
            dMotivo.focar()
        }
        function salvar() {
            secao.janela.chamarGerente("cheque_devolver", { id: cheque.id, motivo: dMotivo.texto, divida: divida.checked }, r => {
                if (!r.ok) {
                    erro = r.erro
                    // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                    secao.janela.oferecerReferencia(r, devolucao)
                    return
                }
                close()
                secao.carregar()
            })
        }
        contentItem: ColumnLayout {
            spacing: 12
            Nota {
                text: devolucao.cheque ? "R$ " + devolucao.cheque.valor + (devolucao.cheque.situacao === "depositado" ? ". O valor sai de " + devolucao.cheque.conta + "." : ".") : ""
                font.pixelSize: 15
                Layout.fillWidth: true
            }
            Campo { id: dMotivo; corretor: "cheque_devolver"; valorEnviado: d => d.motivo; rotulo: "Motivo"; dica: "Ex.: sem fundos"; maximo: 120; Layout.fillWidth: true; onConfirmado: devolucao.salvar() }
            Marcar {
                id: divida
                visible: !!devolucao.cheque && devolucao.cheque.clienteId !== ""
                text: devolucao.cheque ? "Lançar como dívida de " + devolucao.cheque.cliente + " no Receber" : ""
            }
            TextoErro { text: devolucao.erro }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { text: "Registrar"; tipo: "perigo"; onClicked: devolucao.salvar() }
            }
        }
    }

    PerguntaMotivo { id: motivo; onFeito: secao.carregar() }

    Component.onCompleted: {
        carregar()
        busca.focar()
    }
}
