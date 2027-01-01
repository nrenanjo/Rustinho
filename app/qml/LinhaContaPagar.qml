import QtQuick
import QtQuick.Layouts
import rustinho

// Uma conta a pagar (parcela) na lista do Financeiro.
LinhaBase {
    id: linha
    property var item: ({})
    property int indice: 0
    property alias botaoPagar: botao

    signal abrir()
    signal pagar()

    readonly property bool fechada: item.situacao === "paga" || item.situacao === "cancelada"
    readonly property var nomes: ({ vencida: "Vencida", hoje: "Vence hoje", aberta: "Em aberto", paga: "Paga", cancelada: "Tirada" })

    property real vencimento: Tema.medida.linhaDupla + Tema.medida.linha
    property real categoria: Tema.medida.linhaDupla * 2
    property real saldo: vencimento
    property real situacao: vencimento
    readonly property bool compacta: width < Tema.medida.janelinhaMaxima
    readonly property string atraso: item.diasAtraso > 0 ? item.diasAtraso + (item.diasAtraso === 1 ? " dia" : " dias") + " atrasada" : ""
    readonly property string valor: Tema.valor(fechada ? item.valor : item.saldo, "financeiro")
    readonly property string parcial: !fechada && item.pago !== "0,00" && item.pago ? "de R$ " + Tema.valor(item.valor, "financeiro") : ""
    readonly property string descricao: Tema.sigiloTexto(item.descricao || "", "financeiro")
    readonly property string documento: Tema.mascaraGrupo(item.documento, "financeiro")
    readonly property string parcela: item.parcela && item.parcela !== "1/1" ? "parcela " + item.parcela : ""
    readonly property string fornecedor: item.fornecedor && item.descricao.indexOf(item.fornecedor) < 0 ? item.fornecedor : ""
    readonly property string estado: nomes[item.situacao] || ""
    readonly property color erro: Tema.tintaNo(corDoFundo, Tema.vermelho)

    ordemDaLinha: indice
    duasLinhas: true
    nomeDaLinha: [descricao, fornecedor, documento, parcela, item.vencimento, atraso,
                  item.categoria, valor, parcial, estado].filter(Boolean).join(", ")
    onAbriuLinha: abrir()

    ColunaDaLoja {
        visible: !linha.compacta
        largura: linha.vencimento
        titulo: linha.item.vencimento || ""
        apoio: linha.atraso
        tinta: linha.item.situacao === "vencida" ? linha.erro : linha.corDoTexto
        secundaria: linha.erro
    }
    ColumnLayout {
        Layout.fillWidth: true
        Layout.preferredWidth: 0
        spacing: 0
        ColunaDaLoja {
            titulo: linha.descricao
            apoio: linha.compacta ? [linha.estado, linha.parcela, "R$ " + linha.valor, linha.parcial].filter(Boolean).join(" · ")
                                 : [linha.fornecedor, linha.documento, linha.parcela].filter(Boolean).join(" · ")
            quebrar: linha.compacta
        }
        // Quando falta largura, a linha quebra em vez de cortar a data.
        TextoEmPedacos {
            pedacos: ["vence " + (linha.item.vencimento || "") + (linha.atraso ? " (" + linha.atraso + ")" : ""),
                      linha.fornecedor, linha.item.categoria, linha.documento]
            visible: linha.compacta
            // Largura inicial independente do texto enquanto a janela muda de tamanho.
            width: Tema.medida.janelinha / 2
            color: linha.item.situacao === "vencida" ? linha.erro : linha.corDoApoio
            font: Tema.letra.apoio
            Layout.fillWidth: true
            Layout.preferredWidth: 0
        }
    }
    ColunaDaLoja {
        visible: !linha.compacta
        largura: linha.categoria
        titulo: linha.item.categoria || ""
    }
    ColunaDaLoja {
        visible: !linha.compacta
        largura: linha.saldo
        direita: true
        titulo: linha.valor
        apoio: linha.parcial
    }
    Item {
        visible: !linha.compacta
        Layout.preferredWidth: linha.situacao
        implicitHeight: selo.height
        Chip {
            id: selo
            texto: linha.estado
            funcao: ({ vencida: "erro", hoje: "atencao", paga: "certo" })[linha.item.situacao] || "neutro"
        }
    }
    larguraDosBotoes: compacta ? botao.implicitWidth : Tema.medida.linhaDupla + Tema.e5
    botoesDaLinha: Botao {
        id: botao
        visible: !linha.fechada
        text: "Pagar"
        pequeno: true
        tipo: "secundario"
        onClicked: linha.pagar()
    }
}
