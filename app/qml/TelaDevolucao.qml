import QtQuick
import QtQuick.Controls.Basic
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
    property bool trocarAgora: false
    readonly property bool emPecas: parte === "pecas"
    readonly property bool cancelada: !!venda && !!venda.situacao && venda.situacao !== "concluida"
    readonly property bool compacta: corpo.width < Tema.medida.janelinhaMaxima
    readonly property bool temValor: !!calc?.valoresDosItens
    readonly property bool podeContinuar: !espera.running && !!calc && calc.itens > 0 && !feita && !cancelada
    readonly property string total: espera.running || !calc?.valor ? "—" : "R$ " + Tema.valor(calc.valor)
    readonly property string aviso: Tema.sigiloTexto(erro || calc?.erro || "")
    readonly property bool haDivida: !!venda?.crediarioAberto && venda.crediarioAberto !== "0,00"
    readonly property var formas: [{id:"vale", nome:"Vale-troca"}, {id:"dinheiro", nome:"Dinheiro"}, {id:"pix", nome:"Pix ou cartão"}]
    readonly property bool emDinheiro: !!calc?.partes.some(p => p.destino === "dinheiro")
    property var caixa: null
    readonly property bool foraDaGaveta: !!caixa?.lojaToda && !caixa.souGaveta
    readonly property bool caixaFechado: emDinheiro && !!caixa && !caixa.aberto && !foraDaGaveta
    readonly property var devolvida: feita?.venda?.devolucoes?.find(d => d.id === feita.id)
    property string vendaId: ""
    property var venda: null
    property var calc: null
    property var chequesEscolhidos: null
    property var clienteDiferenca: null
    property var achados: []
    readonly property bool temVale: !!calc && calc.partes.some(p => p.destino === "vale")
    readonly property bool temDiferenca: !!calc && !!calc.diferenca
    readonly property bool soAcerto: !!calc && calc.partes.length > 0 &&
        calc.partes.every(p => p.destino === "crediario" || p.destino === "cheque")
    // venda_item_id → { quantidade, defeito }
    property var escolha: ({})
    readonly property bool motivoDefeito: motivo.texto.trim() === "Veio com defeito"
    readonly property string resumoDefeito: !calc || !calc.itens || calc.erro ? ""
        : calc.comDefeito ? "Com defeito: " + calc.comDefeito + ". Confira as marcações antes de devolver."
        : motivoDefeito ? "Nenhuma peça marcada com defeito." : ""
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
        if (motivo.texto.trim() !== "" || destino !== "vale" || resto !== "vale"
                || buscaCliente.texto.trim() !== "" || vencimento.texto.trim() !== "")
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
    AvisoDaEdicao { id: avisoDaEdicao; trabalho: rascunho }
    RascunhoDaTela {
        id: rascunho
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
                     cheques: tela.chequesEscolhidos, clienteDiferenca: tela.clienteDiferenca, buscaCliente: buscaCliente.texto,
                     vencimento: vencimento.texto, parte: tela.parte, trocarAgora: tela.trocarAgora,
                     chave: tela.chaveDevolucao }
        }
        temOQueGuardar: function () { return tela.alterado }
        chaveOperacao: function () { return tela.chaveDevolucao }
    }
    onParteChanged: rascunho.mudou()
    onTrocarAgoraChanged: rascunho.mudou()
    onEscolhaChanged: rascunho.mudou()
    onDestinoChanged: rascunho.mudou()
    onRestoChanged: rascunho.mudou()
    onChequesEscolhidosChanged: rascunho.mudou()
    onClienteDiferencaChanged: rascunho.mudou()
    Connections {
        target: motivo
        function onTextoChanged() { rascunho.mudou() }
    }

    readonly property var motivos: ["Peça errada", "Não serviu no carro", "Veio com defeito", "Desistiu da compra", "Comprou a mais"]

    function carregar() {
        chaveDevolucao = Api.novaChave()
        const r = Api.chamar("devolucao_venda", { id: vendaId })
        if (!r.ok) {
            ServicosDaTela.avisar(Tema.sigiloTexto(r.erro), "erro")
            ServicosDaTela.voltar()
            return
        }
        // T081 F1: a escolha vem antes da venda, para cada linha da lista já nascer com a quantidade anotada.
        if (rascunhoRecuperado && rascunhoRecuperado.estado) {
            const rec = rascunhoRecuperado
            rascunhoRecuperado = null
            rascunho.rascunhoId = rec.resumo ? (rec.resumo.id || "") : ""
            const est = rec.estado
            parte = est.parte === "como" ? "como" : "pecas"
            trocarAgora = est.trocarAgora === true
            chequesEscolhidos = est.cheques || null
            clienteDiferenca = est.clienteDiferenca || null
            buscaCliente.texto = clienteDiferenca ? clienteDiferenca.nome : est.buscaCliente || ""
            vencimento.texto = est.vencimento || ""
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
            itens.push({ vendaItemId: id, quantidade: escolha[id].quantidade, defeito: escolha[id].defeito,
                         daEncomenda: escolha[id].daEncomenda || "" })
        return { vendaId: vendaId, itens: itens, destino: destino, resto: resto, motivo: motivo.texto,
                 chequesDevolvidos: chequesEscolhidos,
                 trabalhoId: trabalhoDesativadoId || rascunho.rascunhoId }
    }

    function atualizarEntrega(campo) {
        const m = /^itens\.(\d+)\.daEncomenda$/.exec(campo || "")
        const id = m && Object.keys(escolha)[Number(m[1])]
        const anterior = id && venda?.itens.find(it => it.vendaItemId === id)
        if (!anterior)
            return false
        const r = Api.chamar("devolucao_venda", { id: vendaId })
        if (!r.ok) {
            ServicosDaTela.avisar(Tema.sigiloTexto(r.erro), "erro")
            return false
        }
        const atual = r.dados.itens.find(it => it.vendaItemId === id)
        if (!atual || (atual.pode === anterior.pode && atual.entregue === anterior.entregue
                       && atual.encomendado === anterior.encomendado))
            return false
        // A quantidade entregue mudou em outro caixa. Manter a escolha e o
        // rascunho. A divisão anterior pode ter deixado de fazer sentido.
        const nova = Object.assign({}, escolha)
        nova[id] = Object.assign({}, nova[id], { daEncomenda: "" })
        escolha = nova
        chequesEscolhidos = null
        venda = r.dados
        return true
    }

    function recalcular() {
        erro = ""
        let r = Api.chamar("devolucao_calcular", entrada())
        if (r.ok && atualizarEntrega(r.dados?.campo))
            r = Api.chamar("devolucao_calcular", entrada())
        calc = r.ok ? r.dados : null
        if (!r.ok)
            ServicosDaTela.avisar(Tema.sigiloTexto(r.erro), "erro")
    }

    function selecionarCheque(id, marcado) {
        const ids = calc.chequesDevolvidos
        chequesEscolhidos = calc.carteira.filter(c => c.id === id ? marcado : ids.includes(c.id)).map(c => c.id)
        recalcular()
    }

    function mudar(id, campo, valor) {
        if (campo === "quantidade")
            chequesEscolhidos = null
        const e = Object.assign({}, escolha)
        e[id] = Object.assign({ quantidade: "", defeito: motivoDefeito }, e[id] || {})
        if (campo === "quantidade" && e[id].quantidade !== valor)
            e[id].daEncomenda = ""
        e[id][campo] = valor
        escolha = e
        espera.restart()
    }

    function tudo() {
        chequesEscolhidos = null
        const e = {}
        for (const it of venda.itens)
            if (it.pode !== "0")
                e[it.vendaItemId] = { quantidade: it.pode, defeito: escolha[it.vendaItemId]?.defeito ?? motivoDefeito }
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
        if (espera.running) {
            espera.stop()
            const antes = calc && JSON.stringify([calc.partes, calc.chequesDevolvidos, calc.diferenca, calc.comDefeito])
            recalcular()
            if (calc && !calc.erro && antes !== JSON.stringify([calc.partes, calc.chequesDevolvidos, calc.diferenca, calc.comDefeito])) {
                erro = "A devolução mudou. Confira as peças e os valores antes de confirmar de novo."
                return
            }
        }
        if (!calc || calc.erro)
            return
        const dados = entrada()
        dados.partesConferidas = calc.partes
        dados.itensConferidos = calc.itensConferidos
        if (calc.chequesDevolvidos && calc.chequesDevolvidos.length) {
            dados.chequesDevolvidos = calc.chequesDevolvidos
            let mensagem = calc.partes.map(p => p.nome + " · R$ " + p.valor).join("\n")
            if (resumoDefeito) mensagem += "\n" + resumoDefeito
            if (temDiferenca) {
                if (calc.precisaCliente && !clienteDiferenca) {
                    erro = "Escolha ou cadastre o cliente da diferença."
                    buscaCliente.focar()
                    return
                }
                if (!vencimento.texto.trim()) {
                    erro = "O gerente precisa escolher o vencimento."
                    vencimento.focar()
                    return
                }
                dados.clienteId = calc.precisaCliente ? clienteDiferenca.id : (venda.clienteId || "")
                dados.diferenca = calc.diferenca
                dados.vencimento = vencimento.texto
                const nome = calc.precisaCliente ? clienteDiferenca.nome : venda.cliente
                mensagem += "\n\n" + nome + " ficará devendo R$ " + dados.diferenca + " até " + dados.vencimento + "."
            }
            ServicosDaTela.confirmar("Devolver o próprio cheque ao cliente?", Tema.sigiloTexto(mensagem), "Confirmar", () => {
                ServicosDaTela.chamarGerente("devolucao_gravar", dados, r => tela.aposDevolver(r, trocar), tela.chaveDevolucao)
            })
            return
        }
        aposDevolver(Api.gravar("devolucao_gravar", dados, chaveDevolucao), trocar)
    }

    function aposDevolver(r, trocar) {
        if (!r.ok) {
            if (atualizarEntrega(r.campo) || r.campo === "chequesDevolvidos"
                    || r.campo === "partesConferidas" || r.campo === "itensConferidos") {
                chequesEscolhidos = null
                recalcular()
            }
            erro = r.erro
            if (r.campo?.startsWith("itens.")) parte = "pecas"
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
            ServicosDaTela.avisar("Devolução feita. O vale-troca já está no Vender.", "ok")
            const vale = feita.valeId
            ServicosDaTela.voltar()
            ServicosDaTela.abrir("TelaVender", { valeId: vale })
            return
        }
        pronto.open()
    }

    function imprimir() {
        Api.imprimir("devolucao", feita.id, r => {
            if (!r)
                return
            if (!r.ok)
                ServicosDaTela.avisar(Tema.sigiloTexto(r.erro), "erro")
            else if (r.dados.impresso)
                ServicosDaTela.avisar("Enviado para a impressora.", "ok")
        })
    }

    function aoEsc() {
        if (!emPecas) {
            parte = "pecas"
            abas.forceActiveFocus()
            return
        }
        rascunho.sair("Descartar a devolução em andamento?", "As peças e o motivo escolhidos ainda não foram devolvidos.")
    }

    Timer { id: espera; interval: 150; onTriggered: tela.recalcular() }

    function lerCaixa() {
        if (!emDinheiro) return
        const r = Api.chamar("caixa_estado", {})
        caixa = r.ok ? r.dados : null
        if (!r.ok) ServicosDaTela.avisar(Tema.sigiloTexto(r.erro), "erro")
    }
    onEmDinheiroChanged: lerCaixa()
    StackView.onActivated: if (!ServicosDaTela.retornandoDeF11) lerCaixa()

    function abrirCaixa() {
        ServicosDaTela.guiar("requisito:caixa.aberto", "Abra o caixa para devolver em dinheiro.",
            satisfeito => tela.lerCaixa(), "Caixa aberto. Confira a devolução.")
    }

    function mudarParte(id) {
        if (espera.running) {
            espera.stop()
            recalcular()
        }
        if (id === "como" && calc?.campo?.startsWith("itens.")) {
            parte = "pecas"
            return
        }
        parte = id
        abas.forceActiveFocus()
    }

    function proxima(de) {
        for (let i = de + 1; i < lista.count; i++) {
            if (venda.itens[i].pode === "0") continue
            lista.irParaLinha(i)
            lista.currentItem?.editar()
            return
        }
        if (espera.running) {
            espera.stop()
            recalcular()
        }
        if (continuar.enabled) continuar.forceActiveFocus()
    }

    function resumoDasPecas() {
        if (!venda) return ""
        const linhas = []
        for (const it of venda.itens) {
            const q = escolha[it.vendaItemId]?.quantidade
            if (q && !comparacao.iguais(q, "0", "quantidade"))
                linhas.push(q + " " + it.descricao)
        }
        if (linhas.length > 3)
            return linhas.slice(0, 3).join("\n") + "\ne mais " + (linhas.length - 3)
        return linhas.join("\n")
    }

    ColumnLayout {
        id: corpo
        anchors.fill: parent
        anchors.margins: Tema.medida.margem
        anchors.topMargin: Tema.medida.topo
        anchors.bottomMargin: Tema.e4
        spacing: Tema.medio ? Tema.e3 : Tema.e4

        Cabecalho {
            titulo: tela.venda ? "Devolução da venda " + tela.venda.numero : "Devolução"
            subtitulo: !tela.venda ? "" : Tema.sigiloTexto([tela.venda.cliente || "Consumidor", tela.venda.caixa, tela.venda.quando,
                       tela.venda.total ? "R$ " + Tema.valor(tela.venda.total) : ""].filter(Boolean).join(" · "))
            sensivel: true
            Layout.fillWidth: true
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.alterado && rascunho.status !== "" && rascunho.status !== avisoDaEdicao.dito
                text: rascunho.status
                color: rascunho.falhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: Tema.e2
            }
            Botao {
                visible: !!tela.venda && !tela.cancelada && tela.emPecas
                text: "Devolver tudo"
                tipo: "secundario"
                onClicked: tela.tudo()
            }
            Botao {
                visible: !!tela.venda && !tela.cancelada && !tela.emPecas
                text: tela.temVale && tela.trocarAgora ? "Devolver e trocar" : "Devolver"
                icone: "check"
                enabled: tela.podeContinuar
                onClicked: {
                    if (tela.caixaFechado) tela.abrirCaixa()
                    else tela.devolver(tela.temVale && tela.trocarAgora)
                }
            }
        }
        SuperficieCartao {
            visible: tela.cancelada
            Layout.fillWidth: true
            color: Tema.cartaoDestaque
            implicitHeight: cancelamento.implicitHeight + Tema.e3 * 2
            Nota {
                id: cancelamento
                anchors.centerIn: parent
                width: parent.width - Tema.e4 * 2
                text: "Esta venda foi cancelada: as peças já voltaram ao estoque."
                color: Tema.vermelhoNo(palette.window)
                font: Tema.letra.corpo
                wrapMode: Text.Wrap
            }
        }
        Item { visible: tela.cancelada; Layout.fillHeight: true }
        Pilulas {
            id: abas
            objectName: "abasDaDevolucao"
            nome: "O que mostrar"
            visible: !tela.cancelada
            modelo: [{ id: "pecas", nome: "Peças" }, { id: "como", nome: "Como devolver" }]
            atual: tela.parte
            onEscolhido: id => tela.mudarParte(id)
        }

        // ---------- Peças da venda ----------
        SuperficieCartao {
            id: quadro
            visible: !tela.cancelada && tela.emPecas
            readonly property int vendidas: Tema.medida.linha * 2
            readonly property int campo: Tema.medida.campo * 3
            readonly property int condicao: Tema.medida.linhaDupla * 2 + Tema.e3
            readonly property int valor: Tema.medida.linhaDupla * 2
            Layout.fillHeight: true
            Layout.fillWidth: true
            Layout.preferredHeight: corpo.height
            Layout.maximumHeight: lista.count && lista.contentHeight > 0 ? lista.contentHeight
                                + lista.anchors.topMargin + lista.anchors.bottomMargin : Infinity
            CabecalhoLista {
                id: cab
                width: parent.width
                visible: !tela.compacta
                colunasDaLista: [{titulo:"Peça"}, {titulo:"Vendidas", largura:quadro.vendidas}, {titulo:"Devolver", largura:quadro.campo},
                    {titulo:"Condição", largura:quadro.condicao}].concat(tela.temValor ? [{titulo:"Valor R$", largura:quadro.valor, direita:true}] : [])
            }
            ListaBase {
                id: lista
                objectName: "listaDaDevolucao"
                anchors.fill: parent
                anchors.topMargin: cab.visible ? cab.height : Tema.e3
                anchors.bottomMargin: Tema.e3
                seguirMouse: false
                footer: null // o quadro acompanha as linhas e já tem a folga dele: com outra dentro, a lista que cabe inteira rolava
                model: tela.venda ? tela.venda.itens : []
                delegate: LinhaBase {
                    id: linha
                    required property var modelData
                    required property int index
                    readonly property var it: modelData
                    readonly property bool podeVoltar: it.pode !== "0"
                    readonly property bool escolhida: {
                        const e = tela.escolha[it.vendaItemId]
                        return !!e && e.quantidade !== "" && e.quantidade !== "0"
                    }
                    readonly property bool dividir: escolhida && !!it.encomendado && it.encomendado !== "0"
                        && it.entregue !== "0" && !comparacao.iguais(tela.escolha[it.vendaItemId].quantidade,it.pode,"quantidade")
                    readonly property string parte: tela.escolha[it.vendaItemId]?.daEncomenda || ""
                    onParteChanged: if (daEncomenda.texto !== parte) daEncomenda.texto = parte
                    function atualizar() {
                        const e = tela.escolha[it.vendaItemId]
                        quantidade.texto = e ? e.quantidade : ""
                        daEncomenda.texto = parte
                    }
                    ordemDaLinha: index
                    duasLinhas: true
                    recebeTrave: podeVoltar
                    fundoDaLinha: escolhida ? Tema.cartaoDestaque : index % 2 ? Tema.zebra : Tema.cartao
                    nomeDaLinha: [descricao.text, detalhes.text, vendidas.text, quantidade.texto,
                                  defeito.checked ? "Com defeito" : "", credito.text].filter(Boolean).join(", ")
                    function editar() { quantidade.focarSempre() }
                    onAbriuLinha: editar()
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: Tema.e2
                        GridLayout {
                            columns: tela.compacta ? 2 : tela.temValor ? 5 : 4
                            columnSpacing: Tema.medida.vaoLinha
                            rowSpacing: Tema.e1
                            Layout.fillWidth: true
                            ColumnLayout {
                                Layout.columnSpan: tela.compacta ? 2 : 1
                                Layout.preferredWidth: 0
                                Layout.fillWidth: true
                                spacing: Tema.e1
                                Titulo {
                                    id: descricao
                                    text: Tema.sigiloTexto(linha.it.descricao)
                                    font: Tema.letra.lista
                                    color: linha.podeVoltar ? linha.corDoNome : linha.corDoApoio
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                                Nota {
                                    id: detalhes
                                    text: Tema.sigiloTexto(["cód. " + linha.it.codigo, !linha.podeVoltar ? "já voltou tudo"
                                        : linha.it.devolvido && linha.it.devolvido !== "0" ? "já voltou " + linha.it.devolvido : "",
                                        tela.compacta ? "R$ " + Tema.valor(linha.it.valorUnitario) + " cada" : ""].filter(Boolean).join(" · "))
                                    font: Tema.letra.apoio
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                            }
                            Titulo {
                                id: vendidas
                                text: (tela.compacta ? "Vendidas " : "") + linha.it.vendido + " " + linha.it.unidade
                                Layout.preferredWidth: quadro.vendidas
                                Layout.fillWidth: tela.compacta
                                font: Tema.letra.lista
                                wrapMode: Text.Wrap
                            }
                            Campo {
                                id: quantidade
                                objectName: "quantidadeDaDevolucao"
                                enabled: linha.podeVoltar
                                numerico: true
                                maximo: 10
                                dica: "0"
                                sufixo: linha.it.unidade
                                tamanhoFonte: Tema.letra.lista.pixelSize
                                Layout.preferredWidth: quadro.campo
                                onEditado: tela.mudar(linha.it.vendaItemId, "quantidade", texto)
                                onConfirmado: linha.dividir ? daEncomenda.focarSempre() : tela.proxima(linha.index)
                                Binding { target: quantidade.entrada; property: "activeFocusOnTab"; value: linha.entraNoTab }
                            }
                            Marcar {
                                id: defeito
                                activeFocusOnTab: linha.entraNoTab
                                enabled: linha.escolhida && linha.podeVoltar
                                checked: tela.escolha[linha.it.vendaItemId]?.defeito ?? false
                                text: "Com defeito"
                                Layout.preferredWidth: quadro.condicao
                                onToggled: tela.mudar(linha.it.vendaItemId, "defeito", checked)
                            }
                            Titulo {
                                id: credito
                                visible: tela.temValor
                                text: linha.escolhida && !espera.running && tela.calc?.valoresDosItens?.[linha.it.vendaItemId]
                                    ? Tema.valor(tela.calc.valoresDosItens[linha.it.vendaItemId]) : "—"
                                font: Tema.letra.lista
                                Layout.preferredWidth: quadro.valor
                                horizontalAlignment: Text.AlignRight
                                wrapMode: Text.Wrap
                                HoverHandler { id: sobreValor }
                                ToolTip.visible: sobreValor.hovered
                                ToolTip.text: Tema.dicaSegura("R$ " + Tema.valor(linha.it.valorUnitario) + " cada, com o desconto da venda.")
                            }
                        }
                        GridLayout {
                            visible: linha.dividir
                            columns: tela.compacta ? 1 : 2
                            columnSpacing: Tema.medida.vaoLinha
                            rowSpacing: Tema.e1
                            Layout.fillWidth: true
                            Nota {
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                                text: "Quanto sai da encomenda? Restam " + (linha.it.encomendado || "0")
                                      + " na encomenda e " + (linha.it.entregue || "0")
                                      + " já entregues. O restante da devolução sai das entregues."
                            }
                            Campo {
                                id: daEncomenda
                                objectName: "parteDaEncomenda"
                                numerico: true
                                maximo: 10
                                dica: "Quanto?"
                                sufixo: linha.it.unidade
                                tamanhoFonte: Tema.letra.lista.pixelSize
                                Layout.preferredWidth: quadro.campo
                                onEditado: tela.mudar(linha.it.vendaItemId,"daEncomenda",texto)
                                onConfirmado: tela.proxima(linha.index)
                                Binding { target: daEncomenda.entrada; property: "activeFocusOnTab"; value: linha.entraNoTab }
                            }
                        }
                    }
                    Component.onCompleted: atualizar()
                }
            }
        }
        Nota {
            visible: tela.emPecas && !tela.cancelada && !!tela.calc?.comDefeito
            text: "Peça com defeito não volta para a prateleira. Fica anotado para a garantia com o fornecedor."
            Layout.fillWidth: true
        }
        Nota {
            objectName: "resumoDefeito"
            visible: text !== "" && !tela.cancelada
            text: espera.running ? "" : Tema.sigiloTexto(tela.resumoDefeito)
            font: Tema.letra.corpo
            Layout.fillWidth: true
        }
        TextoErro {
            text: tela.cancelada ? "" : tela.aviso
        }
        GridLayout {
            objectName: "acoesDaDevolucao"
            visible: tela.emPecas && !tela.cancelada
            columns: Tema.estreito ? 1 : 2
            columnSpacing: Tema.e3
            rowSpacing: Tema.e2
            Layout.fillWidth: true
            Titulo {
                text: "Volta para o cliente · " + tela.total
                font: Tema.letra.lista
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            Botao {
                id: continuar
                text: "Como devolver"
                enabled: tela.podeContinuar
                onClicked: tela.mudarParte("como")
            }
        }
        Item {
            visible: tela.emPecas && !tela.cancelada
            Layout.fillHeight: true
            Layout.preferredHeight: 0
        }

        // ---------- Valor e como devolver ----------
        Flickable {
            id: como
            ArrastoLista {}
            SeguirFoco { rolagem: como }
            objectName: "rolagemDoComo"
            visible: !tela.cancelada && !tela.emPecas
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.leftMargin: -Tema.e3
            Layout.rightMargin: -Tema.e3
            contentHeight: lado.implicitHeight + Tema.margem
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            FolgaDoFim { objectName: "fimDeRolagemDoComo"; y: lado.implicitHeight }
            GridLayout {
                id: lado
                x: Tema.e3
                y: Tema.e2
                width: como.width - 2 * Tema.e3
                columns: tela.compacta ? 1 : 2
                columnSpacing: Tema.medida.entreCartoes
                rowSpacing: Tema.medida.entreCartoes
                ColumnLayout {
                    spacing: Tema.e3
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.alignment: Qt.AlignTop
                    Faixa {
                        titulo: "Como devolver"
                        Layout.fillWidth: true
                        espacamento: Tema.e2
                        preenchimento: Tema.medio ? Tema.e4 : Tema.e6
                        Pilulas {
                            visible: !tela.soAcerto
                            nome: "Como devolver o dinheiro"
                            pequenas: true
                            modelo: tela.haDivida ? tela.formas.concat([{id:"crediario", nome:"Abater do crediário"}]) : tela.formas
                            atual: tela.destino
                            onEscolhido: id => {
                                tela.destino = id
                                tela.recalcular()
                            }
                        }
                        Nota {
                            visible: !tela.soAcerto
                            text: ({
                                vale: "Vira crédito para outra compra (é assim a troca). Pode usar de uma vez ou aos poucos.",
                                dinheiro: "Sai da gaveta do caixa aberto.",
                                pix: "Devolvido por Pix ou estornado na maquininha (não mexe na gaveta).",
                                crediario: tela.venda ? "O cliente ainda deve R$ " + Tema.valor(tela.venda.crediarioAberto) + " desta venda. O valor abate as parcelas." : ""
                            })[tela.destino] || ""
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                        }
                        ColumnLayout {
                            visible: !!tela.calc?.precisaResto
                            spacing: Tema.e2
                            Layout.fillWidth: true
                            Rotulo { text: "E o que o cliente já tinha pago?" }
                            Pilulas {
                                nome: "Como devolver o que o cliente já tinha pago"
                                pequenas: true
                                modelo: tela.formas
                                atual: tela.resto
                                onEscolhido: id => {
                                    tela.resto = id
                                    tela.recalcular()
                                }
                            }
                        }
                        Nota {
                            visible: tela.emDinheiro && (tela.caixaFechado || tela.foraDaGaveta)
                            text: tela.foraDaGaveta ? "Devolva em dinheiro no " + Tema.sigiloTexto(tela.caixa?.gaveta?.nome || "caixa da loja")
                                  + " ou escolha outra forma." : "O caixa está fechado."
                            Layout.fillWidth: true
                        }
                        LinkAcao {
                            visible: tela.caixaFechado
                            text: "Abrir caixa"
                            onClicked: tela.abrirCaixa()
                        }
                        Rotulo { text: "Motivo"; Layout.topMargin: Tema.e2 }
                        Pilulas {
                            objectName: "motivosDaDevolucao"
                            nome: "Motivo"
                            pequenas: true
                            modelo: tela.motivos.map(m => ({id:m, nome:m}))
                            atual: motivo.texto
                            onEscolhido: m => {
                                motivo.texto = m
                                if (m === "Veio com defeito") {
                                    const e = Object.assign({}, tela.escolha)
                                    for (const id in e)
                                        e[id] = Object.assign({}, e[id], { defeito: true })
                                    tela.escolha = e
                                    tela.recalcular()
                                }
                            }
                        }
                        Campo {
                            id: motivo
                            corretor: "devolucao_gravar"
                            valorEnviado: d => d.motivo
                            dica: "Ex.: peça errada, não serviu no carro"
                            maximo: 200
                            sugestoes: tela.motivos
                            Layout.fillWidth: true
                        }
                        Marcar {
                            id: troca
                            objectName: "trocarAgora"
                            visible: tela.temVale
                            text: "Trocar agora"
                            checked: tela.trocarAgora
                            onToggled: tela.trocarAgora = checked
                            ToolTip.visible: hovered || activeFocus
                            ToolTip.text: "Devolve e já abre o Vender com o vale-troca, para o cliente levar outra peça."
                        }
                    }

                    Faixa {
                        titulo: "Cheques em carteira"
                        visible: !!tela.calc && !!tela.calc.carteira && tela.calc.carteira.length > 1
                        Layout.fillWidth: true
                        Nota {
                            text: "Sugerimos os que vencem por último. O gerente pode escolher outros."
                            Layout.fillWidth: true
                        }
                        Repeater {
                            model: tela.calc && tela.calc.carteira ? tela.calc.carteira : []
                            delegate: Marcar {
                                required property var modelData
                                text: "Nº " + modelData.numero + " · " + modelData.bomPara + " · R$ " + Tema.valor(modelData.valor)
                                checked: !!tela.calc && tela.calc.chequesDevolvidos.includes(modelData.id)
                                onToggled: tela.selecionarCheque(modelData.id, checked)
                            }
                        }
                    }

                    Faixa {
                        titulo: "Diferença no crediário"
                        visible: tela.temDiferenca
                        Layout.fillWidth: true
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            text: tela.temDiferenca ? "Ao entregar o cheque inteiro, o cliente fica devendo R$ " + Tema.valor(tela.calc.diferenca) + "." : ""
                            Layout.fillWidth: true
                        }
                        ColumnLayout {
                            visible: tela.temDiferenca && !!tela.calc.precisaCliente
                            Layout.fillWidth: true
                            Campo {
                                id: buscaCliente
                                pesquisa: true
                                rotulo: "Cliente"
                                dica: "Buscar pelo nome"
                                Layout.fillWidth: true
                                onEditado: {
                                    tela.clienteDiferenca = null
                                    rascunho.mudou()
                                    const t = texto.trim()
                                    const r = t.length >= 2 ? Api.chamar("pessoas_buscar", { texto: t, papel: "cliente", inativos: false, limite: 5 }) : null
                                    tela.achados = r && r.ok ? r.dados.itens : []
                                }
                            }
                            Repeater {
                                model: tela.achados
                                delegate: Botao {
                                    required property var modelData
                                    text: Tema.sigiloTexto(modelData.nome)
                                    tipo: "secundario"
                                    onClicked: {
                                        tela.clienteDiferenca = {id: modelData.id, nome: modelData.nome}
                                        buscaCliente.texto = modelData.nome
                                        tela.achados = []
                                    }
                                }
                            }
                            Botao {
                                text: "Cadastrar cliente"
                                tipo: "secundario"
                                onClicked: ServicosDaTela.abrir("TelaPessoa", {pessoaId:"", papel:"cliente", voltarAoConcluir:true})
                            }
                        }
                        Campo {
                            id: vencimento
                            rotulo: "Vencimento da diferença"
                            dica: "dd/mm/aaaa"
                            maximo: 10
                            Layout.fillWidth: true
                            onEditado: rascunho.mudou()
                        }
                    }

                }
                Faixa {
                    titulo: "Volta para o cliente"
                    Layout.alignment: Qt.AlignTop
                    Layout.preferredWidth: tela.compacta ? 0 : lado.width * 0.37
                    Layout.fillWidth: tela.compacta
                    emDestaque: true
                    Titulo {
                        text: tela.total
                        font: Tema.letra.numero
                        color: Tema.acao
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                    }
                    Nota {
                        text: Tema.sigiloTexto(tela.resumoDasPecas())
                        visible: text !== ""
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                    Repeater {
                        model: tela.calc ? tela.calc.partes : []
                        delegate: RowLayout {
                            required property var modelData
                            Layout.fillWidth: true
                            Titulo {
                                text: Tema.sigiloTexto(modelData.nome)
                                font: Tema.letra.corpo
                                wrapMode: Text.Wrap
                                Layout.fillWidth: true
                            }
                            Titulo {
                                text: "R$ " + Tema.valor(modelData.valor)
                                font: Tema.letra.lista
                            }
                        }
                    }
                    Nota {
                        text: "A devolução abate primeiro a dívida desta venda. O valor já considera os descontos."
                        font: Tema.letra.apoio
                        Layout.fillWidth: true
                    }
                }
            }
        }
    }

    // ---------- Devolução feita ----------
    // Imprimir mantém a troca disponível. A seta e o Esc encerram a operação.
    Painel {
        id: pronto
        soInforma: true
        titulo: "Devolução feita"
        property bool vender: false
        onClosed: {
            const vale = vender && tela.feita?.valeId
            ServicosDaTela.voltar()
            if (vale) ServicosDaTela.abrir("TelaVender", {valeId:vale})
        }
        function resultado(p) {
            const valor = "R$ " + Tema.valor(p.valor)
            switch (p.destino) {
            case "vale":
                const numero = tela.devolvida?.valeNumero || tela.devolvida?.como?.match(/vale-troca nº ([0-9]+)/i)?.[1]
                return (numero ? "Vale-troca " + numero : "Vale-troca")
                    + " emitido para " + (tela.venda?.cliente || "o cliente") + "."
            case "dinheiro": return valor + " saíram da gaveta."
            case "pix": return "Devolva " + valor + " por Pix ou estorne na maquininha."
            case "crediario": return valor + " abatidos do crediário."
            default: return p.nome + " · " + valor
            }
        }
        contentItem: ColumnLayout {
            spacing: Tema.e3
            MioloDaJanelinha {
                Repeater {
                    model: tela.feita && tela.calc ? tela.calc.partes : []
                    delegate: RowLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        Icone { nome: "check"; cor: Tema.verdeEscuro; tamanho: Tema.medida.marcar }
                        Nota {
                            text: Tema.sigiloTexto(pronto.resultado(modelData))
                            font: Tema.letra.corpo
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                    }
                }
                Faixa {
                    titulo: "Saldo do vale"
                    visible: !!tela.feita?.valeId && !!tela.devolvida?.saldoVale
                    Layout.fillWidth: true
                    emDestaque: true
                    Titulo {
                        text: "R$ " + Tema.valor(tela.devolvida?.saldoVale)
                        font: Tema.letra.numero
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                }
                Nota {
                    text: "As peças já voltaram ao estoque (menos as com defeito)."
                    Layout.fillWidth: true
                }
            }
            GridLayout {
                columns: Tema.estreito ? 1 : 2
                Layout.alignment: Qt.AlignRight
                columnSpacing: Tema.e2
                rowSpacing: Tema.e2
                Botao {
                    text: "Imprimir comprovante"
                    icone: "impressora"
                    tipo: tela.feita?.valeId ? "secundario" : "principal"
                    onClicked: tela.imprimir()
                }
                Botao {
                    text: "Trocar agora"
                    visible: !!tela.feita?.valeId
                    onClicked: { pronto.vender = true; pronto.close() }
                }
            }
        }
    }

    Component.onCompleted: carregar()
}
