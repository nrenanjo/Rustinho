import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// A pagar: contas da loja (duplicatas das compras, aluguel, energia...).
FocusScope {
    id: secao
    readonly property var janela: ApplicationWindow.window
    property var painel: null
    property string quais: "abertas"
    property var opcoes: ({ formas: [], contas: [], gaveta: null, categorias: [] })
    property bool buscou: false

    function carregar() {
        const o = Api.chamar("pagar_formas")
        if (o.ok)
            opcoes = o.dados
        const r = Api.chamar("pagar_painel", { texto: busca.texto, quais: quais })
        if (r.ok)
            painel = r.dados
        else
            janela.avisar(r.erro, "erro")
        buscou = true
    }

    function lancar() {
        lancamento.abrirCom()
    }

    function aoEsc() {
        if (busca.texto !== "") {
            busca.texto = ""
            carregar()
            return true
        }
        return false
    }

    function nomesCategorias() {
        return ["Sem categoria"].concat(opcoes.categorias.filter(c => c.tipo === "despesa").map(c => c.nome))
    }
    function idCategoria(indice) {
        const lista = opcoes.categorias.filter(c => c.tipo === "despesa")
        return indice > 0 ? lista[indice - 1].id : ""
    }
    function indiceCategoria(id) {
        const lista = opcoes.categorias.filter(c => c.tipo === "despesa")
        return lista.findIndex(c => c.id === id) + 1
    }
    function hoje() {
        return Qt.formatDate(new Date(), "dd/MM/yyyy")
    }

    Timer { id: espera; interval: 200; onTriggered: secao.carregar() }

    implicitHeight: corpoPagar.implicitHeight

    ColumnLayout {
        id: corpoPagar
        anchors.fill: parent
        spacing: Tema.baixo ? 8 : 12

        Linha {
            // T042: por cima da linha da barra de pesquisa logo abaixo: o halo da barra passa atrás, não por cima.
            z: 1
            colunasEstreito: 2
            spacing: Tema.baixo ? 8 : 12
            Layout.fillWidth: true
            CartaoNumero {
                rotulo: "Total a pagar"
                valor: secao.painel ? secao.painel.total : ""
            }
            CartaoNumero {
                rotulo: "Vencido"
                valor: secao.painel ? secao.painel.vencido : ""
                cor: Tema.cartaoDestaque
                corValor: secao.painel && secao.painel.vencido !== "0,00" ? Tema.vermelho : Tema.tinta
            }
            CartaoNumero {
                rotulo: "Vence hoje"
                valor: secao.painel ? secao.painel.venceHoje : ""
            }
            CartaoNumero {
                rotulo: "Próximos 7 dias"
                valor: secao.painel ? secao.painel.vence7Dias : ""
                corValor: Tema.verdeEscuro
            }
        }

        // T056 (pedido do proprietário, 20/11/2026, com Orçamentos como
        // referência): os filtros numa linha própria, com Categorias à direita
        // (fora da busca); embaixo, a busca na largura toda.
        Flow {
            // T042: por cima da barra de pesquisa logo abaixo: o halo da barra passa atrás dos filtros.
            z: 1
            spacing: Tema.largura < 420 ? 8 : 14
            Layout.fillWidth: true
            Pilulas {
                nome: "Quais contas mostrar"
                pequenas: true
                modelo: [{ id: "abertas", nome: "Em aberto" }, { id: "pagas", nome: "Pagas" }, { id: "todas", nome: "Todas" }]
                atual: secao.quais
                onEscolhido: id => {
                    secao.quais = id
                    secao.carregar()
                }
            }
            Botao {
                text: "Categorias"
                tipo: "discreto"
                onClicked: categorias.abrirCom()
            }
        }
        Campo {
            id: busca
            icone: "busca"
            altura: 46
            tamanhoFonte: 16
            dica: "Procurar: descrição, fornecedor, nota ou categoria"
            Layout.fillWidth: true
            onEditado: espera.restart()
        }

        ListView {
            ArrastoLista {}
            id: lista
            objectName: "listaAPagar"
            // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
            footer: FolgaDoFim { objectName: "fimDeListaAPagar" }
            Layout.fillWidth: true
            Layout.fillHeight: true
            // Pelo menos uma conta inteira à vista (97) e o começo da seguinte: faltando altura, quem rola é a tela (TelaFinanceiro).
            Layout.minimumHeight: Tema.baixo ? 160 : 110
            clip: true
            spacing: 6
            model: secao.painel ? secao.painel.parcelas : []
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            LugarDaLista { id: lugar; lista: lista; comTab: false }
            EmDia {
                ativo: secao.visible
                comando: "pagar_painel"
                acao: "financeiro"
                dados: ({ texto: busca.texto, quais: secao.quais })
                mostrado: secao.painel
                lista: lista
                esperar: espera.running
                onMudou: lugar.refazer(() => secao.carregar())
            }
            delegate: LinhaContaPagar {
                required property var modelData
                required property int index
                width: lista.width
                item: modelData
                indice: index
                onAbrir: ficha.abrirCom(modelData.id)
                onPagar: pagamento.abrirCom(modelData)
            }
            ColumnLayout {
                // VIS33-09 (7.2): no celular, logo abaixo dos filtros (no meio da
                // lista, que lá é baixa, ficava por baixo deles).
                anchors.centerIn: Tema.estreito ? undefined : parent
                anchors.top: Tema.estreito ? parent.top : undefined
                anchors.topMargin: Tema.estreito ? 12 : 0
                anchors.horizontalCenter: Tema.estreito ? parent.horizontalCenter : undefined
                width: Math.min(parent.width - 40, 620)
                visible: secao.buscou && lista.count === 0
                spacing: 8
                Titulo {
                    text: busca.texto !== "" ? "Nada encontrado" : secao.quais === "abertas" ? "Nenhuma conta em aberto" : "Nada por aqui"
                    font.pixelSize: Tema.estreito ? 24 : 30
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
                Nota {
                    visible: secao.quais === "abertas" && busca.texto === ""
                    text: "As duplicatas das notas de compra entram sozinhas ao lançar a compra. Aluguel, energia e o resto: “Lançar conta”."
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
            }
        }
    }

    // ---------- Lançar conta ----------
    Painel {
        id: lancamento
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Lançar conta a pagar"
        tamanhoTitulo: 32
        property string chave: ""
        property string fornecedor: ""
        property var achados: []
        property var previa: []
        property string erro: ""
        width: Math.min(620, Tema.largura - 24)

        function abrirCom() {
            chave = Api.novaChave()
            erro = ""
            fornecedor = ""
            campoFornecedor.texto = ""
            achados = []
            lDescricao.texto = ""
            lCategoria.indice = 0
            lDocumento.texto = ""
            lValor.texto = ""
            lParcelas.texto = "1"
            lVencimento.texto = ""
            lCompetencia.texto = ""
            previa = []
            if (opened)
                janela.rolarSuave(rolagemLancamento, 0)
            else
                rolagemLancamento.contentY = 0
            open()
            lDescricao.focar()
        }
        function entrada() {
            return { fornecedorId: fornecedor, categoriaId: secao.idCategoria(lCategoria.indice), descricao: lDescricao.texto,
                     documento: lDocumento.texto, valor: lValor.texto, parcelas: parseInt(lParcelas.texto) || 1,
                     primeiroVencimento: lVencimento.texto, competencia: lCompetencia.texto }
        }
        function atualizar() {
            const r = Api.chamar("pagar_previa", entrada())
            previa = r.ok ? r.dados : []
            erro = r.ok ? "" : r.erro
        }
        function buscarFornecedor() {
            fornecedor = ""
            const t = campoFornecedor.texto.trim()
            if (t.length < 2) {
                achados = []
                return
            }
            const r = Api.chamar("pessoas_buscar", { texto: t, papel: "fornecedor", inativos: false, limite: 6 })
            achados = r.ok ? r.dados.itens : []
        }
        function salvar() {
            secao.janela.chamarGerente("pagar_lancar", entrada(), r => {
                if (!r.ok) {
                    erro = r.erro
                    return
                }
                close()
                janela.avisar(r.dados.length > 1 ? r.dados.length + " parcelas lançadas." : "Conta lançada.", "ok")
                secao.carregar()
            }, lancamento.chave)
        }

        Timer { id: esperaFornecedor; interval: 200; onTriggered: lancamento.buscarFornecedor() }

        contentItem: ColumnLayout {
            spacing: 12
            // T040 (BUG-20261117-DXN3, padrão H06, o mesmo da janelinha de receber): o miolo rola quando a janelinha
            // não cabe na janela (celular, celular deitado, muitas parcelas na prévia); a mensagem e o botão Lançar
            // ficam sempre à vista, embaixo. Antes, o Lançar ficava abaixo da borda, sem rolagem que o trouxesse.
            Flickable {
                ArrastoLista {}
                id: rolagemLancamento
                // A área que rola corta o que passa dela: vai até onde chegam o anel dos campos e a sombra das pílulas.
                readonly property real folga: Tema.sombraLeve.desfoque
                Layout.leftMargin: -folga
                Layout.rightMargin: -folga
                // A geometria do miolo para os roteiros (GEO:rolagemDoLancamento).
                objectName: "rolagemDoLancamento"
                clip: true
                contentWidth: width
                contentHeight: mioloLancamento.implicitHeight
                implicitWidth: mioloLancamento.implicitWidth + 2 * folga
                implicitHeight: mioloLancamento.implicitHeight
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumHeight: Math.min(mioloLancamento.implicitHeight, 120)

                ColumnLayout {
                    id: mioloLancamento
                    x: rolagemLancamento.folga
                    width: rolagemLancamento.width - 2 * rolagemLancamento.folga
                    spacing: 12
                    Campo {
                        id: lDescricao
                        corretor: "pagar_lancar"
                        valorEnviado: d => d.descricao
                        rotulo: "Do que é"
                        dica: "Ex.: aluguel de outubro, energia, boleto da distribuidora"
                        maximo: 80
                        Layout.fillWidth: true
                        onConfirmado: lValor.focar()
                    }
                    Linha {
                        spacing: 12
                        Layout.fillWidth: true
                        Selecao {
                            id: lCategoria
                            rotulo: "Categoria"
                            modelo: secao.nomesCategorias()
                            Layout.fillWidth: true
                        }
                        Campo {
                            id: lDocumento
                            rotulo: "Nº da nota ou boleto"
                            dica: "opcional"
                            maximo: 40
                            Layout.preferredWidth: 200
                        }
                    }
                    Campo {
                        id: campoFornecedor
                        rotulo: "Fornecedor (opcional)"
                        dica: "Nome ou CNPJ"
                        Layout.fillWidth: true
                        onEditado: esperaFornecedor.restart()
                        onConfirmado: {
                            // T068 (AUD-L-2, o mesmo defeito do bug 22): o Enter dado dentro da espera (o leitor
                            // ou a digitação rápida) agia sobre a lista de antes. Agora a busca do texto atual sai
                            // na hora, nada é escolhido e a pessoa escolhe na lista; o texto fica selecionado.
                            if (esperaFornecedor.running) {
                                esperaFornecedor.stop()
                                lancamento.buscarFornecedor()
                                campoFornecedor.focar()
                                return
                            }
                            if (lancamento.achados.length > 0)
                                linhasFornecedor.itemAt(0).escolher()
                        }
                    }
                    Repeater {
                        id: linhasFornecedor
                        model: lancamento.fornecedor ? [] : lancamento.achados
                        delegate: Rectangle {
                            required property var modelData
                            function escolher() {
                                lancamento.fornecedor = modelData.id
                                campoFornecedor.texto = modelData.nome
                                lancamento.achados = []
                                lValor.focar()
                            }
                            Layout.fillWidth: true
                            radius: Tema.raioCampo
                            color: sobreF.hovered ? Tema.azul : Tema.vela(0.5)
                            implicitHeight: 36
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                x: 12
                                text: modelData.nome + (modelData.documento ? "  ·  " + Tema.sigilo(modelData.documento) : "")
                                textFormat: Text.PlainText
                                color: Tema.tinta
                                font.family: Tema.texto
                                font.pixelSize: 15
                            }
                            HoverHandler { id: sobreF; cursorShape: Qt.PointingHandCursor }
                            PressaoLinha { id: pressaoLinha1 }
                            TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) parent.escolher() } }
                        }
                    }
                    Linha {
                        spacing: 12
                        Layout.fillWidth: true
                        Campo {
                            id: lValor
                            rotulo: "Valor total"
                            prefixo: "R$"
                            numerico: true
                            maximo: 14
                            Layout.fillWidth: true
                            onEditado: lancamento.atualizar()
                        }
                        Campo {
                            id: lParcelas
                            rotulo: "Parcelas"
                            sufixo: "×"
                            numerico: true
                            maximo: 2
                            Layout.preferredWidth: 110
                            onEditado: lancamento.atualizar()
                        }
                        Campo {
                            id: lVencimento
                            rotulo: "Vencimento"
                            dica: "Vazio: hoje"
                            maximo: 10
                            Layout.preferredWidth: 160
                            onEditado: lancamento.atualizar()
                            onConfirmado: lCompetencia.focar()
                        }
                        Campo {
                            id: lCompetencia
                            rotulo: "Mês de referência"
                            dica: "mm/aaaa"
                            maximo: 7
                            Layout.preferredWidth: 150
                            onConfirmado: lancamento.salvar()
                        }
                    }
                    Nota {
                        text: "Mês de referência: o mês a que a conta se refere (o aluguel de outubro pago em novembro é de 10/aaaa). Vazio: o mês do vencimento. Serve para o resultado (DRE) do Painel."
                        font.pixelSize: 13
                        Layout.fillWidth: true
                    }
                    Flow {
                        spacing: 14
                        visible: lancamento.previa.length > 1
                        Layout.fillWidth: true
                        Repeater {
                            model: lancamento.previa
                            delegate: Text {
                                required property var modelData
                                text: modelData.numero + "ª  " + modelData.vencimento + "  R$ " + modelData.valor
                                textFormat: Text.PlainText
                                color: Tema.tintaSuave
                                font.family: Tema.texto
                                font.pixelSize: 14
                            }
                        }
                    }
                }
            }
            TextoErro { text: lancamento.erro }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { text: "Lançar"; icone: "check"; onClicked: lancamento.salvar() }
            }
        }
        onClosed: busca.focar()
    }

    // ---------- Pagar ----------
    Painel {
        id: pagamento
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: pagamento.conta ? "Pagar " + pagamento.conta.descricao : ""
        property string chave: ""
        property var conta: null
        property string forma: "boleto"
        property string erro: ""
        // ids na mesma ordem da Selecao "De onde sai"
        property var origens: []
        width: Math.min(700, Tema.largura - 24)

        function abrirCom(c) {
            chave = Api.novaChave()
            conta = c
            erro = ""
            const lista = []
            const nomes = []
            if (secao.opcoes.gaveta) {
                lista.push("gaveta")
                nomes.push("Gaveta do " + secao.opcoes.gaveta + " (dinheiro)")
            }
            for (const ct of secao.opcoes.contas) {
                lista.push(ct.id)
                nomes.push(ct.nome + "  ·  saldo R$ " + ct.saldo)
            }
            origens = lista
            pOrigem.modelo = nomes
            escolherForma("boleto")
            pValor.texto = c.saldo
            pJuros.texto = ""
            pDesconto.texto = ""
            pData.texto = secao.hoje()
            pCheque.texto = ""
            open()
            pValor.focar()
        }
        function escolherForma(f) {
            forma = f
            erro = ""
            // dinheiro: gaveta (se aberta) ou Caixa geral; o resto: o primeiro banco
            let alvo = -1
            if (f === "dinheiro")
                alvo = origens.indexOf("gaveta") >= 0 ? origens.indexOf("gaveta") : origens.indexOf("caixa-geral")
            else {
                const banco = secao.opcoes.contas.find(c => c.tipo === "banco")
                alvo = banco ? origens.indexOf(banco.id) : origens.indexOf("caixa-geral")
            }
            if (alvo >= 0)
                pOrigem.indice = alvo
            if (f === "cheque")
                pCheque.focar()
        }
        // ARQ-09 (dev.3.3, 2.2): o total pela leitura do núcleo ("1.5" = 1,50;
        // a tela lia 15). Número inválido não vira 0: o total fica "—".
        readonly property string total: {
            const r = Api.chamar("numero_somar", { tipo: "dinheiro", somar: [pValor.texto, pJuros.texto], subtrair: [pDesconto.texto] })
            return r.ok ? r.dados.texto : "—"
        }
        function concluir() {
            secao.janela.chamarGerente("pagar_pagar", {
                contaId: conta.id, valor: pValor.texto, juros: pJuros.texto, desconto: pDesconto.texto, data: pData.texto,
                forma: forma, origem: origens[pOrigem.indice] || "", chequeNumero: pCheque.texto
            }, r => {
                if (!r.ok) {
                    erro = r.erro
                    // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                    secao.janela.oferecerReferencia(r, pagamento)
                    return
                }
                close()
                janela.avisar("Pago R$ " + total + ".", "ok")
                secao.carregar()
                ficha.recarregar()
            }, pagamento.chave)
        }

        contentItem: ColumnLayout {
            spacing: 12
            Nota {
                text: pagamento.conta ? "Falta R$ " + pagamento.conta.saldo + "  ·  vence " + pagamento.conta.vencimento
                                        + (pagamento.conta.diasAtraso > 0 ? " (" + pagamento.conta.diasAtraso + " dias de atraso)" : "") : ""
                font.pixelSize: 15
                Layout.fillWidth: true
            }
            Flow {
                spacing: 8
                Layout.fillWidth: true
                Repeater {
                    model: secao.opcoes.formas
                    delegate: Botao {
                        required property var modelData
                        text: modelData.nome
                        tipo: pagamento.forma === modelData.forma ? "principal" : "secundario"
                        pequeno: true
                        onClicked: pagamento.escolherForma(modelData.forma)
                    }
                }
            }
            Linha {
                spacing: 12
                Layout.fillWidth: true
                Campo {
                    id: pValor
                    rotulo: "Valor (da conta)"
                    prefixo: "R$"
                    numerico: true
                    maximo: 14
                    Layout.fillWidth: true
                    onConfirmado: pagamento.concluir()
                }
                Campo {
                    id: pJuros
                    rotulo: "Juros e multa"
                    prefixo: "R$"
                    numerico: true
                    maximo: 12
                    Layout.preferredWidth: 150
                }
                Campo {
                    id: pDesconto
                    rotulo: "Desconto"
                    prefixo: "R$"
                    numerico: true
                    maximo: 12
                    Layout.preferredWidth: 150
                }
            }
            Linha {
                spacing: 12
                Layout.fillWidth: true
                Selecao {
                    id: pOrigem
                    rotulo: "De onde sai o dinheiro"
                    Layout.fillWidth: true
                }
                Campo {
                    id: pData
                    rotulo: pagamento.forma === "cheque" ? "Bom para" : "Data"
                    maximo: 10
                    Layout.preferredWidth: 150
                }
                Campo {
                    id: pCheque
                    visible: pagamento.forma === "cheque"
                    rotulo: "Nº do cheque"
                    maximo: 20
                    Layout.preferredWidth: 130
                }
            }
            Text {
                text: "Sai R$ " + pagamento.total
                textFormat: Text.PlainText
                color: Tema.tinta
                font.family: Tema.texto
                font.weight: Font.Bold
                font.pixelSize: 26
                Layout.fillWidth: true
            }
            TextoErro { text: pagamento.erro }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { text: "Pagar"; icone: "check"; atalho: "Enter"; onClicked: pagamento.concluir() }
            }
        }
        onClosed: busca.focar()
    }

    // 10b (C8, dev3.3): outra seção (Comissões) pede a ficha de uma conta;
    // aoFechar roda quando a ficha fecha (a volta para lá).
    function abrirConta(id, aoFechar) {
        ficha.aoFechar = aoFechar || null
        ficha.abrirCom(id)
    }

    // ---------- Ficha da conta ----------
    Painel {
        id: ficha
        soInforma: true
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: ficha.p ? ficha.p.descricao : ""
        property string contaId: ""
        property var dados: null
        property var aoFechar: null
        width: Math.min(660, Tema.largura - 24)

        function abrirCom(id) {
            contaId = id
            recarregar()
            open()
        }
        function recarregar() {
            if (!contaId)
                return
            const r = Api.chamar("pagar_ficha", { id: contaId })
            if (r.ok)
                dados = r.dados
        }
        readonly property var p: dados ? dados.parcela : null
        readonly property bool aberta: !!p && p.situacao !== "paga" && p.situacao !== "cancelada"

        contentItem: ColumnLayout {
            spacing: 10
            Nota {
                text: !ficha.p ? "" : [ficha.p.fornecedor, ficha.p.categoria, ficha.p.documento ? "doc. " + ficha.p.documento : "",
                                       ficha.p.parcela !== "1/1" ? "parcela " + ficha.p.parcela : "",
                                       ficha.p.competencia ? "referente a " + ficha.p.competencia : ""].filter(x => !!x).join("  ·  ")
                visible: text !== ""
                font.pixelSize: 15
                Layout.fillWidth: true
            }
            RowLayout {
                spacing: 12
                Layout.fillWidth: true
                CartaoNumero { rotulo: "Vencimento"; prefixo: ""; valor: ficha.p ? ficha.p.vencimento : "" }
                CartaoNumero { rotulo: "Valor"; valor: ficha.p ? ficha.p.valor : "" }
                CartaoNumero {
                    rotulo: ficha.aberta ? "Falta" : "Pago"
                    valor: ficha.p ? (ficha.aberta ? ficha.p.saldo : ficha.p.pago) : ""
                    cor: ficha.aberta ? Tema.cartaoDestaque : Tema.cartao
                    corValor: ficha.aberta ? Tema.vermelho : Tema.verdeEscuro
                }
            }
            Nota {
                visible: !!ficha.p && ficha.p.observacoes !== ""
                text: ficha.p ? ficha.p.observacoes : ""
                font.pixelSize: 14
                Layout.fillWidth: true
            }
            Nota {
                visible: !!ficha.dados && ficha.dados.motivoCancelamento !== ""
                text: ficha.dados ? "Tirada: " + ficha.dados.motivoCancelamento : ""
                color: Tema.vermelho
                font.pixelSize: 14
                Layout.fillWidth: true
            }
            Rotulo { text: "Pagamentos"; visible: !!ficha.dados && ficha.dados.pagamentos.length > 0; Layout.topMargin: 6 }
            Repeater {
                model: ficha.dados ? ficha.dados.pagamentos : []
                delegate: Rectangle {
                    id: faixaDaLista
                    required property int index
                    required property var modelData
                    Layout.fillWidth: true
                    radius: Tema.raioCampo
                    // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                    readonly property bool par: (index + 1) % 2 === 0
                    color: Tema.faixa(faixaDaLista.par)
                    palette.window: Tema.superficie(color)
                    implicitHeight: 46
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 14
                        anchors.rightMargin: 8
                        spacing: 12
                        Text {
                            text: [modelData.data, modelData.forma + (modelData.chequeNumero ? " nº " + modelData.chequeNumero : ""),
                                   modelData.origem, modelData.usuario,
                                   modelData.juros !== "0,00" ? "juros R$ " + modelData.juros : "",
                                   modelData.desconto !== "0,00" ? "desconto R$ " + modelData.desconto : "",
                                   modelData.estornado ? "ESTORNADO: " + modelData.motivoEstorno : ""].filter(x => !!x).join("  ·  ")
                            textFormat: Text.PlainText
                            color: Tema.tintaSuaveDaFaixa(faixaDaLista.par)
                            font.family: Tema.texto
                            font.pixelSize: 13
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                        Text {
                            text: "R$ " + modelData.total
                            textFormat: Text.PlainText
                            color: Tema.tintaDaFaixa(faixaDaLista.par)
                            font.family: Tema.texto
                            font.weight: Font.Bold
                            font.pixelSize: 15
                            font.strikeout: modelData.estornado
                        }
                        Botao {
                            visible: !modelData.estornado
                            text: "Estornar"
                            tipo: "discreto"
                            altura: 32
                            // D-09: a senha da consulta do Financeiro não vale para estornar.
                            onClicked: motivo.perguntar("Estornar o pagamento?",
                                "R$ " + modelData.total + " de " + modelData.data + ". A conta volta a ficar em aberto.",
                                "Estornar", (m, pronto) => secao.janela.chamarGerente("pagamento_estornar", { id: modelData.id, motivo: m }, pronto))
                        }
                    }
                }
            }
            Linha {
                Layout.topMargin: 8
                spacing: 10
                Layout.fillWidth: true
                Botao {
                    visible: ficha.aberta && !!ficha.dados && ficha.dados.pagamentos.every(x => x.estornado)
                    text: "Tirar"
                    tipo: "discreto"
                    onClicked: motivo.perguntar("Tirar esta conta?", ficha.p.descricao + " · R$ " + ficha.p.valor,
                                                "Tirar", (m, pronto) => secao.janela.chamarGerente("pagar_cancelar", { id: ficha.contaId, motivo: m }, pronto))
                }
                Botao {
                    visible: ficha.aberta
                    text: "Corrigir"
                    tipo: "discreto"
                    icone: "lapis"
                    onClicked: correcao.abrirCom(ficha.p)
                }
                Botao {
                    visible: !!ficha.p && ficha.p.compraId !== ""
                    text: "Ver a compra"
                    tipo: "discreto"
                    onClicked: {
                        ficha.close()
                        janela.abrir("TelaCompra", { compraId: ficha.p.compraId })
                    }
                }
                Item { Layout.fillWidth: true }
                Botao {
                    visible: ficha.aberta
                    text: "Pagar"
                    icone: "check"
                    onClicked: pagamento.abrirCom(ficha.p)
                }
            }
        }
        // 10b (C8): a ficha foi aberta por outra seção (Comissões): ao fechar, volta para lá.
        onClosed: {
            // A-1 da revisão: fechada pela guia do caso 7 (vai reabrir na volta), não é a volta do 10b.
            if (secao.janela && secao.janela.fechandoParaGuia)
                return
            const f = aoFechar
            aoFechar = null
            if (f)
                f()
        }
    }

    // ---------- Corrigir ----------
    Painel {
        id: correcao
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Corrigir a conta"
        property string contaId: ""
        property string erro: ""
        width: Math.min(600, Tema.largura - 24)
        function abrirCom(p) {
            contaId = p.id
            erro = ""
            cDescricao.texto = p.descricao
            cCategoria.indice = secao.indiceCategoria(p.categoriaId)
            cDocumento.texto = p.documento
            cValor.texto = p.valor
            cVencimento.texto = p.vencimento
            cCompetencia.texto = p.competencia || ""
            cObs.texto = p.observacoes
            open()
            cVencimento.focar()
        }
        function salvar() {
            secao.janela.chamarGerente("pagar_alterar", { id: contaId, descricao: cDescricao.texto, categoriaId: secao.idCategoria(cCategoria.indice),
                                                    documento: cDocumento.texto, valor: cValor.texto, vencimento: cVencimento.texto,
                                                    competencia: cCompetencia.texto, observacoes: cObs.texto }, r => {
                if (!r.ok) {
                    erro = r.erro
                    // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                    secao.janela.oferecerReferencia(r, correcao)
                    return
                }
                close()
                ficha.dados = r.dados
                secao.carregar()
            })
        }
        contentItem: ColumnLayout {
            spacing: 12
            Campo { id: cDescricao; corretor: "pagar_alterar"; valorEnviado: d => d.descricao; rotulo: "Do que é"; maximo: 80; Layout.fillWidth: true }
            RowLayout {
                spacing: 12
                Layout.fillWidth: true
                Selecao { id: cCategoria; rotulo: "Categoria"; modelo: secao.nomesCategorias(); Layout.fillWidth: true }
                Campo { id: cDocumento; rotulo: "Nº da nota ou boleto"; maximo: 40; Layout.preferredWidth: 200 }
            }
            RowLayout {
                spacing: 12
                Layout.fillWidth: true
                Campo { id: cValor; rotulo: "Valor"; prefixo: "R$"; numerico: true; maximo: 14; Layout.fillWidth: true }
                Campo { id: cVencimento; rotulo: "Vencimento"; maximo: 10; Layout.preferredWidth: 160; onConfirmado: correcao.salvar() }
                Campo { id: cCompetencia; rotulo: "Mês de referência"; dica: "mm/aaaa"; maximo: 7; Layout.preferredWidth: 150; onConfirmado: correcao.salvar() }
            }
            Campo { id: cObs; corretor: "pagar_alterar"; valorEnviado: d => d.observacoes; rotulo: "Observações"; maximo: 300; Layout.fillWidth: true }
            TextoErro { text: correcao.erro }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { text: "Salvar"; icone: "check"; onClicked: correcao.salvar() }
            }
        }
    }

    // ---------- Categorias ----------
    Painel {
        id: categorias
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Categorias"
        // FALHA-04: chave da categoria nova (renovada ao abrir e depois de criar).
        property string chaveNova: ""
        property var itens: []
        property string erro: ""
        width: Math.min(560, Tema.largura - 24)
        function abrirCom() {
            chaveNova = Api.novaChave()
            erro = ""
            nova.texto = ""
            recarregar()
            open()
            nova.focar()
        }
        function recarregar() {
            const r = Api.chamar("categorias", { quais: "todas" })
            if (r.ok)
                itens = r.dados.filter(c => c.tipo === "despesa")
        }
        // depois(): só quando gravou (a senha do gerente pode ser pedida antes).
        function salvar(c, nome, ativo, depois) {
            secao.janela.chamarGerente("categoria_salvar", { id: c ? c.id : "", nome: nome, tipo: "despesa", ativo: ativo }, r => {
                erro = r.ok ? "" : r.erro
                if (r.ok) {
                    if (!c)
                        categorias.chaveNova = Api.novaChave()
                    recarregar()
                    secao.carregar()
                    if (depois)
                        depois()
                }
            }, c ? undefined : categorias.chaveNova)
        }
        contentItem: ColumnLayout {
            spacing: 10
            Nota {
                text: "Para saber para onde vai o dinheiro. Mude o nome à vontade; desmarque as que não usa."
                font.pixelSize: 14
                Layout.fillWidth: true
            }
            ListView {
                ArrastoLista {}
                id: listaCat
                Layout.fillWidth: true
                Layout.preferredHeight: Math.min(contentHeight, 380)
                clip: true
                spacing: 4
                model: categorias.itens
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                delegate: Linha {
                    required property var modelData
                    width: listaCat.width - 12
                    spacing: 10
                    Marcar {
                        checked: modelData.ativo
                        onToggled: categorias.salvar(modelData, nomeCat.texto, checked)
                    }
                    Campo {
                        id: nomeCat
                        corretor: "categoria_salvar"
                        valorEnviado: d => d.id === modelData.id && d.nome
                        texto: modelData.nome
                        maximo: 40
                        altura: 36
                        Layout.fillWidth: true
                        onSaiu: if (texto !== modelData.nome) categorias.salvar(modelData, texto, modelData.ativo)
                        onConfirmado: if (texto !== modelData.nome) categorias.salvar(modelData, texto, modelData.ativo)
                    }
                }
            }
            Linha {
                spacing: 10
                Layout.fillWidth: true
                Campo {
                    id: nova
                    corretor: "categoria_salvar"
                    valorEnviado: d => d.id === "" && d.nome
                    dica: "Nova categoria"
                    maximo: 40
                    Layout.fillWidth: true
                    onConfirmado: categorias.salvar(null, texto, true, () => texto = "")
                }
                Botao {
                    text: "Criar"
                    icone: "mais"
                    tipo: "secundario"
                    onClicked: categorias.salvar(null, nova.texto, true, () => nova.texto = "")
                }
            }
            TextoErro { text: categorias.erro }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                Botao { text: "Pronto"; onClicked: categorias.close() }
            }
        }
        onClosed: busca.focar()
    }

    PerguntaMotivo {
        id: motivo
        onFeito: {
            secao.carregar()
            ficha.recarregar()
        }
    }

    Component.onCompleted: {
        carregar()
        busca.focar()
    }
}
