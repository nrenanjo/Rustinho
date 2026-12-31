import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

Flickable {
    id: ficha
    required property var e
    required property Item secao
    readonly property bool aberta: e.situacao !== "entregue" && e.situacao !== "cancelada"
    objectName: "detalheDaEncomenda"
    clip: true
    contentWidth: width
    contentHeight: cartao.y + cartao.height + Tema.e6
    boundsBehavior: Flickable.StopAtBounds
    ArrastoLista {}
    SeguirFoco { rolagem: ficha }
    ScrollBar.vertical: ScrollBar {}

    function focar() {
        contentY = originY
        const b = [pedir, chegou, vender, entregar, avisar, receber, peca, copiar].find(i => i.visible)
        if (b) b.forceActiveFocus(Qt.TabFocusReason)
        else forceActiveFocus()
    }

    SuperficieCartao {
        id: cartao
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(ficha.width, Tema.medida.janelinhaMaxima)
        height: corpo.implicitHeight + 2 * corpo.y
        ColumnLayout {
            id: corpo
            x: Tema.estreito ? Tema.e4 : Tema.e6
            y: x
            width: parent.width - 2 * x
            spacing: Tema.e2
            RowLayout {
                Layout.fillWidth: true
                spacing: Tema.e3
                IconeCirculo { nome: "caixa"; tamanho: Tema.medida.seta }
                ColunaDaLoja {
                    titulo: "Encomenda " + (ficha.e.numero || "")
                    letra: Tema.letra.tituloCartao
                    quebrar: true
                }
                Chip { texto: ficha.e.nomeSituacao || ""; funcao: ficha.secao.corSituacao(ficha.e) }
            }
            Text {
                id: peca
                text: [ficha.e.descricao, ficha.e.quantidade, ficha.e.unidade].filter(Boolean).join(" ")
                textFormat: Text.PlainText
                font: Tema.letra.lista
                color: activeFocus || ficha.e.produtoId ? Tema.acao : Tema.tinta
                wrapMode: Text.Wrap
                Layout.fillWidth: true
                activeFocusOnTab: !!ficha.e.produtoId
                Accessible.role: activeFocusOnTab ? Accessible.Link : Accessible.StaticText
                Accessible.name: text
                function ver() {
                    if (ficha.e.produtoId) ServicosDaTela.abrir("TelaPeca", { produtoId: ficha.e.produtoId })
                }
                HoverHandler { enabled: peca.activeFocusOnTab; cursorShape: Qt.PointingHandCursor }
                PressaoLinha { id: pressao }
                TapHandler { onTapped: p => { if (pressao.clique(p)) peca.ver() } }
                Keys.onReturnPressed: ver()
                Keys.onEnterPressed: ver()
                Accessible.onPressAction: ver()
            }
            Repeater {
                model: [["Cliente", ficha.e.cliente], ["Celular", ficha.e.telefone], ["Pagamento", ficha.e.nomePagamento],
                        ["Fornecedor", ficha.e.fornecedor], ["Feita em", ficha.e.criadoEm || ficha.e.desde],
                        ["Chegou em", ficha.e.chegouEm], ["Avisado em", ficha.e.avisado && ficha.e.avisadoEm],
                        ["Venda nº", ficha.e.vendaNumero], ["Caixa", ficha.e.caixa], ["Código", ficha.e.codigo],
                        ["Observação", ficha.e.observacoes], ["Motivo do cancelamento", ficha.e.motivo]].filter(x => !!x[1])
                delegate: RowLayout {
                    id: dado
                    required property var modelData
                    Layout.fillWidth: true
                    Layout.minimumHeight: Tema.medida.aba
                    spacing: Tema.e3
                    Text {
                        textFormat: Text.PlainText
                        text: dado.modelData[0]
                        font: Tema.letra.apoio
                        color: Tema.tintaSuave
                        wrapMode: Text.Wrap
                        Layout.maximumWidth: corpo.width / 3
                    }
                    ColunaDaLoja { titulo: String(dado.modelData[1]); direita: true; quebrar: true }
                }
            }
            TextEdit { id: telefone; visible: false; readOnly: true; textFormat: TextEdit.PlainText; text: ficha.e.telefone || "" }
            Flow {
                Layout.fillWidth: true
                spacing: Tema.e2
                Botao {
                    id: copiar
                    visible: !!ficha.e.telefone
                    text: "Copiar telefone"
                    tipo: "secundario"
                    onClicked: { telefone.selectAll(); telefone.copy(); telefone.deselect() }
                }
                Botao {
                    visible: ficha.aberta
                    text: "Cancelar encomenda"
                    tipo: "perigoSuave"
                    onClicked: ficha.secao.cancelar(ficha.e)
                }
            }
            Flow {
                visible: ficha.aberta
                Layout.fillWidth: true
                spacing: Tema.e2
                layoutDirection: Qt.RightToLeft
                Botao {
                    id: pedir
                    visible: ficha.e.situacao === "aberta"
                    text: "Já pedi"
                    onClicked: ficha.secao.acao("encomenda_pedir", { id: ficha.e.id }, "")
                }
                Botao {
                    id: chegou
                    visible: ficha.e.situacao === "pedida"
                    text: "Chegou"
                    onClicked: ficha.secao.chegou(ficha.e)
                }
                Botao {
                    id: vender
                    visible: ficha.e.situacao === "chegou" && !!ficha.e.podeVender
                    text: "Vender"
                    onClicked: ServicosDaTela.abrir("TelaVender", { encomendaId: ficha.e.id })
                }
                Botao {
                    id: entregar
                    visible: ficha.e.situacao === "chegou" && !!ficha.e.podeEntregar
                    text: "Entregar"
                    onClicked: ficha.secao.entregar(ficha.e)
                }
                Botao {
                    id: receber
                    visible: ficha.e.pagamento === "falta"
                    text: "Receber"
                    tipo: "secundario"
                    onClicked: ServicosDaTela.abrir("TelaReceber", { clienteInicial: ficha.e.clienteId })
                }
                Botao {
                    visible: ficha.e.situacao === "pedida"
                    text: "Não pedi"
                    tipo: "secundario"
                    onClicked: ficha.secao.acao("encomenda_pedir", { id: ficha.e.id, desfazer: true }, "")
                }
                Botao {
                    id: avisar
                    visible: !!ficha.e.temWhatsapp
                    text: ficha.e.situacao !== "chegou" ? "WhatsApp" : ficha.e.avisado ? "Avisar de novo" : "Avisar"
                    icone: "mensagem"
                    tipo: "secundario"
                    onClicked: ficha.secao.avisar(ficha.e)
                }
            }
        }
    }
}
