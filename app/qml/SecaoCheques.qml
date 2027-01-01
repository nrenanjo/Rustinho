import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Cheques recebidos: em carteira (por "bom para"), depositar, repassar,
// devolvido.
FocusScope {
    id: secao
    readonly property var paineisProtegidos: [conferencia, repasse, deposito, devolucao, motivo, conta.janelaDeEscolha]
    // H16 (7.2, técnica DP-26): a linha tocada fica escolhida e mostra as ações
    // que antes só apareciam com o mouse em cima (no toque não há "em cima").
    property string linhaEscolhida: ""
    property var painel: null
    property string quais: "carteira"
    property var contas: []
    property bool buscou: false
    property var buscasDaTela: null
    readonly property bool cobrirNumero: Tema.ocultarGrupo("financeiro")
    onCobrirNumeroChanged: {
        // Uma busca pode confirmar um número mesmo com a coluna já coberta.
        // Refazer o filtro na hora, sem renovar a consulta nem perder a posição.
        if (painel && (busca.texto || espera.running)) {
            espera.stop()
            lugar.refazer(() => secao.carregar(true))
        }
    }
    function retomarBuscas(memoria, comDestino, buscaInicial) {
        const antes = quais
        if (buscaInicial)
            quais = "todos"
        else if (!comDestino)
            quais = memoria.ultima("cheques", ["carteira", "todos"], quais)
        buscasDaTela = memoria
        if (memoria.mostrar(busca, "cheques", quais, comDestino, "", buscaInicial) || antes !== quais)
            carregar(true)
    }
    // A consulta do Início seleciona e mostra a linha completa. O depósito continua sendo uma ação explícita.
    function mostrarCheque(id) {
        const i = painel ? painel.cheques.findIndex(c => c.id === id) : -1
        if (i < 0)
            return
        linhaEscolhida = id
        lista.irParaLinha(i)
    }
    onQuaisChanged: {
        if (buscasDaTela) {
            espera.stop()
            buscasDaTela.mostrar(busca, "cheques", quais)
        }
    }

    function protegerConsulta(geral) {
        if (geral) return
        conta.limparEscolha()
        deposito.bancos = []
        conferencia.limpar()
        conferencia.close()
        if (devolucao.visible) devolucao.guardaDoPainel.conferirPainel()
        for (const ficha of [repasse, deposito, devolucao]) {
            if (ficha === devolucao && devolucao.guardaDoPainel.falhou) continue
            if (ficha.visible) ficha.close()
            ficha.cheque = null
        }
        if (motivo.visible) motivo.guardaDoPainel.conferirPainel()
        motivo.mensagem = motivo.titulo = ""
        motivo.acao = null
        repasse.escolhidas = []
        repasse.parcelas = []
        linhaEscolhida = ""
        painel = null
        contas = []
    }
    function carregar(automatica) {
        const r = Api.chamar("cheques_painel", { texto: busca.texto, quais: quais, cobrirNumero: cobrirNumero,
                                                semRenovar: automatica === true })
        buscou = true
        if (!r.ok) {
            protegerConsulta(false)
            if (!automatica) ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        painel = r.dados
        const c = Api.chamar("contas_loja", {})
        contas = c.ok ? c.dados : []
    }
    // As perguntas sobre um cheque nascem aqui, e não na linha: a linha pode sair da tela (a lista se pôs em dia, a janela mudou
    // de tamanho) antes da resposta, e a resposta tem de valer do mesmo jeito.
    function retomarAnotacao(rec) {
        const r = Api.chamar("cheques_painel", {texto: "", quais: "todos", cobrirNumero: cobrirNumero})
        const ch = r.ok && r.dados.cheques.find(x => x.id === rec.estado.id)
        if (!ch || ch.situacao !== rec.estado.situacao) {
            ServicosDaTela.avisar(r.ok ? "A situação do cheque mudou. Confira a lista." : r.erro, "info")
            return
        }
        if (rec.resumo.alvoId === "cheque_repassar")
            repassar(ch, rec)
        else
            devolucao.abrirCom(ch, rec)
    }
    function repassar(ch, rec) {
        if (conferencia.verificar(ch)) return
        const mensagem = () => "R$ " + Tema.valor(ch.valor, "financeiro") + ". Ex.: pagou o fornecedor com ele."
        const titulo = () => "Repassar o cheque nº " + Tema.mascaraGrupo(ch.numero, "financeiro") + "?"
        motivo.perguntar(Qt.binding(titulo), Qt.binding(mensagem), "Repassar",
                         null, "Para quem", "principal", {comando: "cheque_repassar", nome: "Repassar cheque",
                         area: "financeiro", campos: {id: ch.id, situacao: ch.situacao}}, rec)
    }
    // D-09: a senha da consulta do Financeiro não vale para desfazer.
    // R19 (DP-18): no cheque devolvido, desfaz a devolução; é sempre do gerente (o núcleo confere).
    function desfazer(ch) {
        const devolvido = ch.situacao === "devolvido"
        if (!devolvido && conferencia.verificar(ch))
            return
        const efeito = devolvido
            ? (ch.conta !== "" ? " volta a ficar depositado em " + ch.conta + ", e a saída da conta é estornada."
                               : " volta a ficar em carteira.")
              + " Se a devolução lançou uma dívida no Receber, ela é cancelada. Só o gerente pode."
            : " volta a ficar em carteira."
              + (ch.situacao === "repassado" ? " Se pagou contas, os valores voltam a ficar em aberto e a sobra sai do crédito com o fornecedor. Se já usou o crédito, estorne esse pagamento primeiro." : "")
        const mensagem = () => "O cheque nº " + Tema.mascaraGrupo(ch.numero, "financeiro") + efeito
        ServicosDaTela.confirmar(devolvido ? "Desfazer a devolução do cheque?" : "Devolver o cheque à carteira?",
                         Qt.binding(mensagem),
                         devolvido ? "Desfazer a devolução" : "Devolver à carteira", () => ServicosDaTela.chamarGerente("cheque_desfazer", { id: ch.id }, r => {
                             // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                             if (!r.ok && !ServicosDaTela.oferecerReferencia(r, null))
                                 // A notificação acompanha a pessoa fora do Financeiro.
                                 ServicosDaTela.avisar(r.erro.replace(/R\$ ?-?[\d.]+,\d\d/g, "R$ •••"), "erro")
                             carregar()
                         }))
    }
    function aoEsc() {
        if (busca.texto !== "") {
            busca.texto = ""
            carregar()
            return true
        }
        return false
    }

    Timer { id: espera; interval: 200; onTriggered: secao.carregar() }

    implicitHeight: corpoCheques.implicitHeight

    ColumnLayout {
        id: corpoCheques
        anchors.fill: parent
        spacing: Tema.e3

        Linha {
            visible: secao.quais === "carteira"
            // T042: por cima da linha da barra de pesquisa logo abaixo: o halo da barra passa atrás, não por cima.
            z: 1
            colunasEstreito: 2
            spacing: Tema.e3
            Layout.fillWidth: true
            CartaoNumero {
                emDestaque: true
                rotulo: "Em carteira"
                valor: secao.painel ? Tema.valor(secao.painel.emCarteira, "financeiro") : ""
                nota: secao.painel ? secao.painel.quantosEmCarteira + (secao.painel.quantosEmCarteira === 1 ? " cheque" : " cheques") : ""
            }
            CartaoNumero {
                rotulo: "Pode depositar"
                valor: secao.painel ? Tema.valor(secao.painel.bonsAteHoje, "financeiro") : ""
                corValor: Tema.verdeEscuro
            }
            CartaoNumero {
                rotulo: "Próximos 30 dias"
                valor: secao.painel ? Tema.valor(secao.painel.proximos30Dias, "financeiro") : ""
            }
            CartaoNumero {
                rotulo: "Devolvidos"
                valor: secao.painel ? Tema.valor(secao.painel.devolvidos, "financeiro") : ""
                corValor: !Tema.ocultarGrupo("financeiro") && secao.painel && secao.painel.devolvidos !== "0,00" ? Tema.vermelho : Tema.tinta
            }
        }

        // T056 (pedido do proprietário, 20/11/2026, com Orçamentos como
        // referência): os filtros numa linha própria; embaixo, a busca na
        // largura toda.
        Pilulas {
            nome: "Quais cheques mostrar"
            pequenas: true
            modelo: [{ id: "carteira", nome: "Em carteira" }, { id: "todos", nome: "Todos" }]
            atual: secao.quais
            onEscolhido: id => {
                secao.quais = id
                secao.carregar()
                lista.positionViewAtBeginning()
            }
        }
        Campo {
            id: busca
            icone: "busca"
            dica: secao.cobrirNumero ? "Procurar: quem assinou, cliente ou banco" : "Procurar: número, quem assinou, cliente ou banco"
            Layout.fillWidth: true
            onEditado: espera.restart()
        }

        QuadroDaLoja {
            id: quadro
            readonly property bool todos: secao.quais === "todos"
            // Mesmo com a coluna de situação, reservar o nome do cliente antes de alargar as ações.
            readonly property bool justo: width < Tema.medida.janelinha * 2
            readonly property real numero: justo ? Tema.medida.linha * 2 : Tema.medida.linhaDupla * 2 + Tema.e5
            readonly property real dataCheque: justo ? Tema.medida.linha * 2 : prazo
            readonly property real prazo: Tema.medida.linhaDupla * 2
            readonly property real valor: Tema.medida.linhaDupla + Tema.medida.linha
            readonly property real acoes: width < Tema.medida.janelinhaMaxima + prazo * (todos ? 4 : 2)
                                          ? Tema.medida.linhaDupla * 3 + Tema.e5 : Tema.medida.linhaDupla * 6
            compacto: width < Tema.medida.janelinhaMaxima + (todos ? Tema.medida.linha : 0)
            Layout.minimumHeight: compacto ? Tema.medida.linhaDupla * 3 + Tema.margem : Tema.medida.linhaDupla * 2 + Tema.raioCartao
            implicitHeight: Layout.minimumHeight
            colunas: [{titulo: "Cheque", largura: numero}, {titulo: "Cliente"}, {titulo: "Bom para", largura: dataCheque}]
                .concat(todos ? [{titulo: "Situação", largura: prazo}] : [])
                .concat([{titulo: "Valor (R$)", largura: valor, direita: true}, {titulo: "Ações", largura: acoes, direita: true}])
            ListaBase {
                id: lista
                objectName: "listaDeCheques"
                footer: FolgaDoFim { objectName: "fimDeListaDeCheques" }
                anchors.fill: parent
                model: secao.painel ? secao.painel.cheques : []
                LugarDaLista { id: lugar; lista: lista }
                EmDia {
                    ativo: secao.visible
                    comando: "cheques_painel"
                    acao: "financeiro"
                    dados: ({ texto: busca.texto, quais: secao.quais, cobrirNumero: secao.cobrirNumero })
                    mostrado: secao.painel
                    lista: lista
                    esperar: espera.running
                    onMudou: lugar.refazer(() => secao.carregar(true))
                }
                delegate: Rectangle {
                    id: linha
                    required property var modelData
                    required property int index
                    readonly property var ch: modelData
                    width: lista.width
                    readonly property bool linhaInteira: true
                    readonly property bool atualNaLista: ListView.isCurrentItem
                    readonly property bool escolhida: secao.linhaEscolhida === ch.id || Tema.celular || (!quadro.compacto && atualNaLista)
                    readonly property string observacao: [ch.conta ? "em " + ch.conta : "", ch.situacaoEm, Tema.sigiloTexto(ch.observacoes, "financeiro")].filter(Boolean).join(" · ")
                    readonly property string valor: Tema.valor(ch.valor, "financeiro")
                    readonly property string numero: "Nº " + Tema.mascaraGrupo(ch.numero, "financeiro")
                    readonly property string cliente: ch.cliente || ch.emitente || "sem nome"
                    readonly property string emitente: ch.emitente && ch.emitente !== cliente ? "assinado por " + ch.emitente : ""
                    readonly property string descricaoDaLinha: [numero, cliente, emitente, ch.banco, ch.bomPara, chip, observacao, valor].filter(Boolean).join(", ")
                    implicitHeight: Math.max(Tema.medida.linha + Tema.e3 / 2, conteudoCh.implicitHeight + Tema.e3, quadro.compacto ? 0 : acoesCh.height + Tema.e2)
                        + (quadro.compacto && acoesCh.height ? acoesCh.height + Tema.e2 : 0)
                    // O clique ou o foco revela novas ações. Só depois da quebra
                    // dos botões a lista sabe a altura inteira da linha escolhida.
                    onHeightChanged: {
                        if (secao.linhaEscolhida === ch.id)
                            Qt.callLater(mostrarEscolhida)
                    }
                    function mostrarEscolhida() {
                        if (secao.linhaEscolhida !== ch.id || lista.itemAtIndex(index) !== linha)
                            return
                        lista.forceLayout()
                        lista.positionViewAtIndex(index, ListView.Contain)
                    }
                    readonly property string chip: ch.situacao !== "carteira" ? ch.nomeSituacao || ""
                                                   : ch.atrasado ? "Passou do dia"
                                                   : ch.podeDepositar ? "Pode depositar"
                                                   : ch.diasPara === 1 ? "Amanhã" : ch.diasPara ? "Em " + ch.diasPara + " dias" : "Em carteira"
                    color: atualNaLista ? Tema.selecao : index % 2 ? Tema.zebra : Tema.cartao
                    palette.window: color
                    Accessible.role: Accessible.ListItem
                    Accessible.name: descricaoDaLinha
                    Accessible.onPressAction: abrir()
                    function abrir() {
                        secao.linhaEscolhida = ch.id
                        lista.irParaLinha(index, true)
                        if (ch.situacao === "carteira")
                            deposito.abrirCom(ch)
                    }
                    Keys.onReturnPressed: evento => { if (!evento.isAutoRepeat && !lista.linhaTrocouSozinha()) abrir() }
                    Keys.onEnterPressed: evento => { if (!evento.isAutoRepeat && !lista.linhaTrocouSozinha()) abrir() }
                    PressaoLinha { id: pressaoLinha1 }
                    TapHandler {
                        onTapped: p => {
                            if (!pressaoLinha1.clique(p) || ServicosDaTela.descartandoCliqueNaLista || ServicosDaTela.conferirToqueAgora() === true)
                                return
                            if (acoesCh.contains(acoesCh.mapFromItem(linha, p.position))) return
                            if (quadro.compacto) {
                                lista.irParaLinha(index, true)
                                secao.linhaEscolhida = linha.ch.id
                            } else linha.abrir()
                        }
                    }
                    // R11 (D-AUD-9) e decisão 5 do proprietário (25/11/2026): a linha é alcançável pelo teclado. Com o Tab,
                    // ela fica escolhida e os botões dela aparecem (e seguem no Tab); a marca lateral mostra onde está o foco.
                    activeFocusOnTab: true
                    onActiveFocusChanged: {
                        if (activeFocus) {
                            lista.irParaLinha(index, true)
                            secao.linhaEscolhida = linha.ch.id
                            ListView.view.positionViewAtIndex(linha.index, ListView.Contain)
                        }
                    }
                    RowLayout {
                        id: conteudoCh
                        x: Tema.estreito ? Tema.e3 : Tema.medida.folgaLinha
                        width: parent.width - 2 * x
                        spacing: Tema.medida.vaoLinha
                        y: (parent.height - height - (quadro.compacto && acoesCh.height ? acoesCh.height + Tema.e2 : 0)) / 2
                        ColunaDaLoja {
                            largura: quadro.compacto ? 0 : quadro.numero
                            titulo: linha.numero + (quadro.compacto ? " · " + linha.cliente : "")
                            apoio: quadro.compacto ? ["bom para " + linha.ch.bomPara, linha.chip, linha.ch.banco, linha.emitente, linha.observacao].filter(Boolean).join(" · ") : linha.ch.banco || ""
                            quebrar: quadro.compacto && (quadro.todos || linha.escolhida || linha.observacao !== "")
                        }
                        ColunaDaLoja {
                            visible: !quadro.compacto
                            titulo: linha.cliente
                            quebrar: quadro.justo
                            apoio: [linha.emitente, quadro.todos ? "" : linha.observacao].filter(Boolean).join(" · ")
                        }
                        ColunaDaLoja {
                            visible: !quadro.compacto
                            largura: quadro.dataCheque
                            titulo: linha.ch.bomPara
                            apoio: quadro.todos ? "" : linha.chip
                            secundaria: Tema.tintaNo(linha.color, linha.ch.atrasado ? Tema.vermelho : linha.ch.podeDepositar ? Tema.verdeEscuro : Tema.tintaSuave)
                        }
                        ColumnLayout {
                            visible: !quadro.compacto && quadro.todos
                            Layout.preferredWidth: quadro.prazo
                            Layout.fillWidth: false
                            Layout.maximumWidth: quadro.prazo
                            Layout.minimumWidth: quadro.prazo
                            spacing: 0
                            Chip {
                                texto: linha.ch.nomeSituacao || linha.chip
                                funcao: linha.ch.situacao === "devolvido" ? "erro" : linha.ch.situacao === "depositado" ? "certo" : "neutro"
                            }
                            ColunaDaLoja { visible: apoio !== ""; apoio: linha.observacao }
                        }
                        ColunaDaLoja {
                            largura: quadro.valor
                            titulo: (quadro.compacto ? "R$ " : "") + linha.valor
                            direita: true
                        }
                        Item { visible: !quadro.compacto; Layout.preferredWidth: quadro.acoes }
                    }
                    Flow {
                        id: acoesCh
                        width: quadro.compacto ? conteudoCh.width : quadro.acoes
                        anchors.right: parent.right
                        anchors.rightMargin: conteudoCh.x
                        y: quadro.compacto ? parent.height - height - Tema.e1 : (parent.height - height) / 2
                        spacing: Tema.e1
                        layoutDirection: Qt.RightToLeft
                        Botao {
                            visible: linha.ch.situacao === "carteira"
                            text: "Depositar"
                            tipo: "secundario"
                            pequeno: true
                            onClicked: deposito.abrirCom(linha.ch)
                        }
                        Botao {
                            visible: (linha.ch.situacao === "carteira" || linha.ch.situacao === "depositado") && linha.escolhida
                            text: "Devolvido"
                            tipo: "discreto"
                            pequeno: true
                            onClicked: devolucao.abrirCom(linha.ch)
                        }
                        Botao {
                            visible: linha.ch.situacao === "carteira" && linha.escolhida
                            text: "Pagar conta"
                            tipo: "secundario"
                            pequeno: true
                            onClicked: repasse.abrirCom(linha.ch)
                        }
                        Botao {
                            visible: linha.ch.situacao === "carteira" && linha.escolhida
                            text: "Repassar"
                            tipo: "discreto"
                            pequeno: true
                            onClicked: secao.repassar(linha.ch)
                        }
                        Botao {
                            visible: (quadro.todos || linha.escolhida)
                                     && (linha.ch.situacao === "depositado" || linha.ch.situacao === "repassado" || linha.ch.situacao === "devolvido")
                            text: "Desfazer"
                            tipo: "discreto"
                            pequeno: true
                            onClicked: secao.desfazer(linha.ch)
                        }
                    }
                }
                ColumnLayout {
                    anchors.centerIn: parent
                    width: Math.min(parent.width - 40, 620)
                    visible: secao.buscou && lista.count === 0
                    spacing: 8
                    Titulo {
                        text: busca.texto !== "" ? "Nada encontrado" : quadro.todos ? "Nenhum cheque registrado" : "Nenhum cheque em carteira"
                        font.pixelSize: 30
                        horizontalAlignment: Text.AlignHCenter
                        Layout.fillWidth: true
                    }
                    Nota {
                        visible: busca.texto === ""
                        text: "Cheque recebido na venda ou no crediário (forma “Cheque”) aparece aqui até ser depositado."
                        horizontalAlignment: Text.AlignHCenter
                        Layout.fillWidth: true
                    }
                }
            }
        }
    }

    Painel {
        id: conferencia
        objectName: "conferirCheque"
        titulo: "Conferir o cheque nº " + Tema.mascaraGrupo(cheque?.numero, "financeiro") + (cheque?.valor ? " · R$ " + Tema.valor(cheque.valor, "financeiro") : "")
        width: Math.min(690, Tema.largura - 24)
        property var cheque: null
        property var usos: []
        property bool novaConferencia: false
        property string manter: ""
        property string versao: ""
        property string erro: ""
        property string chave: ""
        function limpar() {
            cheque = null
            usos = []
            novaConferencia = false
            manter = versao = erro = chave = ""
        }
        onClosed: limpar()
        function verificar(ch, aviso) {
            const r = Api.chamar("cheques_painel", {conferirId: ch.id, cobrirNumero: secao.cobrirNumero})
            if (!r.ok || (r.dados.situacao && r.dados.situacao !== ch.situacao)
                    || (aviso && r.dados.usos.length < 2)) {
                limpar()
                close()
                secao.carregar()
                ServicosDaTela.avisar(r.ok ? "O cheque mudou. Confira a lista de novo." : r.erro, "erro")
                return true
            }
            if (r.dados.usos.length < 2) return false
            cheque = ch
            usos = r.dados.usos
            novaConferencia = !!r.dados.novaConferencia
            versao = r.dados.versao
            manter = ""
            erro = aviso || ""
            chave = Api.novaChave()
            if (!visible) open()
            return true
        }
        function confirmar() {
            if (!opened || !cheque || !manter) return
            const pedido = {id:cheque.id, manterUso:manter, versao:versao, confirmado:true}
            const atual = chave
            ServicosDaTela.chamarGerente("cheque_desfazer", pedido, r => {
                if (atual !== chave || !opened) return
                if (!r.ok) {
                    if (r.campo === "versao") verificar(cheque, r.erro)
                    else erro = r.erro
                    return
                }
                close()
                secao.carregar()
                ServicosDaTela.avisar("O uso escolhido foi mantido. Os outros foram estornados.", "ok")
            }, atual)
        }
        contentItem: ColumnLayout {
            spacing: 10
            // São poucos usos: rolam junto com o texto, se faltar altura.
            MioloDaJanelinha {
                espacoDoMiolo: 8
                Nota {
                    Layout.fillWidth: true
                    text: conferencia.novaConferencia
                        ? "Dois gerentes fizeram escolhas diferentes. As duas foram anuladas. Confira o extrato e quem recebeu o cheque. Depois escolha de novo o que manter."
                        : conferencia.cheque?.situacao === "carteira"
                        ? "O cheque aparece em carteira e também foi usado em outro caixa. Confira o extrato e escolha o que manter."
                        : "O cheque foi usado mais de uma vez. O gerente escolhe o uso correto e confirma o estorno dos outros."
                }
                Repeater {
                    model: conferencia.usos
                    delegate: Rectangle {
                        id: usoDoCheque
                        required property var modelData
                        required property int index
                        Layout.fillWidth: true
                        implicitHeight: conteudoDoUso.implicitHeight + 12
                        readonly property bool escolhido: conferencia.manter === modelData.id
                        // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                        readonly property bool par: (index + 1) % 2 === 0
                        color: Tema.faixa(par)
                        palette.window: Tema.superficie(color)
                        radius: Tema.raioCampo
                        ColumnLayout {
                            id: conteudoDoUso
                            x: 8
                            y: 6
                            width: usoDoCheque.width - 16
                            spacing: 2
                            Marcar {
                                objectName: "manter-" + modelData.id
                                Layout.fillWidth: true
                                text: (modelData.tipo === "deposito" ? "Depósito em " : "") + modelData.destino
                                checked: escolhido
                                onToggled: conferencia.manter = checked ? modelData.id : ""
                            }
                            Nota {
                                Layout.fillWidth: true
                                text: [modelData.caixa, modelData.pessoa, modelData.quando].filter(v=>!!v).join(" · ")
                            }
                            Nota {
                                Layout.fillWidth: true
                                visible: !!conferencia.manter
                                text: modelData.tipo === "carteira" ? (escolhido ? "Deixar em carteira" : "Retirar da carteira")
                                    : escolhido ? "Manter este uso" : modelData.afetadas.length ?
                                    "Estornar e reabrir os valores abaixo" : "Estornar este uso"
                                color: escolhido ? Tema.verdeEscuroDaFaixa(par) : Tema.vermelhoDaFaixa(par)
                            }
                            Repeater {
                                model: modelData.afetadas
                                Nota {
                                    required property string modelData
                                    Layout.fillWidth: true
                                    text: Tema.sigiloTexto(modelData, "financeiro")
                                }
                            }
                        }
                    }
                }
            }
            TextoErro { Layout.fillWidth: true; text: Tema.sigiloTexto(conferencia.erro, "financeiro") }
            Botao {
                objectName: "confirmarUso"
                Layout.alignment: Qt.AlignRight
                enabled: conferencia.manter !== ""
                text: "Confirmar estorno"
                tipo: "principal"
                onClicked: conferencia.confirmar()
            }
        }
    }

    Painel {
        id: repasse
        objectName: "pagarFornecedorComCheque"
        titulo: "Pagar fornecedor com o cheque nº " + Tema.mascaraGrupo(cheque?.numero, "financeiro")
        width: Math.min(730,Tema.largura-24)
        property var cheque: null
        property var parcelas: []
        property var escolhidas: []
        property string erro: ""
        property string chave: ""
        readonly property string fornecedor: escolhidas[0]?.fornecedorId || ""
        readonly property string sobra: {
            if (!cheque) return ""
            const r=Api.chamar("numero_somar",{tipo:"dinheiro",somar:[cheque.valor],subtrair:escolhidas.map(p=>p.saldo)})
            return r.ok ? r.dados.texto : ""
        }
        function abrirCom(ch) {
            if (conferencia.verificar(ch)) return
            cheque=ch
            erro=""
            chave=Api.novaChave()
            escolhidas=[]
            filtroRepasse.texto=""
            consultar()
            open()
        }
        function consultar() {
            const r=Api.chamar("pagar_painel",{quais:"abertas",texto:filtroRepasse.texto})
            parcelas=r.ok ? r.dados.parcelas.filter(p=>!!p.fornecedorId) : []
            if (!r.ok) erro=r.erro
        }
        function marcar(p,sim) {
            if (sim && fornecedor && p.fornecedorId!==fornecedor) return
            const lista=escolhidas.filter(c=>c.id!==p.id)
            if (sim) lista.push(p)
            escolhidas=lista
        }
        function salvar() {
            if (!escolhidas.length) return
            const contas = escolhidas.map(p => ({ contaId: p.id, valor: p.saldo }))
            ServicosDaTela.chamarGerente("cheque_repassar", { id: cheque.id, fornecedorId: fornecedor, contas: contas }, r => {
                if (!r.ok) {
                    erro=r.erro
                    if (r.campo==="contas") {
                        escolhidas=[]
                        consultar()
                    }
                    return
                }
                close()
                secao.carregar()
                ServicosDaTela.avisar("Repasse registrado. Confira as contas em A pagar.", "ok")
            },chave)
        }
        contentItem: ColumnLayout {
            spacing: 10
            MioloDaJanelinha {
                espacoDoMiolo: 10
                Nota {
                    Layout.fillWidth: true
                    text: "Cheque de R$ " + Tema.valor(repasse.cheque?.valor, "financeiro") + ". Marque as contas de um fornecedor. As que vencem antes recebem primeiro."
                    wrapMode: Text.WordWrap
                }
                Campo {
                    id: filtroRepasse
                    Layout.fillWidth: true
                    icone: "busca"
                    dica: "Procurar fornecedor ou conta"
                    onEditado: repasse.consultar()
                }
                ListView {
                    ArrastoLista {}
                    id: contasDoRepasse
                    // A lista cede primeiro; o resto só rola quando ela já está no mínimo.
                    Layout.preferredHeight: Math.min(290, Math.max(108, repasse.alturaMaxima - 290))
                    Layout.fillWidth: true
                    model: repasse.parcelas
                    clip: true
                    ScrollBar.vertical: ScrollBar {}
                    delegate: Marcar {
                        required property int index
                        required property var modelData
                        width: contasDoRepasse.width-16
                        readonly property color faixa: Tema.faixa(index % 2 === 1)
                        background: Rectangle { color: parent.faixa; radius: Tema.raioCampo }
                        palette.window: Tema.superficie(faixa)
                        leftPadding: 8
                        rightPadding: 8
                        enabled: !repasse.fornecedor || repasse.fornecedor===modelData.fornecedorId
                        text: modelData.fornecedor + " · " + Tema.sigiloTexto(modelData.descricao, "financeiro")
                            + " · " + modelData.vencimento + " · R$ " + Tema.valor(modelData.saldo, "financeiro")
                        checked: repasse.escolhidas.some(p=>p.id===modelData.id)
                        onToggled: repasse.marcar(modelData,checked)
                    }
                    Nota {
                        anchors.centerIn: parent
                        visible: contasDoRepasse.count===0
                        text: "Nenhuma conta em aberto com fornecedor."
                    }
                }
                Nota {
                    Layout.fillWidth: true
                    visible: repasse.escolhidas.length>0
                    wrapMode: Text.WordWrap
                    text: (repasse.escolhidas[0]?.fornecedor || "") + " · " + (repasse.escolhidas.length === 1
                        ? "1 conta selecionada. " : repasse.escolhidas.length + " contas selecionadas. ")
                        + (repasse.sobra.startsWith("-") ? "Ficam R$ " + Tema.valor(repasse.sobra.slice(1), "financeiro") + " a pagar."
                          : repasse.sobra==="0,00" ? "O cheque cobre o valor exato."
                          : "Sobram R$ " + Tema.valor(repasse.sobra, "financeiro") + " em crédito com o fornecedor.")
                }
            }
            TextoErro { text: Tema.sigiloTexto(repasse.erro, "financeiro"); Layout.fillWidth: true }
            Botao {
                Layout.alignment: Qt.AlignRight
                text: "Confirmar repasse"
                enabled: repasse.escolhidas.length>0 && !!repasse.sobra
                onClicked: repasse.salvar()
            }
        }
    }

    // ---------- Depositar ----------
    Painel {
        id: deposito
        objectName: "depositarCheque"
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: deposito.cheque ? "Depositar o nº " + Tema.mascaraGrupo(deposito.cheque.numero, "financeiro") : ""
        property var cheque: null
        property string erro: ""
        // O índice escolhido pertence à lista que foi mostrada, mesmo que a busca termine depois.
        property var bancos: []
        width: Math.min(500, Tema.largura - 24)
        function abrirCom(c) {
            if (conferencia.verificar(c)) return
            cheque = c
            erro = ""
            bancos = secao.contas
            const i = bancos.findIndex(x => x.tipo === "banco")
            conta.indice = i >= 0 ? i : 0
            open()
        }
        function salvar() {
            const c = bancos[conta.indice]
            ServicosDaTela.chamarGerente("cheque_depositar", { id: cheque.id, conta: c ? c.id : "" }, r => {
                if (!r.ok) {
                    erro = r.erro
                    // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                    ServicosDaTela.oferecerReferencia(r, deposito)
                    return
                }
                close()
                ServicosDaTela.avisar("Cheque depositado.", "ok")
                secao.carregar()
            })
        }
        contentItem: ColumnLayout {
            spacing: 12
            Nota {
                text: deposito.cheque ? "R$ " + Tema.valor(deposito.cheque.valor, "financeiro") + " · bom para " + deposito.cheque.bomPara
                                        + (deposito.cheque.diasPara > 0 ? " (ainda faltam " + deposito.cheque.diasPara + " dias)" : "") : ""
                font.pixelSize: 15
                Layout.fillWidth: true
            }
            Selecao { id: conta; rotulo: "Em qual conta"; modelo: deposito.bancos.map(c => c.nome); Layout.fillWidth: true }
            TextoErro { text: Tema.sigiloTexto(deposito.erro, "financeiro") }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { text: "Depositar"; icone: "check"; onClicked: deposito.salvar() }
            }
        }
    }

    // ---------- Devolvido ----------
    Painel {
        id: devolucao
        objectName: "devolverCheque"
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: devolucao.cheque ? "Cheque nº " + Tema.mascaraGrupo(devolucao.cheque.numero, "financeiro") + " devolvido" : ""
        property var cheque: null
        property string erro: ""
        width: Math.min(520, Tema.largura - 24)
        readonly property var guardaDoPainel: guardaCheque
        RascunhoDaTela {
            id: guardaCheque
            janelinhaVinculada: devolucao
            comando: "cheque_devolver"
            permissaoDaArea: "financeiro"
            ondeDescarta: "Cheque devolvido"
            camposDoPainel: () => ({id: devolucao.cheque.id, situacao: devolucao.cheque.situacao,
                                   motivo: dMotivo.texto, divida: divida.checked})
            temOQueGuardar: () => !!dMotivo.texto.trim() || divida.checked !== !!devolucao.cheque.clienteId
        }
        voltarUmPasso: () => guardaCheque.sairDoPainel()
        onAboutToHide: if (!ServicosDaTela.fechandoParaGuia) guardaCheque.pararCampos()
        function abrirCom(c, rec) {
            if (conferencia.verificar(c) || !guardaCheque.prepararOperacao(rec))
                return
            cheque = c
            erro = ""
            dMotivo.texto = rec?.estado.motivo || ""
            divida.checked = rec ? rec.estado.divida : c.clienteId !== ""
            guardaCheque.iniciarCampos()
            open()
            dMotivo.focar()
        }
        function salvar() {
            const dados = guardaCheque.pedido({id: cheque.id, motivo: dMotivo.texto, divida: divida.checked})
            if (!dados) return
            ServicosDaTela.chamarGerente("cheque_devolver", dados, r => {
                if (!r.ok) {
                    if (r.campo === "manterUso") {
                        const atual = cheque
                        close()
                        conferencia.verificar(atual, r.erro)
                        return
                    }
                    erro = r.erro
                    // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                    ServicosDaTela.oferecerReferencia(r, devolucao)
                    return
                }
                guardaCheque.operacaoFeita()
                close()
                secao.carregar()
            })
        }
        contentItem: ColumnLayout {
            enabled: !guardaCheque.desativadoId
            visible: !guardaCheque.acessoEncerrado
            spacing: 12
            Nota {
                text: devolucao.cheque ? "R$ " + Tema.valor(devolucao.cheque.valor, "financeiro") + (devolucao.cheque.situacao === "depositado" ? ". O valor sai de " + devolucao.cheque.conta + "." : ".") : ""
                font.pixelSize: 15
                Layout.fillWidth: true
            }
            Campo { id: dMotivo; corretor: "cheque_devolver"; valorEnviado: d => d.motivo; rotulo: "Motivo"; dica: "Ex.: sem fundos"; maximo: 120; Layout.fillWidth: true; onConfirmado: confirmarDevolucao.forceActiveFocus() }
            Marcar {
                id: divida
                visible: !!devolucao.cheque && devolucao.cheque.clienteId !== ""
                text: devolucao.cheque ? "Lançar como dívida de " + devolucao.cheque.cliente + " no Receber" : ""
            }
            Nota {
                visible: !!devolucao.cheque && devolucao.cheque.clienteId === ""
                Layout.fillWidth: true
                text: "Sem cliente cadastrado, a devolução não cria dívida no Receber."
            }
            TextoErro { text: Tema.sigiloTexto(devolucao.erro, "financeiro") }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { id: confirmarDevolucao; text: "Registrar"; tipo: "perigo"; onClicked: devolucao.salvar() }
            }
        }
    }

    PerguntaMotivo { id: motivo; onFeito: secao.carregar() }

    Component.onCompleted: {
        carregar(true)
        busca.focar()
    }
}
