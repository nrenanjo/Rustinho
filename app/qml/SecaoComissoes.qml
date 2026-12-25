import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Comissões: quanto cada vendedor ganhou no período; "Fechar" lança no A pagar.
FocusScope {
    id: secao
    readonly property var janela: ApplicationWindow.window
    property var dados: null
    property string periodo: "mes"
    property string erro: ""
    // 10b (C8, dev3.3): a comissão paga leva à conta dela no A pagar (quem
    // abre é o Financeiro); na volta, o fechamento fica destacado. Nada aqui
    // muda valor: estornar, se for o caso, continua lá, com a senha.
    signal verConta(string contaId, string fechamentoId)
    function mostrarFechamento(id) {
        const destacarItem = () => {
            // A lista dos fechamentos fica no rodapé da lista (outro escopo): pelo footerItem.
            const rep = lista.footerItem ? lista.footerItem.fechamentos : null
            for (let i = 0; rep && i < rep.count; i++) {
                const l = rep.itemAt(i)
                if (l && l.modelData.id === id) {
                    janela.destacarAlvo(l, lista)
                    return
                }
            }
        }
        if (janela && typeof janela.rolarSuave === "function") {
            janela.rolarSuave(lista, Math.max(0, lista.contentHeight - lista.height), { aoTerminar: () => Qt.callLater(destacarItem) })
        } else {
            lista.positionViewAtEnd()
            Qt.callLater(destacarItem)
        }
    }

    function datas(p) {
        const h = new Date()
        const f = d => Qt.formatDate(d, "dd/MM/yyyy")
        if (p === "mes")
            return [f(new Date(h.getFullYear(), h.getMonth(), 1)), f(h)]
        if (p === "passado")
            return [f(new Date(h.getFullYear(), h.getMonth() - 1, 1)), f(new Date(h.getFullYear(), h.getMonth(), 0))]
        if (p === "quinzena") {
            const d = h.getDate() <= 15 ? 1 : 16
            return [f(new Date(h.getFullYear(), h.getMonth(), d)), f(h)]
        }
        return [de.texto, ate.texto]
    }
    function usar(p) {
        periodo = p
        const d = datas(p)
        de.texto = d[0]
        ate.texto = d[1]
        carregar()
    }
    // M-4 da revisão (C8): o período escolhido, para a volta do A pagar (10b) devolver a tela como estava.
    function estado() {
        return { periodo: periodo, de: de.texto, ate: ate.texto }
    }
    function restaurar(e) {
        if (!e)
            return
        periodo = e.periodo
        de.texto = e.de
        ate.texto = e.ate
        carregar()
    }
    function carregar() {
        const r = Api.chamar("comissoes", { de: de.texto, ate: ate.texto })
        erro = r.ok ? "" : r.erro
        if (r.ok)
            dados = r.dados
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        Linha {
            spacing: 12
            Layout.fillWidth: true
            Pilulas {
                nome: "Período"
                pequenas: true
                modelo: [{ id: "mes", nome: "Este mês" }, { id: "quinzena", nome: "Esta quinzena" }, { id: "passado", nome: "Mês passado" }]
                atual: secao.periodo
                onEscolhido: id => secao.usar(id)
            }
            Item { Layout.fillWidth: true }
            RowLayout {
                spacing: 8
                // A data mudou: nenhum período pronto fica aceso.
                Campo { id: de; dica: "de"; maximo: 10; Layout.preferredWidth: Tema.estreito ? -1 : 140; Layout.fillWidth: Tema.estreito; onEditado: secao.periodo = ""; onConfirmado: { secao.periodo = ""; secao.carregar() } }
                // Direto sobre o fundo da página: no roxo, a cor clara, como na Nota (BUG-20261208-L5SA).
                Text { text: "a"; color: Tema.roxo ? Tema.tintaSuaveNo(palette.window) : Tema.tintaSuave; font.family: Tema.serifa; font.italic: true; font.pixelSize: 15 }
                Campo { id: ate; dica: "até"; maximo: 10; Layout.preferredWidth: Tema.estreito ? -1 : 140; Layout.fillWidth: Tema.estreito; onEditado: secao.periodo = ""; onConfirmado: { secao.periodo = ""; secao.carregar() } }
                Botao { text: "Ver"; tipo: "secundario"; onClicked: { secao.periodo = ""; secao.carregar() } }
            }
        }
        TextoErro { text: secao.erro }
        // R3 (D-AUD-4, decisão do proprietário de 25/11/2026): a comissão fecha
        // só até ontem (as vendas de hoje ainda podem entrar). Com o período
        // terminando hoje, "Fechar" não aparece; um toque mostra até ontem.
        Linha {
            visible: secao.dados !== null && secao.dados.podeFechar === false
            spacing: 10
            Layout.fillWidth: true
            Nota {
                text: "A comissão fecha só até ontem: as vendas de hoje ainda podem entrar."
                Layout.fillWidth: true
            }
            Botao {
                objectName: "verAteOntem"
                text: "Ver até ontem"
                tipo: "secundario"
                onClicked: {
                    de.texto = secao.dados.deAteOntem
                    ate.texto = secao.dados.ontem
                    secao.periodo = ""
                    secao.carregar()
                }
            }
        }

        ListView {
            ArrastoLista {}
            id: lista
            objectName: "listaDeComissoes"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6
            model: secao.dados ? secao.dados.vendedores : []
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: Rectangle {
                id: linha
                required property var modelData
                required property int index
                width: lista.width
                implicitHeight: 64
                radius: Tema.raio
                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                readonly property bool par: (index + 1) % 2 === 0
                color: Tema.faixa(linha.par)
                palette.window: Tema.superficie(color)
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: Tema.estreito ? 14 : 20
                    anchors.rightMargin: 14
                    spacing: Tema.estreito ? 10 : 16
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        Text {
                            text: linha.modelData.nome
                            textFormat: Text.PlainText
                            color: Tema.tintaDaFaixa(linha.par)
                            font.family: Tema.titulo
                            font.weight: Font.Bold
                            font.pixelSize: 22
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                        Text {
                            text: linha.modelData.percentual ? Tema.pct(linha.modelData.percentual) + "% nas peças sem comissão própria"
                                                             : "sem % no cadastro (só as peças com comissão própria)"
                            textFormat: Text.PlainText
                            color: Tema.tintaSuaveDaFaixa(linha.par)
                            font.family: Tema.serifa
                            font.italic: true
                            font.pixelSize: 13
                        }
                    }
                    ColumnLayout {
                        visible: !Tema.estreito
                        spacing: 0
                        Layout.preferredWidth: 150
                        Text {
                            text: "R$ " + linha.modelData.vendido
                            textFormat: Text.PlainText
                            color: Tema.tintaDaFaixa(linha.par)
                            font.family: Tema.texto
                            font.weight: Font.DemiBold
                            font.pixelSize: 15
                            Layout.alignment: Qt.AlignRight
                        }
                        Text {
                            text: linha.modelData.vendas + (linha.modelData.vendas === 1 ? " venda" : " vendas")
                            textFormat: Text.PlainText
                            color: Tema.tintaSuaveDaFaixa(linha.par)
                            font.family: Tema.texto
                            font.pixelSize: 12
                            Layout.alignment: Qt.AlignRight
                        }
                    }
                    Text {
                        text: "R$ " + Tema.valor(linha.modelData.comissao)
                        textFormat: Text.PlainText
                        color: Tema.tintaDaFaixa(linha.par)
                        font.family: Tema.texto
                        font.weight: Font.Bold
                        font.pixelSize: 19
                        horizontalAlignment: Text.AlignRight
                        Layout.preferredWidth: Tema.estreito ? -1 : 130
                    }
                    Item {
                        Layout.preferredWidth: Tema.estreito ? 76 : 190
                        implicitHeight: 36
                        Chip {
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            visible: !Tema.estreito && texto !== ""
                            texto: linha.modelData.jaFechado ? "Fechada " + linha.modelData.jaFechado : ""
                            color: Tema.verde
                        }
                        Botao {
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            visible: secao.dados !== null && secao.dados.podeFechar === true
                                     && !linha.modelData.jaFechado && linha.modelData.comissao !== "0,00"
                            text: "Fechar"
                            tipo: "secundario"
                            onClicked: fechamento.abrirCom(linha.modelData)
                        }
                    }
                }
            }
            footer: ColumnLayout {
                // 10b: para mostrarFechamento achar a linha.
                property alias fechamentos: listaFechamentos
                width: lista.width
                spacing: 5
                Nota {
                    text: "A comissão da peça (no cadastro da peça) vale mais que a do vendedor (em Usuários). O desconto da venda é dividido entre as peças; venda cancelada não conta."
                    font.pixelSize: 13
                    Layout.fillWidth: true
                    Layout.topMargin: 10
                }
                Rotulo {
                    text: "Fechamentos"
                    visible: !!secao.dados && secao.dados.fechamentos.length > 0
                    Layout.topMargin: 16
                }
                Repeater {
                    id: listaFechamentos
                    model: secao.dados ? secao.dados.fechamentos : []
                    delegate: Rectangle {
                        id: faixaDaLista
                        required property int index
                        required property var modelData
                        Layout.fillWidth: true
                        radius: Tema.raioCampo
                        // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                        readonly property bool par: (index + 1) % 2 === 0
                        color: Tema.faixa(faixaDaLista.par)
                        palette.window: Tema.superficie(color)
                        implicitHeight: 44
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 14
                            anchors.rightMargin: 8
                            spacing: 12
                            Text {
                                text: [modelData.nome, modelData.periodo, modelData.vendas + " vendas · R$ " + modelData.vendido,
                                       "fechada em " + modelData.criadoEm, modelData.cancelado ? "DESFEITA" : modelData.pago ? "paga" : "no A pagar"].join("  ·  ")
                                textFormat: Text.PlainText
                                color: Tema.tintaSuaveDaFaixa(faixaDaLista.par)
                                font.family: Tema.texto
                                font.pixelSize: 13
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Text {
                                text: "R$ " + Tema.valor(modelData.valor)
                                textFormat: Text.PlainText
                                color: Tema.tintaDaFaixa(faixaDaLista.par)
                                font.family: Tema.texto
                                font.weight: Font.Bold
                                font.pixelSize: 15
                                font.strikeout: modelData.cancelado
                            }
                            Botao {
                                // 10b (C8): paga → a conta no A pagar (Opções; não mexe em valor).
                                visible: !modelData.cancelado && modelData.pago && modelData.contaPagarId !== ""
                                text: "Ver no A pagar"
                                tipo: "discreto"
                                altura: 32
                                onClicked: secao.verConta(modelData.contaPagarId, modelData.id)
                            }
                            Botao {
                                visible: !modelData.cancelado && !modelData.pago
                                text: "Desfazer"
                                tipo: "discreto"
                                altura: 32
                                onClicked: janela.confirmar("Desfazer o fechamento?", "A conta da comissão sai do A pagar.", "Desfazer",
                                                            () => janela.chamarGerente("comissao_reabrir", { id: modelData.id }, r => {
                                    // M-1 da revisão: a conta da comissão com registro inconsistente → o caso 7.
                                    if (!r.ok && janela.oferecerReferencia(r, null, () => secao.carregar())) {
                                        // a oferta já está à vista
                                    } else if (!r.ok && typeof r.campo === "string" && r.campo.indexOf("conta_paga:") === 0) {
                                        // 10b (C8): paga em outro caixa depois de a lista abrir → as opções.
                                        const conta = r.campo.slice("conta_paga:".length), fid = modelData.id
                                        janela.confirmar("A comissão já foi paga", r.erro, "Ver no A pagar", () => secao.verConta(conta, fid))
                                    } else if (!r.ok) {
                                        janela.avisar(r.erro, "erro")
                                    }
                                    secao.carregar()
                                }))
                            }
                        }
                    }
                }
                // 016 T011 (D20, caso B): a folga do fim, depois do conteúdo do rodapé.
                FolgaDoFim { objectName: "fimDeListaDeComissoes"; Layout.fillWidth: true; Layout.preferredHeight: Tema.margem }
            }
        }
    }

    // ---------- Fechar ----------
    Painel {
        id: fechamento
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: fechamento.vendedor ? "Fechar comissão de " + fechamento.vendedor.nome : ""
        property string chave: ""
        property var vendedor: null
        property string erro: ""
        // 10b (C8): o fechamento que já cobre o período (vem na recusa).
        property string jaFechado: ""
        width: Math.min(520, Tema.largura - 24)
        function abrirCom(v) {
            chave = Api.novaChave()
            vendedor = v
            erro = ""
            jaFechado = ""
            vencimento.texto = Qt.formatDate(new Date(), "dd/MM/yyyy")
            open()
            vencimento.focar()
        }
        function salvar() {
            secao.janela.chamarGerente("comissao_fechar", { usuarioId: vendedor.usuarioId, de: de.texto, ate: ate.texto, vencimento: vencimento.texto }, r => {
                if (!r.ok) {
                    erro = r.erro
                    jaFechado = typeof r.campo === "string" && r.campo.indexOf("fechamento:") === 0
                                ? r.campo.slice("fechamento:".length) : ""
                    return
                }
                close()
                secao.dados = r.dados
                janela.avisar("Comissão lançada no A pagar.", "ok")
            }, fechamento.chave)
        }
        contentItem: ColumnLayout {
            spacing: 12
            Nota {
                text: fechamento.vendedor ? de.texto + " a " + ate.texto + "  ·  " + fechamento.vendedor.vendas + " vendas  ·  comissão R$ " + Tema.valor(fechamento.vendedor.comissao) : ""
                font.pixelSize: 15
                Layout.fillWidth: true
            }
            Campo { id: vencimento; rotulo: "Pagar em"; maximo: 10; Layout.preferredWidth: 180; onConfirmado: fechamento.salvar() }
            TextoErro { text: fechamento.erro }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao {
                    visible: fechamento.jaFechado !== ""
                    text: "Ver o fechamento"
                    tipo: "secundario"
                    onClicked: {
                        const id = fechamento.jaFechado
                        fechamento.close()
                        secao.mostrarFechamento(id)
                    }
                }
                Botao { text: "Fechar e lançar"; icone: "check"; onClicked: fechamento.salvar() }
            }
        }
    }

    Component.onCompleted: usar("mes")
}
