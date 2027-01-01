import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Ordens de serviço: as abertas (orçamento e em serviço), as prontas para
// entregar, as entregues e todas.
FocusScope {
    id: tela
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Ordens de serviço"
    property string quais: "abertas"
    property var itens: []
    property var contagem: ({ abertas: 0, prontas: 0, atrasadas: 0 })
    property bool buscou: false

    property var bloqueios: []
    property string consulta: ""
    property string falha: ""

    function carregar() {
        const chave = quais + "/" + busca.texto
        const r = Api.chamar("os_listar", { quais: quais, texto: busca.texto })
        if (r.ok) {
            falha = ""
            contagem = r.dados.contagem
            if (consulta === chave) {
                lista.refazerNoLugar(() => tela.itens = r.dados.itens)
            } else {
                consulta = chave
                itens = r.dados.itens
                lista.currentIndex = itens.findIndex(o => o.id === linhaGuardada)
                if (lista.currentIndex < 0)
                    lista.positionViewAtBeginning()
                linhaGuardada = ""
            }
        } else {
            falha = r.erro || "Não consegui ler as OS agora."
            // A lista de antes não é a do texto de agora.
            consulta = ""
            itens = []
            ServicosDaTela.avisar(falha, "erro")
        }
        buscou = r.ok
    }
    function conferirCaixas() {
        const r = Api.chamar("os_rascunho_pode", {})
        if (r.ok)
            bloqueios = r.dados.caixas || []
        else
            ServicosDaTela.avisar(r.erro, "erro")
    }
    function abrirOrdem(o) {
        if (buscou && consulta === quais + "/" + busca.texto)
            ServicosDaTela.abrir("TelaOrdem", { osId: o.id })
    }

    // O Esc e a seta fazem o mesmo (D-V3, decidida pelo dono em 07/11/2026:
    // com a busca preenchida, os dois voltam direto). limparBuscaAntes só
    // limparia a busca antes se a regra mudasse em Main.
    function aoEsc(daSeta) {
        if (busca.texto !== "" && ServicosDaTela.limparBuscaAntes(daSeta)) {
            busca.texto = ""
            carregar()
        } else {
            ServicosDaTela.voltar()
        }
    }
    function focarBusca() {
        busca.focar()
    }

    property bool comDestino: false
    property string buscaInicial: ""
    property string linhaGuardada: ""
    LembrancaDaTela {
        id: posicao
        nomeDaTela: "linha/TelaOrdens"
        retrato: () => ({id: tela.itens[lista.currentIndex]?.id || ""})
        aplicar: est => tela.linhaGuardada = est.id || ""
    }
    BuscasDaTela { id: buscas; nomeDaTela: "busca/TelaOrdens"; onBuscaReposta: tela.carregar() }
    StackView.onRemoved: buscas.sair()
    Component.onCompleted: {
        if (!comDestino)
            posicao.ler()
        buscas.iniciar()
        if (!comDestino && quais === "abertas")
            quais = buscas.ultima("ordens", ["abertas", "prontas", "entregues", "todas"], quais, q => tela.quais = q)
        buscas.mostrar(busca, "ordens", quais, comDestino, "", buscaInicial)
    }
    onQuaisChanged: {
        if (buscas.lida) {
            buscas.mostrar(busca, "ordens", quais)
            carregar()
        }
    }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta
        onActivated: ServicosDaTela.abrir("TelaOrdem", {})
    }

    readonly property bool compacta: Tema.estreito || lista.width < Tema.medida.janelinhaMaxima + Tema.medida.linhaDupla * 2
    readonly property real numero: Tema.medida.seta * 2
    readonly property real pessoa: Math.max(Tema.medida.aba * 5, Math.round(lista.width / 5))
    readonly property real prazo: Math.max(Tema.medida.linha * 2 + Tema.e6, Math.round(lista.width / 6))
    readonly property real etapa: Math.max(Tema.medida.linha * 2, Math.round(lista.width / 7))
    readonly property real valor: Tema.medida.aba * 3
    readonly property var situacoes: ({abertas:"Abertas", prontas:"Prontas", entregues:"Entregues", todas:"Todas"})

    component Dado: Text {
        textFormat: Text.PlainText
        color: Tema.tinta
        font: Tema.letra.lista
        wrapMode: Text.Wrap
        Layout.fillWidth: true
    }
    component Apoio: Dado {
        color: Tema.tintaSuave
        font: Tema.letra.apoio
        visible: text !== ""
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.medida.margem
        // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
        anchors.bottomMargin: 0
        anchors.topMargin: Tema.medida.topo
        spacing: Tema.baixo ? Tema.e2 : Tema.medio ? Tema.e3 : Tema.medida.entreCartoes

        Cabecalho {
            titulo: "Ordens de serviço"
            sensivel: true
            subtitulo: {
                const c = tela.contagem
                const prontas = c.prontas ? c.prontas + (c.prontas === 1 ? " pronta para entrega" : " prontas para entrega") : ""
                const atrasadas = c.atrasadas ? c.atrasadas + (c.atrasadas === 1 ? " passou da previsão" : " passaram da previsão") : ""
                return "Oficina · " + ([prontas, atrasadas].filter(Boolean).join(" · ") || "nenhuma OS pronta agora")
            }
            Layout.fillWidth: true
            Botao {
                text: "Nova OS"
                icone: "mais"
                atalho: "F2"
                onClicked: ServicosDaTela.abrir("TelaOrdem", {})
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: Tema.medio ? Tema.e3 : Tema.medida.entreCartoes
            Pilulas {
                nome: "Quais ordens mostrar"
                modelo: [
                    { id: "abertas", nome: "Abertas" + (tela.contagem.abertas ? " · " + tela.contagem.abertas : "") },
                    { id: "prontas", nome: "Prontas" + (tela.contagem.prontas ? " · " + tela.contagem.prontas : "") },
                    { id: "entregues", nome: "Entregues" },
                    { id: "todas", nome: "Todas" }
                ]
                atual: tela.quais
                onEscolhido: id => tela.quais = id
            }
            BuscaDaLista {
                id: busca
                icone: "busca"
                dica: Tema.fino ? "Placa, cliente, carro, OS ou previsão"
                                : "Placa, cliente, carro, número da OS, celular, mecânico ou previsão"
                Layout.fillWidth: true
                onPesquisar: tela.carregar()
                onAbrirResultado: if (tela.itens.length === 1) tela.abrirOrdem(tela.itens[0])
                Keys.onDownPressed: {
                    if (lista.count && tela.buscou)
                        lista.forceActiveFocus(Qt.TabFocusReason)
                }
            }
        }
        Flickable {
            visible: tela.bloqueios.length > 0
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(avisos.implicitHeight, tela.height / 5)
            contentWidth: width
            contentHeight: avisos.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ArrastoLista {}
            ScrollBar.vertical: ScrollBar {}
            ColumnLayout {
                id: avisos
                width: parent.width
                spacing: Tema.e1
                Repeater {
                    model: tela.bloqueios
                    RowLayout {
                        id: aviso
                        required property var modelData
                        Layout.fillWidth: true
                        Dado {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            id: motivo
                            text: aviso.modelData.nome + " está desatualizado. Rascunhos novos de OS estão parados."
                            font: Tema.letra.corpo
                        }
                        LinkAcao {
                            text: "Ver"
                            descricao: "Ver caixas · " + aviso.modelData.nome
                            onClicked: ServicosDaTela.guiar("requisito:caixas.rascunho", motivo.text, tela.conferirCaixas)
                        }
                    }
                }
            }
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            SuperficieCartao {
                objectName: "quadroDasOrdens"
                width: parent.width
                height: Math.min(parent.height, lista.y + lista.contentHeight)
                visible: lista.visible
            }
            CabecalhoLista {
                id: colunas
                objectName: "colunasDasOrdens"
                width: parent.width
                visible: !Tema.estreito && lista.visible
                colunasDaLista: [
                    {titulo:"OS", largura:tela.numero}, {titulo:tela.compacta ? "Veículo e cliente" : "Veículo"},
                    ...(tela.compacta ? [] : [{titulo:"Cliente", largura:tela.pessoa}]),
                    {titulo:"Previsão", largura:tela.prazo}, {titulo:"Etapa", largura:tela.etapa},
                    {titulo:"Total", largura:tela.valor, direita:true}
                ]
            }
            ListaBase {
                id: lista
                objectName: "listaDeOrdens"
                footer: FolgaDoFim { objectName: "fimDeListaDeOrdens" }
                anchors.fill: parent
                anchors.topMargin: colunas.visible ? colunas.height : 0
                visible: !tela.falha && count > 0
                model: tela.itens
                onCurrentIndexChanged: posicao.mudou()
                linhasPorPagina: Math.max(1, Math.floor(height / Tema.medida.linhaDupla))
                delegate: LinhaBase {
                    id: linha
                    required property var modelData
                    required property int index
                    readonly property var o: modelData
                    readonly property string carro: o.veiculo || "Carro sem nome"
                    readonly property string cliente: o.cliente || "Balcão"
                    readonly property string total: "R$ " + Tema.valor(o.total)
                    ordemDaLinha: index
                    duasLinhas: true
                    nomeDaLinha: [o.numero ? "OS " + o.numero : "", o.caixa, carro, o.placa, o.defeito, cliente, o.mecanico,
                                  o.previsao ? "previsão " + o.previsao : "", o.atrasada ? "passou da previsão" : "", o.quando, o.nomeSituacao, total].filter(Boolean).join(", ")
                    onAbriuLinha: tela.abrirOrdem(o)

                    // FALHA-02: o número é por caixa; o caixa vai junto (duas
                    // OS nº 1 de caixas diferentes não se confundem).
                    ColumnLayout {
                        spacing: 0
                        Layout.preferredWidth: Tema.estreito ? Tema.medida.linhaDupla : tela.numero
                        Layout.fillWidth: false
                        Dado {
                            id: numeroDaOrdem
                            text: linha.o.situacao === "rascunho" ? "—" : linha.o.numero
                            horizontalAlignment: Text.AlignLeft
                        }
                        Apoio { text: linha.o.caixa }
                    }
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        Layout.preferredWidth: 0
                        Dado { text: linha.carro; font: Qt.font({family:Tema.texto, pixelSize:Tema.letra.lista.pixelSize, weight:Font.DemiBold}) }
                        Apoio { text: [linha.o.placa, linha.o.defeito].filter(Boolean).join(" · ") }
                        Apoio { text: tela.compacta ? [linha.cliente, linha.o.mecanico].filter(Boolean).join(" · ") : "" }
                        Apoio { text: Tema.estreito ? "aberta " + linha.o.quando : "" }
                    }
                    ColumnLayout {
                        visible: !tela.compacta
                        spacing: 0
                        Layout.preferredWidth: tela.pessoa
                        Layout.fillWidth: false
                        Dado { text: linha.cliente }
                        Apoio { text: linha.o.mecanico || "" }
                    }
                    ColumnLayout {
                        visible: !Tema.estreito
                        spacing: 0
                        Layout.preferredWidth: tela.prazo
                        Layout.fillWidth: false
                        Dado { text: linha.o.previsao || "—"; color: linha.o.atrasada ? Tema.erro : Tema.tinta }
                        Apoio { text: linha.o.atrasada ? "passou da previsão" : "aberta " + linha.o.quando }
                    }
                    ColumnLayout {
                        spacing: Tema.e1
                        Layout.preferredWidth: tela.etapa
                        Layout.fillWidth: false
                        Chip {
                            texto: linha.o.nomeSituacao
                            funcao: ({orcamento:"atencao", pronta:"certo", cancelada:"erro"})[linha.o.situacao] || "neutro"
                        }
                        Apoio {
                            text: Tema.estreito ? linha.o.previsao || "—" : ""
                            color: linha.o.atrasada ? Tema.erro : Tema.tintaSuave
                        }
                        Apoio { text: Tema.estreito && linha.o.atrasada ? "passou da previsão" : ""; color: Tema.erro }
                        Dado { visible: Tema.estreito; text: linha.total; horizontalAlignment: Text.AlignRight }
                    }
                    Dado {
                        visible: !Tema.estreito
                        text: linha.total
                        Layout.fillWidth: false
                        Layout.preferredWidth: tela.valor
                        horizontalAlignment: Text.AlignRight
                    }
                }
            }
            Flickable {
                anchors.fill: parent
                visible: !lista.visible
                clip: true
                contentWidth: width
                contentHeight: Math.max(height, vazio.implicitHeight)
                boundsBehavior: Flickable.StopAtBounds
                ArrastoLista {}
                ColumnLayout {
                    id: vazio
                    anchors.centerIn: parent
                    width: parent.width
                    spacing: Tema.e1
                    EstadoVazio {
                        Layout.fillWidth: true
                        titulo: tela.falha ? "Não consegui ler as OS agora." : !tela.buscou ? "Buscando…"
                                : busca.texto ? "Nada encontrado" : tela.quais === "prontas" ? "Nenhum carro pronto."
                                : tela.quais === "entregues" ? "Nenhuma OS entregue ainda."
                                : tela.quais === "abertas" ? "Nenhuma OS aberta." : "Nenhuma OS aqui ainda."
                        texto: tela.falha || (!tela.buscou ? "" : busca.texto ? "Procurei só em " + tela.situacoes[tela.quais] + "."
                               : tela.quais === "abertas" ? "Chegou um carro? Toque em Nova OS e comece pela placa."
                               : tela.quais === "prontas" ? "Quando o serviço terminar, abra a OS e toque em Ficou pronta." : "")
                        acao: tela.falha ? "Tentar de novo" : tela.buscou && !busca.texto && tela.quais === "todas" ? "Nova OS" : ""
                        onAcionado: tela.falha ? tela.carregar() : ServicosDaTela.abrir("TelaOrdem", {})
                    }
                    Flow {
                        visible: tela.buscou && busca.texto !== ""
                        Layout.preferredWidth: Math.min(parent.width, todas.implicitWidth + limpar.implicitWidth + spacing)
                        Layout.alignment: Qt.AlignHCenter
                        spacing: Tema.e2
                        LinkAcao {
                            id: todas
                            visible: tela.quais !== "todas"
                            text: "Procurar em Todas"
                            onClicked: {
                                const texto = busca.texto
                                tela.quais = "todas"
                                busca.texto = texto
                                tela.carregar()
                                busca.focar()
                            }
                        }
                        LinkAcao {
                            id: limpar
                            text: "Limpar busca"
                            onClicked: { busca.texto = ""; tela.carregar(); busca.focar() }
                        }
                    }
                }
            }
        }
    }

    StackView.onActivated: {
        if (ServicosDaTela.retornandoDeF11)
            return
        conferirCaixas()
        carregar()
        busca.focar()
    }
}
