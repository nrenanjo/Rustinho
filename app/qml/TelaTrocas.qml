import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Trocas e devoluções: achar a venda para devolver, os vales-troca em
// aberto e as devoluções já feitas (que dá para desfazer).
FocusScope {
    id: tela
    // H16 (7.2, técnica DP-26): a linha tocada fica escolhida e mostra as ações
    // que antes só apareciam com o mouse em cima (no toque não há "em cima").
    property string linhaEscolhida: ""
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Trocas e devoluções"
    readonly property var janela: ApplicationWindow.window
    property string secao: "devolver"
    property var vendas: []
    property var vales: []
    property var feitas: []
    property bool buscou: false

    function carregar() {
        if (secao === "devolver") {
            const r = Api.chamar("vendas_listar", { tipo: "venda", texto: busca.texto, limite: 60 })
            if (r.ok)
                vendas = r.dados.filter(v => v.situacao === "concluida")
        } else if (secao === "vales") {
            const r = Api.chamar("vales_abertos", { id: "" })
            if (r.ok)
                vales = r.dados
        } else {
            const r = Api.chamar("devolucoes_listar", { texto: busca.texto })
            if (r.ok)
                feitas = r.dados
        }
        buscou = true
    }

    function imprimir(tipo, id) {
        const r = JSON.parse(Sistema.imprimir(tipo, id))
        if (!r.ok)
            janela.avisar(r.erro, "erro")
        else if (r.dados.impresso)
            janela.avisar("Enviado para a impressora.", "ok")
    }

    // O Esc e a seta fazem o mesmo (D-V3, decidida pelo dono em 07/11/2026:
    // com a busca preenchida, os dois voltam direto). limparBuscaAntes só
    // limparia a busca antes se a regra mudasse em Main.
    function aoEsc(daSeta) {
        if (busca.texto !== "" && janela.limparBuscaAntes(daSeta)) {
            busca.texto = ""
            carregar()
        } else {
            janela.voltar()
        }
    }

    function focarBusca() {
        busca.focar()
    }

    onSecaoChanged: {
        buscou = false
        carregar()
    }

    Timer { id: espera; interval: 200; onTriggered: tela.carregar() }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.margem
        // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
        anchors.bottomMargin: 0
        anchors.topMargin: Tema.margem - 12
        spacing: 14

        Cabecalho {
            titulo: "Trocas e devoluções"
            subtitulo: "Peça que o cliente devolve, troca e vale-troca"
            Layout.fillWidth: true
        }

        // T055 (pedido do proprietário, 20/11/2026, com Orçamentos como
        // referência): os três botões em cima e, embaixo deles, a busca na
        // largura toda da tela. Vales-troca continua sem busca.
        Pilulas {
            nome: "O que mostrar"
            modelo: [
                { id: "devolver", nome: "Devolver" },
                { id: "vales", nome: "Vales-troca" },
                { id: "feitas", nome: "Já devolvidas" }
            ]
            atual: tela.secao
            onEscolhido: id => tela.secao = id
        }
        Campo {
            id: busca
            visible: tela.secao !== "vales"
            icone: "busca"
            altura: 46
            tamanhoFonte: 16
            dica: tela.secao === "devolver" ? "Número da venda (está no comprovante), cliente ou peça" : "Cliente, número da venda ou peça"
            Layout.fillWidth: true
            onEditado: espera.restart()
            onConfirmado: {
                // T068 (AUD-L-2, o mesmo defeito do bug 22): o Enter dado dentro da espera (o leitor
                // de código de barras manda o código e o Enter em poucos ms) agia sobre a lista de
                // antes. Agora a busca do texto atual sai na hora, nada abre e a pessoa escolhe na
                // lista; o texto fica selecionado para a próxima leitura trocar, e não juntar.
                if (espera.running) {
                    espera.stop()
                    tela.carregar()
                    busca.focar()
                    return
                }
                if (tela.secao === "devolver" && tela.vendas.length === 1)
                    tela.janela.abrir("TelaDevolucao", { vendaId: tela.vendas[0].id })
            }
        }

        // ---------- Devolver: escolher a venda ----------
        ListView {
            ArrastoLista {}
            id: listaVendas
            objectName: "listaDeVendasDaTroca"
            // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
            footer: FolgaDoFim { objectName: "fimDeListaDeVendasDaTroca" }
            visible: tela.secao === "devolver"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6
            model: tela.vendas
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: LinhaVenda {
                required property var modelData
                required property int index
                width: listaVendas.width
                item: modelData
                indice: index
                onAbrir: tela.janela.abrir("TelaDevolucao", { vendaId: modelData.id })
            }
            ColumnLayout {
                anchors.centerIn: parent
                width: Math.min(parent.width - 40, 620)
                visible: tela.buscou && listaVendas.count === 0
                spacing: 8
                Titulo {
                    text: busca.texto !== "" ? "Nenhuma venda encontrada" : "Nenhuma venda ainda"
                    font.pixelSize: 30
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
                Nota {
                    text: "Procure pelo número que está no comprovante da venda, pelo nome do cliente ou pela peça."
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
            }
        }

        // ---------- Vales-troca em aberto ----------
        ListView {
            ArrastoLista {}
            id: listaVales
            objectName: "listaDeVales"
            // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
            footer: FolgaDoFim { objectName: "fimDeListaDeVales" }
            visible: tela.secao === "vales"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6
            model: tela.vales
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: Rectangle {
                id: lv
                required property var modelData
                required property int index
                width: listaVales.width
                implicitHeight: 62
                radius: Tema.raio
                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                readonly property bool par: (index + 1) % 2 === 0
                color: Tema.faixa(lv.par)
                palette.window: Tema.superficie(color)
                HoverHandler { id: sobreVale }
                PressaoLinha { id: pressaoLinha1 }
                TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) tela.linhaEscolhida = "vale:" + lv.modelData.id } }
                // R11 (D-AUD-9, decisão do proprietário de 25/11/2026): a linha é alcançável pelo teclado. Com o Tab,
                // ela fica escolhida e os botões dela aparecem (e seguem no Tab); a marca lateral mostra onde está o foco.
                activeFocusOnTab: true
                onActiveFocusChanged: {
                    if (activeFocus) {
                        tela.linhaEscolhida = "vale:" + lv.modelData.id
                        ListView.view.positionViewAtIndex(lv.index, ListView.Contain)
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
                    anchors.fill: parent
                    anchors.leftMargin: 18
                    anchors.rightMargin: 16
                    spacing: 14
                    Text {
                        text: "nº " + lv.modelData.numero
                        textFormat: Text.PlainText
                        color: Tema.douradoDaFaixa(lv.par)
                        font.family: Tema.titulo
                        font.weight: Font.Bold
                        font.pixelSize: 22
                        Layout.preferredWidth: 70
                    }
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        Text {
                            text: lv.modelData.cliente || "Sem cliente"
                            textFormat: Text.PlainText
                            color: Tema.tintaDaFaixa(lv.par)
                            font.family: Tema.titulo
                            font.weight: Font.Bold
                            font.pixelSize: 20
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                        Text {
                            text: [lv.modelData.quando, lv.modelData.caixa, lv.modelData.vendaNumero ? "da venda " + lv.modelData.vendaNumero : "",
                                   lv.modelData.valor !== lv.modelData.saldo ? "era R$ " + lv.modelData.valor : ""].filter(x => !!x).join("  ·  ")
                            textFormat: Text.PlainText
                            color: Tema.tintaSuaveDaFaixa(lv.par)
                            font.family: Tema.serifa
                            font.italic: true
                            font.pixelSize: 13
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }
                    Botao {
                        visible: (sobreVale.hovered || Tema.celular || tela.linhaEscolhida === "vale:" + lv.modelData.id)
                        text: "Imprimir"
                        icone: "impressora"
                        tipo: "discreto"
                        altura: 36
                        onClicked: tela.imprimir("vale", lv.modelData.id)
                    }
                    Botao {
                        visible: (sobreVale.hovered || Tema.celular || tela.linhaEscolhida === "vale:" + lv.modelData.id)
                        text: "Usar no Vender"
                        tipo: "secundario"
                        altura: 36
                        onClicked: tela.janela.abrir("TelaVender", { valeId: lv.modelData.id })
                    }
                    Text {
                        text: "R$ " + lv.modelData.saldo
                        textFormat: Text.PlainText
                        color: Tema.verdeEscuroDaFaixa(lv.par)
                        font.family: Tema.texto
                        font.weight: Font.Bold
                        font.pixelSize: 18
                        horizontalAlignment: Text.AlignRight
                        Layout.preferredWidth: 120
                    }
                }
            }
            ColumnLayout {
                anchors.centerIn: parent
                width: Math.min(parent.width - 40, 620)
                visible: tela.buscou && listaVales.count === 0
                spacing: 8
                Titulo {
                    text: "Nenhum vale-troca em aberto"
                    font.pixelSize: 30
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
                Nota {
                    text: "O vale-troca nasce na devolução. No Vender, ele aparece no Receber para pagar a compra nova."
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
            }
        }

        // ---------- Devoluções já feitas ----------
        ListView {
            ArrastoLista {}
            id: listaFeitas
            objectName: "listaDeTrocasFeitas"
            // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
            footer: FolgaDoFim { objectName: "fimDeListaDeTrocasFeitas" }
            visible: tela.secao === "feitas"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6
            model: tela.feitas
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: Rectangle {
                id: lf
                required property var modelData
                required property int index
                width: listaFeitas.width
                implicitHeight: 66
                radius: Tema.raio
                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                readonly property bool par: (index + 1) % 2 === 0 && !modelData.cancelada
                color: lf.modelData.cancelada ? (Tema.roxo ? Tema.campoFixo : Tema.vela(0.3)) : Tema.faixa(lf.par)
                palette.window: Tema.superficie(color)
                HoverHandler { id: sobreFeita }
                PressaoLinha { id: pressaoLinha2 }
                TapHandler { onTapped: p => { if (pressaoLinha2.clique(p)) tela.linhaEscolhida = "troca:" + lf.modelData.id } }
                // R11 (D-AUD-9, decisão do proprietário de 25/11/2026): a linha é alcançável pelo teclado. Com o Tab,
                // ela fica escolhida e os botões dela aparecem (e seguem no Tab); a marca lateral mostra onde está o foco.
                activeFocusOnTab: true
                onActiveFocusChanged: {
                    if (activeFocus) {
                        tela.linhaEscolhida = "troca:" + lf.modelData.id
                        ListView.view.positionViewAtIndex(lf.index, ListView.Contain)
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
                    anchors.fill: parent
                    anchors.leftMargin: 18
                    anchors.rightMargin: 16
                    spacing: 14
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        Text {
                            text: "Devolução " + lf.modelData.numero + " · venda " + lf.modelData.vendaNumero + (lf.modelData.cliente ? " · " + lf.modelData.cliente : "")
                            textFormat: Text.PlainText
                            color: Tema.tintaDaFaixa(lf.par)
                            font.family: Tema.titulo
                            font.weight: Font.Bold
                            font.pixelSize: 20
                            font.strikeout: lf.modelData.cancelada
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                        Text {
                            text: [lf.modelData.quando, lf.modelData.itens, lf.modelData.motivo, lf.modelData.cancelada ? "desfeita" : ""].filter(x => !!x).join("  ·  ")
                            textFormat: Text.PlainText
                            color: Tema.tintaSuaveDaFaixa(lf.par)
                            font.family: Tema.serifa
                            font.italic: true
                            font.pixelSize: 13
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }
                    Botao {
                        visible: (sobreFeita.hovered || Tema.celular || tela.linhaEscolhida === "troca:" + lf.modelData.id)
                        text: "Imprimir"
                        icone: "impressora"
                        tipo: "discreto"
                        altura: 36
                        onClicked: tela.imprimir("devolucao", lf.modelData.id)
                    }
                    Botao {
                        visible: (sobreFeita.hovered || Tema.celular || tela.linhaEscolhida === "troca:" + lf.modelData.id) && !lf.modelData.cancelada
                        text: "Desfazer"
                        tipo: "discreto"
                        altura: 36
                        onClicked: pergunta.perguntar("Desfazer a devolução " + lf.modelData.numero + "?",
                                                      lf.modelData.valeUsado ? "O vale-troca desta devolução já foi usado: cancele antes a venda que usou o vale."
                                                                             : "As peças saem de novo do estoque" + (lf.modelData.como.indexOf("vale") >= 0 ? " e o vale-troca é cancelado." : "."),
                                                      "Desfazer",
                                                      (m, pronto) => tela.janela.chamarGerente("devolucao_desfazer", { id: lf.modelData.id, motivo: m }, pronto))
                    }
                    ColumnLayout {
                        spacing: 0
                        Layout.preferredWidth: 190
                        Text {
                            text: "R$ " + lf.modelData.valor
                            textFormat: Text.PlainText
                            color: Tema.tintaDaFaixa(lf.par)
                            font.family: Tema.texto
                            font.weight: Font.Bold
                            font.pixelSize: 17
                            Layout.alignment: Qt.AlignRight
                        }
                        Text {
                            text: lf.modelData.como
                            textFormat: Text.PlainText
                            color: Tema.tintaSuaveDaFaixa(lf.par)
                            font.family: Tema.texto
                            font.pixelSize: 12
                            elide: Text.ElideRight
                            Layout.maximumWidth: 190
                            Layout.alignment: Qt.AlignRight
                        }
                    }
                }
            }
            ColumnLayout {
                anchors.centerIn: parent
                width: Math.min(parent.width - 40, 620)
                visible: tela.buscou && listaFeitas.count === 0
                spacing: 8
                Titulo {
                    text: busca.texto !== "" ? "Nada encontrado" : "Nenhuma devolução ainda"
                    font.pixelSize: 30
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
            }
        }
    }

    PerguntaMotivo {
        id: pergunta
        onFeito: {
            tela.janela.avisar("Devolução desfeita.", "ok")
            tela.carregar()
        }
    }

    StackView.onActivated: {
        if (janela && janela.retornandoDeF11)
            return
        carregar()
        if (secao !== "vales")
            busca.focar()
    }
}
