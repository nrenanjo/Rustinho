import QtQuick
import QtQuick.Layouts
import rustinho

// Um dia do fluxo de caixa: entradas e saídas, com barrinhas.
LinhaBase {
    id: linha
    property var dia: ({})
    property int indice: 0
    property bool mostrarSaldo: false
    property bool expandida: false
    readonly property bool compacta: width < Tema.medida.janelinhaLista
    readonly property real valor: Tema.medida.linhaDupla * 2 + Tema.e2
    readonly property string periodo: [dia.hoje ? "Hoje" : dia.diaSemana, dia.data].filter(Boolean).join(" · ")
    readonly property string entrada: "+ " + Tema.valor(dia.entradas, "financeiro")
    readonly property string saida: "− " + Tema.valor(dia.saidas, "financeiro")
    readonly property string resultado: "R$ " + Tema.valor(mostrarSaldo ? dia.saldo : dia.resultado, "financeiro")
    readonly property string detalhes: expandida ? Tema.sigiloTexto((dia.detalhes || []).join(" · "), "financeiro") : ""
    ordemDaLinha: indice
    nomeDaLinha: [periodo, entrada, saida, resultado, expandida ? "aberto" : "recolhido", detalhes].filter(Boolean).join(", ")
    onAbriuLinha: expandida = !expandida

    ColumnLayout {
        Layout.fillWidth: true
        Layout.preferredWidth: 0
        spacing: Tema.e1
        ColunaDaLoja {
            titulo: linha.periodo
            apoio: linha.compacta ? [linha.entrada, linha.saida, (linha.mostrarSaldo ? "Saldo " : "Resultado ") + linha.resultado].join(" · ") : ""
            quebrar: true
        }
        ColunaDaLoja { visible: linha.detalhes !== ""; apoio: linha.detalhes; quebrar: true }
        ColumnLayout {
            visible: linha.expandida && !Tema.ocultarGrupo("financeiro")
            Layout.fillWidth: true
            spacing: Tema.e1
            Repeater {
                model: [linha.dia.barraEntrada || 0, linha.dia.barraSaida || 0]
                delegate: Rectangle {
                    required property int index
                    required property real modelData
                    visible: modelData > 0
                    implicitHeight: Tema.e1
                    Layout.preferredWidth: Math.max(Tema.e1, parent.width * modelData)
                    radius: Tema.e1
                    color: index === 0 ? Tema.verdeEscuro : Tema.vermelho
                }
            }
        }
    }
    ColunaDaLoja {
        largura: linha.valor
        visible: !linha.compacta
        direita: true
        titulo: linha.entrada
        tinta: Tema.tintaNo(linha.corDoFundo, Tema.verdeEscuro)
    }
    ColunaDaLoja {
        largura: linha.valor
        visible: !linha.compacta
        direita: true
        titulo: linha.saida
        tinta: Tema.tintaNo(linha.corDoFundo, Tema.vermelho)
    }
    ColunaDaLoja {
        largura: linha.valor
        visible: !linha.compacta
        direita: true
        titulo: linha.resultado
        tinta: !Tema.ocultarGrupo("financeiro") && linha.dia.negativo ? Tema.tintaNo(linha.corDoFundo, Tema.vermelho) : linha.corDoTexto
    }
}
