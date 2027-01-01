import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

Rectangle {
    id: linha
    objectName: "linhaFornecedor"
    required property int index
    required property var model
    required property bool ultima
    required property bool marcada
    readonly property bool gravada: model.antes !== ""
    property bool retirar: model.retirar
    property alias campoNome: nome
    property alias campoCodigo: codigo
    property string escolhido: model.fornecedorId
    property string detalhe: model.detalhe
    property var opcoes: []
    property string aviso: ""
    signal editado()
    signal remover()
    signal adicionar()
    signal revelar()
    // O nome pode ocupar mais linhas do que o código em foco. Mostre os dois e o aviso juntos.
    readonly property bool comCursor: nome.entrada.activeFocus || codigo.entrada.activeFocus || desfazer.activeFocus
    onComCursorChanged: if (comCursor) revelar()
    onHeightChanged: if (comCursor) revelar()

    Layout.fillWidth: true
    implicitHeight: conteudo.implicitHeight + Tema.e2
    color: marcada ? Tema.selecao : index % 2 ? Tema.zebra : Tema.cartao
    palette.window: color
    radius: Tema.e2

    function dados() {
        const c = { fornecedorId: escolhido, fornecedor: gravada ? model.fornecedor : nome.texto,
                    antes: model.antes, codigo: codigo.texto }
        if (detalhe) c.detalhe = detalhe
        if (gravada) c.versao = model.versao
        if (retirar) c.retirar = true
        return c
    }
    function alternarRetirada() {
        codigo.erro = ""
        retirar = !retirar
        if (retirar)
            desfazer.forceActiveFocus(Qt.TabFocusReason)
        else
            codigo.focarSempre()
    }
    function distinguir(p) {
        const detalhe = [p.codigo, p.cidade, p.documento && Tema.sigilo(p.documento)].filter(x => x).join(" · ")
        const iguais = opcoes.some(o => o.id !== p.id && o.nome === p.nome && o.codigo === p.codigo
                                   && o.cidade === p.cidade && (Tema.oculto || o.documento === p.documento))
        return !detalhe || iguais ? [detalhe, "Ficha " + p.id.slice(-8)].filter(x => x).join(" · ") : detalhe
    }
    function buscar() {
        const t = nome.texto.trim()
        if (!t || escolhido || gravada) return
        const r = Api.chamar("pessoas_buscar", {texto:t, papel:"fornecedor", inativos:false, limite:1000})
        if (!r.ok) {
            nome.erro = r.erro
            return
        }
        opcoes = r.dados.itens
        sugestoes.currentIndex = -1
        const chave = s => nome.semAcento(s).replace(/\s/g, "")
        const iguais = opcoes.filter(p => chave(p.nome) === chave(t))
        aviso = iguais.length > 1 ? "Escolha o fornecedor na lista."
              : iguais.length ? "" : "Se for novo, o fornecedor será cadastrado junto com a peça."
    }
    function escolher(p) {
        espera.stop()
        escolhido = p.id
        // O documento só aparece na lista, conforme o olho. Não vai para o rascunho.
        detalhe = [p.codigo, p.cidade].filter(x => x).join(" · ") || "Ficha " + p.id.slice(-8)
        nome.texto = p.nome
        nome.erro = ""
        opcoes = []
        aviso = ""
        editado()
        codigo.focar()
    }
    Component.onCompleted: {
        if (!gravada) nome.texto = model.fornecedor
        codigo.texto = model.codigo
        codigo.entrada.cursorPosition = 0
        if (!gravada && nome.texto && !escolhido) espera.restart()
    }
    Timer { id: espera; interval: 200; onTriggered: linha.buscar() }

    ColumnLayout {
        id: conteudo
        x: Tema.e2
        y: Tema.e1
        width: parent.width - 2 * x
        spacing: Tema.e1
        GridLayout {
            Layout.fillWidth: true
            columns: Tema.fino ? 1 : 2
            rowSpacing: Tema.e1
            columnSpacing: Tema.e3
            Nota {
                objectName: "nomeFornecedorGravado"
                visible: linha.gravada
                text: linha.model.fornecedor + (linha.model.fator !== "1" ? "  ·  caixa com " + linha.model.fator : "")
                wrapMode: Text.Wrap
                Layout.fillWidth: true
                Layout.preferredWidth: 1
            }
            Campo {
                id: nome
                pesquisa: true
                visible: !linha.gravada
                dica: "Nome do fornecedor"
                Accessible.name: dica
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                Layout.alignment: Qt.AlignTop
                onEditado: {
                    linha.escolhido = ""
                    linha.detalhe = ""
                    linha.opcoes = []
                    linha.aviso = ""
                    erro = ""
                    espera.restart()
                    linha.editado()
                }
                Keys.onDownPressed: e => {
                    if (espera.running) { espera.stop(); linha.buscar() }
                    if (sugestoes.count) sugestoes.currentIndex = Math.min(sugestoes.count - 1, sugestoes.currentIndex + 1)
                    else e.accepted = false
                }
                Keys.onUpPressed: e => {
                    if (sugestoes.count) sugestoes.currentIndex = Math.max(-1, sugestoes.currentIndex - 1)
                    else e.accepted = false
                }
                onConfirmado: {
                    if (espera.running) { espera.stop(); linha.buscar(); return }
                    if (sugestoes.currentIndex >= 0)
                        linha.escolher(linha.opcoes[sugestoes.currentIndex])
                    else if (!sugestoes.count)
                        codigo.focar()
                }
            }
            RowLayout {
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                Layout.alignment: Qt.AlignTop
                spacing: Tema.e1
                Campo {
                    id: codigo
                    dica: "Código"
                    Accessible.name: "Código no fornecedor"
                    somenteLeitura: linha.retirar
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    // O núcleo avisa se passar de 60. Nunca truncar o que veio do leitor.
                    onEditado: linha.editado()
                    onConfirmado: entrada.cursorPosition = 0
                }
                Botao {
                    visible: !linha.retirar && linha.enabled
                    icone: "lixeira"
                    tipo: "discreto"
                    largura: Tema.medida.alvo
                    Accessible.name: linha.gravada ? "Tirar código de " + linha.model.fornecedor : "Tirar fornecedor"
                    leftPadding: 0
                    rightPadding: 0
                    Layout.alignment: Qt.AlignTop
                    onClicked: linha.remover()
                }
                Botao {
                    objectName: linha.ultima ? "adicionarFornecedor" : ""
                    visible: linha.ultima && linha.enabled
                    text: "+"
                    font: Tema.letra.tituloCartao
                    tipo: "secundario"
                    Accessible.name: "Adicionar fornecedor"
                    Layout.alignment: Qt.AlignTop
                    onClicked: linha.adicionar()
                }
            }
        }
        RowLayout {
            visible: linha.retirar
            Layout.fillWidth: true
            spacing: Tema.e2
            Nota {
                text: "Ao salvar, o código " + linha.model.antes + " será retirado desta peça."
                wrapMode: Text.Wrap
                Layout.fillWidth: true
                Layout.preferredWidth: 1
            }
            Botao {
                id: desfazer
                text: "Desfazer"
                tipo: "secundario"
                onClicked: linha.remover()
            }
        }
        Nota {
            visible: text !== ""
            readonly property bool ehAviso: true
            ProtecaoAviso { visible: !linha.detalhe && !!linha.aviso }
            text: linha.detalhe || linha.aviso
            font: Tema.letra.apoio
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
        ListView {
            id: sugestoes
            visible: nome.entrada.activeFocus && count > 0
            Layout.fillWidth: true
            implicitHeight: Math.min(contentHeight, 3 * Tema.medida.linhaDupla)
            clip: true
            model: linha.opcoes
            currentIndex: -1
            boundsBehavior: Flickable.StopAtBounds
            ArrastoLista {}
            ScrollBar.vertical: ScrollBar {}
            delegate: LinhaBase {
                id: opcao
                required property int index
                required property var modelData
                width: sugestoes.width
                ordemDaLinha: index
                nomeDaLinha: modelData.nome + " · " + linha.distinguir(modelData)
                onAbriuLinha: linha.escolher(modelData)
                Text {
                    text: opcao.nomeDaLinha
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: opcao.corDoNome
                    font: Tema.letra.lista
                    Layout.fillWidth: true
                }
            }
        }
    }
}
