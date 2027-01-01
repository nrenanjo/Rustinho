import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Um item da nota de compra e o que fazer com ele.
LinhaBase {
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

    property bool expandida: true
    property bool custoAberto: false
    readonly property bool compacto: Tema.estreito || width < Tema.medida.janelinhaMaxima
    readonly property string nomeDaPeca: peca ? [peca.codigo, peca.nome].filter(Boolean).join(" · ") : ""
    readonly property string identificacao: item.conserto ? "Conserto" : ignorado ? "Fora do estoque"
            : pendente ? "Escolher peça" : item.acao === "nova" ? "Peça nova" : nomeDaPeca || "Peça não encontrada"
    readonly property string entrada: editavel || ignorado ? [item.quantidade, item.unidade].filter(Boolean).join(" ")
            : [item.quantidadePecas, peca?.unidade || item.unidade].filter(Boolean).join(" ")
    readonly property string descricao: !editavel && peca ? peca.nome : item.descricao
    readonly property string codigo: !editavel && peca ? [peca.codigo, peca.marca].filter(Boolean).join(" · ") : item.codigoFornecedor || ""
    readonly property bool baixou: editavel && !ignorado && !!peca && !!peca.custoBaixou
    ordemDaLinha: Math.max(0, (item.ordem || 1) - 1)
    nomeDaLinha: [descricao, codigo, entrada, !Tema.oculto && item.custoUnitario, identificacao,
                  baixou && !Tema.oculto && "Custo menor", Tema.valor(item.valorProdutos || "")].filter(Boolean).join(", ")
    duasLinhas: true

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
    function confirmarFator() { fator.confirmarEdicao() }
    function focarFator() { fator.focarSempre() }
    function desfazerFator() {
        fator.digitou = false
        fator.texto = item.fator
    }

    // PEND-17 (0.9.18): os botões da decisão. No computador ficam na linha
    // do "Que peça é esta?", à direita (como sempre); na tela estreita
    // (celular), numa linha própria embaixo do texto, quebrando a linha se
    // não couberem. Antes, no celular, ficavam por cima do texto e passavam
    // da tela.
    readonly property var botoesDecisao: item.conserto ? [] : [
        { id: "escolher", visivel: editavel, texto: peca || item.acao === "ligar" ? "Trocar peça" : "Escolher peça",
          tipo: pendente ? "principal" : "secundario" },
        { id: "nova", visivel: editavel && item.acao !== "nova", texto: "Cadastrar nova",
          tipo: pendente ? "secundario" : "discreto" },
        { id: "ignorar", visivel: editavel && !ignorado, texto: "Não lançar", tipo: "perigoSuave" }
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
        pequeno: true
    }

    component Dado: Text {
        textFormat: Text.PlainText
        font: Tema.letra.lista
        color: linha.ignorado ? linha.corDoApoio : linha.corDoTexto
        wrapMode: Text.Wrap
    }
    component Numero: SuperficieCartao {
        property string titulo
        property string valor
        id: bloco
        property bool destaque: false
        Layout.fillWidth: true
        Layout.preferredWidth: 0
        dentroDeLinha: true
        color: destaque ? Tema.cartaoDestaque : Tema.cartao
        implicitHeight: Math.max(Tema.medida.numero, dados.implicitHeight + Tema.e3)
        Column {
            id: dados
            anchors.centerIn: parent
            width: parent.width - Tema.e5
            Text { textFormat: Text.PlainText; text: bloco.titulo; color: Tema.tintaSuave; font: Tema.letra.apoio; width: parent.width; wrapMode: Text.Wrap }
            Text { textFormat: Text.PlainText; text: bloco.valor ? "R$ " + bloco.valor : "Sem preço"; color: Tema.tinta; font: Tema.letra.numero; width: parent.width; wrapMode: Text.Wrap }
        }
    }

    ColumnLayout {
        id: coluna
        Layout.fillWidth: true
        spacing: Tema.e2

        GridLayout {
            columns: linha.compacto ? 1 : 3 + (Tema.oculto ? 0 : 1) + (linha.editavel ? 1 : 0)
            Layout.fillWidth: true
            columnSpacing: Tema.medida.vaoLinha
            rowSpacing: Tema.e1
            ColumnLayout {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                spacing: Tema.e1
                Dado { text: linha.descricao || ""; Layout.fillWidth: true; Layout.minimumWidth: 0 }
                Dado {
                    text: [linha.codigo, !linha.editavel && linha.ignorado ? linha.identificacao : ""].filter(Boolean).join(" · ")
                    visible: text !== ""
                    font: Tema.letra.apoio
                    color: linha.corDoApoio
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                }
            }
            Dado {
                text: linha.entrada
                Layout.preferredWidth: Tema.medida.folgaLinha * 5
            }
            Dado {
                visible: !Tema.oculto
                text: linha.item.custoUnitario && !linha.ignorado
                      ? (linha.compacto ? "Custo por peça R$ " : "") + linha.item.custoUnitario : "—"
                horizontalAlignment: linha.compacto ? Text.AlignLeft : Text.AlignRight
                Layout.preferredWidth: linha.compacto ? -1 : Tema.e5 * 8
            }
            ColumnLayout {
                visible: linha.editavel
                spacing: Tema.e1
                Layout.fillWidth: false
                Layout.preferredWidth: linha.compacto ? -1 : Tema.e5 * 15
                Layout.alignment: Qt.AlignLeft
                Chip {
                    texto: linha.identificacao
                    funcao: linha.pendente ? "atencao" : linha.item.acao === "ligar" ? "certo" : "neutro"
                    Layout.maximumWidth: linha.compacto ? linha.width - 2 * linha.folgaDaLinha : Tema.e5 * 15
                }
                Chip { texto: !Tema.oculto && linha.baixou ? "Custo menor" : ""; funcao: "atencao" }
            }
            Dado {
                text: linha.item.valorProdutos ? (linha.compacto ? "Total R$ " : "") + Tema.valor(linha.item.valorProdutos) : "—"
                horizontalAlignment: Text.AlignRight
                Layout.preferredWidth: linha.compacto ? -1 : Tema.medida.folgaLinha * 6
                Layout.alignment: Qt.AlignRight
            }
        }

        // O campo continua vivo mesmo quando o cartão fecha. A saída e a conferência leem o que ficou digitado.
        Faixa {
            id: decisao
            visible: linha.expandida
            Layout.fillWidth: true
            dentroDeLinha: true
            color: linha.linhaAtual ? Tema.cartao : Tema.destaqueNaLinha
            preenchimento: Tema.e3
            espacamento: Tema.e2
            Nota {
                text: [linha.item.ordem ? "Item " + linha.item.ordem : "",
                       linha.item.codigoFornecedor ? "Cód. " + linha.item.codigoFornecedor : "",
                       linha.item.gtin ? "Barras " + linha.item.gtin : "", linha.item.ncm ? "NCM " + linha.item.ncm : "",
                       linha.item.cest ? "CEST " + linha.item.cest : "", linha.item.monofasico ? "monofásico" : "",
                       linha.item.valorUnitario ? linha.item.quantidade + " " + linha.item.unidade + " × R$ " + Tema.valor(linha.item.valorUnitario) : ""]
                       .filter(Boolean).join(" · ")
                font: Tema.letra.apoio
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            RowLayout {
                spacing: Tema.e2
                Layout.fillWidth: true
                Icone {
                    nome: linha.pendente ? "ajuste" : linha.ignorado ? "fechar" : linha.item.acao === "nova" ? "mais" : "check"
                    cor: linha.pendente ? Tema.vermelho : linha.ignorado ? Tema.apagado : Tema.verdeEscuro
                    tamanho: Tema.e5
                }
                ColumnLayout {
                    spacing: 0
                    Layout.fillWidth: true
                    Text {
                        text: {
                            if (linha.item.conserto)
                                return "Conserto"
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
                        font.pixelSize: Tema.letra.corpo.pixelSize
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                        // A15 (0.9.18): no celular, o nome da peça (que abre a
                        // peça) ocupa 48 dp de altura, com o texto no meio.
                        Layout.preferredHeight: Tema.celular && !!linha.peca ? Math.max(implicitHeight, Tema.toqueMinimo) : -1
                        verticalAlignment: Text.AlignVCenter
                        activeFocusOnTab: !!linha.peca
                        Keys.onReturnPressed: if (linha.peca) linha.abrirPeca(linha.peca.id)
                        Keys.onEnterPressed: if (linha.peca) linha.abrirPeca(linha.peca.id)
                        font.underline: !!linha.peca && activeFocus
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
                            if (linha.item.conserto)
                                return "Fica na nota, fora do estoque e do valor da compra."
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
                        font.pixelSize: Tema.letra.apoio.pixelSize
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
                spacing: Tema.e2
                Layout.fillWidth: true
                Repeater {
                    model: linha.botoesDecisao
                    delegate: BotaoDecisao { onClicked: linha.decidir(modelData.id) }
                }
            }

            // Quantidade e custo
            Linha {
                visible: !linha.ignorado && !linha.pendente
                spacing: Tema.e3
                Layout.fillWidth: true
                Layout.leftMargin: Tema.estreito ? 0 : Tema.e6
                Text {
                    text: "Cada " + linha.item.unidade + " da nota tem"
                    textFormat: Text.PlainText
                    color: Tema.tintaSuave
                    font.family: Tema.texto
                    font.pixelSize: Tema.letra.apoio.pixelSize
                }
                Campo {
                    id: fator
                    objectName: "fatorDaCompra"
                    property bool digitou: false
                    function confirmarEdicao() {
                        if (digitou || texto !== linha.item.fator) {
                            digitou = false
                            linha.fatorMudou(texto)
                        }
                    }
                    texto: linha.item.fator
                    numerico: true
                    maximo: 8
                    altura: Tema.medida.subaba
                    tamanhoFonte: Tema.letra.corpo.pixelSize
                    somenteLeitura: !linha.editavel
                    Layout.preferredWidth: Tema.medida.linhaDupla
                    onEditado: {
                        digitou = true
                        linha.fatorEditado(texto)
                    }
                    onConfirmado: confirmarEdicao()
                    onSaiu: confirmarEdicao()
                }
                Text {
                    text: (linha.item.fator === "1" ? "peça" : "peças") + "  →  entram " + linha.item.quantidadePecas
                          + " " + (linha.peca ? linha.peca.unidade : "") + " no estoque"
                    textFormat: Text.PlainText
                    color: Tema.tintaSuave
                    font.family: Tema.texto
                    font.pixelSize: Tema.letra.apoio.pixelSize
                    // D-12: com pouco espaço, quebra a linha em vez de passar por baixo do custo.
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
                ColumnLayout {
                    spacing: 0
                    Text {
                        // OLHO-1: o custo some com o título com o olho fechado.
                        visible: !Tema.oculto
                        text: "Custo R$ " + Tema.valor(linha.item.custoUnitario || "0,00") + " cada"
                        textFormat: Text.PlainText
                        color: Tema.tinta
                        font.family: Tema.texto
                        font.weight: Font.Bold
                        font.pixelSize: Tema.letra.corpo.pixelSize
                        Layout.alignment: Qt.AlignRight
                    }
                    Text {
                        visible: !Tema.oculto && linha.editavel && !!linha.peca && linha.peca.custoAtual !== ""
                        text: linha.peca ? "antes R$ " + Tema.valor(linha.peca.custoAtual) + (linha.peca.variacaoCusto && !Tema.oculto ? "  (" + linha.peca.variacaoCusto + "%)" : "") : ""
                        textFormat: Text.PlainText
                        color: linha.peca && linha.peca.custoSubiu ? Tema.vermelho : Tema.tintaSuave
                        font.family: Tema.texto
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.alignment: Qt.AlignRight
                    }
                }
                ColumnLayout {
                    visible: !!linha.peca
                    spacing: 0
                    Layout.leftMargin: Tema.e2
                    Text {
                        // A peça pode não ter preço (a tabela está sem lucro sugerido): nunca "Revenda R$ " vazio.
                        readonly property string revenda: !linha.peca ? "" : (linha.editavel && !linha.precosFicam ? linha.peca.precoNovo : linha.peca.precoAtual) || ""
                        text: !linha.peca ? "" : revenda === "" ? "Sem preço de revenda"
                                                                : (linha.editavel ? "Revenda R$ " : "Revenda hoje R$ ") + revenda
                        textFormat: Text.PlainText
                        color: revenda === "" ? Tema.tintaSuave : Tema.verdeEscuro
                        font.family: Tema.texto
                        font.weight: Font.Bold
                        font.pixelSize: Tema.letra.corpo.pixelSize
                        Layout.alignment: Qt.AlignRight
                    }
                    Text {
                        visible: linha.editavel && !linha.precosFicam && !!linha.peca && !!linha.peca.precoAtual && linha.peca.precoAtual !== linha.peca.precoNovo
                        text: linha.peca ? "era R$ " + linha.peca.precoAtual : ""
                        textFormat: Text.PlainText
                        color: Tema.tintaSuave
                        font.family: Tema.texto
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.alignment: Qt.AlignRight
                    }
                }
            }

            Botao {
                id: verCusto
                visible: !Tema.oculto && !linha.pendente && !linha.ignorado && !!linha.item.custoUnitario
                text: linha.custoAberto ? "Fechar custo" : "Ver custo"
                pequeno: true
                tipo: "discreto"
                onClicked: {
                    linha.custoAberto = !linha.custoAberto
                    if (linha.custoAberto)
                        Qt.callLater(linha.mostrarCusto)
                }
            }
            GridLayout {
                id: custos
                visible: linha.custoAberto && !Tema.oculto && !linha.pendente && !linha.ignorado
                columns: linha.compacto ? 1 : linha.peca?.custoAtual ? 3 : 2
                columnSpacing: Tema.medida.entreNumeros
                rowSpacing: Tema.e2
                Layout.fillWidth: true
                Numero { titulo: "Custo anterior"; valor: linha.peca?.custoAtual || ""; visible: valor !== "" }
                Numero { titulo: "Novo custo"; valor: linha.item.custoUnitario || ""; destaque: true }
                Numero {
                    titulo: linha.peca?.custoSubiu && !linha.precosFicam ? "Revenda nova" : "Revenda atual"
                    valor: (linha.peca?.custoSubiu && !linha.precosFicam ? linha.peca?.precoNovo : linha.peca?.precoAtual) || ""
                }
            }
            // A peça que tem lucro e ainda não tem preço pode ganhar o dela, e a pessoa escolhe. Sem nenhum preço para
            // oferecer, não há pergunta.
            // O custo baixou: o preço baixa junto?
            SuperficieCartao {
                visible: linha.editavel && !linha.precosFicam && !!linha.peca && linha.peca.custoBaixou && (linha.item.acao === "ligar" || linha.item.acao === "nova") && linha.peca.precoSeBaixar !== ""
                Layout.fillWidth: true
                Layout.leftMargin: Tema.estreito ? 0 : Tema.e6
                dentroDeLinha: true
                color: Qt.colorEqual(decisao.color, Tema.cartao) ? Tema.destaqueNaLinha : Tema.cartao
                radius: Tema.raioCampo
                implicitHeight: perguntaPreco.implicitHeight + Tema.e4
                Linha {
                    id: perguntaPreco
                    x: Tema.e3
                    y: Tema.e2
                    width: parent.width - Tema.e6
                    spacing: Tema.e4
                    Text {
                        text: "O custo baixou. O preço de revenda:"
                        wrapMode: Text.Wrap
                        color: Tema.verdeEscuro
                        font.family: Tema.texto
                        font.weight: Font.DemiBold
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    Pilulas {
                        objectName: "revendaDaCompra"
                        nome: "Preço de revenda"
                        pequenas: true
                        modelo: !linha.peca ? [] : [
                            {id: "manter", nome: linha.peca.precoAtual ? "fica R$ " + linha.peca.precoAtual : "fica sem preço"},
                            {id: "baixar", nome: (linha.peca.precoAtual ? "baixa para R$ " : "passa a ser R$ ") + linha.peca.precoSeBaixar}
                        ]
                        atual: linha.peca?.baixarPreco ? "baixar" : "manter"
                        onEscolhido: id => linha.baixarPrecoMudou(id === "baixar")
                    }
                }
            }
        }
    }

    // Em janela baixa o preço ficaria todo abaixo do botão, fora da vista.
    function mostrarCusto() {
        const lista = ListView.view
        if (!lista || !custos.visible)
            return
        lista.forceLayout()
        const inicio = verCusto.mapToItem(lista, 0, 0).y
        const fim = custos.mapToItem(lista, 0, custos.height).y
        if (inicio > 0 && fim > lista.height)
            lista.contentY += Math.min(inicio, fim - lista.height + Tema.e2)
    }
}
