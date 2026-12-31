import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Comissões. Só o saldo positivo gera uma conta a pagar.
FocusScope {
    id: secao
    readonly property var daLoja: ServicosDaTela.estado
    property var dados: null
    property var consulta: null
    readonly property bool periodoConferido: !!dados && !!consulta && consulta.de === de.texto && consulta.ate === ate.texto
    property alias periodo: intervalo.periodo
    property string erro: ""
    property bool equipe: false
    function acessoFinanceiro() {
        return !!(daLoja.usuario && ServicosDaTela.podeGerente("financeiro", true, true))
    }
    function conferirConsulta() {
        if (!acessoFinanceiro()) {
            fechamento.limpar()
            equipe = false
            consulta = null
            dados = null
            erro = "Peça ao gerente para abrir o Financeiro de novo."
            return false
        }
        if (equipe && !ServicosDaTela.podeGerente("financeiro_comissoes", true, true)) {
            fechamento.limpar()
            carregar(true)
            return false
        }
        return true
    }
    function verEquipe() {
        if (equipe) {
            Api.chamar("gerente_encerrar", {acoes:["financeiro_comissoes"],soConsultas:true})
            carregar()
            return
        }
        ServicosDaTela.comGerente("financeiro_comissoes", carregar)
    }
    ConferirConsulta {
        proteger: [secao, fechamento]
        running: (secao.equipe || !!secao.dados) && ServicosDaTela.disponivel
        onConferir: secao.conferirConsulta()
    }
    // 10b (C8, dev3.3): a comissão paga leva à conta dela no A pagar (quem
    // abre é o Financeiro); na volta, o fechamento fica destacado. Nada aqui
    // muda valor: estornar, se for o caso, continua lá, com a senha.
    signal verConta(string contaId, string fechamentoId)
    function mostrarFechamento(id) {
        const destacarItem = () => {
            // A lista dos fechamentos fica no rodapé da lista (outro escopo): pelo footerItem.
            const rep = lista.footerItem ? lista.footerItem.fechamentos : null
            for (let i = 0; rep && i < rep.count; i++) {
                const l = rep.itemAt(i)
                if (l && l.modelData.id === id) {
                    ServicosDaTela.destacarAlvo(l, lista)
                    return
                }
            }
        }
        if (ServicosDaTela.temRolagemSuave) {
            ServicosDaTela.rolarSuave(lista, Math.max(0, lista.contentHeight - lista.height), { aoTerminar: () => Qt.callLater(destacarItem) })
        } else {
            lista.positionViewAtEnd()
            Qt.callLater(destacarItem)
        }
    }

    PeriodoFinanceiro {
        id: intervalo
        inicio: de
        fim: ate
        atalho: "quinzena"
        onAplicado: secao.carregar()
    }
    // M-4 da revisão (C8): o período escolhido, para a volta do A pagar (10b) devolver a tela como estava.
    function estado() {
        return { periodo: periodo, de: de.texto, ate: ate.texto }
    }
    function restaurar(e) {
        if (!e)
            return
        periodo = e.periodo
        de.texto = e.de
        ate.texto = e.ate
        carregar()
    }
    function carregar(automatica) {
        equipe = acessoFinanceiro() && ServicosDaTela.podeGerente("financeiro_comissoes", true, true)
        if (!equipe && fechamento.vendedor)
            fechamento.limpar()
        const filtro = { de: de.texto, ate: ate.texto }
        const r = Api.chamar("comissoes", automatica === true ? Object.assign({semRenovar:true}, filtro) : filtro)
        erro = r.ok ? "" : r.erro
        consulta = r.ok ? filtro : null
        dados = r.ok ? r.dados : null
    }

    implicitHeight: corpoComissoes.implicitHeight

    ColumnLayout {
        id: corpoComissoes
        anchors.fill: parent
        spacing: 12

        Linha {
            spacing: Tema.e3
            Layout.fillWidth: true
            Pilulas {
                nome: "Período"
                Layout.fillWidth: false
                pequenas: true
                modelo: [{ id: "mes", nome: "Este mês" }, { id: "quinzena", nome: "Esta quinzena" }, { id: "passado", nome: "Mês passado" }]
                atual: secao.periodo
                onEscolhido: id => intervalo.usar(id)
            }
            Item { Layout.fillWidth: true }
            RowLayout {
                id: linhaDasDatas
                spacing: 8
                // A data mudou: nenhum período pronto fica aceso.
                Campo { id: de; dica: "de"; maximo: 10; Layout.preferredWidth: Tema.estreito ? -1 : Tema.medida.linhaDupla * 2; Layout.fillWidth: Tema.estreito; onEditado: secao.periodo = ""; onConfirmado: { secao.periodo = ""; secao.carregar() } }
                // Direto sobre o fundo da página: no roxo, a cor clara, como na Nota (BUG-20261208-L5SA).
                Text { text: "a"; color: Tema.roxo ? Tema.tintaSuaveNo(palette.window) : Tema.tintaSuave; font.family: Tema.serifa; font.italic: true; font.pixelSize: 15 }
                Campo { id: ate; dica: "até"; maximo: 10; Layout.preferredWidth: Tema.estreito ? -1 : Tema.medida.linhaDupla * 2; Layout.fillWidth: Tema.estreito; onEditado: secao.periodo = ""; onConfirmado: { secao.periodo = ""; secao.carregar() } }
                Botao { text: "Ver"; tipo: "secundario"; onClicked: { secao.periodo = ""; secao.carregar() } }
            }
        }
        TextoErro { text: secao.erro }
        // R3 (D-AUD-4, decisão do proprietário de 25/11/2026): a comissão fecha
        // só até ontem (as vendas de hoje ainda podem entrar). Com o período
        // terminando hoje, "Fechar" não aparece; um toque mostra até ontem.
        Linha {
            id: linhaDeOntem
            readonly property bool ateOntem: secao.dados !== null && secao.dados.podeFechar === false
            visible: ateOntem || (!!secao.daLoja.usuario && Tema.fino)
            spacing: Tema.e2
            Layout.fillWidth: true
            Nota {
                visible: linhaDeOntem.ateOntem
                text: "A comissão fecha só até ontem: as vendas de hoje ainda podem entrar."
                Layout.fillWidth: true
            }
            Botao {
                objectName: "verComissoesEquipe"
                // Sem o aviso de ontem, ele ficaria sozinho numa linha: vai para a do período.
                parent: linhaDeOntem.ateOntem || Tema.fino ? linhaDeOntem : linhaDasDatas
                visible: !!secao.daLoja.usuario
                text: secao.equipe ? "Ver só a minha" : "Ver outras comissões"
                pequeno: true
                tipo: "secundario"
                onClicked: secao.verEquipe()
            }
            Botao {
                visible: linhaDeOntem.ateOntem
                pequeno: true
                objectName: "verAteOntem"
                text: "Ver até ontem"
                tipo: "secundario"
                onClicked: {
                    de.texto = secao.dados.deAteOntem
                    ate.texto = secao.dados.ontem
                    secao.periodo = ""
                    secao.carregar()
                }
            }
        }

        QuadroDaLoja {
            id: quadro
            readonly property real vendas: Tema.medida.linhaDupla + Tema.e5
            readonly property real valor: Tema.medida.linhaDupla * 2 + Tema.e2
            readonly property real botao: Tema.medida.linhaDupla * 2 + Tema.e6
            compacto: width < Tema.medida.janelinhaMaxima
            Layout.minimumHeight: compacto ? Tema.medida.linhaDupla * 3 : Tema.medida.linhaDupla * 2 + Tema.raioCartao
            implicitHeight: Layout.minimumHeight
            colunas: [{titulo: "Vendedor"}, {titulo: "Vendas", largura: vendas, direita: true},
                      {titulo: "Vendido (R$)", largura: valor, direita: true}, {titulo: "Comissão (R$)", largura: valor, direita: true},
                      {titulo: "", largura: botao}]
            ListaBase {
                id: lista
                objectName: "listaDeComissoes"
                anchors.fill: parent
                model: secao.dados ? secao.dados.vendedores : []
                delegate: LinhaBase {
                    id: linha
                    required property var modelData
                    required property int index
                    readonly property var v: modelData
                    readonly property string vendido: Tema.valor(v.vendido)
                    readonly property string comissao: Tema.valor(v.comissao)
                    readonly property string qtd: v.vendas + (v.vendas === 1 ? " venda" : " vendas")
                    readonly property string regra: v.percentual ? Tema.pct(v.percentual) + "% nas peças sem comissão própria"
                        : "sem percentual (só as peças com comissão própria)"
                    readonly property string fechada: v.jaFechado ? "Fechada " + v.jaFechado : ""
                    ordemDaLinha: index
                    duasLinhas: true
                    // Reservar as quebras da regra e dos valores já na primeira medida da lista estreita.
                    height: quadro.compacto ? Math.max(implicitHeight, Tema.medida.linha * 2) : implicitHeight
                    nomeDaLinha: [v.nome, regra, qtd, vendido, comissao, fechada].filter(Boolean).join(", ")
                    ColunaDaLoja {
                        titulo: linha.v.nome
                        apoio: quadro.compacto ? [linha.regra, linha.qtd, "Vendido R$ " + linha.vendido,
                                "Comissão R$ " + linha.comissao, linha.fechada].filter(Boolean).join(" · ") : linha.regra
                        quebrar: quadro.compacto
                    }
                    ColunaDaLoja { visible: !quadro.compacto; largura: quadro.vendas; titulo: String(linha.v.vendas); direita: true }
                    ColunaDaLoja { visible: !quadro.compacto; largura: quadro.valor; titulo: linha.vendido; direita: true }
                    ColunaDaLoja { visible: !quadro.compacto; largura: quadro.valor; titulo: linha.comissao; direita: true }
                    larguraDosBotoes: quadro.compacto ? (fechar.visible ? fechar.implicitWidth : 0) : quadro.botao
                    botoesDaLinha: [
                        Chip { visible: !quadro.compacto && texto !== ""; texto: linha.fechada },
                        Botao {
                            id: fechar
                            visible: secao.periodoConferido && secao.dados.podeFechar === true
                                     && !linha.modelData.jaFechado && linha.modelData.temMovimento !== false
                            text: "Fechar"
                            tipo: "secundario"
                            pequeno: true
                            onClicked: fechamento.abrirCom(linha.modelData)
                        }
                    ]
                }
                footer: ColumnLayout {
                    // 10b: para mostrarFechamento achar a linha.
                    property alias fechamentos: listaFechamentos
                    width: lista.width
                    spacing: Tema.e2
                    Rectangle {
                        visible: !!secao.dados && lista.count > 0
                        color: Tema.cabecalhoInicio
                        Layout.fillWidth: true
                        implicitHeight: Tema.medida.linha
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Tema.medida.folgaLinha
                            anchors.rightMargin: Tema.medida.folgaLinha
                            spacing: Tema.medida.vaoLinha
                            ColunaDaLoja { titulo: "Total do período"; letra: Tema.letra.rotulo; quebrar: true }
                            ColunaDaLoja {
                                titulo: "R$ " + Tema.valor(secao.dados?.total)
                                largura: quadro.valor
                                letra: Tema.letra.rotulo
                                direita: true
                            }
                            Item { visible: !quadro.compacto; Layout.preferredWidth: quadro.botao }
                        }
                    }
                    Nota {
                        visible: !!secao.dados && lista.count === 0
                        text: "Nenhum vendedor com vendas no período."
                        Layout.fillWidth: true
                        Layout.leftMargin: Tema.medida.folgaLinha
                    }
                    Nota {
                        text: "A comissão da peça tem prioridade sobre a do vendedor. O desconto é dividido entre as peças. Acertos após o fechamento entram no período seguinte."
                        font: Tema.letra.apoio
                        Layout.fillWidth: true
                        Layout.leftMargin: Tema.medida.folgaLinha
                        Layout.rightMargin: Tema.medida.folgaLinha
                        Layout.topMargin: Tema.e3
                    }
                    Rotulo {
                        text: "Fechamentos"
                        visible: !!secao.dados && secao.dados.fechamentos.length > 0
                        Layout.topMargin: Tema.e4
                        Layout.leftMargin: Tema.medida.folgaLinha
                    }
                    Repeater {
                        id: listaFechamentos
                        model: secao.dados ? secao.dados.fechamentos : []
                        delegate: Rectangle {
                            id: faixaDaLista
                            required property int index
                            required property var modelData
                            Layout.fillWidth: true
                            color: index % 2 ? Tema.zebra : Tema.cartao
                            palette.window: color
                            implicitHeight: Math.max(Tema.medida.linhaDupla, campos.implicitHeight + Tema.e4)
                            GridLayout {
                                id: campos
                                anchors.fill: parent
                                anchors.leftMargin: Tema.medida.folgaLinha
                                anchors.rightMargin: Tema.medida.folgaLinha
                                columns: quadro.compacto ? 1 : 4
                                columnSpacing: Tema.medida.vaoLinha
                                rowSpacing: Tema.e1
                                ColunaDaLoja {
                                    titulo: modelData.nome + " · " + modelData.periodo
                                    apoio: [modelData.vendas + " vendas · R$ " + Tema.valor(modelData.vendido),
                                            "fechada em " + modelData.criadoEm].join(" · ")
                                    quebrar: true
                                }
                                ColunaDaLoja {
                                    titulo: "R$ " + Tema.valor(modelData.valor)
                                    direita: !quadro.compacto
                                    largura: quadro.valor
                                }
                                Chip {
                                    texto: modelData.cancelado ? "Desfeita" : modelData.pago ? "Paga" : modelData.contaPagarId ? "No A pagar"
                                        : modelData.valor === "0,00" ? "sem valor a pagar" : "saldo para o próximo período"
                                    funcao: modelData.pago && !modelData.cancelado ? "certo" : "neutro"
                                }
                                Flow {
                                    Layout.preferredWidth: quadro.compacto ? campos.width : quadro.botao * 2
                                    spacing: Tema.e1
                                    Botao {
                                        // 10b (C8): paga → a conta no A pagar (Opções; não mexe em valor).
                                        visible: !modelData.cancelado && !!modelData.contaPagarId
                                        text: "Ver no A pagar"
                                        tipo: "discreto"
                                        pequeno: true
                                        onClicked: secao.verConta(modelData.contaPagarId, modelData.id)
                                    }
                                    Botao {
                                        visible: !modelData.cancelado && !modelData.pago
                                        text: "Desfazer"
                                        tipo: "discreto"
                                        pequeno: true
                                        onClicked: ServicosDaTela.confirmar("Desfazer o fechamento?", modelData.nome + " · " + modelData.periodo + "\n" + (modelData.contaPagarId
                                                                    ? "A conta de R$ " + modelData.valor + " sai do A pagar." : "O período volta a ficar aberto."), "Desfazer",
                                                                    () => ServicosDaTela.chamarGerente("comissao_reabrir", { id: modelData.id }, r => {
                                            // M-1 da revisão: a conta da comissão com registro inconsistente → o caso 7.
                                            if (!r.ok && ServicosDaTela.oferecerReferencia(r, null, () => secao.carregar())) {
                                                // a oferta já está à vista
                                            } else if (!r.ok && typeof r.campo === "string" && r.campo.indexOf("conta_paga:") === 0) {
                                                // 10b (C8): paga em outro caixa depois de a lista abrir → as opções.
                                                const conta = r.campo.slice("conta_paga:".length), fid = modelData.id
                                                ServicosDaTela.confirmar("A comissão já foi paga", r.erro, "Ver no A pagar", () => secao.verConta(conta, fid))
                                            } else if (!r.ok) {
                                                ServicosDaTela.avisar(r.erro, "erro")
                                            }
                                            secao.carregar()
                                        }))
                                    }
                                }
                            }
                        }
                    }
                    // 016 T011 (D20, caso B): a folga do fim, depois do conteúdo do rodapé.
                    FolgaDoFim { objectName: "fimDeListaDeComissoes"; Layout.fillWidth: true; Layout.preferredHeight: Tema.margem }
                }
            }
        }
    }

    // ---------- Fechar ----------
    Painel {
        id: fechamento
        objectName: "fecharComissao"
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: fechamento.vendedor ? "Fechar comissão de " + fechamento.vendedor.nome : ""
        property string chave: ""
        property var vendedor: null
        readonly property bool geraConta: !!vendedor && vendedor.geraConta !== false
        property string inicio: ""
        property string fim: ""
        property string erro: ""
        // 10b (C8): o fechamento que já cobre o período (vem na recusa).
        property string jaFechado: ""
        width: Math.min(Tema.medida.janelinha, Tema.largura - Tema.raioCartao)
        function limpar() {
            close()
            vendedor = null
            inicio = fim = chave = jaFechado = erro = ""
            vencimento.texto = ""
        }
        function abrirCom(v) {
            if (!secao.conferirConsulta() || (!secao.equipe && v.usuarioId !== secao.daLoja.usuario.id))
                return
            chave = Api.novaChave()
            vendedor = v
            inicio = secao.dados ? secao.dados.de : ""
            fim = secao.dados ? secao.dados.ate : ""
            erro = ""
            jaFechado = ""
            vencimento.texto = Qt.formatDate(new Date(), "dd/MM/yyyy")
            open()
            if (geraConta) vencimento.focar()
        }
        function salvar() {
            if (!secao.conferirConsulta() || !vendedor)
                return
            if (!secao.periodoConferido || inicio !== secao.dados.de || fim !== secao.dados.ate) {
                erro = "O período mudou. Confira as comissões de novo."
                return
            }
            const lancouConta = geraConta
            const conferido = { vendas: vendedor.vendas, vendido: vendedor.vendido,
                                comissao: vendedor.comissao, saldoAnterior: vendedor.saldoAnterior || "" }
            ServicosDaTela.chamarGerente("comissao_fechar", { usuarioId: vendedor.usuarioId, de: inicio, ate: fim,
                                        vencimento: vencimento.texto, conferido: conferido }, r => {
                if (!r.ok) {
                    if (r.campo === "conferido") {
                        limpar()
                        secao.carregar()
                        if (!secao.erro)
                            secao.erro = r.erro
                        return
                    }
                    erro = r.erro
                    jaFechado = typeof r.campo === "string" && r.campo.indexOf("fechamento:") === 0
                                ? r.campo.slice("fechamento:".length) : ""
                    return
                }
                close()
                secao.carregar()
                ServicosDaTela.avisar(lancouConta ? "Comissão lançada no A pagar." : "Comissão fechada sem conta a pagar.", "ok")
            }, fechamento.chave)
        }
        contentItem: ColumnLayout {
            spacing: 12
            Nota {
                text: fechamento.vendedor ? fechamento.inicio + " a " + fechamento.fim + "  ·  " + fechamento.vendedor.vendas + " vendas" : ""
                font: Tema.letra.apoio
                Layout.fillWidth: true
            }
            Nota {
                visible: !!fechamento.vendedor && !!fechamento.vendedor.saldoAnterior
                text: visible ? "Já inclui o saldo anterior de R$ " + Tema.valor(fechamento.vendedor.saldoAnterior) + "." : ""
                Layout.fillWidth: true
            }
            Nota {
                visible: !fechamento.geraConta
                text: fechamento.vendedor && fechamento.vendedor.comissao !== "0,00"
                      ? "O saldo negativo será descontado no próximo período." : "Não há valor a pagar."
                Layout.fillWidth: true
            }
            Campo { id: vencimento; visible: fechamento.geraConta; rotulo: "Pagar em"; maximo: 10; Layout.preferredWidth: 180; onConfirmado: confirmarFechamento.forceActiveFocus() }
            ColunaDaLoja {
                titulo: fechamento.vendedor?.comissao ? "R$ " + Tema.valor(fechamento.vendedor.comissao) : ""
                apoio: fechamento.geraConta ? "A comissão vira uma conta no A pagar." : "Comissão"
                letra: Tema.letra.numero
                quebrar: true
            }
            TextoErro { text: fechamento.erro }
            Linha {
                Layout.fillWidth: true
                spacing: 10
                Item { Layout.fillWidth: true }
                Botao {
                    visible: fechamento.jaFechado !== ""
                    text: "Ver o fechamento"
                    tipo: "secundario"
                    onClicked: {
                        const id = fechamento.jaFechado
                        fechamento.close()
                        secao.mostrarFechamento(id)
                    }
                }
                Botao { id: confirmarFechamento; text: fechamento.geraConta ? "Fechar e lançar" : "Fechar sem lançar"; icone: "check"; onClicked: fechamento.salvar() }
            }
        }
    }

    Component.onCompleted: intervalo.usar("mes")
}
