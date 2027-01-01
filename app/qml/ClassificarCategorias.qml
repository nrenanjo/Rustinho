import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Em que linha da DRE entra cada categoria. A de fábrica é só uma sugestão:
// o gerente confere com o contador e confirma (fica na auditoria).
Painel {
    id: janelinha
    // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
    titulo: "Classificar categorias"
    tamanhoTitulo: janelinha.estreita ? Tema.letra.numero.pixelSize : Tema.letra.tituloJanelinha.pixelSize
    property var c: null
    property var escolhas: ({})
    property string erro: ""
    signal salvo()
    width: Math.min(Tema.medida.janelinhaLista, Tema.largura - 2 * Tema.e3)
    height: Math.min(Tema.medida.janelinhaLista - Tema.medida.alvo, alturaMaxima)
    readonly property bool estreita: width < Tema.medida.janelinha

    property bool explicacao: false
    readonly property bool alterada: !!c && (confirmar.checked || c.categorias.some(x => escolhas[x.id] !== x.grupo))
    // As escolhas são locais. Nunca reaplicar a confirmação do contador ou trocar
    // em silêncio um grupo que a loja já mudou em outro caixa.
    LembrancaDaTela {
        id: anotacao
        nomeDaTela: "ClassificarCategorias"
        exigirConfirmacao: true
        retrato: () => {
            const mudancas = {}
            for (const x of janelinha.c?.categorias || [])
                if (janelinha.escolhas[x.id] !== x.grupo)
                    mudancas[x.id] = { antes: x.grupo, escolha: janelinha.escolhas[x.id] }
            return { mudancas: mudancas }
        }
        aplicar: estado => {
            const e = Object.assign({}, janelinha.escolhas)
            for (const x of janelinha.c.categorias) {
                const m = estado.mudancas?.[x.id]
                if (!m)
                    continue
                if (m.antes === x.grupo && (!m.escolha || janelinha.indiceDe(m.escolha)))
                    e[x.id] = m.escolha
                else if (m.escolha !== x.grupo)
                    janelinha.erro = "A classificação mudou em outro caixa. Confira as categorias antes de salvar."
            }
            janelinha.escolhas = e
        }
    }
    voltarUmPasso: () => {
        if (!alterada)
            return false
        saida.open()
        return true
    }
    Painel {
        id: saida
        titulo: "Salvar a classificação?"
        width: Math.min(Tema.medida.janelinha, Tema.largura - 2 * Tema.e3)
        contentItem: ColumnLayout {
            spacing: Tema.e3
            Nota {
                text: "Anotar guarda as escolhas neste computador. Para confirmar a classificação, confira de novo com o contador."
                Layout.fillWidth: true
            }
            Linha {
                Layout.fillWidth: true
                Botao {
                    text: "Descartar"
                    tipo: "perigoSuave"
                    onClicked: {
                        saida.close()
                        if (anotacao.esquecer())
                            janelinha.close()
                        else
                            janelinha.erro = "Não consegui apagar as escolhas anotadas."
                    }
                }
                Item { Layout.fillWidth: true }
                Botao {
                    text: "Anotar"
                    tipo: "secundario"
                    onClicked: {
                        saida.close()
                        if (anotacao.agora())
                            janelinha.close()
                        else
                            janelinha.erro = "Não consegui anotar. As escolhas continuam aqui."
                    }
                }
                Botao { text: "Salvar"; onClicked: { saida.close(); janelinha.salvar() } }
            }
        }
    }

    function abrir() {
        const r = Api.chamar("dre_classificacao")
        if (!r.ok) {
            Qt.callLater(() => ServicosDaTela.avisar(r.erro, "erro"))
            return
        }
        c = r.dados
        const e = {}
        for (const x of c.categorias)
            e[x.id] = x.grupo
        escolhas = e
        confirmar.checked = false
        erro = ""
        explicacao = false
        anotacao.ler()
        open()
    }
    function nomesGrupos() {
        return ["Sem classificação"].concat(c ? c.grupos.map(g => g.nome) : [])
    }
    function indiceDe(grupo) {
        if (!c || !grupo)
            return 0
        const i = c.grupos.findIndex(g => g.id === grupo)
        return i < 0 ? 0 : i + 1
    }
    function salvar() {
        const lista = Object.keys(escolhas).map(id => ({ id: id, grupo: escolhas[id] }))
        ServicosDaTela.chamarGerente("dre_classificacao_salvar", { categorias: lista, confirmar: confirmar.checked }, r => {
            if (!r.ok) {
                erro = r.erro
                return
            }
            anotacao.esquecer()
            close()
            salvo()
            ServicosDaTela.avisar("Classificação salva.", "ok")
        })
    }

    contentItem: ColumnLayout {
        spacing: Tema.e3
        Flickable {
            ArrastoLista {}
            id: rolagemClassificar
            objectName: "rolagemClassificar"
            SeguirFoco { rolagem: rolagemClassificar }
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: width
            contentHeight: mioloClassificar.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}

            ColumnLayout {
                id: mioloClassificar
                width: rolagemClassificar.width - (rolagemClassificar.contentHeight > rolagemClassificar.height ? Tema.medida.entreNumeros : 0)
                spacing: Tema.e3

                Nota {
                    text: "Cada categoria de conta entra numa linha do resultado."
                    Layout.fillWidth: true
                }
                LinkAcao {
                    text: janelinha.explicacao ? "Recolher explicação" : "Entender as opções"
                    onClicked: janelinha.explicacao = !janelinha.explicacao
                }
                Nota {
                    visible: janelinha.explicacao
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    text: (janelinha.c ? (janelinha.c.nota || "") + " " : "") + "Categoria sem classificação conta como despesa e deixa o resultado incompleto."
                    font: Tema.letra.apoio
                    Layout.fillWidth: true
                }
                Nota {
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    visible: janelinha.explicacao && !!janelinha.c && janelinha.c.confirmada
                    text: "A classificação já foi confirmada. Mudanças ficam registradas na auditoria."
                    color: Tema.verdeEscuroNo(palette.window)
                    font: Tema.letra.apoio
                    Layout.fillWidth: true
                }
                ColumnLayout {
                    spacing: 0
                    Layout.fillWidth: true
                    CabecalhoLista {
                        visible: !janelinha.estreita
                        colunasDaLista: [{titulo:"Categoria"}, {titulo:"Classificação", largura:Tema.medida.campo * 6}]
                        Layout.fillWidth: true
                    }
                    Repeater {
                        model: (janelinha.c?.categorias || []).slice().sort((a, b) => Number(!!a.grupo) - Number(!!b.grupo))
                        delegate: Rectangle {
                            id: linha
                            required property var modelData
                            required property int index
                            Layout.fillWidth: true
                            // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                            readonly property bool par: (index + 1) % 2 === 0
                            color: Tema.faixa(linha.par)
                            palette.window: Tema.superficie(color)
                            implicitHeight: conteudoDaFaixa.implicitHeight + 2 * Tema.e2
                            GridLayout {
                                id: conteudoDaFaixa
                                x: janelinha.estreita ? Tema.e3 : Tema.medida.folgaLinha
                                y: Tema.e2
                                width: linha.width - 2 * x
                                columns: janelinha.estreita ? 1 : 2
                                columnSpacing: Tema.medida.vaoLinha
                                rowSpacing: Tema.e2
                                ColumnLayout {
                                    spacing: 0
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                    Text {
                                        text: linha.modelData.nome
                                        textFormat: Text.PlainText
                                        color: linha.modelData.ativo ? Tema.tintaDaFaixa(linha.par) : Tema.apagadoDaFaixa(linha.par)
                                        font: Tema.letra.lista
                                        wrapMode: Text.Wrap
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                    }
                                    Text {
                                        text: (linha.modelData.tipo === "receita" ? "entrada" : "saída") + (linha.modelData.ativo ? "" : " · desativada")
                                        textFormat: Text.PlainText
                                        color: Tema.apagadoDaFaixa(linha.par)
                                        font: Tema.letra.apoio
                                        Layout.fillWidth: true
                                    }
                                    Chip { texto: janelinha.escolhas[linha.modelData.id] ? "" : "Sem classificação"; funcao: "atencao" }
                                }
                                Selecao {
                                    modelo: janelinha.nomesGrupos()
                                    // T072 A4: a janelinha diz de qual categoria é a escolha.
                                    tituloDaEscolha: "Grupo de " + linha.modelData.nome
                                    indice: janelinha.indiceDe(janelinha.escolhas[linha.modelData.id])
                                    Layout.fillWidth: janelinha.estreita
                                    Layout.preferredWidth: janelinha.estreita ? -1 : Tema.medida.campo * 6
                                    onEscolhido: {
                                        const e = Object.assign({}, janelinha.escolhas)
                                        e[linha.modelData.id] = indice === 0 ? "" : janelinha.c.grupos[indice - 1].id
                                        janelinha.escolhas = e
                                        anotacao.mudou()
                                    }
                                }
                            }
                        }
                    }
                }
                Marcar {
                    id: confirmar
                    visible: !!janelinha.c && !janelinha.c.confirmada
                    text: "Conferi com o contador e confirmo a classificação."
                    Layout.fillWidth: true
                }
                TextoErro { text: janelinha.erro; Layout.fillWidth: true }
            }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: Tema.e3
            Item { Layout.fillWidth: true }
            Botao { text: "Salvar"; icone: "check"; onClicked: janelinha.salvar() }
        }
    }
}
