import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Pagamentos no Painel: como os clientes pagam (o que entra na hora e o que
// entra depois).
FocusScope {
    id: secao
    property int dias: 30
    property var dados: null
    property bool falha: false

    function carregar() {
        const r = Api.chamar("painel_pagamentos", { dias: dias })
        dados = r.ok ? r.dados : null
        falha = !r.ok
        if (!r.ok)
            ServicosDaTela.avisar(r.erro, "erro")
    }
    onDiasChanged: carregar()

    // Como nas outras seções do Painel: o que não cabe rola, e os números do alto não somem embaixo das formas.
    Flickable {
        ArrastoLista {}
        id: rolagem
        objectName: "rolagemDosPagamentos"
        anchors.fill: parent
        // A folga no alto e à esquerda deixa aparecer a sombra dos cartões da beirada.
        readonly property int folga: Tema.e3
        anchors.topMargin: -folga
        anchors.leftMargin: -folga
        anchors.rightMargin: -folga
        clip: true
        contentHeight: corpo.y + corpo.height + Tema.margem
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}

        FolgaDoFim { objectName: "fimDeRolagemDosPagamentos"; y: corpo.y + corpo.height }

        ColumnLayout {
            id: corpo
            x: rolagem.folga
            y: rolagem.folga
            width: rolagem.width - 2 * rolagem.folga
            height: Math.max(implicitHeight, rolagem.height - rolagem.folga - Tema.margem)
            spacing: Tema.medida.entreCartoes

            Linha {
                colunasEstreito: 1
                spacing: Tema.medida.entreCartoes
                Layout.fillWidth: true
                CartaoNumero {
                    expandir: true
                    notaEmbaixo: true
                    Layout.preferredWidth: 1
                    cor: Tema.cartaoDestaque
                    corValor: Tema.acao
                    rotulo: "Vendido"
                    sensivel: true
                    valor: secao.dados ? secao.dados.total : ""
                    nota: secao.dados ? secao.dados.vendas + (secao.dados.vendas === 1 ? " venda" : " vendas") : ""
                }
                CartaoNumero {
                    expandir: true
                    notaEmbaixo: true
                    Layout.preferredWidth: 1
                    rotulo: "Entra na hora"
                    sensivel: true
                    valor: secao.dados ? secao.dados.naHora : ""
                    nota: secao.dados && secao.dados.naHoraParte ? Tema.pct(secao.dados.naHoraParte) + " · dinheiro, Pix e débito" : "dinheiro, Pix e débito"
                    corValor: Tema.verdeEscuro
                }
                CartaoNumero {
                    expandir: true
                    notaEmbaixo: true
                    Layout.preferredWidth: 1
                    rotulo: "Entra depois"
                    sensivel: true
                    valor: secao.dados ? secao.dados.depois : ""
                    nota: secao.dados && secao.dados.depoisParte ? Tema.pct(secao.dados.depoisParte) + " · crédito, cheque e crediário" : "crédito, cheque e crediário"
                }
            }

            Faixa {
                titulo: "Formas de pagamento"
                espacamento: Tema.e4
                Layout.fillWidth: true
                RankingPainel {
                    pagamentos: true
                    soParaLer: true
                    model: secao.dados ? secao.dados.itens : []
                }
                Nota {
                    visible: !!secao.dados && secao.dados.itens.length === 0
                    text: "Nenhuma venda no período."
                    font: Tema.letra.apoio
                }
            }

            Item { Layout.fillHeight: true }

            Nota {
                text: "Venda dividida entre duas formas conta nas duas. O dinheiro aparece já sem o troco."
                font: Tema.letra.apoio
                Layout.fillWidth: true
            }
        }
    }

    Component.onCompleted: carregar()
}
