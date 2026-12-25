import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Templates as T
import QtQuick.Layouts
import rustinho

// Devolução de uma venda: quais peças voltam (e se vieram com defeito) e
// como o valor volta ao cliente. Com vale-troca dá para trocar na hora.
FocusScope {
    id: tela
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Devolução"
    property string parte: "pecas"
    readonly property var janela: ApplicationWindow.window
    property string vendaId: ""
    property var venda: null
    property var calc: null
    // venda_item_id → { quantidade, defeito }
    property var escolha: ({})
    property string destino: "vale"
    property string resto: "vale"
    property string erro: ""
    property var feita: null
    // FALHA-04: chave desta devolução (a mesma se repetir; nova ao carregar de novo).
    property string chaveDevolucao: Api.novaChave()

    // 016 T081 F1 (dono, 09/12, "nada se perde"): o que a pessoa escolheu fica guardado nos Rascunhos enquanto ela
    // preenche; o "Continuar" dos Rascunhos volta com as peças, o destino e o motivo.
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""
    readonly property bool rascunhoFalhou: rascunho.falhou
    RascunhoDaTela.ComparacaoDaFicha { id: comparacao }
    readonly property bool alterado: {
        if (feita)
            return false
        if (motivo.texto.trim() !== "" || destino !== "vale" || resto !== "vale")
            return true
        for (const id in escolha) {
            const item = escolha[id]
            if (item.defeito || (item.quantidade.trim() !== "" && !comparacao.iguais(item.quantidade, "0", "quantidade")))
                return true
        }
        return false
    }
    function guardarRascunhoAgora(anotar) {
        return rascunho.guardar(anotar)
    }
    RascunhoDaTela {
        id: rascunho
        janela: tela.janela
        tipo: "devolucao"
        ondeDescarta: "devolução"
        desativadoId: tela.trabalhoDesativadoId
        alvo: function () { return tela.vendaId }
        titulo: function () {
            return !tela.venda ? "Devolução"
                               : "Devolução da venda " + tela.venda.numero + " · " + (tela.venda.cliente || "Consumidor")
        }
        retrato: function () {
            return { escolha: tela.escolha, destino: tela.destino, resto: tela.resto, motivo: motivo.texto,
                     chave: tela.chaveDevolucao }
        }
        temOQueGuardar: function () { return tela.alterado }
        chaveOperacao: function () { return tela.chaveDevolucao }
    }
    onEscolhaChanged: rascunho.mudou()
    onDestinoChanged: rascunho.mudou()
    onRestoChanged: rascunho.mudou()
    Connections {
        target: motivo
        function onTextoChanged() { rascunho.mudou() }
    }

    readonly property var motivos: ["Peça errada", "Não serviu no carro", "Veio com defeito", "Desistiu da compra", "Comprou a mais"]

    function carregar() {
        chaveDevolucao = Api.novaChave()
        const r = Api.chamar("devolucao_venda", { id: vendaId })
        if (!r.ok) {
            janela.avisar(r.erro, "erro")
            janela.voltar()
            return
        }
        // T081 F1: a escolha vem antes da venda, para cada linha da lista já nascer com a quantidade anotada.
        if (rascunhoRecuperado && rascunhoRecuperado.estado) {
            const rec = rascunhoRecuperado
            rascunhoRecuperado = null
            rascunho.rascunhoId = rec.resumo ? (rec.resumo.id || "") : ""
            const est = rec.estado
            if (est.escolha && typeof est.escolha === "object")
                escolha = est.escolha
            if (typeof est.destino === "string" && est.destino !== "")
                destino = est.destino
            if (typeof est.resto === "string" && est.resto !== "")
                resto = est.resto
            if (typeof est.motivo === "string")
                motivo.texto = est.motivo
            if (typeof est.chave === "string" && est.chave !== "")
                chaveDevolucao = est.chave
            rascunho.status = rec.resumo && rec.resumo.atualizadoTexto
                              ? "Rascunho retomado (" + rec.resumo.atualizadoTexto + ")" : "Rascunho retomado"
        }
        venda = r.dados
        recalcular()
        // Revisão 11, 2.2.B: o gerente conferindo a devolução de um usuário desativado parte do retrato aberto.
        if (trabalhoDesativadoId !== "")
            rascunho.fixarInicioDesativado()
    }

    function entrada() {
        const itens = []
        for (const id in escolha)
            itens.push({ vendaItemId: id, quantidade: escolha[id].quantidade, defeito: escolha[id].defeito })
        return { vendaId: vendaId, itens: itens, destino: destino, resto: resto, motivo: motivo.texto,
                 trabalhoId: trabalhoDesativadoId || rascunho.rascunhoId }
    }

    function recalcular() {
        const r = Api.chamar("devolucao_calcular", entrada())
        if (r.ok)
            calc = r.dados
        else
            janela.avisar(r.erro, "erro")
    }

    function mudar(id, campo, valor) {
        const e = Object.assign({}, escolha)
        e[id] = Object.assign({ quantidade: "", defeito: false }, e[id] || {})
        e[id][campo] = valor
        escolha = e
        espera.restart()
    }

    function tudo() {
        const e = {}
        for (const it of venda.itens)
            if (it.pode !== "0")
                e[it.vendaItemId] = { quantidade: it.pode, defeito: (escolha[it.vendaItemId] || {}).defeito || false }
        escolha = e
        for (let i = 0; i < lista.count; i++) {
            const l = lista.itemAtIndex(i)
            if (l)
                l.atualizar()
        }
        recalcular()
    }

    function devolver(trocar) {
        erro = ""
        const r = Api.gravar("devolucao_gravar", entrada(), chaveDevolucao)
        if (!r.ok) {
            erro = r.erro
            if (r.campo === "motivo")
                motivo.focar()
            return
        }
        rascunho.concluir()
        // Revisão 11, 3.3: a próxima devolução nesta tela é outro trabalho.
        trabalhoDesativadoId = ""
        feita = r.dados
        feita.trocar = trocar
        if (trocar && feita.valeId) {
            janela.avisar("Devolução feita. O vale-troca já está no Vender.", "ok")
            const vale = feita.valeId
            janela.voltar()
            janela.abrir("TelaVender", { valeId: vale })
            return
        }
        pronto.open()
    }

    function imprimir() {
        const r = JSON.parse(Sistema.imprimir("devolucao", feita.id))
        if (!r.ok)
            janela.avisar(r.erro, "erro")
        else if (r.dados.impresso)
            janela.avisar("Enviado para a impressora.", "ok")
    }

    function aoEsc() {
        rascunho.sair("Descartar a devolução em andamento?", "As peças e o motivo escolhidos ainda não foram devolvidos.")
    }

    Timer { id: espera; interval: 150; onTriggered: tela.recalcular() }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.margem
        anchors.topMargin: Tema.margem - 12
        // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
        anchors.bottomMargin: 0
        spacing: 12

        Cabecalho {
            titulo: tela.venda ? "Devolução da venda " + tela.venda.numero : "Devolução"
            subtitulo: !tela.venda ? "" : [tela.venda.quando, tela.venda.caixa, tela.venda.cliente || "Consumidor", "total R$ " + tela.venda.total].join(" · ")
            Layout.fillWidth: true
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.alterado && rascunho.status !== ""
                text: rascunho.status
                color: rascunho.falhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: 6
            }
            Botao {
                visible: !!tela.venda && tela.venda.situacao === "concluida"
                text: "Devolver tudo"
                tipo: "secundario"
                onClicked: tela.tudo()
            }
        }

        SuperficieCartao {
            visible: !!tela.venda && tela.venda.situacao !== "concluida"
            Layout.fillWidth: true
            radius: Tema.raioCampo
            color: Tema.cartaoDestaque
            implicitHeight: 44
            Text {
                anchors.verticalCenter: parent.verticalCenter
                x: 14
                text: "Esta venda foi cancelada: as peças já voltaram ao estoque."
                color: Tema.vermelho
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: 15
            }
        }

        // Celular: uma parte de cada vez, escolhida nas pílulas.
        Pilulas {
            nome: "O que mostrar"
            visible: Tema.estreito && (true)
            modelo: [{ id: "pecas", nome: "Peças" }, { id: "como", nome: "Como devolver" }]
            atual: tela.parte
            onEscolhido: id => tela.parte = id
        }

        RowLayout {
            spacing: 18
            Layout.fillWidth: true
            Layout.fillHeight: true

            // ---------- Peças da venda ----------
            ColumnLayout {
                visible: !Tema.estreito || tela.parte === "pecas"
                spacing: 8
                Layout.fillWidth: true
                Layout.fillHeight: true
                Rotulo { text: "Quais peças voltam? Digite a quantidade." }
                ListView {
                    ArrastoLista {}
                    id: lista
                    objectName: "listaDaDevolucao"
                    // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
                    // A nota vai no fim da lista (como no Fluxo): fora dela, tomava a faixa de baixo.
                    footer: Column {
                        width: lista.width
                        Item { width: parent.width; height: 8 }
                        Nota {
                            text: "“Com defeito”: a peça não volta para a prateleira (fica anotado no histórico dela, para a garantia com o fornecedor)."
                            font.pixelSize: 12
                            width: parent.width
                        }
                        FolgaDoFim { objectName: "fimDeListaDaDevolucao"; width: parent.width }
                    }
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 6
                    model: tela.venda ? tela.venda.itens : []
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar {}
                    delegate: Rectangle {
                        id: linha
                        required property var modelData
                        required property int index
                        readonly property var it: modelData
                        readonly property bool podeVoltar: it.pode !== "0"
                        readonly property bool escolhida: {
                            const e = tela.escolha[it.vendaItemId]
                            return !!e && e.quantidade !== "" && e.quantidade !== "0"
                        }
                        function atualizar() {
                            const e = tela.escolha[it.vendaItemId]
                            quantidade.texto = e ? e.quantidade : ""
                            defeito.checked = e ? e.defeito : false
                        }
                        width: lista.width
                        implicitHeight: 72
                        radius: Tema.raio
                        // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                        readonly property bool par: (index + 1) % 2 === 0 && !escolhida
                        color: escolhida ? Tema.verde : Tema.faixa(linha.par)
                        palette.window: Tema.superficie(color)
                        readonly property color tintaDevolvida: Tema.apagadoNo(color)
                        Behavior on color { ColorAnimation { duration: 120 } }
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 18
                            anchors.rightMargin: 14
                            spacing: 14
                            ColumnLayout {
                                spacing: 1
                                Layout.fillWidth: true
                                Text {
                                    text: linha.it.descricao
                                    textFormat: Text.PlainText
                                    color: linha.podeVoltar ? Tema.tintaDaFaixa(linha.par) : linha.tintaDevolvida
                                    font.family: Tema.titulo
                                    font.weight: Font.Bold
                                    font.pixelSize: 20
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: ["cód. " + linha.it.codigo, "vendeu " + linha.it.vendido + " " + linha.it.unidade,
                                           linha.it.devolvido ? "já voltou " + linha.it.devolvido : "",
                                           "R$ " + linha.it.valorUnitario + " cada"].filter(x => !!x).join("  ·  ")
                                    textFormat: Text.PlainText
                                    color: linha.podeVoltar ? Tema.tintaSuaveDaFaixa(linha.par) : linha.tintaDevolvida
                                    font.family: Tema.serifa
                                    font.italic: true
                                    font.pixelSize: 13
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                            }
                            Marcar {
                                id: defeito
                                visible: linha.escolhida
                                text: "Com defeito"
                                onToggled: tela.mudar(linha.it.vendaItemId, "defeito", checked)
                            }
                            Text {
                                visible: !linha.podeVoltar
                                text: "já voltou tudo"
                                color: linha.tintaDevolvida
                                font.family: Tema.serifa
                                font.italic: true
                                font.pixelSize: 14
                            }
                            Campo {
                                id: quantidade
                                visible: linha.podeVoltar
                                numerico: true
                                maximo: 10
                                dica: "0"
                                sufixo: linha.it.unidade
                                altura: 44
                                tamanhoFonte: 18
                                Layout.preferredWidth: 130
                                Layout.alignment: Qt.AlignVCenter
                                onEditado: tela.mudar(linha.it.vendaItemId, "quantidade", texto)
                            }
                        }
                        Component.onCompleted: atualizar()
                    }
                }
            }

            // ---------- Valor e como devolver ----------
            Flickable {
                ArrastoLista {}
                objectName: "rolagemDoComo"
                visible: !Tema.estreito || tela.parte === "como"
                Layout.preferredWidth: Tema.estreito ? -1 : 430
                Layout.fillWidth: Tema.estreito
                Layout.fillHeight: true
                // 016 T011 (D20, caso D): a folga do fim depois do conteúdo.
                contentHeight: lado.implicitHeight + Tema.margem
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                FolgaDoFim { objectName: "fimDeRolagemDoComo"; y: lado.implicitHeight }

                ColumnLayout {
                    id: lado
                    width: parent.width
                    spacing: 14

                    Faixa {
                        titulo: "Volta para o cliente"
                        Layout.fillWidth: true
                        Text {
                            text: "R$ " + (tela.calc ? tela.calc.valor : "0,00")
                            textFormat: Text.PlainText
                            color: Tema.tinta
                            font.family: Tema.titulo
                            font.weight: Font.Bold
                            font.pixelSize: 44
                        }
                        Nota {
                            text: "O que o cliente pagou pelas peças, já com o desconto da venda."
                            font.pixelSize: 13
                            Layout.fillWidth: true
                        }
                    }

                    Faixa {
                        titulo: "Como devolver"
                        Layout.fillWidth: true
                        Flow {
                            spacing: 6
                            Layout.fillWidth: true
                            Pilulas {
                                nome: "Como devolver o dinheiro"
                                pequenas: true
                                modelo: [{ id: "vale", nome: "Vale-troca" }, { id: "dinheiro", nome: "Dinheiro" }, { id: "pix", nome: "Pix ou cartão" }]
                                        .concat(tela.venda && tela.venda.crediarioAberto !== "0,00" ? [{ id: "crediario", nome: "Abater do crediário" }] : [])
                                atual: tela.destino
                                onEscolhido: id => {
                                    tela.destino = id
                                    tela.recalcular()
                                }
                            }
                        }
                        Nota {
                            text: ({
                                vale: "Vira crédito para outra compra (é assim a troca). Pode usar de uma vez ou aos poucos.",
                                dinheiro: "Sai da gaveta do caixa aberto.",
                                pix: "Devolvido por Pix ou estornado na maquininha (não mexe na gaveta).",
                                crediario: tela.venda ? "O cliente ainda deve R$ " + tela.venda.crediarioAberto + " desta venda: o valor abate as parcelas." : ""
                            })[tela.destino] || ""
                            font.pixelSize: 13
                            Layout.fillWidth: true
                        }
                        ColumnLayout {
                            visible: !!tela.calc && tela.calc.precisaResto
                            spacing: 6
                            Layout.fillWidth: true
                            Rotulo { text: "E o que o cliente já tinha pago?" }
                            Pilulas {
                                nome: "Como devolver o que o cliente já tinha pago"
                                pequenas: true
                                modelo: [{ id: "vale", nome: "Vale-troca" }, { id: "dinheiro", nome: "Dinheiro" }, { id: "pix", nome: "Pix ou cartão" }]
                                atual: tela.resto
                                onEscolhido: id => {
                                    tela.resto = id
                                    tela.recalcular()
                                }
                            }
                        }
                        Repeater {
                            model: tela.calc && tela.calc.partes.length > 1 ? tela.calc.partes : []
                            delegate: RowLayout {
                                required property var modelData
                                Layout.fillWidth: true
                                Text { text: modelData.nome; textFormat: Text.PlainText; color: Tema.tinta; font.family: Tema.texto; font.pixelSize: 15; Layout.fillWidth: true }
                                Text { text: "R$ " + modelData.valor; textFormat: Text.PlainText; color: Tema.tinta; font.family: Tema.texto; font.weight: Font.Bold; font.pixelSize: 15 }
                            }
                        }
                    }

                    Faixa {
                        titulo: "Motivo"
                        corTitulo: Tema.verdeEscuro
                        Layout.fillWidth: true
                        Campo {
                            id: motivo
                            corretor: "devolucao_gravar"
                            valorEnviado: d => d.motivo
                            dica: "Ex.: peça errada, não serviu no carro"
                            maximo: 200
                            sugestoes: tela.motivos
                            Layout.fillWidth: true
                        }
                        Flow {
                            spacing: 6
                            Layout.fillWidth: true
                            Repeater {
                                model: tela.motivos
                                delegate: Rectangle {
                                    required property var modelData
                                    radius: height / 2
                                    height: 28
                                    width: rotuloMotivo.implicitWidth + 22
                                    color: motivo.texto === modelData ? Tema.tinta : sobreMotivo.hovered ? Tema.vela(0.75) : Tema.vela(0.45)
                                    Text {
                                        id: rotuloMotivo
                                        anchors.centerIn: parent
                                        text: modelData
                                        textFormat: Text.PlainText
                                        color: motivo.texto === modelData ? Tema.claro : Tema.tintaSuave
                                        font.family: Tema.texto
                                        font.pixelSize: 13
                                    }
                                    HoverHandler { id: sobreMotivo; cursorShape: Qt.PointingHandCursor }
                                    PressaoLinha { id: pressaoLinha1 }
                                    TapHandler {
                                        onTapped: p => {
                                            if (!pressaoLinha1.clique(p)) return
                                            motivo.texto = modelData
                                            if (modelData === "Veio com defeito") {
                                                const e = Object.assign({}, tela.escolha)
                                                for (const id in e)
                                                    e[id] = Object.assign({}, e[id], { defeito: true })
                                                tela.escolha = e
                                                for (let i = 0; i < lista.count; i++) {
                                                    const l = lista.itemAtIndex(i)
                                                    if (l)
                                                        l.atualizar()
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    TextoErro {
                        text: tela.erro !== "" ? tela.erro : (tela.calc && tela.calc.erro ? tela.calc.erro : "")
                        Layout.fillWidth: true
                    }

                    Linha {
                        spacing: 10
                        Layout.fillWidth: true
                        Botao {
                            visible: tela.destino === "vale" || (tela.calc && tela.calc.precisaResto && tela.resto === "vale")
                            text: "Trocar agora"
                            tipo: "secundario"
                            enabled: !!tela.calc && tela.calc.itens > 0
                            onClicked: tela.devolver(true)
                        }
                        Item { Layout.fillWidth: true }
                        Botao {
                            text: "Devolver"
                            icone: "check"
                            enabled: !!tela.calc && tela.calc.itens > 0
                            onClicked: tela.devolver(false)
                        }
                    }
                    Nota {
                        visible: tela.destino === "vale"
                        text: "“Trocar agora” devolve e já abre o Vender com o vale-troca, para o cliente levar outra peça."
                        font.pixelSize: 12
                        Layout.fillWidth: true
                    }
                }
            }
        }
    }

    // ---------- Devolução feita ----------
    // A seta, o Esc e o imprimir fecham e voltam para a tela de antes (fim
    // da operação; antes, o "Fechar" fazia isso e o Esc só fechava).
    Painel {
        id: pronto
        soInforma: true
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Devolução feita"
        tamanhoTitulo: 34
        cor: Tema.cartao
        width: Math.min(520, Tema.largura - 24)
        onClosed: tela.janela.voltar()
        contentItem: ColumnLayout {
            spacing: 12
            Nota {
                text: !tela.feita ? "" : tela.feita.valeId ? "Ficou um vale-troca para o cliente. Imprima e entregue o comprovante."
                                                           : "As peças já voltaram ao estoque (menos as com defeito)."
                font.pixelSize: 16
                Layout.fillWidth: true
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao {
                    text: "Imprimir comprovante"
                    icone: "impressora"
                    onClicked: { tela.imprimir(); pronto.close() }
                }
            }
        }
    }

    Component.onCompleted: carregar()
}
