import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Contas da loja: o Caixa geral (cofre) e os bancos, com o extrato de cada um.
FocusScope {
    id: secao
    property string parte: "contas"
    readonly property var janela: ApplicationWindow.window
    property var contas: []
    property string contaId: "caixa-geral"
    property var extrato: null
    property var categorias: []
    property bool inativas: false

    readonly property var atual: contas.find(c => c.id === contaId) || null

    function carregar() {
        const r = Api.chamar("contas_loja", { quais: inativas ? "todas" : "" })
        if (r.ok)
            contas = r.dados
        if (!contas.some(c => c.id === contaId) && contas.length > 0)
            contaId = contas[0].id
        const g = Api.chamar("categorias", {})
        if (g.ok)
            categorias = g.dados
        carregarExtrato()
    }
    function carregarExtrato() {
        const r = Api.chamar("conta_loja_extrato", { id: contaId })
        extrato = r.ok ? r.dados : null
    }
    function abrir(id) {
        contaId = id
        carregarExtrato()
        if (Tema.estreito)
            parte = "extrato"
    }
    function novaConta() {
        cadastro.abrirCom(null)
    }
    function hoje() {
        return Qt.formatDate(new Date(), "dd/MM/yyyy")
    }

    // Celular: uma parte de cada vez, escolhida nas pílulas.
    Pilulas {
        id: pilulasContas
        visible: Tema.estreito
        width: parent.width
        modelo: [{ id: "contas", nome: "Contas" }, { id: "extrato", nome: "Extrato" }]
        atual: secao.parte
        onEscolhido: id => secao.parte = id
    }

    RowLayout {
        anchors.fill: parent
        anchors.topMargin: pilulasContas.visible ? pilulasContas.height + 10 : 0
        spacing: 18

        // As contas
        ColumnLayout {
            visible: !Tema.estreito || secao.parte === "contas"
            spacing: 8
            Layout.preferredWidth: Tema.estreito ? -1 : 360
            Layout.fillWidth: Tema.estreito
            Layout.maximumWidth: Tema.estreito ? Number.POSITIVE_INFINITY : 400
            Layout.fillHeight: true
            ListView {
                ArrastoLista {}
                id: lista
                objectName: "listaDeContas"
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 8
                model: secao.contas
                boundsBehavior: Flickable.StopAtBounds
                delegate: Rectangle {
                    id: cartao
                    required property var modelData
                    required property int index
                    readonly property bool escolhida: modelData.id === secao.contaId
                    // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                    readonly property bool par: (index + 1) % 2 === 0
                    readonly property color base: Tema.faixa(par)
                    width: lista.width
                    implicitHeight: 82
                    radius: Tema.raio
                    color: escolhida ? Tema.atual : sobre.hovered ? Qt.darker(base, 1.04) : base
                    palette.window: Tema.superficie(color)
                    ColumnLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 20
                        anchors.rightMargin: 18
                        anchors.topMargin: 12
                        anchors.bottomMargin: 12
                        spacing: 2
                        RowLayout {
                            spacing: 8
                            Layout.fillWidth: true
                            Text {
                                text: cartao.modelData.nome
                                textFormat: Text.PlainText
                                color: cartao.escolhida ? Tema.tintaAtual : Tema.tintaDaFaixa(cartao.par)
                                font.family: Tema.titulo
                                font.weight: Font.Bold
                                font.pixelSize: 22
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Text {
                                text: cartao.modelData.ativo ? (cartao.modelData.tipo === "banco" ? "banco" : "dinheiro") : "desativada"
                                color: cartao.escolhida ? Tema.claroSuave(0.7) : Tema.apagadoDaFaixa(cartao.par)
                                font.family: Tema.serifa
                                font.italic: true
                                font.pixelSize: 13
                            }
                        }
                        Text {
                            text: "R$ " + Tema.valor(cartao.modelData.saldo)
                            textFormat: Text.PlainText
                            color: cartao.escolhida ? (cartao.modelData.saldo.startsWith("-") ? Tema.vermelhoSobre : Tema.tintaAtual)
                                                    : (cartao.modelData.saldo.startsWith("-") ? Tema.vermelhoDaFaixa(cartao.par) : Tema.tintaDaFaixa(cartao.par))
                            font.family: Tema.texto
                            font.weight: Font.Bold
                            font.pixelSize: 20
                        }
                    }
                    HoverHandler { id: sobre; cursorShape: Qt.PointingHandCursor }
                    PressaoLinha { id: pressaoLinha1 }
                    TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) secao.abrir(cartao.modelData.id) } }
                }
                footer: ColumnLayout {
                    width: lista.width
                    spacing: 6
                    Nota {
                        text: "O Caixa geral é o dinheiro guardado na loja (cofre). A gaveta de cada caixa fica no Caixa; a sangria pode vir para cá."
                        font.pixelSize: 13
                        Layout.fillWidth: true
                        Layout.topMargin: 10
                    }
                    Marcar {
                        text: "Mostrar desativadas"
                        checked: secao.inativas
                        onToggled: {
                            secao.inativas = checked
                            secao.carregar()
                        }
                    }
                    // 016 T011 (D20, caso B): a folga do fim, depois do conteúdo do rodapé.
                    FolgaDoFim { objectName: "fimDeListaDeContas"; Layout.fillWidth: true; Layout.preferredHeight: Tema.margem }
                }
            }
        }

        // O extrato
        Rectangle {
            visible: !Tema.estreito || secao.parte === "extrato"
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: Tema.raio
            color: Tema.pergaminho
            palette.window: Tema.superficie(color)

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 20
                spacing: 12

                Linha {
                    spacing: 12
                    Layout.fillWidth: true
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        Titulo {
                            text: secao.atual ? secao.atual.nome : ""
                            font.pixelSize: 32
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                        Nota {
                            text: secao.atual ? "Saldo inicial R$ " + Tema.valor(secao.atual.saldoInicial) : ""
                            font.pixelSize: 14
                        }
                    }
                    ColumnLayout {
                        spacing: 0
                        Rotulo { text: "Saldo hoje"; Layout.alignment: Qt.AlignRight }
                        Text {
                            text: secao.atual ? "R$ " + Tema.valor(secao.atual.saldo) : ""
                            textFormat: Text.PlainText
                            color: secao.atual && secao.atual.saldo.startsWith("-") ? Tema.vermelho : Tema.tinta
                            font.family: Tema.titulo
                            font.weight: Font.Bold
                            font.pixelSize: 30
                            Layout.alignment: Qt.AlignRight
                        }
                    }
                }

                Flow {
                    spacing: 8
                    Layout.fillWidth: true
                    visible: !!secao.atual && secao.atual.ativo
                    Botao { text: "Entrada"; icone: "mais"; tipo: "secundario"; onClicked: movimento.abrirCom("entrada") }
                    Botao { text: "Saída"; tipo: "secundario"; onClicked: movimento.abrirCom("saida") }
                    Botao { text: "Transferir"; tipo: "secundario"; onClicked: transferencia.abrirCom() }
                    Botao { text: "Conferir saldo"; tipo: "secundario"; onClicked: conferencia.abrirCom() }
                    Botao { text: "Editar"; tipo: "discreto"; icone: "lapis"; onClicked: cadastro.abrirCom(secao.atual) }
                }

                ListView {
                    ArrastoLista {}
                    id: listaExtrato
                    objectName: "listaDoExtrato"
                    // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
                    footer: FolgaDoFim { objectName: "fimDeListaDoExtrato" }
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 4
                    model: secao.extrato ? secao.extrato.linhas : []
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar {}
                    delegate: Rectangle {
                        required property int index
                        id: mov
                        required property var modelData
                        width: listaExtrato.width - 10
                        implicitHeight: 52
                        radius: Tema.raioCampo
                        // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                        readonly property bool par: (index + 1) % 2 === 0
                        color: Tema.faixa(mov.par, modelData.futuro ? Tema.vela(0.25) : Tema.vela(0.5), "transparent")
                        palette.window: Tema.superficie(color)
                        readonly property color tintaEstornada: Tema.apagadoNo(color)
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 14
                            anchors.rightMargin: 8
                            spacing: 12
                            Text {
                                text: mov.modelData.data
                                textFormat: Text.PlainText
                                color: mov.modelData.estornado ? mov.tintaEstornada : Tema.tintaSuaveDaFaixa(mov.par)
                                font.family: Tema.texto
                                font.weight: Font.DemiBold
                                font.pixelSize: 14
                                Layout.preferredWidth: 86
                            }
                            ColumnLayout {
                                spacing: 0
                                Layout.fillWidth: true
                                Text {
                                    text: mov.modelData.descricao
                                    textFormat: Text.PlainText
                                    color: mov.modelData.estornado ? mov.tintaEstornada : Tema.tintaDaFaixa(mov.par)
                                    font.family: Tema.texto
                                    font.weight: Font.DemiBold
                                    font.pixelSize: 15
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: [mov.modelData.tipo, mov.modelData.categoria, mov.modelData.futuro ? "ainda não saiu" : "",
                                           mov.modelData.estornado ? "ESTORNADO: " + mov.modelData.motivoEstorno : ""].filter(x => !!x).join("  ·  ")
                                    textFormat: Text.PlainText
                                    color: mov.modelData.estornado ? mov.tintaEstornada : Tema.tintaSuaveDaFaixa(mov.par)
                                    font.family: Tema.serifa
                                    font.italic: true
                                    font.pixelSize: 12
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                            }
                            Text {
                                text: (mov.modelData.entrada ? "+ " : "− ") + "R$ " + mov.modelData.valor
                                textFormat: Text.PlainText
                                color: mov.modelData.estornado ? mov.tintaEstornada : mov.modelData.entrada ? Tema.verdeEscuroDaFaixa(mov.par) : Tema.vermelhoDaFaixa(mov.par)
                                font.family: Tema.texto
                                font.weight: Font.Bold
                                font.pixelSize: 15
                                font.strikeout: mov.modelData.estornado
                                horizontalAlignment: Text.AlignRight
                                Layout.preferredWidth: 130
                            }
                            Text {
                                text: mov.modelData.estornado ? "" : "R$ " + Tema.valor(mov.modelData.saldo)
                                textFormat: Text.PlainText
                                color: mov.modelData.estornado ? mov.tintaEstornada : Tema.tintaSuaveDaFaixa(mov.par)
                                font.family: Tema.texto
                                font.pixelSize: 13
                                horizontalAlignment: Text.AlignRight
                                Layout.preferredWidth: 110
                            }
                            Item {
                                Layout.preferredWidth: 86
                                implicitHeight: 32
                                Botao {
                                    anchors.fill: parent
                                    visible: mov.modelData.estornavel
                                    text: "Estornar"
                                    tipo: "discreto"
                                    // D-09: a senha da consulta do Financeiro não vale para estornar.
                                    onClicked: motivo.perguntar("Estornar o movimento?", mov.modelData.descricao + " · R$ " + mov.modelData.valor,
                                                                "Estornar", (m, pronto) => secao.janela.chamarGerente("movimento_estornar", { id: mov.modelData.id, motivo: m }, pronto))
                                }
                            }
                        }
                    }
                    Nota {
                        anchors.centerIn: parent
                        visible: listaExtrato.count === 0
                        text: "Nenhum movimento ainda."
                        font.pixelSize: 16
                    }
                }
            }
        }
    }

    // ---------- Cadastro da conta ----------
    Painel {
        id: cadastro
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: cadastro.id_ ? "Editar conta" : "Nova conta da loja"
        property string chave: ""
        property string id_: ""
        property string erro: ""
        // Caso 5 da navegação contextual (0.9.18): aberto pela transferência
        // sem conta de destino. A transferência fica aberta embaixo, com o que
        // já foi digitado; ao salvar, volta a ela com a conta nova escolhida
        // (sem transferir: quem transfere é o clique em "Transferir").
        property bool paraTransferencia: false
        width: Math.min(520, Tema.largura - 24)
        function abrirCom(c) {
            chave = Api.novaChave()
            id_ = c ? c.id : ""
            erro = ""
            paraTransferencia = false
            cNome.texto = c ? c.nome : ""
            cTipo.indice = c && c.tipo === "caixa" ? 1 : 0
            cInicial.texto = c ? c.saldoInicial : ""
            cAtiva.checked = c ? c.ativo : true
            open()
            cNome.focar()
        }
        function abrirParaTransferencia() {
            abrirCom(null)
            paraTransferencia = true
        }
        // Desistir (Cancelar ou Esc) só fecha o cadastro: a transferência
        // continua aberta, como estava.
        onClosed: paraTransferencia = false
        function salvar() {
            secao.janela.chamarGerente("conta_loja_salvar", { id: id_, nome: cNome.texto, tipo: cTipo.indice === 1 ? "caixa" : "banco",
                                                        saldoInicial: cInicial.texto, ativo: cAtiva.checked }, r => {
                if (!r.ok) {
                    erro = r.erro
                    return
                }
                const destino = paraTransferencia && transferencia.opened
                close()
                if (destino) {
                    // A conta de origem (a escolhida) não muda.
                    secao.carregar()
                    transferencia.escolherDestino(r.dados)
                    return
                }
                secao.contaId = r.dados
                secao.carregar()
            }, cadastro.chave)
        }
        contentItem: ColumnLayout {
            spacing: 12
            Campo { id: cNome; rotulo: "Nome"; dica: "Ex.: Sicoob, Banco do Brasil, Cofre"; maximo: 40; Layout.fillWidth: true }
            Linha {
                spacing: 12
                Layout.fillWidth: true
                Selecao { id: cTipo; rotulo: "Tipo"; modelo: ["Banco", "Dinheiro (cofre)"]; Layout.fillWidth: true }
                Campo {
                    id: cInicial
                    rotulo: "Saldo no começo"
                    prefixo: "R$"
                    numerico: true
                    maximo: 14
                    Layout.preferredWidth: 200
                    onConfirmado: cadastro.salvar()
                }
            }
            Nota {
                text: "Saldo no começo: o que tinha na conta quando começou a usar o Rustinho."
                font.pixelSize: 13
                Layout.fillWidth: true
            }
            Marcar { id: cAtiva; text: "Conta em uso"; visible: cadastro.id_ !== "" }
            TextoErro { text: cadastro.erro }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { text: "Salvar"; icone: "check"; onClicked: cadastro.salvar() }
            }
        }
    }

    // ---------- Entrada ou saída ----------
    Painel {
        id: movimento
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: (movimento.tipo === "entrada" ? "Entrada em " : "Saída de ") + (secao.atual ? secao.atual.nome : "")
        property string chave: ""
        property string tipo: "entrada"
        property string erro: ""
        readonly property var cats: secao.categorias.filter(c => c.tipo === (tipo === "entrada" ? "receita" : "despesa"))
        width: Math.min(560, Tema.largura - 24)
        function abrirCom(t) {
            chave = Api.novaChave()
            tipo = t
            erro = ""
            mValor.texto = ""
            mData.texto = secao.hoje()
            mDescricao.texto = ""
            mCategoria.indice = 0
            open()
            mDescricao.focar()
        }
        function salvar() {
            secao.janela.chamarGerente("movimento_lancar", {
                contaId: secao.contaId, tipo: tipo, valor: mValor.texto, data: mData.texto, descricao: mDescricao.texto,
                categoriaId: mCategoria.indice > 0 ? cats[mCategoria.indice - 1].id : ""
            }, r => {
                if (!r.ok) {
                    erro = r.erro
                    return
                }
                close()
                secao.carregar()
            }, movimento.chave)
        }
        contentItem: ColumnLayout {
            spacing: 12
            Nota {
                text: movimento.tipo === "entrada" ? "Dinheiro que entrou fora das vendas: rendimento, dinheiro do dono, devolução..."
                                                   : "Saída sem conta lançada: tarifa do banco, retirada do dono... (contas e boletos: use o A pagar)"
                font.pixelSize: 14
                Layout.fillWidth: true
            }
            Campo { id: mDescricao; rotulo: "Do que é"; maximo: 80; Layout.fillWidth: true; onConfirmado: mValor.focar() }
            RowLayout {
                spacing: 12
                Layout.fillWidth: true
                Campo { id: mValor; rotulo: "Valor"; prefixo: "R$"; numerico: true; maximo: 14; Layout.fillWidth: true; onConfirmado: movimento.salvar() }
                Campo { id: mData; rotulo: "Data"; maximo: 10; Layout.preferredWidth: 150 }
            }
            Selecao {
                id: mCategoria
                rotulo: "Categoria"
                modelo: ["Sem categoria"].concat(movimento.cats.map(c => c.nome))
                Layout.fillWidth: true
            }
            TextoErro { text: movimento.erro }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { text: "Lançar"; icone: "check"; onClicked: movimento.salvar() }
            }
        }
    }

    // ---------- Transferir ----------
    Painel {
        id: transferencia
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Transferir de " + (secao.atual ? secao.atual.nome : "")
        property string chave: ""
        property string erro: ""
        readonly property var outras: secao.contas.filter(c => c.ativo && c.id !== secao.contaId)
        width: Math.min(560, Tema.largura - 24)
        function abrirCom() {
            chave = Api.novaChave()
            erro = ""
            tValor.texto = ""
            tData.texto = secao.hoje()
            tDescricao.texto = ""
            tPara.indice = 0
            open()
            tValor.focar()
        }
        // Caso 5 (0.9.18): de volta do cadastro da conta nova. O valor, a data
        // e a observação continuam como estavam; só o destino é escolhido.
        function escolherDestino(id) {
            const i = outras.findIndex(c => c.id === id)
            if (i >= 0)
                tPara.indice = i
            tValor.focar()
        }
        function salvar() {
            const para = outras[tPara.indice]
            secao.janela.chamarGerente("transferir", { de: secao.contaId, para: para ? para.id : "", valor: tValor.texto,
                                                 data: tData.texto, descricao: tDescricao.texto }, r => {
                if (!r.ok) {
                    erro = r.erro
                    return
                }
                close()
                secao.carregar()
            }, transferencia.chave)
        }
        contentItem: ColumnLayout {
            spacing: 12
            Nota {
                text: transferencia.outras.length === 0
                      ? "Ainda não há outra conta para receber a transferência. Cadastre a conta de destino: o que você já digitou aqui continua."
                      : "Ex.: depósito do dinheiro do cofre no banco."
                font.pixelSize: 14
                Layout.fillWidth: true
            }
            // Caso 5 da navegação contextual: leva ao cadastro sem fechar a
            // transferência.
            Botao {
                visible: transferencia.outras.length === 0
                text: "Cadastrar conta"
                icone: "mais"
                tipo: "secundario"
                onClicked: cadastro.abrirParaTransferencia()
            }
            Selecao { id: tPara; rotulo: "Para"; modelo: transferencia.outras.map(c => c.nome); Layout.fillWidth: true }
            RowLayout {
                spacing: 12
                Layout.fillWidth: true
                Campo { id: tValor; rotulo: "Valor"; prefixo: "R$"; numerico: true; maximo: 14; Layout.fillWidth: true; onConfirmado: transferencia.salvar() }
                Campo { id: tData; rotulo: "Data"; maximo: 10; Layout.preferredWidth: 150 }
            }
            Campo { id: tDescricao; rotulo: "Observação (opcional)"; maximo: 60; Layout.fillWidth: true }
            TextoErro { text: transferencia.erro }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { text: "Transferir"; icone: "check"; enabled: transferencia.outras.length > 0; onClicked: transferencia.salvar() }
            }
        }
    }

    // ---------- Conferir saldo ----------
    Painel {
        id: conferencia
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Conferir saldo"
        property string erro: ""
        width: Math.min(520, Tema.largura - 24)
        function abrirCom() {
            erro = ""
            real.texto = ""
            open()
            real.focar()
        }
        function salvar() {
            secao.janela.chamarGerente("conta_loja_conferir", { contaId: secao.contaId, saldo: real.texto }, r => {
                if (!r.ok) {
                    erro = r.erro
                    return
                }
                close()
                janela.avisar(r.dados === "0,00" ? "Saldo certinho." : "Ajuste de R$ " + r.dados + " lançado.", "ok")
                secao.carregar()
            })
        }
        contentItem: ColumnLayout {
            spacing: 12
            Nota {
                text: "Pelo Rustinho, " + (secao.atual ? secao.atual.nome + " tem R$ " + Tema.valor(secao.atual.saldo) : "") +
                      ". Digite o saldo de verdade (do extrato do banco ou contado no cofre); a diferença vira um ajuste."
                font.pixelSize: 14
                Layout.fillWidth: true
            }
            Campo { id: real; rotulo: "Saldo de verdade"; prefixo: "R$"; numerico: true; maximo: 14; altura: 52; tamanhoFonte: 22; Layout.fillWidth: true; onConfirmado: conferencia.salvar() }
            TextoErro { text: conferencia.erro }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { text: "Conferir"; icone: "check"; onClicked: conferencia.salvar() }
            }
        }
    }

    PerguntaMotivo { id: motivo; onFeito: secao.carregar() }

    Component.onCompleted: carregar()
}
