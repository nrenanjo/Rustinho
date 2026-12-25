import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Templates as T
import QtQuick.Layouts
import rustinho

// Uma ordem de serviço: o carro e o cliente, o que ele reclamou, as peças
// e a mão de obra. Orçamento → Em serviço → Pronta → Entregue (vira venda).
FocusScope {
    id: tela
    property string parte: "carro"
    readonly property var janela: ApplicationWindow.window
    property string osId: ""
    property var ficha: null
    // [{ tipo, produtoId, descricao, quantidade, preco, desconto }]
    property var itens: []
    property var calc: null
    property string clienteId: ""
    property var achados: []
    property var mecanicos: []
    property alias alterado: comparacao.alterado
    RascunhoDaTela.ComparacaoDaFicha { id: comparacao }

    function dadosDaOrdem() {
        const dados = entrada()
        delete dados.trabalhoId
        return dados
    }

    function conferirAlteracao() {
        comparacao.conferir(dadosDaOrdem(), "os", osId, trabalhoDesativadoId)
    }
    property string erro: ""
    property string campoErro: ""
    // R2 (REC-1 / REC-2): retrato único da OS em andamento e indicador honesto de rascunho guardado.
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""
    property alias rascunhoId: comparacao.rascunhoId
    property alias rascunhoStatus: comparacao.rascunhoStatus
    property alias rascunhoFalhou: comparacao.rascunhoFalhou

    readonly property bool nova: osId === ""
    readonly property string situacao: ficha ? ficha.situacao : "orcamento"
    // Rascunho (0.9.15): guardado ao sair, sem número; "Salvar" o torna orçamento.
    readonly property bool rascunho: situacao === "rascunho"
    // Chave da operação: a mesma gravação repetida (duplo clique) é recusada
    // pelo núcleo. Muda a cada gravação que deu certo.
    property string chave: Api.novaChave()
    readonly property bool travada: situacao === "entregue" || situacao === "cancelada"
    readonly property var servicosComuns: ["Mão de obra", "Troca de óleo e filtro", "Troca de pastilhas", "Alinhamento", "Balanceamento",
                                           "Revisão", "Diagnóstico", "Troca de correia dentada", "Troca de amortecedores", "Limpeza de bicos"]

    function carregar() {
        const m = Api.chamar("mecanicos")
        mecanicos = m.ok ? m.dados : []
        if (nova) {
            ficha = null
            itens = []
            recalcular()
            if (tela.janela && tela.janela.estado.usuario) {
                const i = mecanicos.findIndex(x => x.id === tela.janela.estado.usuario.id)
                mecanico.indice = i + 1
            }
            comparacao.fixar(dadosDaOrdem())
            if (rascunhoRecuperado && rascunhoRecuperado.estado) {
                const rec = rascunhoRecuperado
                rascunhoRecuperado = null
                rascunhoId = rec.resumo ? (rec.resumo.id || "") : ""
                restaurarRetrato(rec.estado)
                rascunhoStatus = !alterado ? "" : rec.resumo && rec.resumo.atualizadoTexto ? ("Rascunho retomado (" + rec.resumo.atualizadoTexto + ")") : "Rascunho retomado"
            }
            placa.focar()
            return
        }
        const r = Api.chamar("os_abrir", { id: osId })
        if (!r.ok) {
            janela.avisar(r.erro, "erro")
            janela.voltar()
            return
        }
        preencher(r.dados)
        if (rascunhoRecuperado && rascunhoRecuperado.estado) {
            const rec = rascunhoRecuperado
            rascunhoRecuperado = null
            rascunhoId = rec.resumo ? (rec.resumo.id || "") : ""
            restaurarRetrato(rec.estado)
            rascunhoStatus = !alterado ? "" : rec.resumo && rec.resumo.atualizadoTexto ? ("Rascunho retomado (" + rec.resumo.atualizadoTexto + ")") : "Rascunho retomado"
        }
    }

    function coletarRetrato() {
        return {
            entrada: entrada(),
            clienteTexto: cliente.texto,
            parte: parte,
            chave: chave
        }
    }

    function restaurarRetrato(est) {
        if (!est || typeof est !== "object")
            return
        if (typeof est.chave === "string" && est.chave !== "")
            chave = est.chave
        const e = est.entrada && typeof est.entrada === "object" ? est.entrada : est
        if (typeof est.parte === "string" && est.parte !== "")
            parte = est.parte
        clienteId = e.clienteId || ""
        cliente.texto = est.clienteTexto !== undefined ? est.clienteTexto : (e.clienteNome || "")
        telefone.texto = e.telefone || ""
        placa.texto = e.placa || ""
        veiculo.texto = e.veiculo || ""
        km.texto = e.km || ""
        defeito.texto = e.defeito || ""
        diagnostico.texto = e.diagnostico || ""
        observacoes.texto = e.observacoes || ""
        previsao.texto = e.previsao || ""
        desconto.texto = e.desconto || ""
        if (e.mecanicoId !== undefined)
            mecanico.indice = Math.max(0, mecanicos.findIndex(x => x.id === e.mecanicoId) + 1)
        itens = Array.isArray(e.itens) ? e.itens : []
        recalcular()
        alterado = comparacao.mudou(dadosDaOrdem())
    }

    function guardarRascunhoAgora() {
        timerRascunhoOs.stop()
        conferirAlteracao()
        if (!alterado || travada || trabalhoDesativadoId !== "")
            return
        const carro = [veiculo.texto.trim(), placa.texto.trim()].filter(x => !!x).join(" · ")
        const cli = cliente.texto.trim()
        const tituloOs = [carro, cli].filter(x => !!x).join(" — ") || (nova ? "Nova OS" : "OS em edição")
        const r = Api.chamar("trabalho_guardar", {
            id: rascunhoId,
            tipo: "os",
            alvoId: osId,
            titulo: tituloOs,
            estado: coletarRetrato(),
            baseAtualizadoEm: ficha && ficha.atualizadoEm ? ficha.atualizadoEm : "",
            chaveOperacao: chave
        })
        if (r.ok && r.dados) {
            rascunhoId = r.dados.id || rascunhoId
            rascunhoStatus = "Guardado às " + (r.dados.guardadoHora || "")
            rascunhoFalhou = false
        } else {
            rascunhoStatus = "Não foi possível guardar"
            rascunhoFalhou = true
        }
    }

    function concluirRascunho() {
        timerRascunhoOs.stop()
        if (trabalhoDesativadoId !== "") {
            janela.chamarGerente("trabalho_gerente_concluir", {
                id: trabalhoDesativadoId,
                motivo: "OS salva pelo gerente"
            }, () => {})
            trabalhoDesativadoId = ""
        } else if (rascunhoId !== "" || alterado) {
            Api.chamar("trabalho_concluir", {
                id: rascunhoId,
                tipo: "os",
                alvoId: osId
            })
        }
        rascunhoId = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
    }

    function descartarRascunho(depois) {
        timerRascunhoOs.stop()
        if (trabalhoDesativadoId !== "") {
            const desc = [veiculo.texto.trim(), placa.texto.trim(), cliente.texto.trim()].filter(x => !!x).join(" · ") || "OS"
            janela.descartarTrabalhoDesativado(trabalhoDesativadoId, desc, () => {
                trabalhoDesativadoId = ""
                rascunhoId = ""
                rascunhoStatus = ""
                rascunhoFalhou = false
                if (depois)
                    depois()
            })
            return
        }
        if (rascunhoId !== "") {
            Api.chamar("trabalho_descartar", { id: rascunhoId, motivo: "Descartado na ordem de serviço" })
        } else if (alterado) {
            Api.chamar("trabalho_concluir", {
                id: "",
                tipo: "os",
                alvoId: osId
            })
        }
        rascunhoId = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
        if (depois)
            depois()
    }

    Timer {
        id: timerRascunhoOs
        interval: 600
        onTriggered: tela.guardarRascunhoAgora()
    }

    function preencher(f) {
        ficha = f
        osId = f.id
        clienteId = f.clienteId
        cliente.texto = f.cliente
        telefone.texto = f.telefone
        placa.texto = f.placa
        veiculo.texto = f.veiculo
        km.texto = f.km
        defeito.texto = f.defeito
        diagnostico.texto = f.diagnostico
        observacoes.texto = f.observacoes
        previsao.texto = f.previsao
        desconto.texto = f.descontoTexto
        mecanico.indice = Math.max(0, mecanicos.findIndex(x => x.id === f.mecanicoId) + 1)
        itens = f.calculo.itens.map(i => ({ tipo: i.tipo, produtoId: i.produtoId, descricao: i.descricao,
                                            quantidade: i.quantidade, preco: i.preco, desconto: i.desconto }))
        calc = f.calculo
        comparacao.fixar(dadosDaOrdem())
        alterado = false
    }

    function entrada() {
        return {
            id: osId, clienteId: clienteId, clienteNome: clienteId ? "" : cliente.texto, telefone: telefone.texto,
            trabalhoId: trabalhoDesativadoId || rascunhoId,
            placa: placa.texto, veiculo: veiculo.texto, km: km.texto, defeito: defeito.texto, diagnostico: diagnostico.texto,
            observacoes: observacoes.texto, previsao: previsao.texto, desconto: desconto.texto,
            mecanicoId: mecanico.indice > 0 ? mecanicos[mecanico.indice - 1].id : "",
            itens: itens
        }
    }

    function recalcular() {
        const r = Api.chamar("os_calcular", entrada())
        if (r.ok)
            calc = r.dados
    }

    function mudou() {
        conferirAlteracao()
        espera.restart()
        if (alterado)
            timerRascunhoOs.restart()
        else
            timerRascunhoOs.stop()
        if (janela)
            janela.reavaliarValidacaoProgressiva(tela)
    }

    function mudarItem(i, campo, valor) {
        const lista = itens.slice()
        lista[i] = Object.assign({}, lista[i])
        lista[i][campo] = valor
        itens = lista
        mudou()
    }

    function addPeca(id) {
        itens = itens.concat([{ tipo: "peca", produtoId: id, descricao: "", quantidade: "1", preco: "", desconto: "" }])
        mudou()
        recalcular()
        // O preço vem da tabela: grava no item para poder mudar.
        const k = itens.length - 1
        if (calc && calc.itens[k])
            mudarItem(k, "preco", calc.itens[k].preco)
    }

    function addServico(descricao) {
        itens = itens.concat([{ tipo: "servico", produtoId: "", descricao: descricao || "", quantidade: "1", preco: "", desconto: "" }])
        mudou()
        Qt.callLater(() => {
            const l = listaItens.itemAtIndex(itens.length - 1)
            if (l) {
                // Com o nome pronto (botão de serviço comum), vai direto ao valor.
                if (descricao)
                    l.focarPreco()
                else
                    l.focarDescricao()
            }
        })
    }

    function tirar(i) {
        const lista = itens.slice()
        lista.splice(i, 1)
        itens = lista
        mudou()
        recalcular()
    }

    function pendenciasDeValidacao() {
        const lista = []
        if (!clienteId && cliente.texto.trim() === "") {
            lista.push({
                chave: "cliente",
                item: cliente,
                rolagem: rolagemCarro,
                preparar: () => { parte = "carro" },
                titulo: "Falta o cliente da OS",
                texto: "Diga de quem é o carro (o cliente)."
            })
        } else {
            cliente.erro = ""
        }
        if (placa.texto.trim() === "" && veiculo.texto.trim() === "") {
            lista.push({
                chave: "placa",
                item: placa,
                rolagem: rolagemCarro,
                preparar: () => { parte = "carro" },
                titulo: "Falta o veículo da OS",
                texto: "Digite a placa ou o carro."
            })
        } else {
            placa.erro = ""
        }
        return lista
    }

    function salvar() {
        erro = ""
        campoErro = ""
        if (janela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao))
            return false
        const era = nova || rascunho
        const r = Api.gravar("os_salvar", entrada(), chave)
        if (!r.ok) {
            erro = r.erro
            campoErro = r.campo || ""
            if (r.campo === "placa")
                janela.rolarAteItem(rolagemCarro, placa, 24, () => placa.focar())
            else if (r.campo === "cliente")
                janela.rolarAteItem(rolagemCarro, cliente, 24, () => cliente.focar())
            return false
        }
        janela.encerrarValidacaoProgressiva(tela)
        concluirRascunho()
        chave = Api.novaChave()
        preencher(r.dados)
        janela.avisar(era ? "OS " + r.dados.numero + (r.dados.caixa ? " (" + r.dados.caixa + ")" : "") + " aberta." : "OS salva.", "ok")
        return true
    }

    // Guarda os campos preenchidos e os itens para continuar depois (a OS
    // aparece em Abertas como "Rascunho"). Não exige cliente nem carro.
    function salvarRascunho() {
        erro = ""
        campoErro = ""
        const r = Api.gravar("os_rascunho_salvar", entrada(), chave)
        if (!r.ok) {
            if (r.campo === "previsao")
                previsao.focar()
            // Caso 6 (0.9.18): bloqueado por um caixa desatualizado. A janela
            // de saída mostra o motivo e as opções (resolver ou continuar sem
            // rascunho); nada muda de tela sem a pessoa escolher.
            if (r.campo === "requisito:caixas.rascunho") {
                saida.bloqueio = r.erro
                saida.campoBloqueio = r.campo
                return false
            }
            janela.avisar(r.erro, "erro")
            return false
        }
        concluirRascunho()
        chave = Api.novaChave()
        preencher(r.dados)
        janela.avisar("Rascunho guardado. Ele fica em Ordens de serviço › Abertas para continuar depois.", "ok")
        return true
    }

    // Caso 6: "Ver caixas" leva a Configurações › Simultaneidade › Caixas
    // (o caixa que bloqueia destacado). Esta OS fica na pilha, inteira, com
    // os itens. Na volta, o rascunho NÃO é salvo sozinho: com o requisito
    // satisfeito, a janela de saída abre de novo para a pessoa escolher.
    function resolverBloqueioDoRascunho() {
        const campo = saida.campoBloqueio
        const motivo = saida.bloqueio
        saida.close()
        janela.guiar(campo, motivo, satisfeito => {
            if (satisfeito) {
                saida.bloqueio = ""
                saida.open()
            }
        })
    }
    // Como esta tela aparece no "voltar" da tela que ela abriu.
    readonly property string nomeNaNavegacao: nova ? "Nova OS" : rascunho ? "Rascunho de OS"
                                              : ficha && ficha.numero ? "OS " + ficha.numero : "OS"

    function excluirRascunho() {
        janela.confirmar("Excluir este rascunho?", "O que foi preenchido e os itens serão apagados.", "Excluir rascunho", () => {
            const r = Api.gravar("os_rascunho_excluir", { id: osId })
            if (!r.ok) {
                janela.avisar(r.erro, "erro")
                return
            }
            alterado = false
            janela.avisar("Rascunho excluído.", "ok")
            janela.voltar()
        }, "perigo")
    }

    function passar(nova_) {
        if (alterado && !salvar())
            return
        const r = Api.gravar("os_situacao", { id: osId, situacao: nova_ })
        if (!r.ok) {
            janela.avisar(r.erro, "erro")
            return
        }
        preencher(r.dados)
        janela.avisar(nova_ === "aprovada" ? "Aprovada: o carro está em serviço." : nova_ === "pronta" ? "Pronta! Avise o cliente." : "Voltou.", "ok")
    }

    function entregar() {
        if ((alterado || nova) && !salvar())
            return
        janela.abrir("TelaVender", { osId: osId })
    }

    function imprimir() {
        if ((alterado || nova) && !salvar())
            return
        const r = JSON.parse(Sistema.imprimir("os", osId))
        if (!r.ok)
            janela.avisar(r.erro, "erro")
        else if (r.dados.impresso)
            janela.avisar("Enviado para a impressora.", "ok")
    }

    function whatsapp() {
        const fone = (telefone.texto || "").replace(/\D/g, "")
        if (fone.length < 10)
            return
        const carro = [veiculo.texto, placa.texto].filter(x => !!x).join(" ")
        const msg = "Olá, " + (cliente.texto.split(" ")[0] || "") + "! Aqui é da " + (tela.janela.estado.loja || "loja")
                    + ". O seu carro" + (carro ? " (" + carro + ")" : "") + " está pronto."
                    + (calc ? " Total: R$ " + calc.total + "." : "") + " Pode vir buscar quando quiser."
        Qt.openUrlExternally("https://wa.me/55" + fone + "?text=" + encodeURIComponent(msg))
    }

    function buscarCliente() {
        const t = cliente.texto.trim()
        if (t.length < 2) {
            achados = []
            return
        }
        const r = Api.chamar("pessoas_buscar", { texto: t, papel: "cliente", inativos: false, limite: 5 })
        achados = r.ok ? r.dados.itens : []
    }

    function escolherCliente(c) {
        clienteId = c.id
        cliente.texto = c.nome
        if (!telefone.texto)
            telefone.texto = c.telefone || ""
        achados = []
        mudou()
        defeito.focar()
    }

    // Placa conhecida: traz o carro e o cliente.
    function conferirPlaca() {
        if (placa.texto.replace(/[^0-9A-Za-z]/g, "").length < 7 || cliente.texto !== "")
            return
        const r = Api.chamar("os_placa", { texto: placa.texto })
        if (r.ok && r.dados) {
            clienteId = r.dados.clienteId
            cliente.texto = r.dados.cliente
            telefone.texto = r.dados.telefone
            if (!veiculo.texto)
                veiculo.texto = r.dados.veiculo
            placa.texto = r.dados.placa
            mudou()
            janela.avisar("Carro conhecido: " + r.dados.cliente + ".", "info")
        }
    }

    // Ao sair da Nova OS (ou de um rascunho) com algo preenchido: três
    // opções. "Salvar rascunho" guarda tudo; a seta (ou o Esc) da janelinha
    // volta ao formulário sem perder nada; "Sair sem salvar" descarta o que
    // não foi salvo.
    function aoEsc() {
        conferirAlteracao()
        if (saida.opened)
            return
        if (trabalhoDesativadoId !== "") {
            const desc = [veiculo.texto.trim(), placa.texto.trim(), cliente.texto.trim()].filter(x => !!x).join(" · ") || "OS"
            janela.confirmarSaidaTrabalhoDesativado(desc, () => { alterado = false; janela.voltar() })
        } else if (alterado && (nova || rascunho))
            saida.open()
        else if (alterado && !travada)
            janela.confirmar("Sair sem salvar?", "As mudanças nesta OS ainda não foram salvas.", "Sair",
                             () => tela.descartarRascunho(() => { tela.alterado = false; janela.voltar() }), "perigo")
        else
            janela.voltar()
    }

    Timer { id: espera; interval: 300; onTriggered: tela.recalcular() }
    Timer { id: esperaCli; interval: 200; onTriggered: tela.buscarCliente() }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !tela.travada
        onActivated: tela.salvar()
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.margem
        anchors.topMargin: Tema.margem - 12
        // 016 T011 (D20, caso F): o pé encosta na borda; a folga fica por dentro dele.
        anchors.bottomMargin: 0
        spacing: 12

        Cabecalho {
            // Revisão 24 (A3): a OS que não abriu fica sem ficha até a tela voltar; o título não lê o que não existe.
            titulo: tela.nova ? "Nova OS" : !tela.ficha ? "OS"
                    : tela.rascunho ? "Rascunho de OS" + (tela.ficha.placa ? " · " + tela.ficha.placa : "")
                    : "OS " + tela.ficha.numero + (tela.ficha.caixa ? " · " + tela.ficha.caixa : "") + (tela.ficha.placa ? " · " + tela.ficha.placa : "")
            subtitulo: !tela.ficha ? "Comece pela placa: se o carro já veio antes, o Rustinho preenche o resto."
                       : [tela.ficha.veiculo, tela.ficha.cliente, "aberta " + tela.ficha.criadoEm + (tela.ficha.criadoPor ? " por " + tela.ficha.criadoPor : ""),
                          tela.ficha.vendaNumero ? "venda " + tela.ficha.vendaNumero : ""].filter(x => !!x).join(" · ")
            Layout.fillWidth: true
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.alterado && tela.rascunhoStatus !== ""
                text: tela.rascunhoStatus
                color: tela.rascunhoFalhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: 6
            }
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.alterado
                text: "Não salvo"
                color: Tema.vermelhoNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: 6
            }
            Botao {
                visible: tela.rascunho
                text: "Excluir rascunho"
                tipo: "discreto"
                onClicked: tela.excluirRascunho()
            }
            Botao {
                visible: !tela.nova && !tela.travada && !tela.rascunho
                text: "Cancelar OS"
                tipo: "discreto"
                onClicked: pergunta.perguntar("Cancelar a OS " + tela.ficha.numero + (tela.ficha.caixa ? " (" + tela.ficha.caixa + ")" : "") + "?", "Nada sai do estoque. A OS fica na lista como cancelada.",
                                              "Cancelar OS", (m) => Api.gravar("os_cancelar", { id: tela.osId, motivo: m }))
            }
            Botao {
                text: "Imprimir"
                icone: "impressora"
                tipo: "secundario"
                onClicked: tela.imprimir()
            }
            Botao {
                visible: !tela.travada
                text: "Salvar"
                icone: "check"
                atalho: "F2"
                tipo: tela.situacao === "pronta" ? "secundario" : "principal"
                onClicked: tela.salvar()
            }
        }

        // Caminho da OS e o próximo passo
        SuperficieCartao {
            Layout.fillWidth: true
            radius: Tema.raio
            color: tela.situacao === "cancelada" || tela.situacao === "pronta" ? Tema.cartaoDestaque : Tema.cartao
            implicitHeight: Tema.estreito ? caminhoOs.implicitHeight + 20 : 58
            Linha {
                id: caminhoOs
                x: 16
                width: parent.width - 26
                anchors.verticalCenter: parent.verticalCenter
                spacing: 12
                Text {
                    visible: tela.rascunho
                    text: "Rascunho: salve para virar orçamento com número"
                    color: Tema.tinta
                    font.family: Tema.texto
                    font.weight: Font.DemiBold
                    font.pixelSize: 16
                }
                Etapas {
                    visible: tela.situacao !== "cancelada" && !tela.rascunho
                    modelo: [{ id: "orcamento", nome: "Orçamento" }, { id: "aprovada", nome: "Em serviço" },
                             { id: "pronta", nome: "Pronta" }, { id: "entregue", nome: "Entregue" }]
                    atual: tela.situacao
                }
                Text {
                    visible: tela.situacao === "cancelada"
                    text: "Cancelada" + (tela.ficha && tela.ficha.motivoCancelamento ? ": " + tela.ficha.motivoCancelamento : "")
                    textFormat: Text.PlainText
                    color: Tema.vermelho
                    font.family: Tema.texto
                    font.weight: Font.Bold
                    font.pixelSize: 16
                }
                Item { Layout.fillWidth: true }
                Text {
                    visible: !!tela.ficha && tela.ficha.atrasada
                    text: "passou da previsão"
                    color: Tema.vermelho
                    font.family: Tema.serifa
                    font.italic: true
                    font.pixelSize: 14
                }
                Botao {
                    visible: tela.situacao === "aprovada" || tela.situacao === "pronta"
                    text: "Voltar etapa"
                    tipo: "discreto"
                    altura: 38
                    onClicked: tela.passar(tela.situacao === "pronta" ? "aprovada" : "orcamento")
                }
                Botao {
                    visible: tela.situacao === "pronta" && telefone.texto.replace(/\D/g, "").length >= 10
                    text: "Avisar no WhatsApp"
                    icone: "mensagem"
                    tipo: "secundario"
                    altura: 38
                    onClicked: tela.whatsapp()
                }
                Botao {
                    visible: !tela.travada
                    // Rascunho: o mesmo que a Nova OS (salva com número e aprova).
                    text: tela.situacao === "orcamento" || tela.rascunho ? "Cliente aprovou" : tela.situacao === "aprovada" ? "Ficou pronta" : "Entregar e receber"
                    icone: tela.situacao === "pronta" ? "check" : "direita"
                    altura: 40
                    enabled: tela.situacao === "pronta" || (!tela.nova && !tela.rascunho) || tela.itens.length > 0
                    onClicked: {
                        if (tela.situacao === "pronta")
                            tela.entregar()
                        else if (tela.nova || tela.rascunho) {
                            if (tela.salvar())
                                tela.passar("aprovada")
                        } else
                            tela.passar(tela.situacao === "orcamento" ? "aprovada" : "pronta")
                    }
                }
            }
        }

        TextoErro { text: tela.erro; Layout.fillWidth: true }

        // Celular: uma parte de cada vez, escolhida nas pílulas.
        Pilulas {
            nome: "O que mostrar"
            visible: Tema.estreito && (true)
            modelo: [{ id: "carro", nome: "Carro e cliente" }, { id: "pecas", nome: "Peças e serviços" }]
            atual: tela.parte
            onEscolhido: id => tela.parte = id
        }

        RowLayout {
            spacing: 18
            Layout.fillWidth: true
            Layout.fillHeight: true

            // ---------- Carro, cliente e o problema ----------
            Flickable {
                ArrastoLista {}
                id: rolagemCarro
                objectName: "rolagemDoCarro"
                visible: !Tema.estreito || tela.parte === "carro"
                Layout.preferredWidth: Tema.estreito ? -1 : 420
                Layout.fillWidth: Tema.estreito
                Layout.fillHeight: true
                // 016 T011 (revisão 16, caso D): a folga do fim depois do conteúdo, como nas outras rolagens.
                contentHeight: lado.implicitHeight + Tema.margem
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                interactive: contentHeight > height
                FolgaDoFim { objectName: "fimDeRolagemDoCarro"; y: lado.implicitHeight }
                ColumnLayout {
                    id: lado
                    width: parent.width
                    spacing: 14
                    enabled: !tela.travada

                    Faixa {
                        titulo: "Carro e cliente"
                        Layout.fillWidth: true
                        Linha {
                            spacing: 10
                            Layout.fillWidth: true
                            Campo {
                                id: placa
                                rotulo: "Placa"
                                dica: "ABC1D23"
                                maiusculas: true
                                maximo: 8
                                erro: tela.campoErro === "placa" ? " " : ""
                                Layout.preferredWidth: 130
                                onEditado: tela.mudou()
                                onSaiu: tela.conferirPlaca()
                                onConfirmado: { tela.conferirPlaca(); veiculo.focar() }
                            }
                            Campo {
                                id: veiculo
                                corretor: "os_salvar"
                                valorEnviado: d => d.id === tela.osId && d.veiculo
                                participa: tela.visible
                                rotulo: "Carro"
                                dica: "Gol G5 1.6 2012"
                                maximo: 60
                                Layout.fillWidth: true
                                onEditado: tela.mudou()
                                onConfirmado: km.focar()
                            }
                            Campo {
                                id: km
                                rotulo: "Km"
                                numerico: true
                                maximo: 9
                                Layout.preferredWidth: 100
                                onEditado: tela.mudou()
                                onConfirmado: cliente.focar()
                            }
                        }
                        Campo {
                            id: cliente
                            rotulo: tela.clienteId ? "Cliente (cadastrado)" : "Cliente"
                            icone: "pessoa"
                            dica: "Nome, CPF, telefone ou placa"
                            maximo: 100
                            erro: tela.campoErro === "cliente" ? " " : ""
                            Layout.fillWidth: true
                            onEditado: {
                                // Redigitar o mesmo nome recupera o vínculo original.
                                tela.clienteId = tela.ficha && texto.trim() === tela.ficha.cliente.trim() ? tela.ficha.clienteId : ""
                                tela.mudou()
                                esperaCli.restart()
                            }
                            onConfirmado: {
                                // T068 (AUD-L-2 e AUD-E1-02, o mesmo defeito do bug 22): o Enter dado dentro da
                                // espera (o leitor ou a digitação rápida) escolhia o 1º cliente da lista de antes.
                                // Agora a busca do texto atual sai na hora, nada é escolhido e a pessoa escolhe na
                                // lista; o texto fica selecionado.
                                if (esperaCli.running) {
                                    esperaCli.stop()
                                    tela.buscarCliente()
                                    cliente.focar()
                                    return
                                }
                                if (tela.achados.length > 0)
                                    tela.escolherCliente(tela.achados[0])
                                else
                                    telefone.focar()
                            }
                        }
                        Repeater {
                            model: tela.achados
                            delegate: Rectangle {
                                required property var modelData
                                Layout.fillWidth: true
                                implicitHeight: 36
                                radius: Tema.raioCampo
                                color: sobreCli.hovered ? Tema.azul : Tema.vela(0.45)
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    x: 12
                                    width: parent.width - 24
                                    text: modelData.nome + (modelData.telefone ? "  ·  " + modelData.telefone : "") + (modelData.veiculos ? "  ·  " + modelData.veiculos : "")
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font.family: Tema.texto
                                    font.pixelSize: 14
                                    elide: Text.ElideRight
                                }
                                HoverHandler { id: sobreCli; cursorShape: Qt.PointingHandCursor }
                                PressaoLinha { id: pressaoLinha1 }
                                TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) tela.escolherCliente(modelData) } }
                            }
                        }
                        Campo {
                            id: telefone
                            rotulo: "Celular (para avisar)"
                            dica: "(15) 91234-0000"
                            maximo: 20
                            Layout.fillWidth: true
                            onEditado: tela.mudou()
                            onConfirmado: defeito.focar()
                        }
                    }

                    Faixa {
                        titulo: "O que o cliente falou"
                        Layout.fillWidth: true
                        AreaTexto {
                            id: defeito
                            corretor: "os_salvar"
                            valorEnviado: d => d.id === tela.osId && d.defeito
                            participa: tela.visible
                            dica: "Ex.: barulho ao frear, luz da injeção acesa"
                            Layout.fillWidth: true
                            onEditado: tela.mudou()
                        }
                        Rotulo { text: "Diagnóstico (o que o mecânico achou)" }
                        AreaTexto {
                            id: diagnostico
                            corretor: "os_salvar"
                            valorEnviado: d => d.id === tela.osId && d.diagnostico
                            participa: tela.visible
                            dica: "Ex.: pastilhas no fim e disco riscado"
                            Layout.fillWidth: true
                            onEditado: tela.mudou()
                        }
                    }

                    Faixa {
                        titulo: "Serviço"
                        corTitulo: Tema.verdeEscuro
                        Layout.fillWidth: true
                        Linha {
                            spacing: 10
                            Layout.fillWidth: true
                            Selecao {
                                id: mecanico
                                rotulo: "Mecânico"
                                modelo: ["—"].concat(tela.mecanicos.map(m => m.nome))
                                Layout.fillWidth: true
                                onEscolhido: tela.mudou()
                            }
                            Campo {
                                id: previsao
                                rotulo: "Previsão"
                                dica: "dd/mm/aaaa"
                                maximo: 10
                                Layout.preferredWidth: 150
                                onEditado: tela.mudou()
                            }
                        }
                        Flow {
                            spacing: 6
                            Layout.fillWidth: true
                            Repeater {
                                model: [["Hoje", 0], ["Amanhã", 1], ["Em 2 dias", 2], ["Em 1 semana", 7]]
                                // A15 (0.9.18): a célula é a área de toque (no celular,
                                // 48 × 48 dp); o atalho fica do tamanho de sempre, no meio.
                                delegate: Item {
                                    id: celulaPrev
                                    required property var modelData
                                    height: Math.max(28, Tema.toqueMinimo)
                                    width: Math.max(rotuloPrev.implicitWidth + 22, Tema.toqueMinimo)
                                    Rectangle {
                                        anchors.centerIn: parent
                                        radius: height / 2
                                        height: 28
                                        width: rotuloPrev.implicitWidth + 22
                                        color: sobrePrev.hovered ? Tema.vela(0.75) : Tema.vela(0.45)
                                        Text {
                                            id: rotuloPrev
                                            anchors.centerIn: parent
                                            text: celulaPrev.modelData[0]
                                            textFormat: Text.PlainText
                                            color: Tema.tintaSuave
                                            font.family: Tema.texto
                                            font.pixelSize: 13
                                        }
                                    }
                                    HoverHandler { id: sobrePrev; cursorShape: Qt.PointingHandCursor }
                                    PressaoLinha { id: pressaoLinha2 }
                                    TapHandler {
                                        onTapped: p => {
                                            if (!pressaoLinha2.clique(p)) return
                                            const d = new Date()
                                            d.setDate(d.getDate() + modelData[1])
                                            previsao.texto = Qt.formatDate(d, "dd/MM/yyyy")
                                            tela.mudou()
                                        }
                                    }
                                }
                            }
                        }
                        Rotulo { text: "Observações (saem na OS impressa)" }
                        AreaTexto {
                            id: observacoes
                            corretor: "os_salvar"
                            valorEnviado: d => d.id === tela.osId && d.observacoes
                            participa: tela.visible
                            dica: "Ex.: cliente pediu para guardar as peças velhas"
                            Layout.fillWidth: true
                            onEditado: tela.mudou()
                        }
                    }
                }
            }

            // ---------- Peças e serviços ----------
            ColumnLayout {
                visible: !Tema.estreito || tela.parte === "pecas"
                // 016 T011 (rod16b, caso F): sem espaço entre a lista e o pé. A folga do fim (FolgaDoFim) já deixa
                // Tema.margem depois do último item; os 10 px de antes ficam como margem de cada um dos outros.
                spacing: 0
                Layout.fillWidth: true
                Layout.fillHeight: true

                // 016 T090 (rod16d, 400×800): na tela fina o rótulo, que repete a pílula "Peças e serviços", sai e
                // os dois botões ficam lado a lado. Antes eram três andares (uns 96 px) e a lista ficava com 140 px,
                // menos que um item: nenhum aparecia inteiro.
                Linha {
                    spacing: 10
                    colunasEstreito: 2
                    Layout.fillWidth: true
                    Layout.bottomMargin: 10
                    Rotulo { visible: !Tema.fino; text: "Peças e mão de obra"; Layout.fillWidth: true }
                    Botao {
                        visible: !tela.travada
                        text: "Peça"
                        icone: "mais"
                        tipo: "secundario"
                        altura: 38
                        onClicked: escolher.abrirCom("", "")
                    }
                    Botao {
                        visible: !tela.travada
                        text: "Serviço"
                        icone: "mais"
                        tipo: "secundario"
                        altura: 38
                        onClicked: tela.addServico("")
                    }
                }

                ListView {
                    ArrastoLista {}
                    id: listaItens
                    objectName: "listaDeItensDaOs"
                    // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
                    footer: FolgaDoFim { objectName: "fimDeListaDeItensDaOs" }
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 6
                    model: tela.itens.length
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar {}
                    delegate: Rectangle {
                        id: li
                        required property int index
                        readonly property var e: tela.itens[index] || ({})
                        readonly property var c: tela.calc && tela.calc.itens[index] ? tela.calc.itens[index] : ({})
                        readonly property bool servico: e.tipo === "servico"
                        function focarDescricao() {
                            descricaoServico.focar()
                        }
                        function focarPreco() {
                            precoItem.focar()
                        }
                        // 016 T090: a linha pedia uns 600 px e, em 1024×600, a lista tem 522: a descrição sumia, o
                        // valor saía cortado e a lixeira ficava fora. Pela largura da lista: 0 = uma linha só (como
                        // antes), 1 = duas (a descrição e a lixeira em cima, os números embaixo), 2 = três (celular: a descrição em cima,
                        // entre o selo e a lixeira, com uns 190 px; embaixo qtd e preço; depois desconto e total). Com
                        // quatro andares o item pedia uns 210 px e, em 400×800, a lista tem menos que isso (rod16d).
                        readonly property int modo: listaItens.width >= 760 ? 0 : listaItens.width >= 480 ? 1 : 2
                        width: listaItens.width
                        implicitHeight: modo === 0 ? 74 : grade.implicitHeight + 24
                        radius: Tema.raio
                        // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                        readonly property bool par: (index + 1) % 2 === 0 && !c.erro && !servico
                        color: c.erro ? Tema.rosa : servico ? Tema.verde : Tema.faixa(li.par)
                        palette.window: Tema.superficie(color)
                        // Modo 0: selo, descrição, qtd, preço, desconto, total, lixeira numa linha.
                        // Modo 1: selo, descrição e lixeira; embaixo qtd, preço, desconto e o total à direita.
                        // Modo 2: selo, descrição e lixeira; qtd e preço; desconto e o total à direita.
                        GridLayout {
                            id: grade
                            anchors.fill: parent
                            anchors.leftMargin: 14
                            anchors.rightMargin: 8
                            anchors.topMargin: li.modo === 0 ? 0 : 12
                            anchors.bottomMargin: li.modo === 0 ? 0 : 12
                            columnSpacing: 10
                            rowSpacing: 8
                            enabled: !tela.travada
                            Chip {
                                texto: li.servico ? "serviço" : "peça"
                                color: Tema.vela(0.55)
                                corTexto: li.servico ? Tema.verdeEscuro : Tema.tintaSuave
                                Layout.row: 0
                                Layout.column: 0
                                Layout.alignment: Qt.AlignVCenter | Qt.AlignLeft
                            }
                            ColumnLayout {
                                objectName: "pecaDoItemDaOs"
                                visible: !li.servico
                                spacing: 0
                                Layout.row: 0
                                Layout.column: 1
                                Layout.columnSpan: li.modo === 1 ? 3 : 1
                                Layout.fillWidth: true
                                Text {
                                    text: li.c.descricao || ""
                                    textFormat: Text.PlainText
                                    color: Tema.tintaDaFaixa(li.par)
                                    font.family: Tema.titulo
                                    font.weight: Font.Bold
                                    font.pixelSize: 19
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: ["cód. " + (li.c.codigo || ""), li.c.estoque !== undefined && li.c.estoque !== "" ? "tem " + li.c.estoque + " " + (li.c.unidade || "") : ""]
                                          .filter(x => !!x).join("  ·  ")
                                    textFormat: Text.PlainText
                                    color: li.c.falta ? Tema.vermelhoDaFaixa(li.par) : Tema.tintaSuaveDaFaixa(li.par)
                                    font.family: Tema.serifa
                                    font.italic: true
                                    font.pixelSize: 13
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                            }
                            Campo {
                                id: descricaoServico
                                corretor: "os_salvar"
                                valorEnviado: d => d.id === tela.osId && d.itens[li.index].tipo === "servico" && d.itens[li.index].descricao
                                participa: tela.visible
                                objectName: "descricaoDoItemDaOs"
                                visible: li.servico
                                texto: li.e.descricao || ""
                                dica: "O que vai ser feito (ex.: troca de pastilhas)"
                                sugestoes: tela.servicosComuns
                                maximo: 120
                                altura: 42
                                Layout.row: 0
                                Layout.column: 1
                                Layout.columnSpan: li.modo === 1 ? 3 : 1
                                Layout.fillWidth: true
                                Layout.alignment: Qt.AlignVCenter
                                onEditado: tela.mudarItem(li.index, "descricao", texto)
                                onConfirmado: precoItem.focar()
                            }
                            Campo {
                                id: qtdItem
                                texto: li.e.quantidade || ""
                                numerico: true
                                maximo: 8
                                sufixo: li.servico ? "×" : (li.c.unidade || "")
                                altura: 42
                                Layout.preferredWidth: 96
                                Layout.row: li.modo === 0 ? 0 : 1
                                Layout.column: li.modo === 0 ? 2 : 0
                                Layout.alignment: Qt.AlignVCenter
                                onEditado: tela.mudarItem(li.index, "quantidade", texto)
                            }
                            Campo {
                                id: precoItem
                                texto: li.e.preco || ""
                                prefixo: "R$"
                                numerico: true
                                maximo: 12
                                dica: li.servico ? "valor" : ""
                                altura: 42
                                Layout.preferredWidth: 124
                                Layout.row: li.modo === 0 ? 0 : 1
                                Layout.column: li.modo === 0 ? 3 : 1
                                Layout.columnSpan: li.modo === 2 ? 2 : 1
                                Layout.alignment: Qt.AlignVCenter
                                onEditado: tela.mudarItem(li.index, "preco", texto)
                            }
                            Campo {
                                texto: li.e.desconto || ""
                                dica: "desconto"
                                numerico: true
                                maximo: 10
                                altura: 42
                                Layout.preferredWidth: 104
                                Layout.row: li.modo === 0 ? 0 : li.modo === 1 ? 1 : 2
                                Layout.column: li.modo === 0 ? 4 : li.modo === 1 ? 2 : 0
                                Layout.alignment: Qt.AlignVCenter
                                onEditado: tela.mudarItem(li.index, "desconto", texto)
                            }
                            Text {
                                objectName: "totalDoItemDaOs"
                                text: li.c.total ? "R$ " + li.c.total : ""
                                textFormat: Text.PlainText
                                color: Tema.tintaDaFaixa(li.par)
                                font.family: Tema.texto
                                font.weight: Font.Bold
                                font.pixelSize: 16
                                horizontalAlignment: Text.AlignRight
                                Layout.preferredWidth: 104
                                Layout.minimumWidth: implicitWidth
                                Layout.row: li.modo === 0 ? 0 : li.modo === 1 ? 1 : 2
                                Layout.column: li.modo === 0 ? 5 : li.modo === 1 ? 3 : 1
                                Layout.columnSpan: li.modo === 0 ? 1 : 2
                                Layout.fillWidth: li.modo !== 0
                                Layout.alignment: Qt.AlignVCenter | Qt.AlignRight
                            }
                            Botao {
                                objectName: "lixeiraDoItemDaOs"
                                visible: !tela.travada
                                tipo: "discreto"
                                icone: "lixeira"
                                text: ""
                                altura: 36
                                Layout.row: 0
                                Layout.column: li.modo === 0 ? 6 : li.modo === 1 ? 4 : 2
                                Layout.alignment: Qt.AlignVCenter | Qt.AlignRight
                                onClicked: tela.tirar(li.index)
                            }
                        }
                    }
                    ColumnLayout {
                        anchors.centerIn: parent
                        width: Math.min(parent.width - 40, 520)
                        visible: listaItens.count === 0
                        spacing: 8
                        Titulo {
                            text: "Peças e mão de obra"
                            font.pixelSize: 28
                            horizontalAlignment: Text.AlignHCenter
                            Layout.fillWidth: true
                        }
                        Nota {
                            text: "“+ Peça” procura no estoque; “+ Serviço” é a mão de obra (digite o que vai ser feito e o valor). "
                                  + "As peças só saem do estoque quando o carro for entregue."
                            horizontalAlignment: Text.AlignHCenter
                            Layout.fillWidth: true
                        }
                        Flow {
                            visible: !tela.travada
                            spacing: 6
                            Layout.alignment: Qt.AlignHCenter
                            Layout.preferredWidth: 480
                            Repeater {
                                model: tela.servicosComuns.slice(0, 6)
                                delegate: Rectangle {
                                    required property var modelData
                                    radius: height / 2
                                    height: 30
                                    width: rotuloServ.implicitWidth + 24
                                    color: sobreServ.hovered ? Tema.vela(0.75) : Tema.vela(0.45)
                                    Text {
                                        id: rotuloServ
                                        anchors.centerIn: parent
                                        text: "+ " + modelData
                                        textFormat: Text.PlainText
                                        color: Tema.tintaSuave
                                        font.family: Tema.texto
                                        font.pixelSize: 13
                                    }
                                    HoverHandler { id: sobreServ; cursorShape: Qt.PointingHandCursor }
                                    PressaoLinha { id: pressaoLinha3 }
                                    TapHandler { onTapped: p => { if (pressaoLinha3.clique(p)) tela.addServico(modelData) } }
                                }
                            }
                        }
                    }
                }

                // A caixa do pé chega à borda. Sua parte inferior acomoda a sombra.
                Item {
                    id: peDaOs
                    objectName: "peDaOs"
                    readonly property int folga: Math.max(Tema.margem, Tema.alturaSombraCartao)
                    Layout.fillWidth: true
                    implicitHeight: 76 + folga
                    SuperficieCartao {
                        objectName: "cartaoDosTotaisDaOs"
                        anchors.fill: parent
                        anchors.bottomMargin: Tema.alturaSombraCartao
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 18
                            anchors.rightMargin: 18
                            anchors.bottomMargin: peDaOs.folga - Tema.alturaSombraCartao
                            spacing: 22
                            ColumnLayout {
                                spacing: 0
                                Rotulo { text: "Peças" }
                                Text { text: "R$ " + (tela.calc ? tela.calc.pecas : "0,00"); textFormat: Text.PlainText; color: Tema.tinta; font.family: Tema.texto; font.weight: Font.DemiBold; font.pixelSize: 17 }
                            }
                            ColumnLayout {
                                spacing: 0
                                Rotulo { text: "Mão de obra" }
                                Text { text: "R$ " + (tela.calc ? tela.calc.servicos : "0,00"); textFormat: Text.PlainText; color: Tema.tinta; font.family: Tema.texto; font.weight: Font.DemiBold; font.pixelSize: 17 }
                            }
                            Campo {
                                id: desconto
                                rotulo: "Desconto"
                                dica: "R$ ou %"
                                numerico: true
                                maximo: 10
                                somenteLeitura: tela.travada
                                Layout.preferredWidth: 130
                                onEditado: tela.mudou()
                            }
                            Item { Layout.fillWidth: true }
                            ColumnLayout {
                                spacing: 0
                                Rotulo { text: "Total"; Layout.alignment: Qt.AlignRight }
                                Text {
                                    text: "R$ " + (tela.calc ? tela.calc.total : "0,00")
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font.family: Tema.titulo
                                    font.weight: Font.Bold
                                    font.pixelSize: 32
                                }
                            }
                        }
                    }
                }
                // Também na ordem que só abriu: a antiga, salva antes de uma regra, já diz o que corrigir.
                TextoErro { text: tela.calc && !tela.travada ? tela.calc.erro || "" : ""; Layout.fillWidth: true; Layout.topMargin: 10 }

                // Outras vezes que o carro veio
                Text {
                    visible: !!tela.ficha && tela.ficha.historico.length > 0
                    Layout.topMargin: 10
                    text: tela.ficha ? "Este carro já veio: " + tela.ficha.historico.slice(0, 4).map(h => "OS " + h.numero + " (" + (h.caixa ? h.caixa + ", " : "") + h.quando + ")").join(", ") : ""
                    textFormat: Text.PlainText
                    color: Tema.tintaSuaveNo(palette.window)
                    font.family: Tema.serifa
                    font.italic: true
                    font.pixelSize: 13
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }
        }
    }

    EscolherPeca {
        id: escolher
        onEscolhida: id => tela.addPeca(id)
    }

    // Janela de saída da Nova OS: exatamente três opções. Com o rascunho
    // bloqueado (caso 6), as três são: ver os caixas (resolver), continuar
    // sem rascunho (volta à OS, para salvar normalmente) ou sair sem salvar.
    Painel {
        id: saida
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Sair da OS?"
        // O motivo do bloqueio do rascunho (vazio = sem bloqueio) e o
        // requisito que o núcleo mandou.
        property string bloqueio: ""
        property string campoBloqueio: ""
        width: Math.min(560, Tema.largura - 24)
        padding: Tema.estreito ? 18 : 28
        onClosed: bloqueio = ""
        contentItem: ColumnLayout {
            spacing: 14
            Text {
                text: "Os campos preenchidos e os itens ainda não foram salvos. Salve como rascunho para continuar depois."
                color: Tema.tinta
                font.family: Tema.serifa
                font.pixelSize: 16
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Text {
                visible: saida.bloqueio !== ""
                text: saida.bloqueio
                textFormat: Text.PlainText
                color: Tema.vermelho
                font.family: Tema.texto
                font.pixelSize: 15
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Flow {
                spacing: 10
                Layout.fillWidth: true
                Layout.topMargin: 6
                layoutDirection: Qt.RightToLeft
                Botao {
                    visible: saida.bloqueio === ""
                    text: "Salvar rascunho"
                    icone: "check"
                    tipo: "principal"
                    onClicked: {
                        if (tela.salvarRascunho()) {
                            saida.close()
                            tela.janela.voltar()
                        }
                    }
                }
                Botao {
                    visible: saida.bloqueio !== ""
                    text: "Ver caixas"
                    tipo: "principal"
                    onClicked: tela.resolverBloqueioDoRascunho()
                }
                Botao {
                    text: "Sair sem salvar"
                    tipo: "perigo"
                    onClicked: {
                        saida.close()
                        tela.descartarRascunho(() => {
                            tela.alterado = false
                            tela.janela.voltar()
                        })
                    }
                }
            }
        }
    }

    PerguntaMotivo {
        id: pergunta
        onFeito: {
            tela.janela.avisar("OS cancelada.", "ok")
            tela.carregar()
        }
    }

    StackView.onActivated: {
        if (janela && janela.retornandoDeF11)
            return
        if (!tela.nova && !tela.alterado) {
            const r = Api.chamar("os_abrir", { id: osId })
            if (r.ok)
                preencher(r.dados)
        }
    }
    Component.onCompleted: carregar()
}
