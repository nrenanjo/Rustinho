import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// A pagar: contas da loja (duplicatas das compras, aluguel, energia...).
FocusScope {
    id: secao
    readonly property var daLoja: ServicosDaTela.estado
    property var painel: null
    readonly property bool coberto: Tema.ocultarGrupo("financeiro")
    onCobertoChanged: {
        if (!visible || !painel)
            return
        // O resultado anterior pode ter vindo apenas do documento.
        if (busca.texto.trim()) {
            // Os totais continuam presentes, protegidos pelo olho. Remover
            // o painel inteiro mudaria o contexto e dispararia outra busca.
            painel = Object.assign({}, painel, {parcelas: []})
            Qt.callLater(() => { if (secao.visible) secao.carregar(true) })
        }
        if (lancamento.visible && !lancamento.fornecedor) {
            lancamento.achados = []
            esperaFornecedor.restart()
        }
    }
    property string quais: "abertas"
    property var opcoes: ({ formas: [], contas: [], gaveta: null, categorias: [] })
    property bool buscou: false
    property var buscasDaTela: null
    function retomarCategorias(aberto, outroId) { categorias.abrirCom(aberto, outroId) }
    function retomarBuscas(memoria, comDestino, buscaInicial) {
        const antes = quais
        if (buscaInicial)
            quais = "todas"
        else if (!comDestino)
            quais = memoria.ultima("pagar", ["abertas", "pagas", "todas"], quais)
        buscasDaTela = memoria
        if (memoria.mostrar(busca, "pagar", quais, comDestino, "", buscaInicial) || antes !== quais)
            carregar(true)
    }
    onQuaisChanged: {
        if (buscasDaTela) {
            espera.stop()
            buscasDaTela.mostrar(busca, "pagar", quais)
        }
    }
    property bool equipe: false
    readonly property var creditos: painel?.creditos || []

    function avisoCredito(c) {
        return c.fornecedor + "  ·  R$ " + Tema.valor(c.valor, "financeiro") + " de crédito do cheque nº " + c.numero
    }

    function mostrarComissoes() {
        if (equipe) {
            Api.chamar("gerente_encerrar", {acoes:["financeiro_comissoes"],soConsultas:true})
            carregar()
        } else {
            ServicosDaTela.comGerente("financeiro_comissoes", carregar)
        }
    }

    function protegerFichas(geral, semRenovar) {
        // Só fecha o que deixou de ser permitido. Uma conta comum em edição continua aberta.
        const bloqueada = id => id && (!geral || !Api.chamar("pagar_ficha", {id:id, semRenovar:semRenovar}).ok)
        if (!geral && lancamento.visible) {
            lCategoria.limparEscolha()
            esperaFornecedor.stop()
            lancamento.suspenso = true
            if (guardaLancamento.gravarCampos(false))
                lancamento.close()
            else
                guardaLancamento.acessoEncerrado = true
            ServicosDaTela.avisar("A consulta terminou. Para continuar, toque em Lançar conta.", "info")
        }
        if (pagamento.conta && bloqueada(pagamento.conta.id)) {
            pOrigem.limparEscolha()
            pagamento.close()
            pOrigem.modelo = []
            pagamento.conta = null
            pagamento.disponiveis = []
            pagamento.locais = []
            pagamento.origens = []
            pagamento.origemEscolhida = false
            pObs.texto = ""
            pCredito.texto = ""
            pagamento.chave = pagamento.erro = ""
            pValor.texto = pJuros.texto = pDesconto.texto = pCheque.texto = pData.texto = ""
        }
        if (bloqueada(correcao.contaId)) {
            cCategoria.limparEscolha()
            if (!guardaCorrecao.gravarCampos(false))
                guardaCorrecao.acessoEncerrado = true
            else {
                correcao.close()
                correcao.categoriasDaFicha = []
                correcao.contaId = correcao.erro = ""
                cDescricao.texto = cValor.texto = cDocumento.texto = cVencimento.texto = cCompetencia.texto = cObs.texto = ""
            }
        }
        if (bloqueada(ficha.contaId)) {
            if (motivo.visible && motivo.guardaDoPainel && !motivo.guardaDoPainel.gravarCampos(false))
                motivo.guardaDoPainel.acessoEncerrado = true
            else
                motivo.close()
            motivo.mensagem = motivo.erro = ""
            motivo.acao = null
            ficha.aoFechar = null
            ficha.close()
            ficha.dados = null
            ficha.contaId = ""
        }
    }

    ConferirConsulta {
        proteger: [secao, lancamento, pagamento, correcao, ficha, motivo,
                   lCategoria.janelaDeEscolha, pOrigem.janelaDeEscolha, cCategoria.janelaDeEscolha]
        // Uma falha na lista não encerra as fichas que foram consultadas separadamente.
        running: ServicosDaTela.disponivel && (!!secao.painel || !!ficha.contaId
                 || lancamento.visible || !!pagamento.conta || !!correcao.contaId)
        onConferir: {
            if (!ServicosDaTela.podeGerente("financeiro",true,true)
                    || (secao.equipe && !ServicosDaTela.podeGerente("financeiro_comissoes",true,true)))
                secao.carregar(true)
        }
    }

    function carregar(automatica) {
        const semRenovar = automatica === true
        const geral = ServicosDaTela.disponivel && ServicosDaTela.podeGerente("financeiro", true, true)
        const liberada = geral && ServicosDaTela.podeGerente("financeiro_comissoes", true, true)
        if (!geral || (equipe && !liberada))
            protegerFichas(geral, semRenovar)
        equipe = liberada
        if (!geral) {
            painel = null
            return
        }
        const o = Api.chamar("pagar_formas", {semRenovar:semRenovar})
        if (o.ok)
            opcoes = o.dados
        else if (!semRenovar)
            ServicosDaTela.avisar(o.erro, "erro")
        const r = Api.chamar("pagar_painel", { texto: busca.texto, quais: quais, semRenovar:semRenovar })
        if (r.ok)
            painel = r.dados
        else {
            painel = null
            ServicosDaTela.avisar(r.erro, "erro")
        }
        buscou = true
    }

    function lancar() {
        ServicosDaTela.comGerente("financeiro", () => {
            if (!painel)
                carregar(true)
            if (!lancamento.suspenso) {
                lancamento.abrirCom()
                return
            }
            lancamento.suspenso = false
            guardaLancamento.acessoEncerrado = false
            guardaLancamento.iniciarCampos()
            lancamento.open()
            if (!lancamento.fornecedor && campoFornecedor.texto)
                lancamento.buscarFornecedor()
            lDescricao.focar()
        })
    }

    function aoEsc() {
        if (busca.texto !== "") {
            busca.texto = ""
            carregar()
            return true
        }
        return false
    }

    // A busca pode reler as categorias com os cartões já abertos. Cada ficha usa os mesmos nomes e ids até fechar.
    function categoriasPara(conta) {
        const lista = [{id: "", nome: "Sem categoria"}].concat(opcoes.categorias.filter(c => c.tipo === "despesa"))
        // Uma categoria desativada continua valendo nas contas antigas.
        if (conta?.categoriaId && !lista.some(c => c.id === conta.categoriaId))
            lista.push({id: conta.categoriaId, nome: (conta.categoria || "Categoria anterior") + " (fora da lista)"})
        return lista
    }
    function hoje() {
        return Qt.formatDate(new Date(), "dd/MM/yyyy")
    }

    Timer { id: espera; interval: 200; onTriggered: secao.carregar() }

    implicitHeight: corpoPagar.implicitHeight

    ColumnLayout {
        id: corpoPagar
        anchors.fill: parent
        spacing: Tema.baixo ? Tema.e2 : Tema.e3

        Linha {
            visible: secao.quais !== "pagas"
            // T042: por cima da linha da barra de pesquisa logo abaixo: o halo da barra passa atrás, não por cima.
            z: 1
            colunasEstreito: 2
            spacing: Tema.baixo ? Tema.e2 : Tema.e3
            Layout.fillWidth: true
            CartaoNumero {
                emDestaque: true
                rotulo: "Total a pagar"
                valor: secao.painel ? Tema.valor(secao.painel.total, "financeiro") : ""
            }
            CartaoNumero {
                rotulo: "Vencido"
                valor: secao.painel ? Tema.valor(secao.painel.vencido, "financeiro") : ""
                corValor: !Tema.ocultarGrupo("financeiro") && secao.painel && secao.painel.vencido !== "0,00" ? Tema.vermelho : Tema.tinta
            }
            CartaoNumero {
                rotulo: "Vence hoje"
                valor: secao.painel ? Tema.valor(secao.painel.venceHoje, "financeiro") : ""
            }
            CartaoNumero {
                rotulo: "Próximos 7 dias"
                valor: secao.painel ? Tema.valor(secao.painel.vence7Dias, "financeiro") : ""
                corValor: Tema.verdeEscuro
            }
        }

        // T056 (pedido do proprietário, 20/11/2026, com Orçamentos como
        // referência): os filtros numa linha própria, com Categorias à direita
        // (fora da busca); embaixo, a busca na largura toda.
        GridLayout {
            columns: Tema.estreito ? 1 : 4
            // T042: por cima da barra de pesquisa logo abaixo: o halo da barra passa atrás dos filtros.
            z: 1
            rowSpacing: Tema.e2
            columnSpacing: Tema.e3
            Layout.fillWidth: true
            Pilulas {
                Layout.fillWidth: true
                nome: "Quais contas mostrar"
                pequenas: true
                modelo: [{ id: "abertas", nome: "Em aberto" }, { id: "pagas", nome: "Pagas" }, { id: "todas", nome: "Todas" }]
                atual: secao.quais
                onEscolhido: id => {
                    secao.quais = id
                    secao.carregar()
                }
            }
            Item { visible: !Tema.estreito; Layout.fillWidth: true }
            Flow {
                Layout.fillWidth: Tema.estreito
                Layout.columnSpan: Tema.estreito ? 1 : 2
                // O Flow não diz quanto precisa para ficar numa linha só: sem isto, um botão caía embaixo do outro.
                Layout.preferredWidth: Tema.estreito ? -1 : (verEquipe.visible ? verEquipe.implicitWidth + spacing : 0) + abrirCategorias.implicitWidth
                spacing: Tema.e2
                Botao {
                    id: verEquipe
                    pequeno: true
                    objectName: "verEquipePagar"
                    visible: !!secao.daLoja.usuario
                    text: secao.equipe ? "Ocultar outras comissões" : "Ver outras comissões"
                    tipo: "secundario"
                    onClicked: secao.mostrarComissoes()
                }
                Botao {
                    id: abrirCategorias
                    text: "Categorias"
                    pequeno: true
                    tipo: "discreto"
                    onClicked: categorias.abrirCom()
                }
            }
        }
        Nota {
            visible: !secao.equipe && !!secao.painel
            text: "Os totais incluem todas as contas. Só a sua comissão aparece em detalhe."
            Layout.fillWidth: true
        }
        Flickable {
            ArrastoLista {}
            visible: secao.creditos.length > 0
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(76, contentHeight)
            contentWidth: width
            contentHeight: avisosCredito.height
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            ScrollBar.vertical: ScrollBar {}
            Column {
                id: avisosCredito
                width: parent.width - 16
                spacing: 4
                Repeater {
                    model: secao.creditos
                    delegate: Rectangle {
                        required property int index
                        required property var modelData
                        width: avisosCredito.width
                        height: aviso.implicitHeight + 10
                        radius: Tema.raioCampo
                        color: Tema.faixa(index % 2 === 1)
                        palette.window: Tema.superficie(color)
                        Nota {
                            id: aviso
                            objectName: "avisoCreditoFornecedor"
                            x: 10
                            y: 5
                            width: parent.width - 20
                            text: secao.avisoCredito(parent.modelData)
                        }
                    }
                }
            }
        }
        Campo {
            id: busca
            icone: "busca"
            dica: "Buscar conta, fornecedor, categoria ou número da nota"
            Layout.fillWidth: true
            onEditado: espera.restart()
        }

        QuadroDaLoja {
            id: quadro
            // A margem já está no rodapé rolável da última conta.
            folgaInferior: 0
            readonly property real vencimento: Tema.medida.linhaDupla + Tema.medida.linha
            readonly property real categoria: Tema.medida.linhaDupla * 2
            compacto: width < Tema.medida.janelinhaMaxima
            // Uma conta inteira com a data e a descrição, mesmo na janela mínima.
            Layout.minimumHeight: compacto ? Tema.medida.linhaDupla * 3 : Tema.medida.linhaDupla * 2 + Tema.raioCartao
            implicitHeight: Layout.minimumHeight
            colunas: [{titulo: "Vencimento", largura: vencimento}, {titulo: "Conta"}, {titulo: "Categoria", largura: categoria},
                      {titulo: secao.quais === "abertas" ? "Saldo (R$)" : "Valor (R$)", largura: vencimento, direita: true}, {titulo: "Situação", largura: vencimento},
                      {titulo: "", largura: Tema.medida.linhaDupla + Tema.e5}]
            ListaBase {
                id: lista
                objectName: "listaAPagar"
                footer: FolgaDoFim { objectName: "fimDeListaAPagar" }
                anchors.fill: parent
                model: secao.painel ? secao.painel.parcelas : []
                LugarDaLista { id: lugar; lista: lista; comTab: false }
                EmDia {
                    ativo: secao.visible
                    comando: "pagar_painel"
                    acao: "financeiro"
                    dados: ({ texto: busca.texto, quais: secao.quais })
                    mostrado: secao.painel
                    lista: lista
                    esperar: espera.running
                    onMudou: {
                        // Ao voltar à lista o foco cai na linha. Só devolver ao botão da mesma parcela, se ainda for pagável.
                        const antes = lista.currentItem
                        const pagando = antes && antes.botaoPagar.activeFocus ? antes.item.id : null
                        lugar.refazer(() => lista.refazerNoLugar(() => secao.carregar()))
                        const depois = lista.currentItem
                        if (pagando && depois && depois.item.id === pagando && depois.botaoPagar.visible)
                            depois.botaoPagar.forceActiveFocus(Qt.OtherFocusReason)
                    }
                }
                delegate: LinhaContaPagar {
                    required property var modelData
                    required property int index
                    width: lista.width
                    item: modelData
                    indice: index
                    vencimento: quadro.vencimento
                    categoria: quadro.categoria
                    saldo: quadro.vencimento
                    situacao: quadro.vencimento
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
                        text: busca.texto !== "" ? "Nada encontrado" : secao.quais === "abertas" ? "Nenhuma conta em aberto" : secao.quais === "pagas" ? "Nenhum pagamento por aqui" : "Nenhuma conta registrada ainda"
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
    }

    // ---------- Lançar conta ----------
    Painel {
        id: lancamento
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Lançar conta a pagar"
        tamanhoTitulo: Tema.letra.tituloJanelinha.pixelSize
        property bool suspenso: false
        readonly property var guardaDoPainel: guardaLancamento
        RascunhoDaTela {
            id: guardaLancamento
            janelinhaVinculada: lancamento
            permissaoDaArea: "financeiro"
            comando: "pagar_lancar"
            ondeDescarta: "Lançar conta a pagar"
            camposDoPainel: () => Object.assign(lancamento.entrada(), {nome: campoFornecedor.texto, numero: lParcelas.texto})
            temOQueGuardar: () => [lDescricao, lDocumento, campoFornecedor, lValor, lVencimento, lCompetencia, lObs].some(c => !!c.texto.trim())
                                  || lCategoria.indice > 0 || (!!lParcelas.texto.trim() && lParcelas.texto !== "1")
        }
        voltarUmPasso: () => guardaLancamento.sairDoPainel()
        onAboutToHide: guardaLancamento.pararCampos()
        property string fornecedor: ""
        property var categoriasDaFicha: []
        property var achados: []
        property var previa: []
        property string erro: ""
        width: Math.min(Tema.medida.janelinhaLista, Tema.largura - Tema.raioCartao)

        function abrirCom(rec) {
            if (!guardaLancamento.prepararOperacao(rec)) return
            const d = rec?.estado
            categoriasDaFicha = secao.categoriasPara()
            const indice = d ? categoriasDaFicha.findIndex(c => c.id === d.categoriaId) : 0
            if (indice < 0) {
                ServicosDaTela.avisar("A categoria não está mais na lista. A anotação continua nos Rascunhos.", "info")
                return
            }
            erro = ""
            esperaFornecedor.stop()
            fornecedor = d?.fornecedorId || ""
            campoFornecedor.texto = d?.nome || ""
            campoFornecedor.erro = ""
            achados = []
            lDescricao.texto = d?.descricao || ""
            lCategoria.indice = indice
            lDocumento.texto = d?.documento || ""
            lValor.texto = d?.valor || ""
            lParcelas.texto = d ? d.numero : "1"
            lVencimento.texto = d?.primeiroVencimento || ""
            lCompetencia.texto = d?.competencia || ""
            lObs.texto = d?.observacoes || ""
            previa = []
            if (d && d.valor) atualizar()
            guardaLancamento.iniciarCampos()
            if (opened)
                ServicosDaTela.rolarSuave(rolagemLancamento, 0)
            else
                rolagemLancamento.contentY = 0
            open()
            lDescricao.focar()
        }
        function entrada() {
            return { fornecedorId: fornecedor, categoriaId: categoriasDaFicha[lCategoria.indice].id, descricao: lDescricao.texto,
                     documento: lDocumento.texto, valor: lValor.texto, parcelas: parseInt(lParcelas.texto) || 1,
                     primeiroVencimento: lVencimento.texto, competencia: lCompetencia.texto, observacoes: lObs.texto }
        }
        function atualizar() {
            const r = Api.chamar("pagar_previa", entrada())
            previa = r.ok ? r.dados : []
            erro = r.ok ? "" : r.erro
        }
        function escolherFornecedor(id, nome) {
            // A escolha retira a linha da lista. Terminar no painel, que continua aberto.
            campoFornecedor.texto = nome
            campoFornecedor.erro = ""
            fornecedor = id
            achados = []
            lValor.focar()
        }
        function buscarFornecedor() {
            fornecedor = ""
            const t = campoFornecedor.texto.trim()
            if (t.length < 2) {
                achados = []
                return
            }
            const r = Api.chamar("pessoas_buscar", { texto: t, papel: "fornecedor", origem: "financeiro", inativos: false, limite: 6 })
            achados = r.ok ? r.dados.itens : []
        }
        function salvar() {
            if (campoFornecedor.texto.trim() !== "" && !fornecedor) {
                campoFornecedor.erro = "Escolha o fornecedor na lista ou limpe o campo."
                campoFornecedor.focar()
                return
            }
            const pedidoComChave = guardaLancamento.pedido(entrada())
            if (!pedidoComChave) return
            ServicosDaTela.chamarGerente("pagar_lancar", pedidoComChave, r => {
                if (!r.ok) {
                    erro = r.erro
                    return
                }
                suspenso = false
                guardaLancamento.operacaoFeita()
                close()
                ServicosDaTela.avisar(r.dados.length > 1 ? r.dados.length + " parcelas lançadas." : "Conta lançada.", "ok")
                secao.carregar()
            })
        }

        Timer { id: esperaFornecedor; interval: 200; onTriggered: lancamento.buscarFornecedor() }

        contentItem: ColumnLayout {
            enabled: !guardaLancamento.desativadoId
            visible: !guardaLancamento.acessoEncerrado
            spacing: 12
            // T040 (BUG-20261117-DXN3, padrão H06, o mesmo da janelinha de receber): o miolo rola quando a janelinha
            // não cabe na janela (celular, celular deitado, muitas parcelas na prévia); a mensagem e o botão Lançar
            // ficam sempre à vista, embaixo. Antes, o Lançar ficava abaixo da borda, sem rolagem que o trouxesse.
            Flickable {
                ArrastoLista {}
                id: rolagemLancamento
                SeguirFoco { rolagem: rolagemLancamento }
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
                            modelo: lancamento.categoriasDaFicha.map(c => c.nome)
                            Layout.fillWidth: true
                        }
                        Campo {
                            id: lDocumento
                            grupoPrivado: "financeiro"
                            rotulo: "Nº da nota ou boleto"
                            dica: "opcional"
                            maximo: 40
                            Layout.preferredWidth: 200
                        }
                    }
                    Campo {
                        id: campoFornecedor
                        pesquisa: true
                        rotulo: "Fornecedor (opcional)"
                        dica: "Nome ou CNPJ"
                        Layout.fillWidth: true
                        onEditado: {
                            lancamento.fornecedor = ""
                            lancamento.achados = []
                            erro = ""
                            esperaFornecedor.restart()
                        }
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
                                lancamento.escolherFornecedor(modelData.id, modelData.nome)
                            }
                            Layout.fillWidth: true
                            radius: Tema.raioCampo
                            color: sobreF.hovered ? Tema.cartaoEscolhaSobre : Tema.cartaoEscolha
                            implicitHeight: 36
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                x: 12
                                text: modelData.nome + (modelData.documento ? "  ·  " + Tema.sigilo(modelData.documento, "financeiro") : "")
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
                            grupoPrivado: "financeiro"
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
                    }
                    Linha {
                        spacing: Tema.e3
                        Layout.fillWidth: true
                        Campo {
                            id: lCompetencia
                            rotulo: "Mês de referência"
                            dica: "mm/aaaa"
                            maximo: 7
                            Layout.preferredWidth: 150
                            onConfirmado: lObs.focar()
                        }
                        Campo {
                            id: lObs
                            corretor: "pagar_lancar"
                            valorEnviado: d => d.observacoes
                            rotulo: "Observações"
                            maximo: 300
                            Layout.fillWidth: true
                            onConfirmado: confirmarLancamento.forceActiveFocus()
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
                                text: modelData.numero + "ª  " + modelData.vencimento + "  R$ " + Tema.valor(modelData.valor, "financeiro")
                                textFormat: Text.PlainText
                                color: Tema.tintaSuaveNo(palette.window)
                                font.family: Tema.texto
                                font.pixelSize: 14
                            }
                        }
                    }
                }
            }
            TextoErro { text: Tema.sigiloTexto(lancamento.erro, "financeiro") }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { id: confirmarLancamento; text: "Lançar"; icone: "check"; onClicked: lancamento.salvar() }
            }
        }
        onClosed: busca.focar()
    }

    // ---------- Pagar ----------
    Painel {
        id: pagamento
        objectName: "pagarComCredito"
        property var disponiveis: []
        readonly property bool temCredito: disponiveis.length > 0
        readonly property bool semSaida: total === "0,00"

        function oferecerCredito(c) {
            disponiveis = secao.creditos.filter(x => c.fornecedorId && x.fornecedorId === c.fornecedorId)
            pCredito.texto = ""
            if (!temCredito) return
            const valores = disponiveis.map(x => x.valor)
            const sobra = Api.chamar("numero_somar", { tipo: "dinheiro", somar: valores, subtrair: [c.saldo] })
            if (!sobra.ok) return
            if (!sobra.dados.texto.startsWith("-")) {
                pCredito.texto = c.saldo
            } else {
                const soma = Api.chamar("numero_somar", { tipo: "dinheiro", somar: valores })
                if (soma.ok) pCredito.texto = soma.dados.texto
            }
        }
        onOpened: {
            const abertura = chave
            Qt.callLater(() => {
                if (!opened || !_eDeCima || abertura !== chave) return
                if (!temCredito) {
                    pValor.focar()
                    return
                }
                if (!pCredito.visible || pCredito.width <= 0 || pCredito.height <= 0) return
                luzCredito.destacar(pCredito.caixaDaLuz, rolagemPagamento, true, () => {
                    if (opened && _eDeCima && abertura === chave && pCredito.visible)
                        pCredito.focarSempre()
                }, [pCredito])
            })
        }
        onAboutToHide: luzCredito.semDestaque(true)
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: pagamento.conta ? "Pagar " + Tema.sigiloTexto(pagamento.conta.descricao, "financeiro") : ""
        property string chave: ""
        property var conta: null
        property string forma: "boleto"
        property string erro: ""
        // ids na mesma ordem da Selecao "De onde sai"
        property var origens: []
        property bool origemEscolhida: false
        property var locais: []
        readonly property bool saldosCobertos: Tema.ocultarGrupo("financeiro")
        onSaldosCobertosChanged: if (visible) mostrarOrigens()
        function mostrarOrigens() {
            const antes = pOrigem.indice
            const nomes = locais.map(ct => ct.saldo === undefined ? ct.nome : ct.nome + "  ·  saldo R$ " + Tema.valor(ct.saldo, "financeiro"))
            pOrigem.modelo = nomes
            if (antes >= 0 && antes < origens.length)
                pOrigem.indice = antes
            // A janelinha guarda a própria lista desde a abertura.
            if (pOrigem.janelaDeEscolha.visible)
                pOrigem.janelaDeEscolha.opcoes = nomes
        }
        width: Math.min(Tema.medida.janelinhaMaxima, Tema.largura - Tema.raioCartao)

        function abrirCom(c) {
            chave = Api.novaChave()
            conta = c
            erro = ""
            const lista = []
            const nomes = []
            if (secao.opcoes.gaveta) {
                lista.push("gaveta")
                nomes.push({nome: "Gaveta do " + secao.opcoes.gaveta + " (dinheiro)"})
            }
            for (const ct of secao.opcoes.contas) {
                lista.push(ct.id)
                nomes.push(ct)
            }
            origens = lista
            locais = nomes
            origemEscolhida = false
            pOrigem.indice = -1
            mostrarOrigens()
            escolherForma("boleto")
            pValor.texto = c.saldo
            pJuros.texto = ""
            pDesconto.texto = ""
            pData.texto = secao.hoje()
            pCheque.texto = ""
            pObs.texto = ""
            oferecerCredito(c)
            rolagemPagamento.contentY = 0
            open()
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
            if (f !== "dinheiro" && origens[pOrigem.indice] === "gaveta")
                origemEscolhida = false
            if (!origemEscolhida && alvo >= 0)
                pOrigem.indice = alvo
            if (f === "cheque")
                pCheque.focar()
        }
        // ARQ-09 (dev.3.3, 2.2): o total pela leitura do núcleo ("1.5" = 1,50;
        // a tela lia 15). Número inválido não vira 0: o total fica "—".
        readonly property var calculo: conta ? Api.chamar("pagar_calcular", {
            contaId: conta.id, valor: pValor.texto, juros: pJuros.texto, desconto: pDesconto.texto, credito: pCredito.texto
        }) : null
        readonly property string total: calculo && calculo.ok ? calculo.dados.total : "—"
        function concluir() {
            if (!calculo || !calculo.ok)
                return
            const conferido = total
            ServicosDaTela.chamarGerente("pagar_pagar", {
                totalConferido: conferido,
                descontoConferido: calculo.dados.desconto,
                contaId: conta.id, valor: pValor.texto, juros: pJuros.texto, desconto: pDesconto.texto, data: pData.texto,
                credito: pCredito.texto, forma: forma, origem: semSaida ? "" : origens[pOrigem.indice] || "",
                chequeNumero: semSaida ? "" : pCheque.texto, observacoes: pObs.texto
            }, r => {
                if (!r.ok) {
                    if (r.campo === "totalConferido") {
                        const nova = Api.chamar("pagar_ficha", {id: conta.id})
                        if (nova.ok)
                            conta = nova.dados.parcela
                    }
                    erro = r.erro
                    // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                    ServicosDaTela.oferecerReferencia(r, pagamento)
                    return
                }
                close()
                // O aviso pode atravessar telas e permanecer depois de vencer a revelação.
                ServicosDaTela.avisar(temCredito && pCredito.texto ? "Pagamento confirmado com crédito do fornecedor."
                    : conferido === "0,00" ? "Conta quitada com desconto." : "Pagamento confirmado.", "ok")
                secao.carregar()
                ficha.recarregar()
            }, pagamento.chave)
        }

        contentItem: Item {
            implicitHeight: quadroPagamento.implicitHeight
            ColumnLayout {
                id: quadroPagamento
                anchors.fill: parent
                spacing: 12
                Flickable {
                    ArrastoLista {}
                    id: rolagemPagamento
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.minimumHeight: Math.min(120, implicitHeight)
                    // A folga da sombra e do anel do campo fica por fora: o conteúdo começa onde começa o título.
                    Layout.leftMargin: -8
                    Layout.rightMargin: -8
                    implicitHeight: mioloPagamento.implicitHeight
                    clip: true
                    contentWidth: width
                    contentHeight: implicitHeight
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar {}
                    ColumnLayout {
                        id: mioloPagamento
                        x: 8
                        width: rolagemPagamento.width - 16
                        spacing: 12
                        Nota {
                            text: pagamento.conta ? "Falta R$ " + Tema.valor(pagamento.conta.saldo, "financeiro") + "  ·  vence " + pagamento.conta.vencimento
                                                    + (pagamento.conta.diasAtraso > 0 ? " (" + pagamento.conta.diasAtraso + " dias de atraso)" : "") : ""
                            font.pixelSize: 15
                            Layout.fillWidth: true
                        }
                        Nota {
                            visible: pagamento.temCredito
                            Layout.fillWidth: true
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            text: pagamento.disponiveis.map(c => secao.avisoCredito(c)).join("\n")
                                + "\nConfira quanto quer usar. Só será abatido ao confirmar o pagamento."
                        }
                        Linha {
                            visible: pagamento.temCredito
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: pCredito
                                grupoPrivado: "financeiro"
                                objectName: "valorCreditoFornecedor"
                                rotulo: "Usar crédito"
                                prefixo: "R$"
                                numerico: true
                                maximo: 14
                                Layout.fillWidth: true
                                onConfirmado: confirmarPagamento.forceActiveFocus()
                            }
                            Botao {
                                objectName: "naoUsarCredito"
                                text: "Não usar"
                                tipo: "secundario"
                                onClicked: {
                                    luzCredito.semDestaque(true)
                                    pCredito.texto = ""
                                    pValor.focar()
                                }
                            }
                        }
                        Flow {
                            visible: !pagamento.semSaida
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
                                grupoPrivado: "financeiro"
                                rotulo: "Valor (da conta)"
                                prefixo: "R$"
                                numerico: true
                                maximo: 14
                                Layout.fillWidth: true
                                onConfirmado: confirmarPagamento.forceActiveFocus()
                            }
                            Campo {
                                id: pJuros
                                grupoPrivado: "financeiro"
                                rotulo: "Juros e multa"
                                prefixo: "R$"
                                numerico: true
                                maximo: 12
                                Layout.preferredWidth: 150
                            }
                            Campo {
                                id: pDesconto
                                grupoPrivado: "financeiro"
                                rotulo: "Desconto"
                                dica: "R$ ou %"
                                prefixo: texto.trim() && !texto.includes("%") && !texto.includes("R$") ? "R$" : ""
                                onEditado: pagamento.erro = ""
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
                                onEscolhido: pagamento.origemEscolhida = true
                                visible: !pagamento.semSaida
                                rotulo: "De onde sai o dinheiro"
                                Layout.fillWidth: true
                            }
                            Campo {
                                id: pData
                                rotulo: !pagamento.semSaida && pagamento.forma === "cheque" ? "Bom para" : "Data"
                                maximo: 10
                                Layout.preferredWidth: 150
                            }
                            Campo {
                                id: pCheque
                                visible: !pagamento.semSaida && pagamento.forma === "cheque"
                                rotulo: "Nº do cheque"
                                maximo: 20
                                Layout.preferredWidth: 130
                            }
                        }
                        Campo {
                            id: pObs
                            corretor: "pagar_pagar"
                            valorEnviado: d => d.observacoes
                            rotulo: "Observações"
                            maximo: 300
                            Layout.fillWidth: true
                            onConfirmado: confirmarPagamento.forceActiveFocus()
                        }
                    }
                }
                Text {
                    text: Tema.sigiloTexto("Sai R$ " + pagamento.total, "financeiro")
                    textFormat: Text.PlainText
                    color: Tema.tintaNo(palette.window)
                    font.family: Tema.texto
                    font.weight: Font.Bold
                    font.pixelSize: 26
                    Layout.fillWidth: true
                }
                Nota {
                    objectName: "descontoPagarEmReais"
                    visible: pDesconto.texto.trim().endsWith("%") && !!pagamento.calculo && pagamento.calculo.ok
                    text: visible ? Tema.sigiloTexto("Desconto de R$ " + pagamento.calculo.dados.desconto + " sobre a parcela, sem juros.", "financeiro") : ""
                    Layout.fillWidth: true
                }
                TextoErro {
                    objectName: "avisoPagamento"
                    text: Tema.sigiloTexto(pagamento.calculo && !pagamento.calculo.ok ? pagamento.calculo.erro : pagamento.erro, "financeiro")
                }
                RowLayout {
                    Layout.alignment: Qt.AlignRight
                    spacing: 10
                    Botao {
                        id: confirmarPagamento
                        text: "Pagar"
                        icone: "check"
                        atalho: pagamento.temCredito ? "" : "Enter"
                        onClicked: pagamento.concluir()
                    }
                }
            }
            Guia { id: luzCredito; objectName: "luzCreditoFornecedor" }
        }
        onClosed: busca.focar()
    }

    // 10b (C8, dev3.3): outra seção (Comissões) pede a ficha de uma conta;
    // aoFechar roda quando a ficha fecha (a volta para lá).
    function abrirConta(id, aoFechar) {
        ficha.aoFechar = aoFechar || null
        ficha.abrirCom(id)
    }

    function estornar(p, rec) {
        const mensagem = () => "R$ " + Tema.valor(p.total, "financeiro") + " de " + p.data + ". A conta volta a ficar em aberto."
            + (p.credito && p.credito !== "0,00" ? " R$ " + Tema.valor(p.credito, "financeiro") + " voltam ao crédito com o fornecedor." : "")
        motivo.perguntar("Estornar o pagamento?", Qt.binding(mensagem),
            "Estornar", null, "", "", {comando: "pagamento_estornar", nome: "Estornar pagamento", area: "financeiro",
            campos: {id: p.id, contaId: ficha.contaId}}, rec)
    }
    function tirarConta(rec) {
        const conta = ficha.p
        const mensagem = () => Tema.sigiloTexto(conta.descricao, "financeiro") + " · R$ " + Tema.valor(conta.valor, "financeiro")
        motivo.perguntar("Tirar esta conta?", Qt.binding(mensagem), "Tirar", null, "", "",
            {comando: "pagar_cancelar", nome: "Tirar conta", area: "financeiro", campos: {id: ficha.contaId}}, rec)
    }
    function retomarAnotacao(rec) {
        if (rec.resumo.alvoId === "pagar_lancar") {
            if (opcoes && painel)
                lancamento.abrirCom(rec)
            return
        }
        const tirar = rec.resumo.alvoId === "pagar_cancelar"
        const corrigir = rec.resumo.alvoId === "pagar_alterar"
        abrirConta(tirar || corrigir ? rec.estado.id : rec.estado.contaId)
        if (!ficha.dados) return
        if (corrigir) {
            correcao.abrirCom(ficha.p, rec)
            return
        }
        const p = ficha.dados.pagamentos.find(x => x.id === rec.estado.id)
        if (tirar && ficha.aberta && ficha.dados.pagamentos.every(x => x.estornado))
            tirarConta(rec)
        else if (!tirar && p && !p.estornado)
            estornar(p, rec)
        else
            ServicosDaTela.avisar(p?.estornado ? "Este pagamento já foi estornado." : "Essa conta mudou. Confira os pagamentos.", "info")
    }

    // ---------- Ficha da conta ----------
    Painel {
        id: ficha
        objectName: "fichaPagar"
        soInforma: true
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: ficha.p ? Tema.sigiloTexto(ficha.p.descricao, "financeiro") : ""
        property string contaId: ""
        property var dados: null
        property var aoFechar: null
        width: Math.min(Tema.medida.janelinhaLista, Tema.largura - Tema.raioCartao)

        function abrirCom(id) {
            contaId = id
            recarregar()
            if (dados)
                open()
        }
        function recarregar() {
            if (!contaId)
                return
            const r = Api.chamar("pagar_ficha", { id: contaId })
            dados = r.ok ? r.dados : null
            if (!r.ok) {
                contaId = ""
                close()
                ServicosDaTela.avisar(r.erro,"erro")
            }
        }
        readonly property var p: dados ? dados.parcela : null
        readonly property bool aberta: !!p && p.situacao !== "paga" && p.situacao !== "cancelada"

        contentItem: ColumnLayout {
            spacing: 10
            Nota {
                text: !ficha.p ? "" : [ficha.p.fornecedor, ficha.p.categoria, ficha.p.documento ? "doc. " + Tema.mascaraGrupo(ficha.p.documento, "financeiro") : "",
                                       ficha.p.parcela !== "1/1" ? "parcela " + ficha.p.parcela : "",
                                       ficha.p.competencia ? "referente a " + ficha.p.competencia : ""].filter(x => !!x).join("  ·  ")
                visible: text !== ""
                font.pixelSize: 15
                Layout.fillWidth: true
            }
            Linha {
                colunasEstreito: 2
                spacing: 12
                Layout.fillWidth: true
                CartaoNumero {
                    rotulo: "Vencimento"
                    prefixo: ""
                    valor: ficha.p ? ficha.p.vencimento : ""
                    nota: ficha.p?.diasAtraso > 0 ? ficha.p.diasAtraso + (ficha.p.diasAtraso === 1 ? " dia" : " dias") + " atrasada" : ""
                }
                CartaoNumero { rotulo: "Valor"; valor: ficha.p ? Tema.valor(ficha.p.valor, "financeiro") : "" }
                CartaoNumero {
                    rotulo: ficha.aberta ? "Falta" : "Pago"
                    valor: ficha.p ? Tema.valor(ficha.aberta ? ficha.p.saldo : ficha.p.pago, "financeiro") : ""
                    cor: ficha.aberta ? Tema.cartaoDestaque : Tema.cartao
                    corValor: ficha.aberta ? Tema.vermelho : Tema.verdeEscuro
                }
            }
            Nota {
                visible: !!ficha.p && ficha.p.observacoes !== ""
                text: ficha.p ? Tema.sigiloTexto(ficha.p.observacoes, "financeiro") : ""
                font.pixelSize: 14
                Layout.fillWidth: true
            }
            Nota {
                visible: !!ficha.dados && ficha.dados.motivoCancelamento !== ""
                text: ficha.dados ? "Tirada: " + Tema.sigiloTexto(ficha.dados.motivoCancelamento, "financeiro") : ""
                color: Tema.vermelhoNo(palette.window)
                font.pixelSize: 14
                Layout.fillWidth: true
            }
            Nota {
                visible: !!ficha.dados && ficha.dados.pagamentos.length === 0
                text: "Nenhum pagamento ainda."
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
                    color: index % 2 ? Tema.zebra : Tema.cartao
                    palette.window: color
                    implicitHeight: Math.max(Tema.medida.linha, dadosPagamento.implicitHeight + Tema.e4)
                    GridLayout {
                        id: dadosPagamento
                        anchors.fill: parent
                        anchors.leftMargin: Tema.e3
                        anchors.rightMargin: Tema.e2
                        columns: Tema.estreito ? 1 : 3
                        columnSpacing: Tema.e3
                        rowSpacing: Tema.e1
                        ColunaDaLoja {
                            titulo: [modelData.data, modelData.forma + (modelData.chequeNumero ? " nº " + modelData.chequeNumero : ""),
                                   modelData.origem, modelData.usuario].filter(Boolean).join(" · ")
                            apoio: Tema.sigiloTexto([
                                   modelData.credito && modelData.credito !== "0,00" ? "crédito R$ " + modelData.credito : "",
                                   modelData.juros !== "0,00" ? "juros R$ " + modelData.juros : "",
                                   modelData.desconto !== "0,00" ? "desconto R$ " + modelData.desconto : "",
                                   modelData.estornado ? "ESTORNADO: " + modelData.motivoEstorno : ""].filter(x => !!x).join("  ·  "), "financeiro")
                            quebrar: true
                        }
                        ColunaDaLoja {
                            titulo: "R$ " + Tema.valor(modelData.total, "financeiro")
                            largura: Tema.medida.linhaDupla * 2
                            direita: !Tema.estreito
                            quebrar: true
                        }
                        Botao {
                            visible: !modelData.estornado
                            text: "Estornar"
                            tipo: "discreto"
                            pequeno: true
                            // D-09: a senha da consulta do Financeiro não vale para estornar.
                            onClicked: secao.estornar(modelData)
                        }
                    }
                }
            }
            Linha {
                // Quatro botões, um embaixo do outro, não deixavam lugar para a ficha.
                colunasEstreito: 2
                Layout.topMargin: 8
                spacing: 10
                Layout.fillWidth: true
                Botao {
                    visible: ficha.aberta
                    enabled: !!ficha.dados && ficha.dados.pagamentos.every(x => x.estornado)
                    motivoDesabilitado: "Esta conta já tem pagamento. Estorne antes."
                    text: "Tirar"
                    tipo: "perigoSuave"
                    onClicked: secao.tirarConta()
                }
                Botao {
                    visible: ficha.aberta
                    text: "Corrigir"
                    tipo: "secundario"
                    icone: "lapis"
                    onClicked: correcao.abrirCom(ficha.p)
                }
                Botao {
                    visible: !!ficha.p && ficha.p.compraId !== ""
                    text: "Ver a compra"
                    tipo: "discreto"
                    onClicked: {
                        ficha.close()
                        ServicosDaTela.abrir("TelaCompra", { compraId: ficha.p.compraId })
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
            if (ServicosDaTela.fechandoParaGuia)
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
        property var categoriasDaFicha: []
        property string erro: ""
        width: Math.min(Tema.medida.janelinhaLista, Tema.largura - Tema.raioCartao)
        property string inicio: ""
        readonly property var guardaDoPainel: guardaCorrecao
        RascunhoDaTela {
            id: guardaCorrecao
            janelinhaVinculada: correcao
            permissaoDaArea: "financeiro"
            comando: "pagar_alterar"
            ondeDescarta: correcao.titulo
            camposDoPainel: () => Object.assign(correcao.dados(), {inicio: correcao.inicio})
            temOQueGuardar: () => JSON.stringify(correcao.dados()) !== correcao.inicio
        }
        voltarUmPasso: () => guardaCorrecao.sairDoPainel()
        onAboutToHide: if (!ServicosDaTela.fechandoParaGuia) guardaCorrecao.pararCampos()
        function dados() {
            return {id: contaId, descricao: cDescricao.texto, categoriaId: categoriasDaFicha[cCategoria.indice]?.id || "",
                    documento: cDocumento.texto, valor: cValor.texto, vencimento: cVencimento.texto,
                    competencia: cCompetencia.texto, observacoes: cObs.texto}
        }
        function preencher(p) {
            cDescricao.texto = p.descricao
            cCategoria.indice = categoriasDaFicha.findIndex(c => c.id === (p.categoriaId || ""))
            cDocumento.texto = p.documento
            cValor.texto = p.valor
            cVencimento.texto = p.vencimento
            cCompetencia.texto = p.competencia || ""
            cObs.texto = p.observacoes
        }
        function abrirCom(p, rec) {
            if (!guardaCorrecao.prepararOperacao(rec)) return
            contaId = p.id
            erro = ""
            categoriasDaFicha = secao.categoriasPara(p)
            preencher(p)
            inicio = JSON.stringify(dados())
            if (rec) {
                if (!ficha.aberta || rec.estado.inicio !== inicio || !categoriasDaFicha.some(c => c.id === rec.estado.categoriaId)) {
                    ServicosDaTela.avisar("A conta ou a categoria mudou. Confira a ficha antes de corrigir.", "info")
                    return
                }
                preencher(rec.estado)
            }
            guardaCorrecao.iniciarCampos()
            open()
            cVencimento.focar()
        }
        function salvar() {
            const pedido = guardaCorrecao.pedido(dados())
            if (!pedido) return
            ServicosDaTela.chamarGerente("pagar_alterar", pedido, r => {
                if (!r.ok) {
                    erro = r.erro
                    // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                    ServicosDaTela.oferecerReferencia(r, correcao)
                    return
                }
                guardaCorrecao.operacaoFeita()
                close()
                ficha.dados = r.dados
                ServicosDaTela.avisar("Conta corrigida.", "ok")
                secao.carregar()
            })
        }
        contentItem: ColumnLayout {
            enabled: !guardaCorrecao.desativadoId
            visible: !guardaCorrecao.acessoEncerrado
            spacing: 12
            Nota {
                visible: ficha.contaId === correcao.contaId && ficha.dados?.veioDeComissao === true
                text: "Esta conta veio de uma comissão. Corrigir o valor aqui não muda o fechamento."
                Layout.fillWidth: true
            }
            Campo { id: cDescricao; grupoPrivado: Tema.sigiloTexto(texto, "financeiro") === texto ? "" : "financeiro"; corretor: "pagar_alterar"; valorEnviado: d => d.descricao; rotulo: "Do que é"; maximo: 80; Layout.fillWidth: true }
            Linha {
                spacing: 12
                Layout.fillWidth: true
                Selecao { id: cCategoria; rotulo: "Categoria"; modelo: correcao.categoriasDaFicha.map(c => c.nome); Layout.fillWidth: true }
                Campo { id: cDocumento; grupoPrivado: "financeiro"; rotulo: "Nº da nota ou boleto"; maximo: 40; Layout.preferredWidth: 200 }
            }
            Linha {
                spacing: 12
                Layout.fillWidth: true
                Campo { id: cValor; grupoPrivado: "financeiro"; rotulo: "Valor"; prefixo: "R$"; numerico: true; maximo: 14; Layout.fillWidth: true }
                Campo { id: cVencimento; rotulo: "Vencimento"; maximo: 10; Layout.preferredWidth: 160; onConfirmado: cCompetencia.focar() }
                Campo { id: cCompetencia; rotulo: "Mês de referência"; dica: "mm/aaaa"; maximo: 7; Layout.preferredWidth: 150; onConfirmado: cObs.focar() }
            }
            Campo { id: cObs; onConfirmado: confirmarCorrecao.forceActiveFocus(); corretor: "pagar_alterar"; valorEnviado: d => d.observacoes; rotulo: "Observações"; maximo: 300; Layout.fillWidth: true }
            TextoErro { text: Tema.sigiloTexto(correcao.erro, "financeiro") }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { id: confirmarCorrecao; text: "Salvar"; icone: "check"; onClicked: correcao.salvar() }
            }
        }
    }

    // ---------- Categorias ----------
    Painel {
        id: categorias
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: guardaCat.acessoEncerrado && guardaCat.falhou
                ? "Sem acesso. Não consegui guardar. Volte para anotar ou descartar." : "Categorias"
        readonly property var guardaDoPainel: guardaCat
        property var edicoes: ({})
        property bool salvando: false
        RascunhoDaTela {
            id: guardaCat
            permissaoDaArea: "financeiro"
            janelinhaVinculada: categorias
            tipo: "janelinha"
            alvo: () => "categoria_salvar"
            titulo: () => "Categorias"
            ondeDescarta: "Categorias"
            retrato: () => ({ nova: nova.texto, edicoes: categorias.edicoes, chaveNova: categorias.chaveNova })
            temOQueGuardar: () => nova.texto !== "" || Object.keys(categorias.edicoes).length > 0
        }
        ConferirConsulta {
            proteger: [categorias]
            running: categorias.visible
            onConferir: guardaCat.conferirPainel()
        }
        voltarUmPasso: () => salvando || guardaCat.sairDoPainel()
        onAboutToHide: guardaCat.pararCampos()
        // FALHA-04: chave da categoria nova (renovada ao abrir e depois de criar).
        property string chaveNova: ""
        property var itens: []
        property string erro: ""
        width: Math.min(Tema.medida.janelinha, Tema.largura - Tema.raioCartao)
        function ativoDaLinha(c) {
            return edicoes[c.id]?.ativo ?? c.ativo
        }
        function avisoDaCategoria(c) {
            const e = edicoes[c.id]
            return e && e.nomeVisto !== c.nome
                ? "O nome mudou para “" + c.nome + "”. Confira e edite o nome antes de salvar." : ""
        }
        function editar(c, nome, ativo) {
            if (nome === c.nome && ativo === c.ativo) {
                edicoes = Api.semChave(edicoes, c.id)
                return
            }
            const e = { nomeVisto: c.nome, nome: nome }
            if (ativo !== c.ativo)
                e.ativo = ativo
            const lista = Object.assign({}, edicoes)
            lista[c.id] = e
            edicoes = lista
        }
        function abrirCom(aberto, outroId) {
            if (!guardaCat.podeAbrirPainel())
                return
            erro = ""
            const d = guardaCat.lerCampos(aberto, outroId)
            chaveNova = d?.chaveNova || Api.novaChave()
            nova.texto = d?.nova || ""
            edicoes = d?.edicoes || ({})
            recarregar()
            guardaCat.iniciarCampos()
            open()
            if (!outroId)
                nova.focar()
        }
        function recarregar() {
            const r = Api.chamar("categorias", { quais: "todas" })
            if (!r.ok) {
                erro = r.erro
                return
            }
            itens = r.dados.filter(c => c.tipo === "despesa")
            for (const id of Object.keys(edicoes)) {
                const atual = itens.find(x => x.id === id)
                if (!atual)
                    erro += " A categoria não está na lista. Nome anotado: " + edicoes[id].nome
                else if (avisoDaCategoria(atual))
                    erro += " " + avisoDaCategoria(atual)
            }
        }
        // depois(): só quando gravou (a senha do gerente pode ser pedida antes).
        function salvar(c, nome, ativo, depois) {
            if (!ServicosDaTela.disponivel || !guardaCat.acompanhando || salvando)
                return
            if (c) {
                const aviso = avisoDaCategoria(c)
                if (aviso) {
                    erro = aviso
                    return
                }
                editar(c, nome, ativo)
                if (!edicoes[c.id])
                    return
            }
            if (!guardaCat.gravarCampos(false))
                return
            salvando = true
            const enviada = c ? edicoes[c.id] : null
            const retratoEnviado = guardaCat.camposAtuais
            const dados = { id: c ? c.id : "", nome: nome, tipo: "despesa" }
            if (guardaCat.rascunhoId)
                dados.trabalhoId = guardaCat.rascunhoId
            if (c)
                dados.nomeVisto = c.nome
            if (!c || ativo !== c.ativo)
                dados.ativo = ativo
            ServicosDaTela.chamarGerente("categoria_salvar", dados, r => {
                salvando = false
                erro = r.ok ? "" : r.erro
                if (!r.ok && r.campo === "nomeVisto")
                    recarregar()
                if (r.ok) {
                    const mudou = retratoEnviado !== guardaCat.camposAtuais
                    if (c && edicoes[c.id] === enviada)
                        edicoes = Api.semChave(edicoes, c.id)
                    if (!c) {
                        categorias.chaveNova = Api.novaChave()
                        if (depois && nova.texto === nome)
                            depois()
                    }
                    if (r.dados && r.dados.rascunho !== undefined) {
                        if (r.dados.rascunho)
                            Api.lembrarResumo(r.dados.rascunho, true)
                        else
                            guardaCat.zerar()
                        if (!mudou)
                            guardaCat.ultimoRetrato = guardaCat.camposAtuais
                    }
                    guardaCat.gravarCampos(false)
                    recarregar()
                    secao.carregar()
                }
            }, c ? undefined : categorias.chaveNova)
        }
        contentItem: ColumnLayout {
            visible: !guardaCat.acessoEncerrado
            enabled: visible && guardaCat.desativadoId === "" && !categorias.salvando
            spacing: 10
            MioloDaJanelinha {
                espacoDoMiolo: 10
                Nota {
                    text: "Para mudar o nome, digite e toque em Salvar ou aperte Enter. Desmarque as categorias que não usa."
                    font.pixelSize: 14
                    Layout.fillWidth: true
                }
                ListView {
                    ArrastoLista {}
                    id: listaCat
                    Layout.fillWidth: true
                    // A lista cede primeiro; o resto só rola quando ela já está no mínimo.
                    Layout.preferredHeight: Math.min(contentHeight, 380, Math.max(120, categorias.alturaMaxima - 280))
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
                            checked: categorias.ativoDaLinha(modelData)
                            enabled: !categorias.avisoDaCategoria(modelData)
                            onToggled: {
                                if (nomeCat.texto !== modelData.nome)
                                    categorias.editar(modelData, nomeCat.texto, checked)
                                else
                                    categorias.salvar(modelData, nomeCat.texto, checked)
                            }
                        }
                        Campo {
                            id: nomeCat
                            corretor: "categoria_salvar"
                            valorEnviado: d => d.id === modelData.id && d.nome
                            texto: categorias.edicoes[modelData.id]?.nome ?? modelData.nome
                            maximo: 40
                            altura: 36
                            Layout.fillWidth: true
                            onEditado: categorias.editar(modelData, texto, categorias.ativoDaLinha(modelData))
                            onConfirmado: if (categorias.edicoes[modelData.id])
                                              categorias.salvar(modelData, texto, categorias.ativoDaLinha(modelData))
                        }
                        Botao {
                            text: "Salvar"
                            tipo: "secundario"
                            pequeno: true
                            visible: !!categorias.edicoes[modelData.id]
                            onClicked: nomeCat.confirmado()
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
            }
            TextoErro { text: Tema.sigiloTexto(categorias.erro, "financeiro") }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                Botao { text: "Pronto"; onClicked: categorias.retornar() }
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
        carregar(true)
        busca.focar()
    }
}
