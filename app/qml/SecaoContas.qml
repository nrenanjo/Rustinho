import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Contas da loja: o Caixa geral (cofre) e os bancos, com o extrato de cada um.
FocusScope {
    id: secao
    readonly property var paineisProtegidos: [cadastro, movimento, transferencia, conferencia, motivo,
                                             cTipo.janelaDeEscolha, mCategoria.janelaDeEscolha, tPara.janelaDeEscolha]
    property string parte: "contas"
    property var contas: []
    property string contaId: "caixa-geral"
    property var extrato: null
    property bool equipe: false
    property var categorias: []
    property bool inativas: false

    readonly property var atual: contas.find(c => c.id === contaId) || null

    function protegerConsulta(geral) {
        if (!geral) {
            for (const campo of [cTipo, mCategoria, tPara])
                campo.limparEscolha()
            if (motivo.visible) motivo.guardaDoPainel.conferirPainel()
            for (const ficha of [cadastro, movimento, transferencia])
                if (ficha.visible) ficha.guardaDoPainel.conferirPainel()
            conferencia.close()
            motivo.mensagem = ""
            motivo.acao = null
            contas = []
            categorias = []
            extrato = null
            equipe = false
        } else if (equipe && !ServicosDaTela.podeGerente("financeiro_comissoes", true, true)) {
            carregarExtrato(true)
        }
    }
    function carregar() {
        if (!ServicosDaTela.podeGerente("financeiro", true, true)) {
            protegerConsulta(false)
            return
        }
        const r = Api.chamar("contas_loja", { quais: inativas ? "todas" : "" })
        // Sem acesso financeiro a consulta compartilhada ainda fornece nomes, sem saldos.
        if (!r.ok || r.dados.some(c => c.saldo === undefined)) {
            if (!r.ok) ServicosDaTela.avisar(r.erro, "erro")
            protegerConsulta(false)
            return
        }
        contas = r.dados
        if (!contas.some(c => c.id === contaId) && contas.length > 0)
            contaId = contas[0].id
        const g = Api.chamar("categorias", {})
        if (g.ok)
            categorias = g.dados
        carregarExtrato()
    }
    function carregarExtrato(automatica) {
        equipe = ServicosDaTela.podeGerente("financeiro_comissoes", true, true)
        const r = Api.chamar("conta_loja_extrato", { id: contaId, semRenovar: automatica === true })
        extrato = r.ok ? r.dados : null
        if (!r.ok && !automatica) ServicosDaTela.avisar(r.erro, "erro")
    }
    function abrir(id) {
        const mudou = contaId !== id
        contaId = id
        carregarExtrato()
        if (mudou) {
            listaExtrato.currentIndex = -1
            listaExtrato.positionViewAtBeginning()
        }
        if (Tema.estreito)
            parte = "extrato"
    }
    // O extrato pode mudar enquanto o gerente responde. A pergunta fica com o movimento que a pessoa viu.
    function estornar(m, rec) {
        const mensagem = () => m.data + " · " + Tema.sigiloTexto(m.descricao, "financeiro") + " · R$ " + Tema.valor(m.valor, "financeiro")
            + (m.tipo === "Transferência" ? "\nAs duas contas voltam ao que eram." : "")
        motivo.perguntar("Estornar o movimento?", Qt.binding(mensagem),
                         "Estornar", null, "", "", {comando: "movimento_estornar", nome: "Estornar movimento", area: "financeiro",
                                                    campos: {id: m.id, contaId: contaId}}, rec)
    }
    signal verConta(string contaId, string movimentoId)
    signal verCheques()
    function estado() {
        return { contaId: contaId, inativas: inativas, parte: parte, y: listaExtrato.contentY - listaExtrato.originY }
    }
    function restaurar(antes) {
        inativas = antes.inativas
        contaId = antes.contaId
        parte = antes.parte
        carregar()
    }
    function voltarAoMovimento(id, y) {
        if (!extrato) return
        const i = extrato.linhas.findIndex(m => m.id === id)
        if (i < 0) return
        listaExtrato.forceLayout()
        listaExtrato.contentY = listaExtrato.originY + Math.min(y, Math.max(0, listaExtrato.contentHeight - listaExtrato.height))
        listaExtrato.irParaLinha(i, true)
        if (listaExtrato.currentItem) listaExtrato.currentItem.forceActiveFocus()
    }
    function retomarAnotacao(rec) {
        const d = rec.estado
        if (rec.resumo.alvoId === "conta_loja_salvar") {
            const c = contas.find(x => x.id === d.id)
            if (d.id && (!c || JSON.stringify(cadastro.base(c)) !== d.inicio))
                ServicosDaTela.avisar("Esta conta mudou. Confira o cadastro antes de editar.", "info")
            else
                cadastro.abrirCom(c, rec)
            return
        }
        const origem = d.contaId || d.de
        if (!contas.some(c => c.id === origem && c.ativo)) {
            ServicosDaTela.avisar("Não encontrei essa conta em uso. Confira a lista.", "info")
            return
        }
        abrir(origem)
        if (rec.resumo.alvoId === "transferir") {
            transferencia.abrirCom(rec)
            return
        }
        if (rec.resumo.alvoId === "movimento_lancar") {
            movimento.abrirCom(d.tipo, rec)
            return
        }
        const m = extrato?.linhas.find(x => x.id === rec.estado.id)
        if (m?.estornavel && !m.estornado)
            estornar(m, rec)
        else
            ServicosDaTela.avisar(m?.estornado ? "Este movimento já foi estornado." : "Não encontrei o movimento para estornar. Confira o extrato.", "info")
    }
    function novaConta() {
        if (ServicosDaTela.podeGerente("financeiro", true)) {
            cadastro.abrirCom(null)
            return
        }
        protegerConsulta(false)
        ServicosDaTela.comGerente("financeiro", () => {
            carregar()
            cadastro.abrirCom(null)
        })
    }
    function hoje() {
        return Qt.formatDate(new Date(), "dd/MM/yyyy")
    }

    // Celular: uma parte de cada vez, escolhida nas pílulas.
    Pilulas {
        nome: "O que mostrar"
        id: pilulasContas
        visible: Tema.estreito
        width: parent.width
        modelo: [{ id: "contas", nome: "Contas" }, { id: "extrato", nome: "Extrato" }]
        atual: secao.parte
        onEscolhido: id => secao.parte = id
    }

    // O Financeiro precisa saber quando rolar a página para mostrar o extrato.
    implicitHeight: corpoContas.anchors.topMargin + corpoContas.implicitHeight

    RowLayout {
        id: corpoContas
        anchors.fill: parent
        anchors.topMargin: pilulasContas.visible ? pilulasContas.height + Tema.e3 : 0
        spacing: Tema.medida.vaoLinha

        // As contas
        ColumnLayout {
            visible: !Tema.estreito || secao.parte === "contas"
            spacing: Tema.e2
            Layout.preferredWidth: Tema.estreito ? -1 : Math.min(Tema.medida.linhaDupla * 6 - Tema.raioCartao, corpoContas.width / 3)
            Layout.fillWidth: Tema.estreito
            Layout.fillHeight: true
            Titulo { text: "Contas"; font: Tema.letra.tituloCartao }
            QuadroDaLoja {
                id: quadro
                readonly property real saldo: Math.min(Tema.medida.linhaDupla * 2, width / 3)
                colunas: [{titulo: "Nome"}, {titulo: "Saldo", largura: saldo, direita: true}]
                ListaBase {
                    id: lista
                    objectName: "listaDeContas"
                    anchors.fill: parent
                    model: secao.contas
                    delegate: LinhaBase {
                        id: cartao
                        required property var modelData
                        required property int index
                        readonly property bool escolhida: modelData.id === secao.contaId
                        readonly property string tipo: modelData.ativo ? modelData.tipo === "banco" ? "Banco" : "Dinheiro" : "desativada"
                        readonly property string saldo: "R$ " + Tema.valor(modelData.saldo, "financeiro")
                        ordemDaLinha: index
                        linhaAberta: escolhida
                        duasLinhas: true
                        nomeDaLinha: [modelData.nome, tipo, saldo].filter(Boolean).join(", ")
                        onAbriuLinha: secao.abrir(modelData.id)

                        ColunaDaLoja {
                            titulo: cartao.modelData.nome
                            letra: cartao.letraDoNome
                            tinta: cartao.modelData.ativo ? cartao.corDoNome : cartao.corDoApoio
                            apoio: cartao.tipo
                            quebrar: true
                        }
                        ColunaDaLoja {
                            largura: quadro.saldo
                            titulo: cartao.saldo
                            direita: true
                            quebrar: true
                        }
                    }
                    footer: ColumnLayout {
                        width: lista.width
                        spacing: Tema.e2
                        Nota {
                            text: "O Caixa geral é o dinheiro guardado na loja (cofre). A gaveta de cada caixa fica no Caixa; a sangria pode vir para cá."
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                            Layout.topMargin: Tema.e3
                            Layout.leftMargin: Tema.e4
                            Layout.rightMargin: Tema.e4
                        }
                        Marcar {
                            text: "Mostrar desativadas"
                            Layout.leftMargin: Tema.e4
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
        }

        // O extrato
        SuperficieCartao {
            visible: !Tema.estreito || secao.parte === "extrato"
            implicitHeight: corpoExtrato.implicitHeight + 2 * corpoExtrato.anchors.margins
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredWidth: 0

            ColumnLayout {
                id: corpoExtrato
                anchors.fill: parent
                anchors.margins: Tema.e5
                spacing: Tema.e3

                RowLayout {
                    Layout.fillWidth: true
                    ColunaDaLoja {
                        titulo: secao.atual?.nome || ""
                        letra: Tema.letra.tituloCartao
                        apoio: secao.atual ? (secao.atual.tipo === "banco" ? "Banco" : "Dinheiro")
                            + " · Saldo inicial R$ " + Tema.valor(secao.atual.saldoInicial, "financeiro") : ""
                        quebrar: true
                    }
                    Botao {
                        visible: !!secao.atual
                        text: "Editar"
                        tipo: "secundario"
                        pequeno: true
                        icone: "lapis"
                        onClicked: cadastro.abrirCom(secao.atual)
                    }
                }
                Linha {
                    Layout.fillWidth: true
                    Rotulo { text: "Saldo hoje" }
                    ColunaDaLoja {
                        titulo: secao.atual ? "R$ " + Tema.valor(secao.atual.saldo, "financeiro") : ""
                        letra: Tema.letra.numero
                        direita: !Tema.estreito
                        tinta: !Tema.ocultarGrupo("financeiro") && secao.atual?.saldo.startsWith("-") ? Tema.vermelho : Tema.acao
                        quebrar: true
                    }
                }
                Nota {
                    visible: !!secao.atual && !secao.atual.ativo
                    text: "Conta desativada. Use Editar para voltar a usar."
                    Layout.fillWidth: true
                }
                Flow {
                    spacing: Tema.e2
                    Layout.fillWidth: true
                    visible: !!secao.atual && secao.atual.ativo
                    Botao { text: "Entrada"; icone: "mais"; pequeno: true; tipo: "secundario"; onClicked: movimento.abrirCom("entrada") }
                    Botao { text: "Saída"; icone: "sair"; pequeno: true; tipo: "secundario"; onClicked: movimento.abrirCom("saida") }
                    Botao { text: "Transferir"; icone: "trocas"; pequeno: true; tipo: "secundario"; onClicked: transferencia.abrirCom() }
                    Botao { text: "Conferir saldo"; icone: "vistoCirculo"; pequeno: true; tipo: "secundario"; onClicked: conferencia.abrirCom() }
                }
                QuadroDaLoja {
                    id: movimentos
                    readonly property real dataMov: Tema.medida.linhaDupla + Tema.medida.subaba
                    readonly property real valor: Tema.medida.linhaDupla + Tema.medida.linha
                    readonly property real acao: Tema.medida.linhaDupla + Tema.e6
                    compacto: width < Tema.medida.janelinhaLista
                    Layout.minimumHeight: compacto ? Tema.medida.linhaDupla * 3 : Tema.medida.linhaDupla * 2 + Tema.raioCartao
                    implicitHeight: Layout.minimumHeight
                    colunas: [{titulo: "Data", largura: dataMov}, {titulo: "Movimento"},
                              {titulo: "Valor (R$)", largura: valor, direita: true},
                              {titulo: "Saldo (R$)", largura: valor, direita: true}, {titulo: "", largura: acao}]
                    ListaBase {
                        id: listaExtrato
                        objectName: "listaDoExtrato"
                        footer: FolgaDoFim { objectName: "fimDeListaDoExtrato" }
                        anchors.fill: parent
                        readonly property bool empilhar: movimentos.compacto
                        model: secao.extrato ? secao.extrato.linhas : []
                        delegate: LinhaBase {
                            id: mov
                            required property int index
                            required property var modelData
                            readonly property var m: modelData
                            readonly property string tituloMovimento: Tema.sigiloTexto(m.descricao, "financeiro")
                            readonly property string descricao: [m.tipo, m.categoria, m.futuro ? "ainda não saiu" : "",
                                m.estornado ? "Estornado · " + Tema.sigiloTexto(m.motivoEstorno, "financeiro") : ""].filter(Boolean).join(" · ")
                            readonly property string valor: (m.entrada ? "+ " : "− ") + (listaExtrato.empilhar ? "R$ " : "") + Tema.valor(m.valor, "financeiro")
                            readonly property string saldo: m.estornado ? "" : (listaExtrato.empilhar ? "R$ " : "") + Tema.valor(m.saldo, "financeiro")
                            readonly property color tinta: m.estornado ? Tema.apagadoNo(corDoFundo) : corDoTexto
                            readonly property color destaque: m.estornado || Tema.ocultarGrupo("financeiro") ? tinta : Tema.tintaNo(corDoFundo, m.entrada ? Tema.verdeEscuro : Tema.vermelho)
                            ordemDaLinha: index
                            readonly property bool cheque: m.tipo === "Depósito de cheque" || m.tipo === "Cheque devolvido"
                            onAbriuLinha: {
                                if (m.contaPagarId) secao.verConta(m.contaPagarId, m.id)
                                else if (cheque) secao.verCheques()
                            }
                            nomeDaLinha: [m.data, tituloMovimento, descricao, valor, saldo].filter(Boolean).join(", ")
                            ColunaDaLoja {
                                visible: !listaExtrato.empilhar
                                largura: movimentos.dataMov
                                titulo: mov.m.data
                                tinta: mov.tinta
                            }
                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                spacing: 0
                                ColunaDaLoja {
                                    titulo: mov.tituloMovimento
                                    apoio: (listaExtrato.empilhar ? mov.m.data + " · " : "") + mov.descricao
                                    tinta: mov.tinta
                                    dica: [titulo, apoio, mov.m.estornavel ? "" : mov.m.contaPagarId ? "Confira em A pagar" : mov.cheque ? "Confira em Cheques" : ({
                                        Sangria: "Confira no Caixa", Suprimento: "Confira no Caixa"
                                    })[mov.m.tipo]].filter(Boolean).join("\n")
                                }
                                ColunaDaLoja {
                                    visible: listaExtrato.empilhar
                                    titulo: mov.valor
                                    tinta: mov.destaque
                                    apoio: mov.saldo
                                }
                            }
                            ColunaDaLoja {
                                visible: !listaExtrato.empilhar
                                largura: movimentos.valor
                                titulo: mov.valor
                                direita: true
                                tinta: mov.destaque
                            }
                            ColunaDaLoja {
                                visible: !listaExtrato.empilhar
                                largura: movimentos.valor
                                titulo: mov.saldo
                                direita: true
                            }
                            larguraDosBotoes: listaExtrato.empilhar && !m.estornavel ? 0 : movimentos.acao
                            botoesDaLinha: Botao {
                                id: estornarMovimento
                                visible: mov.m.estornavel
                                text: "Estornar"
                                pequeno: true
                                tipo: "discreto"
                                onClicked: secao.estornar(mov.m)
                            }
                        }
                        VazioDaLista {
                            anchors.fill: parent
                            visible: listaExtrato.count === 0
                            titulo: "Nenhum movimento ainda."
                        }
                    }
                }
            }
        }
    }

    // ---------- Cadastro da conta ----------
    Painel {
        id: cadastro
        objectName: "cadastroContaLoja"
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: cadastro.id_ ? "Editar conta" : "Nova conta da loja"
        property string id_: ""
        property string erro: ""
        // Caso 5 da navegação contextual (0.9.18): aberto pela transferência
        // sem conta de destino. A transferência fica aberta embaixo, com o que
        // já foi digitado; ao salvar, volta a ela com a conta nova escolhida
        // (sem transferir: quem transfere é o clique em "Transferir").
        property bool paraTransferencia: false
        width: Math.min(Tema.medida.janelinha, Tema.largura - Tema.raioCartao)
        property string inicio: ""
        readonly property var guardaDoPainel: RascunhoDaTela {
            janelinhaVinculada: cadastro
            comando: "conta_loja_salvar"
            permissaoDaArea: "financeiro"
            ondeDescarta: cadastro.titulo
            camposDoPainel: () => Object.assign({inicio: cadastro.inicio}, cadastro.dados())
            temOQueGuardar: () => JSON.stringify(cadastro.dados()) !== cadastro.inicio
        }
        voltarUmPasso: () => guardaDoPainel.sairDoPainel()
        onAboutToHide: guardaDoPainel.pararCampos()
        function base(c) {
            return {id: c?.id || "", nome: c?.nome || "", tipo: c?.tipo || "banco",
                    saldoInicial: c?.saldoInicial || "", ativo: c ? c.ativo : true}
        }
        function dados() {
            return {id: id_, nome: cNome.texto, tipo: cTipo.indice === 1 ? "caixa" : "banco",
                    saldoInicial: cInicial.texto, ativo: cAtiva.checked}
        }
        function abrirCom(c, rec) {
            if (!guardaDoPainel.prepararOperacao(rec)) return
            inicio = JSON.stringify(base(c))
            const d = rec?.estado || base(c)
            id_ = d.id
            erro = ""
            paraTransferencia = false
            cNome.texto = d.nome
            cTipo.indice = d.tipo === "caixa" ? 1 : 0
            cInicial.texto = d.saldoInicial
            cAtiva.checked = d.ativo
            guardaDoPainel.iniciarCampos()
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
            const pedidoComChave = guardaDoPainel.pedido(dados())
            if (!pedidoComChave) return
            ServicosDaTela.chamarGerente("conta_loja_salvar", pedidoComChave, r => {
                if (!r.ok) {
                    erro = r.erro
                    return
                }
                const destino = paraTransferencia && transferencia.opened
                guardaDoPainel.operacaoFeita()
                close()
                if (destino) {
                    // A conta de origem (a escolhida) não muda.
                    secao.carregar()
                    transferencia.escolherDestino(r.dados)
                    return
                }
                secao.contaId = r.dados
                secao.carregar()
            })
        }
        contentItem: ColumnLayout {
            enabled: !cadastro.guardaDoPainel.desativadoId
            visible: !cadastro.guardaDoPainel.acessoEncerrado
            spacing: 12
            Campo { id: cNome; corretor: "conta_loja_salvar"; valorEnviado: d => d.nome; rotulo: "Nome"; dica: "Ex.: Sicoob, Banco do Brasil, Cofre"; maximo: 40; Layout.fillWidth: true }
            Linha {
                spacing: 12
                Layout.fillWidth: true
                Selecao { id: cTipo; rotulo: "Tipo"; modelo: ["Banco", "Dinheiro (cofre)"]; Layout.fillWidth: true }
                Campo {
                    id: cInicial
                    grupoPrivado: "financeiro"
                    rotulo: "Saldo no começo"
                    prefixo: "R$"
                    numerico: true
                    maximo: 14
                    Layout.preferredWidth: 200
                    onConfirmado: confirmarCadastro.forceActiveFocus()
                }
            }
            Nota {
                text: "Saldo no começo: o que tinha na conta quando começou a usar o Rustinho."
                font.pixelSize: 13
                Layout.fillWidth: true
            }
            Marcar {
                id: cAtiva
                text: "Conta em uso"
                visible: cadastro.id_ !== ""
                enabled: cadastro.id_ !== "caixa-geral"
            }
            Nota {
                visible: !cAtiva.enabled && cAtiva.visible
                text: "O Caixa geral fica sempre em uso."
                Layout.fillWidth: true
            }
            TextoErro { text: Tema.sigiloTexto(cadastro.erro, "financeiro") }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { id: confirmarCadastro; text: "Salvar"; icone: "check"; onClicked: cadastro.salvar() }
            }
        }
    }

    // ---------- Entrada ou saída ----------
    Painel {
        id: movimento
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: (movimento.tipo === "entrada" ? "Entrada em " : "Saída de ") + (secao.atual ? secao.atual.nome : "")
        property string tipo: "entrada"
        property string erro: ""
        readonly property var cats: secao.categorias.filter(c => c.tipo === (tipo === "entrada" ? "receita" : "despesa"))
        width: Math.min(Tema.medida.janelinha, Tema.largura - Tema.raioCartao)
        property string inicio: ""
        readonly property var guardaDoPainel: RascunhoDaTela {
            janelinhaVinculada: movimento
            comando: "movimento_lancar"
            permissaoDaArea: "financeiro"
            ondeDescarta: movimento.tipo === "entrada" ? "Entrada na conta" : "Saída da conta"
            camposDoPainel: () => movimento.dados()
            temOQueGuardar: () => !!mDescricao.texto.trim() || !!mValor.texto.trim() || mCategoria.indice > 0 || mData.texto !== movimento.inicio
        }
        voltarUmPasso: () => guardaDoPainel.sairDoPainel()
        onAboutToHide: guardaDoPainel.pararCampos()
        function dados() {
            return {contaId: secao.contaId, tipo: tipo, valor: mValor.texto, data: mData.texto, descricao: mDescricao.texto,
                    categoriaId: mCategoria.indice > 0 ? cats[mCategoria.indice - 1]?.id || "" : ""}
        }
        function abrirCom(t, rec) {
            if (!guardaDoPainel.prepararOperacao(rec)) return
            tipo = t
            const d = rec?.estado
            const indice = d?.categoriaId ? cats.findIndex(c => c.id === d.categoriaId) + 1 : 0
            if (d?.categoriaId && !indice) {
                ServicosDaTela.avisar("A categoria não está mais na lista. A anotação continua nos Rascunhos.", "info")
                return
            }
            erro = ""
            inicio = secao.hoje()
            mValor.texto = d?.valor || ""
            mData.texto = d ? d.data : inicio
            mDescricao.texto = d?.descricao || ""
            mCategoria.indice = indice
            guardaDoPainel.iniciarCampos()
            open()
            mDescricao.focar()
        }
        function salvar() {
            const pedidoComChave = guardaDoPainel.pedido(dados())
            if (!pedidoComChave) return
            ServicosDaTela.chamarGerente("movimento_lancar", pedidoComChave, r => {
                if (!r.ok) {
                    erro = r.erro
                    return
                }
                guardaDoPainel.operacaoFeita()
                close()
                secao.carregar()
            })
        }
        contentItem: ColumnLayout {
            enabled: !movimento.guardaDoPainel.desativadoId
            visible: !movimento.guardaDoPainel.acessoEncerrado
            spacing: 12
            Nota {
                text: movimento.tipo === "entrada" ? "Dinheiro que entrou fora das vendas: rendimento, dinheiro do dono, devolução..."
                                                   : "Saída sem conta lançada: tarifa do banco, retirada do dono... (contas e boletos: use o A pagar)"
                font.pixelSize: 14
                Layout.fillWidth: true
            }
            Campo { id: mDescricao; corretor: "movimento_lancar"; valorEnviado: d => d.descricao; rotulo: "Do que é"; maximo: 80; Layout.fillWidth: true; onConfirmado: mValor.focar() }
            RowLayout {
                spacing: 12
                Layout.fillWidth: true
                Campo { id: mValor; grupoPrivado: "financeiro"; rotulo: "Valor"; prefixo: "R$"; numerico: true; maximo: 14; Layout.fillWidth: true; onConfirmado: mData.focar() }
                Campo { id: mData; onConfirmado: confirmarMovimento.forceActiveFocus(); rotulo: "Data"; maximo: 10; Layout.preferredWidth: 150 }
            }
            Selecao {
                id: mCategoria
                rotulo: "Categoria"
                modelo: [movimento.tipo === "entrada" ? "Escolha a categoria" : "Sem categoria"].concat(movimento.cats.map(c => c.nome))
                Layout.fillWidth: true
            }
            TextoErro { text: Tema.sigiloTexto(movimento.erro, "financeiro") }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { id: confirmarMovimento; text: "Lançar"; icone: "check"; onClicked: movimento.salvar() }
            }
        }
    }

    // ---------- Transferir ----------
    Painel {
        id: transferencia
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Transferir de " + (secao.atual ? secao.atual.nome : "")
        property string erro: ""
        readonly property var outras: secao.contas.filter(c => c.ativo && c.id !== secao.contaId)
        width: Math.min(Tema.medida.janelinha, Tema.largura - Tema.raioCartao)
        property string inicio: ""
        readonly property var guardaDoPainel: RascunhoDaTela {
            janelinhaVinculada: transferencia
            comando: "transferir"
            permissaoDaArea: "financeiro"
            ondeDescarta: "Transferência"
            camposDoPainel: () => transferencia.dados()
            temOQueGuardar: () => !!tValor.texto.trim() || !!tDescricao.texto.trim() || tPara.indice > 0 || tData.texto !== transferencia.inicio
        }
        voltarUmPasso: () => guardaDoPainel.sairDoPainel()
        onAboutToHide: guardaDoPainel.pararCampos()
        function dados() {
            return {de: secao.contaId, para: outras[tPara.indice]?.id || "", valor: tValor.texto,
                    data: tData.texto, descricao: tDescricao.texto}
        }
        function abrirCom(rec) {
            if (!guardaDoPainel.prepararOperacao(rec)) return
            const d = rec?.estado
            const indice = d?.para ? outras.findIndex(c => c.id === d.para) : 0
            if (indice < 0) {
                ServicosDaTela.avisar("A conta de destino não está mais na lista. Confira as contas.", "info")
                return
            }
            erro = ""
            inicio = secao.hoje()
            tValor.texto = d?.valor || ""
            tData.texto = d ? d.data : inicio
            tDescricao.texto = d?.descricao || ""
            tPara.indice = indice
            guardaDoPainel.iniciarCampos()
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
            const pedidoComChave = guardaDoPainel.pedido(dados())
            if (!pedidoComChave) return
            ServicosDaTela.chamarGerente("transferir", pedidoComChave, r => {
                if (!r.ok) {
                    erro = r.erro
                    return
                }
                guardaDoPainel.operacaoFeita()
                close()
                secao.carregar()
            })
        }
        contentItem: ColumnLayout {
            enabled: !transferencia.guardaDoPainel.desativadoId
            visible: !transferencia.guardaDoPainel.acessoEncerrado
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
                Campo { id: tValor; grupoPrivado: "financeiro"; rotulo: "Valor"; prefixo: "R$"; numerico: true; maximo: 14; Layout.fillWidth: true; onConfirmado: tData.focar() }
                Campo { id: tData; onConfirmado: tDescricao.focar(); rotulo: "Data"; maximo: 10; Layout.preferredWidth: 150 }
            }
            Campo { id: tDescricao; onConfirmado: confirmarTransferencia.forceActiveFocus(); corretor: "transferir"; valorEnviado: d => d.descricao; rotulo: "Observação (opcional)"; maximo: 60; Layout.fillWidth: true }
            TextoErro { text: Tema.sigiloTexto(transferencia.erro, "financeiro") }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { id: confirmarTransferencia; text: "Transferir"; icone: "check"; enabled: transferencia.outras.length > 0; onClicked: transferencia.salvar() }
            }
        }
    }

    // ---------- Conferir saldo ----------
    Painel {
        id: conferencia
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Conferir saldo"
        property string erro: ""
        width: Math.min(Tema.medida.janelinha, Tema.largura - Tema.raioCartao)
        // Prévia sobre o saldo consultado. Ao confirmar, o núcleo confere de novo na gravação.
        readonly property string diferenca: {
            if (!visible || Tema.ocultarGrupo("financeiro") || !secao.atual || !real.texto.trim()) return ""
            const r = Api.chamar("numero_somar", { tipo: "dinheiro", somar: [real.texto], subtrair: [secao.atual.saldo] })
            return r.ok ? r.dados.texto : ""
        }
        function abrirCom() {
            erro = ""
            real.texto = ""
            open()
            real.focar()
        }
        function salvar() {
            ServicosDaTela.chamarGerente("conta_loja_conferir", { contaId: secao.contaId, saldo: real.texto }, r => {
                if (!r.ok) {
                    erro = r.erro
                    return
                }
                close()
                ServicosDaTela.avisar(r.dados === "0,00" ? "Saldo certinho." : "Ajuste lançado.", "ok")
                secao.carregar()
            })
        }
        contentItem: ColumnLayout {
            spacing: 12
            Nota {
                text: "Pelo Rustinho, " + (secao.atual ? secao.atual.nome + " tem R$ " + Tema.valor(secao.atual.saldo, "financeiro") : "") +
                      ". Digite o saldo do extrato ou o que contou no cofre. A diferença vira um ajuste."
                font: Tema.letra.apoio
                Layout.fillWidth: true
            }
            Campo {
                id: real
                grupoPrivado: "financeiro"
                aceitaDigitacaoCoberta: true
                rotulo: "Saldo de verdade"
                prefixo: "R$"
                numerico: true
                maximo: 14
                altura: 52
                tamanhoFonte: 22
                Layout.fillWidth: true
                onConfirmado: confirmarSaldo.forceActiveFocus()
            }
            Nota {
                visible: conferencia.diferenca !== ""
                text: visible ? "Diferença prevista de R$ " + conferencia.diferenca + "." : ""
                Layout.fillWidth: true
            }
            TextoErro { text: Tema.sigiloTexto(conferencia.erro, "financeiro") }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { id: confirmarSaldo; text: "Conferir"; icone: "check"; onClicked: conferencia.salvar() }
            }
        }
    }

    PerguntaMotivo { id: motivo; onFeito: secao.carregar() }

    Component.onCompleted: carregar()
}
