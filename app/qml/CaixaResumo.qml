import QtQuick
import QtQuick.Layouts
import rustinho

ColumnLayout {
    id: coluna
    property var dados: null
    property bool esquerda: false
    property bool fechado: false
    readonly property var r: dados || ({})
    readonly property var formas: r.porForma || []
    readonly property var recebidos: r.recebidoPorForma || []
    readonly property var usuarios: r.porUsuario || []
    readonly property var movimentos: r.movimentos || []
    spacing: Tema.medida.entreCartoes
    Layout.fillWidth: true

    component Valor: RowLayout {
        property string nome: ""
        property string quantia: ""
        property string sinal: ""
        property bool destaque: false
        visible: quantia !== "" && quantia !== "0,00"
        Layout.fillWidth: true
        Layout.minimumHeight: Tema.medida.rotuloValor
        spacing: Tema.e2
        Titulo {
            text: parent.nome
            font: parent.destaque ? Tema.letra.tituloCartao : Tema.letra.corpo
            wrapMode: Text.Wrap
            Layout.fillWidth: true
            Layout.preferredWidth: 0
        }
        Titulo {
            text: parent.sinal + "R$ " + Tema.valor(parent.quantia)
            font: parent.destaque ? Tema.letra.tituloCartao : Tema.letra.lista
            color: parent.destaque ? Tema.acao : Tema.tintaNo(palette.window)
        }
    }

    Faixa {
        objectName: coluna.esquerda ? "dinheiroNaGaveta" : ""
        visible: coluna.esquerda
        emDestaque: true
        titulo: coluna.fechado ? "Fechamento" : "Dinheiro na gaveta"
        espacamento: 0
        Layout.fillWidth: true
        Titulo {
            text: "R$ " + Tema.valor(coluna.fechado ? coluna.r.contado : coluna.r.esperado)
            font: Tema.letra.numero
            color: Tema.acao
            Layout.topMargin: Tema.e3
            Layout.bottomMargin: Tema.e2
        }
        Valor { visible: coluna.fechado; nome: "Esperado"; quantia: coluna.r.esperado || "" }
        Valor {
            visible: coluna.fechado
            nome: Tema.oculto || !coluna.r.diferencaCentavos ? "Diferença" : coluna.r.diferencaCentavos > 0 ? "Sobrou" : "Faltou"
            quantia: (coluna.r.diferenca || "").replace("-", "")
        }
        Nota {
            text: Tema.sigiloTexto(coluna.r.observacoes)
            visible: coluna.fechado && !!text
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
        Valor { visible: true; nome: "Troco inicial"; quantia: coluna.r.valorInicial || "" }
        Valor {
            visible: true
            nome: "Vendas em dinheiro"
            sinal: "+ "
            quantia: coluna.formas.find(f => f.forma === "dinheiro")?.valor || "0,00"
        }
        Valor {
            nome: "Crediário recebido em dinheiro"
            sinal: "+ "
            quantia: coluna.recebidos.find(f => f.forma === "dinheiro")?.valor || ""
        }
        Valor { nome: "Suprimentos"; sinal: "+ "; quantia: coluna.r.suprimentos || "" }
        Valor { nome: "Sangrias"; sinal: "− "; quantia: coluna.r.sangrias || "" }
        Valor { nome: "Devolvido a clientes"; sinal: "− "; quantia: coluna.r.devolvido || "" }
    }
    // 016 T076: as vendas por quem vendeu e em que computador (também no fechamento impresso).
    Faixa {
        objectName: coluna.esquerda ? "vendasPorUsuario" : ""
        visible: coluna.esquerda && coluna.usuarios.length > 0
        titulo: "Vendas por usuário"
        espacamento: 0
        Layout.fillWidth: true
        Repeater {
            model: coluna.esquerda ? coluna.usuarios : []
            delegate: Valor {
                required property var modelData
                visible: true
                nome: (modelData.usuario || "Sem usuário") + " · " + modelData.computador
                      + " (" + modelData.vendas + (modelData.vendas === 1 ? " venda)" : " vendas)")
                quantia: modelData.total
            }
        }
    }
    Faixa {
        objectName: !coluna.esquerda ? "hojeNesteCaixa" : ""
        visible: !coluna.esquerda
        titulo: coluna.fechado ? "Neste caixa" : "Hoje neste caixa"
        espacamento: 0
        Layout.fillWidth: true
        Nota { text: "Nenhuma venda neste caixa ainda."; visible: !coluna.r.vendas; Layout.fillWidth: true }
        Repeater {
            model: coluna.esquerda ? [] : coluna.formas
            delegate: Valor {
                required property var modelData
                visible: true
                nome: modelData.nome
                quantia: modelData.valor
            }
        }
        Valor {
            visible: true
            destaque: true
            nome: (coluna.r.vendas || 0) + (coluna.r.vendas === 1 ? " venda" : " vendas")
            quantia: coluna.r.totalVendido || ""
        }
        Valor {
            visible: coluna.r.recebimentos > 0
            nome: "Recebido do crediário (" + coluna.r.recebimentos + ")"
            quantia: coluna.r.totalRecebido || ""
        }
        Repeater {
            model: coluna.esquerda ? [] : coluna.recebidos
            delegate: Valor {
                required property var modelData
                visible: true
                nome: modelData.nome
                quantia: modelData.valor
            }
        }
        Nota {
            visible: coluna.r.canceladas > 0
            text: "Vendas canceladas: " + coluna.r.canceladas
            Layout.fillWidth: true
        }
        // R14 (R-02): desfeitas depois do fechamento ou em outro computador; o dinheiro foi acertado na gaveta de quem desfez.
        Nota {
            visible: coluna.r.desfeitasFora > 0
            text: "Desfeitas depois do fechamento ou em outro computador: " + coluna.r.desfeitasFora + ". Esta gaveta não muda."
            Layout.fillWidth: true
        }
        Valor { visible: coluna.r.chegouDepois > 0; nome: "Vendas após o fechamento (" + coluna.r.chegouDepois + ")"; quantia: coluna.r.chegouDepoisTotal || "" }
        Valor { visible: coluna.r.recebidoDepois > 0; nome: "Recebimentos após o fechamento (" + coluna.r.recebidoDepois + ")"; quantia: coluna.r.recebidoDepoisTotal || "" }
        Valor { visible: coluna.r.chegando > 0; nome: "Vendas chegando (" + coluna.r.chegando + ")"; quantia: coluna.r.chegandoTotal || "" }
    }
    Faixa {
        visible: !coluna.esquerda && coluna.movimentos.length > 0
        titulo: "Sangrias e suprimentos"
        espacamento: Tema.e2
        Layout.fillWidth: true
        Repeater {
            model: coluna.esquerda ? [] : coluna.movimentos
            delegate: LinhaBase {
                required property var modelData
                required property int index
                ordemDaLinha: index
                recebeTrave: false
                readonly property bool coberta: !!modelData.comissao && Tema.ocultarGrupo("comissao")
                nomeDaLinha: movimento.nome + " " + Tema.valor(movimento.quantia) + " " + motivo.text
                Layout.fillWidth: true
                ColumnLayout {
                    spacing: 0
                    Layout.fillWidth: true
                    Valor {
                        id: movimento
                        visible: true
                        nome: (modelData.quando.length === 10 ? modelData.quando.split("-").reverse().join("/")
                               : Qt.formatTime(new Date(modelData.quando), "HH:mm"))
                              + " · " + (modelData.tipo === "sangria" ? "Sangria" : "Suprimento")
                        quantia: coberta ? "•••,••" : modelData.valor
                    }
                    Nota {
                        id: motivo
                        text: coberta ? "Comissões do dia" : Tema.sigiloTexto([modelData.motivo, modelData.usuario].filter(Boolean).join(" · "))
                        font: Tema.letra.apoio
                        Layout.fillWidth: true
                    }
                }
            }
        }
    }
}
