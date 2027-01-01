import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Fluxo de caixa: o que entrou e saiu, dia a dia, e o que vem pela frente.
FocusScope {
    id: secao
    signal verAPagar()
    property string parte: "aconteceu"
    property var fluxo: null
    property bool equipe: false
    property alias periodo: intervalo.periodo
    property string erro: ""
    // O Financeiro rola a página quando os filtros e a previsão não cabem juntos.
    implicitHeight: corpoFluxo.implicitHeight

    PeriodoFinanceiro {
        id: intervalo
        inicio: de
        fim: ate
        atalho: "semana"
        onAplicado: secao.carregar()
    }
    function protegerConsulta(geral) {
        if (!geral) {
            equipe = false
            fluxo = null
        } else if (equipe && !ServicosDaTela.podeGerente("financeiro_comissoes", true, true)) {
            carregar(true)
        }
    }
    function carregar(automatica) {
        equipe = ServicosDaTela.podeGerente("financeiro_comissoes", true, true)
        const r = Api.chamar("fluxo_caixa", { de: de.texto, ate: ate.texto, dias: 30, semRenovar: automatica === true })
        erro = r.ok ? "" : r.erro
        fluxo = r.ok ? r.dados : null
    }

    ColumnLayout {
        id: corpoFluxo
        anchors.fill: parent
        spacing: Tema.e3

        GridLayout {
            id: faixas
            readonly property bool emDuas: width < Tema.medida.janelinha * 2
            columns: emDuas ? 1 : 2
            columnSpacing: Tema.e4
            rowSpacing: Tema.e2
            Layout.fillWidth: true
            Linha {
                visible: !secao.frente
                Layout.row: faixas.emDuas ? 1 : 0
                Layout.column: 0
                spacing: Tema.e3
                Layout.fillWidth: true
                Pilulas {
                    nome: "Período"
                    Layout.fillWidth: false
                    pequenas: true
                    modelo: [{ id: "mes", nome: "Este mês" }, { id: "passado", nome: "Mês passado" }, { id: "semana", nome: "7 dias" }]
                    atual: secao.periodo
                    onEscolhido: id => intervalo.usar(id)
                }
                Item { Layout.fillWidth: true }
                // Datas: juntas numa linha também no celular.
                RowLayout {
                    spacing: Tema.e2
                    Campo {
                        id: de
                        dica: "de"
                        maximo: 10
                        Layout.preferredWidth: Tema.estreito ? -1 : Tema.medida.linhaDupla * 2
                        Layout.fillWidth: Tema.estreito
                        // A data mudou: nenhum período pronto fica aceso.
                        onEditado: secao.periodo = ""
                        onConfirmado: { secao.periodo = ""; secao.carregar() }
                    }
                    // Direto sobre o fundo da página: no roxo, a cor clara, como na Nota (BUG-20261208-L5SA).
                    Text { text: "a"; color: Tema.roxo ? Tema.tintaSuaveNo(palette.window) : Tema.tintaSuave; font: Tema.letra.apoio }
                    Campo {
                        id: ate
                        dica: "até"
                        maximo: 10
                        Layout.preferredWidth: Tema.estreito ? -1 : Tema.medida.linhaDupla * 2
                        Layout.fillWidth: Tema.estreito
                        onEditado: secao.periodo = ""
                        onConfirmado: { secao.periodo = ""; secao.carregar() }
                    }
                    Botao { text: "Ver"; tipo: "secundario"; onClicked: { secao.periodo = ""; secao.carregar() } }
                }
            }
            Pilulas {
                nome: "O que mostrar"
                Layout.row: 0
                Layout.column: faixas.emDuas ? 0 : 1
                Layout.fillWidth: false
                Layout.alignment: faixas.emDuas ? Qt.AlignLeft : Qt.AlignRight
                pequenas: true
                modelo: [{ id: "aconteceu", nome: "O que aconteceu" }, { id: "frente", nome: "Pela frente" }]
                atual: secao.parte
                onEscolhido: id => secao.parte = id
            }
            Rotulo {
                visible: secao.frente
                text: "Próximos 30 dias"
                Layout.fillWidth: true
                Layout.row: faixas.emDuas ? 1 : 0
                Layout.column: 0
            }
        }
        TextoErro { text: Tema.sigiloTexto(secao.erro, "financeiro") }
        Linha {
            colunasEstreito: 2
            spacing: Tema.e3
            Layout.fillWidth: true
            CartaoNumero {
                rotulo: secao.frente ? "Saldo de partida" : "Entrou"
                emDestaque: secao.frente
                valor: secao.fluxo ? Tema.valor(secao.frente ? secao.fluxo.saldoHoje : secao.fluxo.entradas, "financeiro") : ""
                corValor: secao.frente ? Tema.acao : Tema.verdeEscuro
            }
            CartaoNumero {
                rotulo: secao.frente ? "A receber" : "Saiu"
                valor: secao.fluxo ? Tema.valor(secao.frente ? secao.fluxo.aReceber || "—" : secao.fluxo.saidas, "financeiro") : ""
            }
            CartaoNumero {
                rotulo: secao.frente ? "A pagar" : "Resultado"
                valor: secao.fluxo ? Tema.valor(secao.frente ? secao.fluxo.aPagar || "—" : secao.fluxo.resultado, "financeiro") : ""
                corValor: !Tema.ocultarGrupo("financeiro") && !secao.frente && secao.fluxo?.resultadoNegativo ? Tema.vermelho : Tema.tinta
            }
            CartaoNumero {
                rotulo: secao.frente ? "Saldo previsto" : "Nas contas hoje"
                emDestaque: !secao.frente
                valor: secao.fluxo ? Tema.valor(secao.frente ? secao.fluxo.saldoPrevisto : secao.fluxo.saldoHoje, "financeiro") : ""
                corValor: !Tema.ocultarGrupo("financeiro") && secao.frente && secao.fluxo?.saldoPrevistoNegativo ? Tema.vermelho : Tema.acao
            }
        }
        Nota {
            readonly property bool ehAviso: true
            ProtecaoAviso {}
            readonly property var negativo: secao.frente && !Tema.ocultarGrupo("financeiro") && secao.fluxo?.previsto?.find(d => d.negativo)
            visible: !!negativo
            text: negativo ? "Falta dinheiro a partir de " + negativo.data + "." : ""
            color: Tema.vermelho
            Layout.fillWidth: true
        }
        QuadroDaLoja {
            visible: !secao.frente
            colunas: secao.colunas(false)
            Layout.minimumHeight: Tema.medida.linhaDupla * 3
            implicitHeight: Layout.minimumHeight
            ListaBase {
                id: realizado
                objectName: "listaDoRealizado"
                anchors.fill: parent
                // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
                // A nota vai dentro da lista, no fim, e a folga depois dela (como o caso C): fora da lista, ela
                // tomava a faixa de baixo e a lista não chegava à borda.
                footer: Column {
                    width: realizado.width
                    Item { width: parent.width; height: Tema.e2 }
                    Nota {
                        text: "Vendas em crediário e em cheque entram quando o dinheiro chega (recebimento ou depósito)."
                        font: Tema.letra.apoio
                        x: Tema.medida.folgaLinha
                        width: parent.width - 2 * x
                    }
                    FolgaDoFim { objectName: "fimDeListaDoRealizado"; width: parent.width }
                }
                model: secao.fluxo ? secao.fluxo.realizado : []
                delegate: LinhaFluxo {
                    required property var modelData
                    required property int index
                    dia: modelData
                    indice: index
                }
                VazioDaLista {
                    anchors.fill: parent
                    visible: realizado.count === 0
                    titulo: "Nada neste período."
                }
            }
        }
        ColumnLayout {
            visible: secao.frente
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.bottomMargin: Tema.margem + Tema.e4
            spacing: Tema.e2
            QuadroDaLoja {
                colunas: secao.colunas(true)
                Layout.minimumHeight: Tema.medida.linhaDupla * 3
                implicitHeight: Layout.minimumHeight
                ListaBase {
                    id: previsto
                    objectName: "listaDoPrevisto"
                    footer: FolgaDoFim { objectName: "fimDeListaDoPrevisto" }
                    anchors.fill: parent
                    model: secao.fluxo ? secao.fluxo.previsto : []
                    delegate: LinhaFluxo {
                        required property var modelData
                        required property int index
                        dia: modelData
                        indice: index
                        mostrarSaldo: true
                    }
                    VazioDaLista {
                        anchors.fill: parent
                        visible: previsto.count === 0
                        titulo: "Nada a receber nem a pagar nos próximos 30 dias."
                    }
                }
            }
            Linha {
                visible: !!secao.fluxo && (secao.fluxo.atrasadoReceber !== "0,00" || secao.fluxo.atrasadoPagar !== "0,00")
                Layout.fillWidth: true
                spacing: Tema.e2
                Nota {
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    text: secao.fluxo ? "Fora da previsão · R$ " + Tema.valor(secao.fluxo.atrasadoPagar, "financeiro")
                        + " vencidos no A pagar e R$ " + Tema.valor(secao.fluxo.atrasadoReceber, "financeiro") + " vencidos a receber." : ""
                    Layout.fillWidth: true
                }
                Botao {
                    visible: !!secao.fluxo && secao.fluxo.atrasadoPagar !== "0,00"
                    text: "Ver no A pagar"
                    pequeno: true
                    tipo: "discreto"
                    onClicked: secao.verAPagar()
                }
            }
            Nota {
                text: "Começa com o saldo das contas da loja hoje. Soma o crediário e os cheques a receber e tira as contas a pagar."
                font: Tema.letra.apoio
                Layout.fillWidth: true
            }
        }
    }
    readonly property bool frente: parte === "frente"
    function colunas(previsao) {
        const n = Tema.medida.linhaDupla * 2 + Tema.e2
        return [{titulo: "Período"}, {titulo: previsao ? "Entra (R$)" : "Entrou (R$)", largura: n, direita: true},
                {titulo: previsao ? "Sai (R$)" : "Saiu (R$)", largura: n, direita: true},
                {titulo: previsao ? "Saldo (R$)" : "Resultado (R$)", largura: n, direita: true}]
    }
    Component.onCompleted: intervalo.usar("mes")
}
