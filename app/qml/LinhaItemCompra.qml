import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Um item da nota de compra e o que fazer com ele.
Rectangle {
    id: linha
    property var item: ({})
    property bool editavel: true
    // A compra não vai mexer nos preços de revenda ("Atualizar o preço…" desligado): não há o que perguntar.
    property bool precosFicam: false

    signal escolherPeca()
    signal cadastrarNova()
    signal naoLancar()
    signal fatorMudou(string valor)
    signal fatorEditado(string valor)
    signal baixarPrecoMudou(bool baixar)
    signal abrirPeca(string produtoId)

    readonly property bool pendente: item.acao === ""
    readonly property bool ignorado: item.acao === "ignorar"
    readonly property var peca: item.peca || null

    radius: Tema.raio
    color: pendente ? Tema.rosa : ignorado ? Tema.vela(0.25) : (item.ordem % 2 === 0 ? Tema.azul : Tema.pergaminho)
    palette.window: Tema.superficie(color)
    implicitHeight: coluna.implicitHeight + 32

    function focarFator() {
        fator.focar()
    }

    // A quantidade digitada só vai para a nota ao sair do campo ou com o Enter; até lá, quem a guarda é a tela, e o campo
    // continua com ela quando a lista é refeita.
    property var fatorDigitado: undefined
    readonly property string fatorNoCampo: fator.texto
    readonly property bool digitandoFator: fator.entrada.activeFocus && fator.texto !== item.fator
    function mostrarFatorDigitado() {
        if (fatorDigitado !== undefined && fator.texto !== fatorDigitado)
            fator.texto = fatorDigitado
    }
    onFatorDigitadoChanged: mostrarFatorDigitado()
    Component.onCompleted: mostrarFatorDigitado()
    function desfazerFator() {
        fator.texto = item.fator
    }

    // PEND-17 (0.9.18): os botões da decisão. No computador ficam na linha
    // do "Que peça é esta?", à direita (como sempre); na tela estreita
    // (celular), numa linha própria embaixo do texto, quebrando a linha se
    // não couberem. Antes, no celular, ficavam por cima do texto e passavam
    // da tela.
    readonly property var botoesDecisao: [
        { id: "escolher", visivel: editavel, texto: peca || item.acao === "ligar" ? "Trocar peça" : "Escolher peça",
          tipo: pendente ? "principal" : "secundario" },
        { id: "nova", visivel: editavel && item.acao !== "nova", texto: "Cadastrar nova",
          tipo: pendente ? "secundario" : "discreto" },
        { id: "ignorar", visivel: editavel && !ignorado, texto: "Não lançar", tipo: "discreto" }
    ].filter(b => b.visivel)
    function decidir(id) {
        if (id === "escolher")
            escolherPeca()
        else if (id === "nova")
            cadastrarNova()
        else
            naoLancar()
    }
    component BotaoDecisao: Botao {
        required property var modelData
        text: modelData.texto
        tipo: modelData.tipo
        altura: 36
    }

    ColumnLayout {
        id: coluna
        x: 20
        y: 16
        width: parent.width - 40
        spacing: 10

        // O que veio na nota
        RowLayout {
            spacing: 14
            Layout.fillWidth: true
            Text {
                text: linha.item.ordem
                textFormat: Text.PlainText
                color: Tema.dourado
                font.family: Tema.titulo
                font.weight: Font.Bold
                font.pixelSize: Tema.estreito ? 24 : 30
                Layout.preferredWidth: Tema.estreito ? 20 : 30
                Layout.alignment: Qt.AlignTop
            }
            ColumnLayout {
                spacing: 1
                Layout.fillWidth: true
                Text {
                    text: linha.item.descricao
                    textFormat: Text.PlainText
                    color: Tema.tinta
                    font.family: Tema.fonteLinha
                    font.weight: Font.Bold
                    font.pixelSize: Tema.estreito ? 18 : 21
                    elide: Text.ElideRight
                    wrapMode: Tema.estreito ? Text.WordWrap : Text.NoWrap
                    maximumLineCount: 2
                    Layout.fillWidth: true
                }
                Nota {
                    text: ["Cód. " + linha.item.codigoFornecedor, linha.item.gtin ? "Barras " + linha.item.gtin : "",
                           linha.item.ncm ? "NCM " + linha.item.ncm : "", linha.item.cest ? "CEST " + linha.item.cest : "",
                           linha.item.monofasico ? "monofásico" : ""].filter(x => !!x).join("  ·  ")
                    font.pixelSize: 14
                    wrapMode: Text.NoWrap
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }
            ColumnLayout {
                spacing: 1
                Layout.alignment: Qt.AlignTop
                Text {
                    text: linha.item.quantidade + " " + linha.item.unidade + " × R$ " + Tema.valor(linha.item.valorUnitario)
                    textFormat: Text.PlainText
                    color: Tema.tintaSuave
                    font.family: Tema.texto
                    font.pixelSize: 15
                    Layout.alignment: Qt.AlignRight
                }
                Text {
                    text: "R$ " + Tema.valor(linha.item.valorProdutos)
                    textFormat: Text.PlainText
                    color: Tema.tinta
                    font.family: Tema.texto
                    font.weight: Font.Bold
                    font.pixelSize: 17
                    Layout.alignment: Qt.AlignRight
                }
            }
        }

        // A decisão
        SuperficieCartao {
            Layout.fillWidth: true
            Layout.leftMargin: Tema.estreito ? 0 : 44
            radius: Tema.raioCampo
            dentroDeLinha: true
            color: linha.pendente ? Tema.cartao : Tema.destaqueNaLinha
            implicitHeight: decisao.implicitHeight + 20

            ColumnLayout {
                id: decisao
                x: 14
                y: 10
                width: parent.width - 28
                spacing: 8

                RowLayout {
                    spacing: 10
                    Layout.fillWidth: true
                    Icone {
                        nome: linha.pendente ? "ajuste" : linha.ignorado ? "fechar" : linha.item.acao === "nova" ? "mais" : "check"
                        cor: linha.pendente ? Tema.vermelho : linha.ignorado ? Tema.apagado : Tema.verdeEscuro
                        tamanho: 20
                    }
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        Text {
                            text: {
                                if (linha.pendente)
                                    return "Que peça é esta?"
                                if (linha.ignorado)
                                    return "Não entra no estoque"
                                if (linha.item.acao === "nova" && !linha.peca)
                                    return "Vai ser cadastrada como peça nova"
                                return linha.peca ? linha.peca.codigo + " · " + linha.peca.nome + (linha.peca.marca ? " (" + linha.peca.marca + ")" : "") : "Peça não encontrada"
                            }
                            textFormat: Text.PlainText
                            color: linha.pendente ? Tema.vermelho : Tema.tinta
                            font.family: Tema.texto
                            font.weight: Font.DemiBold
                            font.pixelSize: 16
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                            // A15 (0.9.18): no celular, o nome da peça (que abre a
                            // peça) ocupa 48 dp de altura, com o texto no meio.
                            Layout.preferredHeight: Tema.celular && !!linha.peca ? Math.max(implicitHeight, Tema.toqueMinimo) : -1
                            verticalAlignment: Text.AlignVCenter
                            PressaoLinha { id: pressaoLinha1 }
                            TapHandler {
                                enabled: !!linha.peca
                                onTapped: p => { if (pressaoLinha1.clique(p)) linha.abrirPeca(linha.peca.id) }
                            }
                            HoverHandler { cursorShape: linha.peca ? Qt.PointingHandCursor : Qt.ArrowCursor }
                        }
                        Nota {
                            visible: text !== ""
                            text: {
                                switch (linha.item.achadoPor) {
                                case "fornecedor": return "Ligada sozinha: mesmo código deste fornecedor na última compra"
                                case "barras": return "Ligada sozinha pelo código de barras"
                                case "codigo": return "Ligada sozinha pelo código original — confira"
                                case "importacao": {
                                    if (!linha.editavel)
                                        return "Cadastrada automaticamente na importação desta nota."
                                    const emb = ["CX", "FD", "PCT", "KIT", "JG", "PAR"].indexOf((linha.item.unidade || "").toUpperCase()) >= 0
                                    return "Cadastrada automaticamente ao importar o XML — confira antes de lançar"
                                           + (emb ? " (confira quantas peças vêm na embalagem)." : ".")
                                }
                                }
                                if (linha.pendente)
                                    return linha.item.motivoPendencia || "Não achei esta peça pelo código nem pelo código de barras."
                                if (linha.item.acao === "nova")
                                    return linha.peca ? "Cadastrada como peça nova nesta compra."
                                                      : "Com o nome, NCM, CEST e código de barras da nota, e o preço "
                                                        + (linha.item.novaSemPreco ? "digitado na hora da venda." : "pelo lucro sugerido.")
                                if (linha.ignorado)
                                    return "Use para material de uso da loja, brinde ou item que não é vendido."
                                return ""
                            }
                            font.pixelSize: 13
                            Layout.fillWidth: true
                        }
                    }
                    // No computador: os botões aqui, ao lado do texto.
                    Repeater {
                        model: linha.botoesDecisao
                        delegate: BotaoDecisao { visible: !Tema.estreito; onClicked: linha.decidir(modelData.id) }
                    }
                }
                // Na tela estreita: embaixo do texto, quebrando a linha.
                Flow {
                    visible: Tema.estreito && linha.botoesDecisao.length > 0
                    spacing: 8
                    Layout.fillWidth: true
                    Repeater {
                        model: linha.botoesDecisao
                        delegate: BotaoDecisao { onClicked: linha.decidir(modelData.id) }
                    }
                }

                // Quantidade e custo
                Linha {
                    visible: !linha.ignorado && !linha.pendente
                    spacing: 12
                    Layout.fillWidth: true
                    Layout.leftMargin: Tema.estreito ? 0 : 30
                    Text {
                        text: "Cada " + linha.item.unidade + " da nota tem"
                        textFormat: Text.PlainText
                        color: Tema.tintaSuave
                        font.family: Tema.texto
                        font.pixelSize: 14
                    }
                    Campo {
                        id: fator
                        texto: linha.item.fator
                        numerico: true
                        maximo: 8
                        altura: 32
                        tamanhoFonte: 15
                        somenteLeitura: !linha.editavel
                        Layout.preferredWidth: 70
                        onEditado: linha.fatorEditado(texto)
                        onConfirmado: linha.fatorMudou(texto)
                        onSaiu: if (texto !== linha.item.fator) linha.fatorMudou(texto)
                    }
                    Text {
                        text: (linha.item.fator === "1" ? "peça" : "peças") + "  →  entram " + linha.item.quantidadePecas
                              + " " + (linha.peca ? linha.peca.unidade : "") + " no estoque"
                        textFormat: Text.PlainText
                        color: Tema.tintaSuave
                        font.family: Tema.texto
                        font.pixelSize: 14
                        // D-12: com pouco espaço, quebra a linha em vez de passar por baixo do custo.
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    ColumnLayout {
                        spacing: 0
                        Text {
                            // OLHO-1: o custo some com o título com o olho fechado.
                            visible: !Tema.oculto
                            text: "Custo R$ " + Tema.valor(linha.item.custoUnitario) + " cada"
                            textFormat: Text.PlainText
                            color: Tema.tinta
                            font.family: Tema.texto
                            font.weight: Font.Bold
                            font.pixelSize: 15
                            Layout.alignment: Qt.AlignRight
                        }
                        Text {
                            visible: !Tema.oculto && linha.editavel && !!linha.peca && linha.peca.custoAtual !== ""
                            text: linha.peca ? "antes R$ " + Tema.valor(linha.peca.custoAtual) + (linha.peca.variacaoCusto && !Tema.oculto ? "  (" + linha.peca.variacaoCusto + "%)" : "") : ""
                            textFormat: Text.PlainText
                            color: linha.peca && linha.peca.custoSubiu ? Tema.vermelho : Tema.tintaSuave
                            font.family: Tema.texto
                            font.pixelSize: 13
                            Layout.alignment: Qt.AlignRight
                        }
                    }
                    ColumnLayout {
                        visible: !!linha.peca
                        spacing: 0
                        Layout.leftMargin: 8
                        Text {
                            // A peça pode não ter preço (a tabela está sem lucro sugerido): nunca "Revenda R$ " vazio.
                            readonly property string revenda: !linha.peca ? "" : (linha.editavel ? linha.peca.precoNovo : linha.peca.precoAtual) || ""
                            text: !linha.peca ? "" : revenda === "" ? "Sem preço de revenda"
                                                                    : (linha.editavel ? "Revenda R$ " : "Revenda hoje R$ ") + revenda
                            textFormat: Text.PlainText
                            color: revenda === "" ? Tema.tintaSuave : Tema.verdeEscuro
                            font.family: Tema.texto
                            font.weight: Font.Bold
                            font.pixelSize: 15
                            Layout.alignment: Qt.AlignRight
                        }
                        Text {
                            visible: linha.editavel && !!linha.peca && !!linha.peca.precoAtual && linha.peca.precoAtual !== linha.peca.precoNovo
                            text: linha.peca ? "era R$ " + linha.peca.precoAtual : ""
                            textFormat: Text.PlainText
                            color: Tema.tintaSuave
                            font.family: Tema.texto
                            font.pixelSize: 13
                            Layout.alignment: Qt.AlignRight
                        }
                    }
                }

                // A peça que tem lucro e ainda não tem preço pode ganhar o dela, e a pessoa escolhe. Sem nenhum preço para
                // oferecer, não há pergunta.
                // O custo baixou: o preço baixa junto?
                SuperficieCartao {
                    visible: linha.editavel && !linha.precosFicam && !!linha.peca && linha.peca.custoBaixou && (linha.item.acao === "ligar" || linha.item.acao === "nova") && linha.peca.precoSeBaixar !== ""
                    Layout.fillWidth: true
                    Layout.leftMargin: Tema.estreito ? 0 : 30
                    dentroDeLinha: true
                    radius: Tema.raioCampo
                    implicitHeight: perguntaPreco.implicitHeight + 16
                    Linha {
                        id: perguntaPreco
                        x: 12
                        y: 8
                        width: parent.width - 24
                        spacing: 16
                        Text {
                            text: "O custo baixou. O preço de revenda:"
                            color: Tema.verdeEscuro
                            font.family: Tema.texto
                            font.weight: Font.DemiBold
                            font.pixelSize: 14
                            Layout.fillWidth: true
                        }
                        ButtonGroup { id: grupoPreco }
                        Marcar {
                            text: !linha.peca ? "" : linha.peca.precoAtual ? "fica R$ " + linha.peca.precoAtual : "fica sem preço"
                            checked: !!linha.peca && !linha.peca.baixarPreco
                            font.pixelSize: 14
                            ButtonGroup.group: grupoPreco
                            onToggled: if (checked) linha.baixarPrecoMudou(false)
                        }
                        Marcar {
                            text: !linha.peca ? "" : (linha.peca.precoAtual ? "baixa para R$ " : "passa a ser R$ ") + linha.peca.precoSeBaixar
                            checked: !!linha.peca && linha.peca.baixarPreco
                            font.pixelSize: 14
                            ButtonGroup.group: grupoPreco
                            onToggled: if (checked) linha.baixarPrecoMudou(true)
                        }
                    }
                }
            }
        }
    }
}
