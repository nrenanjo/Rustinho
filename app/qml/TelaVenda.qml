import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Templates as T
import QtQuick.Layouts
import rustinho

// Uma venda ou orçamento: itens, pagamentos, imprimir, cancelar, vender.
FocusScope {
    id: tela
    property var anotacao: null
    property string parte: "itens"
    property string vendaId: ""
    property var v: null
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: !v ? "Venda" : (v.tipo === "orcamento" ? "Orçamento " : "Venda ") + v.numero
    readonly property bool orcamento: !!v && v.tipo === "orcamento"

    function carregar() {
        const r = Api.chamar("venda_abrir", { id: vendaId })
        if (r.ok)
            v = r.dados
        else {
            ServicosDaTela.avisar(r.erro, "erro")
            ServicosDaTela.voltar()
        }
    }

    function imprimir() {
        Api.imprimir(orcamento ? "orcamento" : "venda", vendaId, r => {
            if (!r)
                return
            if (!r.ok)
                ServicosDaTela.avisar(r.erro, "erro")
            else if (r.dados.impresso)
                ServicosDaTela.avisar("Enviado para a impressora.", "ok")
        })
    }

    function cancelar(rec) {
        if (!podeCancelar || (rec && caixaCancelar.impedida)) {
            ServicosDaTela.avisar(cancelada ? (orcamento ? "Este orçamento já foi cancelado." : "Esta venda já foi cancelada.")
                                 : vendida ? "Este orçamento já virou venda." : efeitos(), "info")
            return
        }
        if (!guardaCancelamento.prepararOperacao(rec))
            return
        motivo.texto = rec?.estado.motivo || ""
        motivo.erro = ""
        guardaCancelamento.iniciarCampos()
        caixaCancelar.open()
    }

    property bool cobrirValores: false
    readonly property bool cancelada: !!v && ["cancelado", "cancelada"].includes(v.situacao)
    readonly property bool vendida: v?.situacao === "vendido"
    readonly property bool podeCancelar: !!v && v.situacao === (orcamento ? "aberto" : "concluida")
    readonly property bool recebeuParcela: !!v?.comRecebimento
    readonly property string dataDaVenda: v?.criadoEm ? Qt.formatDateTime(new Date(v.criadoEm), "dd/MM/yyyy 'às' HH:mm") : ""
    readonly property string validade: !orcamento || !v.validade ? "" : v.vencido ? "venceu em " + v.validade
                                        : v.venceHoje ? "vence hoje" : "válido até " + v.validade
    readonly property string situacao: cancelada ? (orcamento ? "Cancelado" : "Cancelada")
                                       : vendida ? "Vendido" : v?.vencido ? "Vencido" : v?.venceHoje ? "Vence hoje" : ""
    function avisarValidade() {
        if (orcamento && v.vencido)
            ServicosDaTela.avisar("O preço vale para o cliente e a quantidade deste orçamento.", "info")
    }
    function verDevolucao() {
        ServicosDaTela.abrir("TelaTrocas", {secao: "feitas", devolucaoInicial: v.devolucao.id})
    }
    function valor(t) { return "R$ " + (cobrirValores ? Tema.valor(t) : t) }

    // A prévia só orienta. A autorização e a conferência da venda inteira continuam no cancelamento.
    function efeitos() {
        if (!v) return ""
        if (orcamento) return "O orçamento " + v.numero + " fica guardado como cancelado."
        if (v.devolucao) return "Esta venda tem a devolução " + v.devolucao.numero + ". Desfaça a devolução primeiro."
        if (recebeuParcela) return "Esta venda tem parcelas ou encargos já pagos. Estorne os recebimentos em Receber antes de cancelar."
        if (v.outraGaveta) return "Dinheiro só entra e sai na gaveta, que fica no " + v.outraGaveta + ". Cancele esta venda por lá."
        if (v.chequeFora) return "O cheque nº " + v.chequeFora.numero + " já foi " + v.chequeFora.situacao + ". Desfaça isso no Financeiro (Cheques) antes."
        const frases = ["As peças voltam ao estoque."]
        if (v.dinheiroLiquido) {
            const dinheiro = valor(v.dinheiroLiquido)
            if (v.origemDinheiro === "aqui")
                frases.push("Devolva " + dinheiro + " em dinheiro ao cliente. O valor sai desta gaveta.")
            else
                frases.push("Aquele caixa não muda. Os " + dinheiro + (v.origemDinheiro === "gaveta"
                    ? " saem da gaveta aberta neste computador." : " saem do Caixa geral, porque não há caixa aberto aqui."))
        }
        for (const p of v.pagamentos) {
            if (p.forma === "dinheiro") continue
            if (p.forma === "crediario")
                frases.push("As parcelas desta venda deixam de ser cobradas.")
            else if (p.forma === "cheque")
                frases.push("O cheque sai da carteira. Devolva-o ao cliente.")
            else if (p.forma === "vale")
                frases.push("Confira o vale-troca usado nesta venda.")
            else
                frases.push("Devolva " + valor(p.valor) + " por " + p.nome + " ao cliente. O Rustinho não faz essa devolução sozinho.")
        }
        if (v.encomendaPaga) frases.push("A encomenda paga aqui é cancelada.")
        if (v.encomendaEntregue) frases.push("A encomenda entregue aqui volta a “chegou”.")
        if (v.ordemEntregue) frases.push("A OS " + v.ordemEntregue + " volta para “pronta”.")
        return frases.join("\n")
    }

    ColumnLayout {
        visible: !!tela.v
        anchors.fill: parent
        anchors.margins: Tema.medida.margem
        anchors.topMargin: Tema.medida.topo
        anchors.bottomMargin: 0
        spacing: Tema.baixo ? Tema.e2 : Tema.medida.entreCartoes

        Cabecalho {
            titulo: tela.v ? tela.nomeNaNavegacao : ""
            subtitulo: !tela.v ? "" : (tela.orcamento
                       ? [tela.v.cliente || "Balcão", tela.dataDaVenda, tela.v.caixa, tela.validade]
                       : [tela.dataDaVenda, tela.v.caixa, tela.v.cliente || "Consumidor", tela.v.vendedor ? "por " + tela.v.vendedor : ""])
                       .filter(x => !!x).join(" · ")
            sensivel: tela.cobrirValores
            Layout.fillWidth: true
            Botao {
                visible: tela.podeCancelar
                text: tela.orcamento ? "Cancelar orçamento" : "Cancelar venda"
                tipo: "perigoSuave"
                onClicked: tela.cancelar()
            }
            Botao {
                text: "Imprimir"
                icone: "impressora"
                tipo: "secundario"
                onClicked: tela.imprimir()
            }
            Botao {
                visible: !tela.orcamento && tela.podeCancelar
                text: "Devolver ou trocar"
                icone: "trocas"
                onClicked: ServicosDaTela.abrir("TelaDevolucao", { vendaId: tela.vendaId })
            }
            Botao {
                visible: tela.orcamento && tela.podeCancelar
                text: "Vender"
                icone: "carrinho"
                onClicked: {
                    tela.avisarValidade()
                    ServicosDaTela.abrir("TelaVender", { orcamentoId: tela.vendaId })
                }
            }
        }
        Item {
            Layout.fillWidth: true
            implicitHeight: !aviso.visible ? abas.height : Tema.estreito ? abas.height + Tema.e1 + aviso.height
                            : Math.max(abas.height, aviso.height)
            Pilulas {
                id: abas
                width: Math.min(implicitWidth, parent.width)
                nome: "O que mostrar"
                modelo: [{ id: "itens", nome: "Peças" }, { id: "total", nome: "Total e pagamento" }]
                atual: tela.parte
                onEscolhido: id => tela.parte = id
            }
            Item {
                id: aviso
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                visible: tela.situacao !== "" || !!tela.v?.devolucao
                x: Tema.estreito ? 0 : abas.width + Tema.medida.vaoLinha
                y: Tema.estreito ? abas.height + Tema.e1 : (parent.height - height) / 2
                width: Math.max(0, parent.width - x)
                implicitHeight: dadosSituacao.implicitHeight
                RowLayout {
                    id: dadosSituacao
                    width: parent.width
                    spacing: Tema.e2
                    Item { visible: !Tema.estreito; Layout.fillWidth: true }
                    Chip {
                        texto: tela.situacao
                        funcao: tela.vendida ? "certo" : tela.v?.vencido ? "erro" : tela.v?.venceHoje ? "atencao" : "neutro"
                    }
                    Text {
                        visible: text !== ""
                        text: tela.vendida ? "Já virou venda." : !tela.cancelada ? "" :
                              [tela.v.canceladoEm ? Qt.formatDateTime(new Date(tela.v.canceladoEm), "'em' dd/MM/yyyy 'às' HH:mm") : "",
                               tela.orcamento ? "" : "As peças voltaram ao estoque.",
                               tela.v.motivoCancelamento ? "Motivo: " + (tela.cobrirValores ? Tema.sigiloTexto(tela.v.motivoCancelamento) : tela.v.motivoCancelamento) : ""]
                              .filter(x => !!x).join(" · ")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font: Tema.letra.apoio
                        color: Tema.tintaSuave
                        Layout.fillWidth: Tema.estreito || tela.cancelada
                    }
                    LinkAcao {
                        visible: tela.vendida && !!tela.v.vendaGerada
                        text: "Ver a venda"
                        onClicked: ServicosDaTela.abrir("TelaVenda", {vendaId: tela.v.vendaGerada, cobrirValores: tela.cobrirValores})
                    }
                    LinkAcao {
                        visible: !!tela.v?.devolucao
                        text: "Devolução " + (tela.v?.devolucao?.numero || "")
                        onClicked: tela.verDevolucao()
                    }
                }
            }
        }
        PecasDaVenda {
            visible: tela.parte === "itens"
            venda: tela.v
            cobrirValores: tela.cobrirValores
            Layout.fillWidth: true
            Layout.fillHeight: true
            // O quadro rola dentro do espaço restante. A quantidade de linhas não mede a janela.
            Layout.preferredHeight: 0
            Layout.minimumHeight: 0
        }
        ResumoDaVenda {
            visible: tela.parte === "total"
            venda: tela.v
            cobrirValores: tela.cobrirValores
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.leftMargin: -margem
            Layout.rightMargin: -margem
            Layout.topMargin: -margem
        }
    }

    Painel {
        id: caixaCancelar
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        readonly property bool impedida: !!tela.v?.devolucao || tela.recebeuParcela || !!tela.v?.outraGaveta || !!tela.v?.chequeFora
        titulo: tela.orcamento ? "Cancelar o orçamento?" : tela.v?.caixaFechado ? "Cancelar venda de caixa fechado?"
                : tela.v?.origemDinheiro && tela.v.origemDinheiro !== "aqui" ? "Cancelar venda de outro caixa?"
                : tela.v?.numero ? "Cancelar a venda " + tela.v.numero + "?" : "Cancelar a venda?"
        width: Math.min(Tema.medida.janelinha, Tema.largura - 2 * Tema.e3)
        property alias erro: motivo.erro
        readonly property var guardaDoPainel: guardaCancelamento
        RascunhoDaTela {
            id: guardaCancelamento
            janelinhaVinculada: caixaCancelar
            comando: "venda_cancelar"
            ondeDescarta: tela.orcamento ? "Cancelar orçamento" : "Cancelar venda"
            camposDoPainel: () => ({id: tela.vendaId, motivo: motivo.texto})
            temOQueGuardar: () => motivo.texto.trim() !== ""
        }
        voltarUmPasso: () => guardaCancelamento.sairDoPainel()
        onAboutToHide: if (!ServicosDaTela.fechandoParaGuia) guardaCancelamento.pararCampos()
        contentItem: ColumnLayout {
            enabled: !guardaCancelamento.desativadoId
            spacing: Tema.e3
            Nota {
                text: tela.efeitos()
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            Campo {
                id: motivo
                visible: !caixaCancelar.impedida
                corretor: "venda_cancelar"
                valorEnviado: d => d.motivo
                rotulo: "Motivo"
                dica: "Ex.: cliente desistiu, peça errada"
                maximo: 120
                Layout.fillWidth: true
                onConfirmado: botaoCancelar.clicked()
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                Botao {
                    visible: !!tela.v?.devolucao || (tela.recebeuParcela && !!tela.v?.clienteId)
                    text: tela.v?.devolucao ? "Ir para a devolução" : "Ir para Receber"
                    onClicked: {
                        caixaCancelar.close()
                        if (tela.v.devolucao)
                            tela.verDevolucao()
                        else
                            ServicosDaTela.abrir("TelaReceber", {clienteInicial:tela.v.clienteId})
                    }
                }
                Botao {
                    id: botaoCancelar
                    visible: !caixaCancelar.impedida
                    text: tela.orcamento ? "Cancelar orçamento" : "Cancelar venda"
                    tipo: "perigoSuave"
                    onClicked: {
                        if (caixaCancelar.impedida) return
                        const dados = guardaCancelamento.pedido(guardaCancelamento.camposDoPainel())
                        if (!dados) return
                        ServicosDaTela.chamarGerente("venda_cancelar", dados, r => {
                            if (r.ok) {
                                guardaCancelamento.operacaoFeita()
                                // A resposta gravada não traz os dados de exibição da consulta.
                                const antes = tela.v
                                if (r.dados && antes) {
                                    const itens = r.dados.itens.map((p, i) => antes.itens[i]?.produtoId === p.produtoId
                                        ? Object.assign({}, antes.itens[i], p) : p)
                                    tela.v = Object.assign({}, r.dados, {nomeTabela: antes.nomeTabela, itens: itens})
                                } else {
                                    tela.v = r.dados
                                }
                                caixaCancelar.close()
                                ServicosDaTela.avisar(tela.orcamento ? "Orçamento cancelado." : "Venda cancelada. As peças voltaram ao estoque.", "ok")
                            } else {
                                motivo.erro = r.erro
                                ServicosDaTela.oferecerReferencia(r, caixaCancelar)
                            }
                        })
                    }
                }
            }
        }
        onOpened: if (!impedida) motivo.focar()
    }

    StackView.onActivated: {
        // Só a ficha que já estava aberta tem o que retomar do F11.
        if (ServicosDaTela.retornandoDeF11 && v)
            return
        carregar()
        avisarValidade()
        if (anotacao && v) {
            cancelar(anotacao)
            anotacao = null
        }
    }
}
