import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Templates as T
import QtQuick.Layouts
import rustinho

// Uma ordem de serviço: o carro e o cliente, o que ele reclamou, as peças
// e a mão de obra. Orçamento → Em serviço → Pronta → Entregue (vira venda).
FocusScope {
    id: tela
    property var anotacao: null
    readonly property var daLoja: ServicosDaTela.estado
    property string parte: "carro"
    property string osId: ""
    property var ficha: null
    property string versaoSaldo: ""
    // [{ tipo, produtoId, descricao, quantidade, preco, desconto }]
    property var itens: []
    property bool emEdicao: false
    readonly property bool resumo: !nova && !rascunho && (travada || (!emEdicao && situacao !== "aprovada"))
    property var historico: []
    property var edicaoItem: null
    property var previaItem: null
    property bool itemAberto: false
    property var retirado: null
    property var calc: null
    property string erroCalculo: ""
    property string clienteId: ""
    property string telefoneSugerido: ""
    property var achados: []
    property var mecanicos: []
    property alias alterado: comparacao.alterado
    RascunhoDaTela.ComparacaoDaFicha { id: comparacao }
    AvisoDaEdicao { id: avisoDaEdicao; trabalho: registro; temSalvar: true; alterado: tela.alterado }

    function dadosDaOrdem() {
        const dados = entrada()
        delete dados.trabalhoId
        if (itemMudou())
            dados.edicaoItem = edicaoItem
        return dados
    }

    function conferirAlteracao() {
        comparacao.conferir(dadosDaOrdem(), "os", osId, trabalhoDesativadoId, registro)
    }
    property string erro: ""
    property string campoErro: ""
    // R2 (REC-1 / REC-2): retrato único da OS em andamento e indicador honesto de rascunho guardado.
    property var rascunhoRecuperado: null
    property alias trabalhoDesativadoId: registro.trabalhoDesativadoId
    property alias rascunhoId: registro.rascunhoId
    property alias rascunhoStatus: registro.rascunhoStatus
    property alias rascunhoFalhou: registro.rascunhoFalhou

    readonly property bool nova: osId === ""
    readonly property string situacao: ficha ? ficha.situacao : "orcamento"
    // Rascunho (0.9.15): guardado ao sair, sem número; "Salvar" o torna orçamento.
    readonly property bool rascunho: situacao === "rascunho"
    // Chave da operação: a mesma gravação repetida (duplo clique) é recusada
    // pelo núcleo. Muda a cada gravação que deu certo.
    property string chave: Api.novaChave()
    readonly property bool travada: situacao === "entregue" || situacao === "cancelada"
    // Com o vão dos avisos aberto, a tela fica mais baixa e se parte nesta altura. Sem ele, 0.
    readonly property real corte: ServicosDaTela.abismoServe && height < Tema.altura - 1 ? ServicosDaTela.corteDosAvisos : 0
    readonly property var servicosComuns: ["Mão de obra", "Troca de óleo e filtro", "Troca de pastilhas", "Alinhamento", "Balanceamento",
                                           "Revisão", "Diagnóstico", "Troca de correia dentada", "Troca de amortecedores", "Limpeza de bicos"]

    function carregar() {
        const m = Api.chamar("mecanicos")
        mecanicos = m.ok ? m.dados : []
        if (nova) {
            ficha = null
            versaoSaldo = ""
            itens = []
            recalcular()
            if (daLoja.usuario) {
                const i = mecanicos.findIndex(x => x.id === daLoja.usuario.id)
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
            ServicosDaTela.avisar(r.erro, "erro")
            ServicosDaTela.voltar()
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

    function conferirDevolucoes(acerto, comoPerda = false) {
        const previa = ficha?.conferenciaAcertos
        if (!previa) return
        const perda = !acerto || comoPerda
        const origem = acerto ? acerto.caixa + " · " + acerto.nomeForma + " · " + acerto.quando : ""
        const motivo = perda
            ? (acerto ? origem + ". O cliente recebeu este valor a mais." : "O cliente recebeu duas vezes.")
              + " A loja assume a perda de R$ " + previa.valor + ". O cliente não fica devendo."
            : "Estornar R$ " + acerto.valor + " de " + origem + ". Os demais registros não mudam."
        ServicosDaTela.confirmar(perda ? (acerto ? "Confirmar a devolução a mais?" : "Confirmar as duas devoluções?") : "Este valor não foi devolvido?",
            motivo + " Todos os registros ficam no histórico da ordem.",
            perda ? "Registrar perda" : "Estornar devolução", () => {
                ServicosDaTela.chamarGerente("conflito_compensar", {
                    id: previa.aviso, operacao: !acerto ? "perda" : (perda ? "perda:" : "estornar:") + acerto.id,
                    versao: previa.versao, confirmado: true
                }, r => {
                    // Atualizar o histórico sem trocar os campos que estão em edição.
                    const atual = Api.chamar("os_abrir", {id:tela.osId})
                    if (atual.ok)
                        tela.ficha = Object.assign({}, tela.ficha, {acertos:atual.dados.acertos,
                                                   conferenciaAcertos:atual.dados.conferenciaAcertos})
                    if (!r.ok) ServicosDaTela.avisar(r.erro, "erro")
                    else if (!atual.ok) ServicosDaTela.avisar("Acerto guardado. Reabra a ordem para conferir.", "acao")
                    else ServicosDaTela.avisar(perda ? "Perda registrada." : "Devolução estornada.", "ok")
                })
            }, "perigo")
    }

    function coletarRetrato() {
        return {
            entrada: entrada(),
            clienteTexto: cliente.texto,
            telefoneSugerido: telefoneSugerido,
            parte: parte,
            edicaoItem: itemMudou() ? edicaoItem : null,
            chave: chave
        }
    }

    function restaurarRetrato(est) {
        if (!est || typeof est !== "object")
            return
        if (typeof est.chave === "string" && est.chave !== "")
            chave = est.chave
        const e = est.entrada && typeof est.entrada === "object" ? est.entrada : est
        versaoSaldo = e.versaoSaldo || ""
        if (typeof est.parte === "string" && est.parte !== "")
            parte = est.parte
        clienteId = e.clienteId || ""
        cliente.texto = est.clienteTexto !== undefined ? est.clienteTexto : (e.clienteNome || "")
        telefone.texto = e.telefone || ""
        telefoneSugerido = est.telefoneSugerido || ""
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
        emEdicao = !travada
        const pendente = est.edicaoItem
        edicaoItem = pendente?.dados && Number.isInteger(pendente.indice) && pendente.indice >= -1
                     && pendente.indice < itens.length ? pendente : null
        recalcular()
        alterado = comparacao.mudou(dadosDaOrdem())
    }

    RascunhoDaTela.Registro {
        id: registro
        retrato: () => tela.coletarRetrato()
        tipo: "os"
        alvoId: tela.osId
    }

    function guardarRascunhoAgora(anotar) {
        timerRascunhoOs.stop()
        conferirAlteracao()
        if (!alterado || travada || trabalhoDesativadoId !== "")
            return
        const carro = [veiculo.texto.trim(), placa.texto.trim()].filter(x => !!x).join(" · ")
        const cli = cliente.texto.trim()
        const tituloOs = [carro, cli].filter(x => !!x).join(" — ") || (nova ? "Nova OS" : "OS em edição")
        return registro.guardar({
            anotar: anotar === true,
            titulo: tituloOs,
            baseAtualizadoEm: ficha && ficha.atualizadoEm ? ficha.atualizadoEm : "",
            chaveOperacao: chave
        })
    }

    function concluirRascunho() {
        timerRascunhoOs.stop()
        registro.concluir("OS salva pelo gerente", alterado)
    }

    function descartarRascunho(depois, baixaConcluida) {
        timerRascunhoOs.stop()
        const desc = [veiculo.texto.trim(), placa.texto.trim(), cliente.texto.trim()].filter(x => !!x).join(" · ") || "OS"
        registro.descartar("Descartado na ordem de serviço", desc, alterado, depois, baixaConcluida)
    }

    RascunhoDaTela.Relogio {
        id: timerRascunhoOs
        onVez: tela.guardarRascunhoAgora()
    }

    function preencher(f) {
        ficha = f
        emEdicao = false
        itemAberto = false
        edicaoItem = retirado = null
        ServicosDaTela.retirarAviso("tirarItem:" + osId)
        historico = (f.historico || []).filter(h => h.numero > 0)
        versaoSaldo = f.versaoSaldo || ""
        osId = f.id
        clienteId = f.clienteId
        cliente.texto = f.cliente
        telefone.texto = f.telefone
        telefoneSugerido = ""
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
        erroCalculo = ""
        comparacao.fixar(dadosDaOrdem())
        alterado = false
    }

    function entrada() {
        return {
            id: osId, versaoSaldo: versaoSaldo, clienteId: clienteId, clienteNome: clienteId ? "" : cliente.texto, telefone: telefone.texto,
            trabalhoId: trabalhoDesativadoId || rascunhoId,
            placa: placa.texto, veiculo: veiculo.texto, km: km.texto, defeito: defeito.texto, diagnostico: diagnostico.texto,
            observacoes: observacoes.texto, previsao: previsao.texto, desconto: desconto.texto,
            mecanicoId: mecanico.indice > 0 ? mecanicos[mecanico.indice - 1].id : "",
            itens: itens
        }
    }

    function recalcular() {
        const r = Api.chamar("os_calcular", entrada())
        calc = r.ok ? r.dados : null
        erroCalculo = r.ok ? "" : r.erro
    }

    function mudou(valorEditado) {
        conferirAlteracao()
        if (valorEditado === true) {
            espera.stop()
            recalcular()
        } else {
            espera.restart()
        }
        if (alterado)
            timerRascunhoOs.restart()
        else
            timerRascunhoOs.stop()
        if (ServicosDaTela.disponivel)
            ServicosDaTela.reavaliarValidacaoProgressiva(tela)
    }

    function mudarItem(i, campo, valor) {
        const lista = itens.slice()
        lista[i] = Object.assign({}, lista[i])
        lista[i][campo] = valor
        itens = lista
        mudou(campo === "desconto" || campo === "quantidade" || campo === "preco")
    }

    function addPeca(id) {
        itens = itens.concat([{ tipo: "peca", produtoId: id, descricao: "", quantidade: "1", preco: "", desconto: "" }])
        mudou()
        recalcular()
        // O preço vem da tabela: grava no item para poder mudar.
        const k = itens.length - 1
        if (calc && calc.itens[k]) {
            const linha = calc.itens[k]
            const atual = itens.slice()
            atual[k] = Object.assign({}, atual[k], {tipo:linha.tipo, preco:linha.preco, descricao:linha.descricao})
            itens = atual
            mudou()
        }
    }

    function cadastrarServico() {
        ServicosDaTela.abrir("TelaPeca", {
            produtoId:"", novoServico:true, voltarAoConcluir:true,
            aoCadastrarNaOrdem: id => tela.trocarItem(id)
        })
    }

    function addServico(descricao) {
        itens = itens.concat([{ tipo: "servico", produtoId: "", descricao: descricao || "", quantidade: "1", preco: "", desconto: "" }])
        mudou()
    }

    // Uma linha incompleta só existe no retrato local. O motor recebe a
    // lista provisória para calcular, nunca para salvar nem para cobrar.
    function itemMudou() {
        return !!edicaoItem && !comparacao.iguais(edicaoItem.dados, itens[edicaoItem.indice], "")
    }

    function abrirItem(i, descricao, produtoId, anterior) {
        if (resumo) {
            if (itens[i]?.produtoId)
                ServicosDaTela.abrir("TelaPeca", {produtoId: itens[i].produtoId})
            return
        }
        if (edicaoItem && i !== undefined && i !== edicaoItem.indice) {
            ServicosDaTela.avisar("Termine o item em andamento primeiro.", "info")
            return
        }
        if (!edicaoItem) {
            const dados = i >= 0 && !produtoId ? Object.assign({}, itens[i])
                : {tipo: produtoId ? "peca" : "servico", produtoId: produtoId || "", descricao: descricao || "",
                   quantidade: anterior?.quantidade ?? "1", preco: "", desconto: anterior?.desconto ?? ""}
            edicaoItem = {indice:i, dados:dados}
            preverItem()
            // Fixar o preço da tabela uma vez. Não substituir o digitado ao voltar.
            if (produtoId && previaItem.linha) {
                const l = previaItem.linha
                edicaoItem = {indice:i, dados:Object.assign({}, dados, {tipo:l.tipo, preco:l.preco, descricao:l.descricao})}
            }
        }
        parte = "pecas"
        itemAberto = true
        ServicosDaTela.retirarAviso("continuarItem:" + osId)
        preverItem()
        conferirAlteracao()
        if (alterado) timerRascunhoOs.restart()
        // Com o nome pronto (botão de serviço comum), vai direto ao valor.
        Qt.callLater(() => {
            if (itemAberto && !editor.activeFocus && !descontoItem.entrada.activeFocus
                    && !qtdItem.entrada.activeFocus && !precoItem.entrada.activeFocus && !descricaoServico.entrada.activeFocus)
                (edicaoItem.dados.produtoId ? qtdItem : edicaoItem.dados.descricao ? precoItem : descricaoServico).focar()
        })
    }

    function editarItem(campo, valor) {
        const dados = Object.assign({}, edicaoItem.dados)
        dados[campo] = valor
        edicaoItem = {indice:edicaoItem.indice, dados:dados}
        preverItem()
        conferirAlteracao()
        timerRascunhoOs.restart()
    }

    function preverItem() {
        const e = entrada()
        e.itens = itens.slice()
        const i = edicaoItem.indice < 0 ? itens.length : edicaoItem.indice
        e.itens[i] = edicaoItem.dados
        const r = Api.chamar("os_calcular", e)
        const l = r.ok ? r.dados.itens[i] : null
        previaItem = {linha:l, calculo:r.ok ? r.dados : null, erro:r.ok ? (l?.erro || "") : r.erro}
    }

    function voltarAosItens(i) {
        itemAberto = false
        if (!itemMudou()) edicaoItem = null
        Qt.callLater(() => {
            if (listaItens.count) {
                listaItens.irParaLinha(Math.min(i, listaItens.count - 1))
                listaItens.forceActiveFocus()
            } else if (continuar.visible) continuar.forceActiveFocus()
            else avulso.forceActiveFocus()
        })
    }

    function concluirItem() {
        preverItem()
        if (!previaItem.linha || previaItem.erro) return
        const lista = itens.slice()
        const i = edicaoItem.indice < 0 ? lista.length : edicaoItem.indice
        lista[i] = edicaoItem.dados
        // O corretor só aprende depois que a OS foi gravada, com a ficha do item já fechada.
        descricaoServico.confirmada = edicaoItem.dados.descricao
        edicaoItem = null
        itens = lista
        mudou(true)
        voltarAosItens(i)
        if (!nova && !rascunho && alterado) salvar()
    }

    function trocarItem(produtoId) {
        const peca = produtoId && edicaoItem?.dados.tipo === "peca" ? edicaoItem.dados : null
        const trocar = () => {
            const i = edicaoItem ? edicaoItem.indice : -1
            edicaoItem = null
            abrirItem(i, "", produtoId, peca)
        }
        if (itemMudou() && (edicaoItem.dados.descricao || edicaoItem.dados.preco || edicaoItem.dados.desconto
                            || edicaoItem.dados.quantidade !== "1"))
            ServicosDaTela.confirmar("Trocar o item?", peca ? "Só a peça e o preço vão mudar."
                : "Os dados digitados neste item serão substituídos.", "Trocar", trocar)
        else trocar()
    }

    function conferirItem() {
        if (!edicaoItem) return true
        if (itemMudou()) {
            abrirItem()
            ServicosDaTela.avisar("Termine o item antes de continuar.", "info")
            return false
        }
        edicaoItem = null
        itemAberto = false
        return true
    }

    function desfazer() {
        if (!retirado || travada || edicaoItem) return
        const lista = itens.slice()
        lista.splice(retirado.indice, 0, retirado.dados)
        itens = lista
        retirado = null
        ServicosDaTela.retirarAviso("tirarItem:" + osId)
        mudou(true)
    }

    function tirar(i) {
        if (travada || !itens[i]) return
        retirado = {indice:i, dados:itens[i]}
        const removido = retirado
        if (ServicosDaTela.abismoServe)
            ServicosDaTela.avisar(removido.dados.descricao + " saiu da OS.", "info", {
                autor:tela, assunto:"tirarItem:" + osId, botao:"Desfazer",
                acao:() => { if (removido === tela.retirado) tela.desfazer() }
            })
        const lista = itens.slice()
        lista.splice(i, 1)
        itens = lista
        mudou()
        recalcular()
    }

    // Onde a luz vai quando não falta mais nada: quem salva é a pessoa.
    readonly property Item botaoDeSalvar: salvarNoAlto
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

    function salvar(depois) {
        if (!conferirItem()) return false
        erro = ""
        campoErro = ""
        if (ServicosDaTela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao))
            return false
        const era = nova || rascunho
        let salvo = false
        ServicosDaTela.chamarGerente("os_salvar", entrada(), r => {
            if (r.ok) {
                ServicosDaTela.encerrarValidacaoProgressiva(tela)
            }
            salvo = tela.aposSalvar(r, era)
            if (salvo && typeof depois === "function")
                depois()
        }, chave)
        return salvo
    }

    function aposSalvar(r, era) {
        if (!r.ok) {
            erro = r.erro
            campoErro = r.campo || ""
            if (r.campo === "placa" || r.campo === "cliente" || r.campo === "previsao")
                parte = "carro"
            else if (r.campo?.startsWith("itens") || r.campo === "desconto")
                parte = "pecas"
            if (r.campo === "placa")
                ServicosDaTela.rolarAteItem(rolagemCarro, placa, Tema.e6, () => placa.focar())
            else if (r.campo === "cliente")
                ServicosDaTela.rolarAteItem(rolagemCarro, cliente, Tema.e6, () => cliente.focar())
            return false
        }
        concluirRascunho()
        chave = Api.novaChave()
        preencher(r.dados)
        ServicosDaTela.avisar(era ? "OS " + r.dados.numero + (r.dados.caixa ? " (" + r.dados.caixa + ")" : "") + " aberta." : "OS salva.", "ok")
        return true
    }

    // Guarda os campos preenchidos e os itens para continuar depois (a OS
    // aparece em Abertas como "Rascunho"). Não exige cliente nem carro.
    function salvarRascunho() {
        if (!conferirItem()) return false
        erro = ""
        campoErro = ""
        const r = Api.gravar("os_rascunho_salvar", entrada(), chave)
        if (!r.ok) {
            if (r.campo === "previsao") {
                parte = "carro"
                previsao.focar()
            }
            // Caso 6 (0.9.18): bloqueado por um caixa desatualizado. A janela
            // de saída mostra o motivo e as opções (resolver ou continuar sem
            // rascunho); nada muda de tela sem a pessoa escolher.
            if (r.campo === "requisito:caixas.rascunho") {
                saida.bloqueio = r.erro
                saida.campoBloqueio = r.campo
                return false
            }
            ServicosDaTela.avisar(r.erro, "erro")
            return false
        }
        concluirRascunho()
        chave = Api.novaChave()
        preencher(r.dados)
        ServicosDaTela.avisar("Rascunho guardado. Ele fica em Ordens de serviço › Abertas para continuar depois.", "ok")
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
        ServicosDaTela.guiar(campo, motivo, satisfeito => {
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
        ServicosDaTela.confirmar("Excluir este rascunho?", "O que foi preenchido e os itens serão apagados.", "Excluir rascunho", () => {
            const r = Api.gravar("os_rascunho_excluir", { id: osId })
            if (!r.ok) {
                ServicosDaTela.avisar(r.erro, "erro")
                return
            }
            tela.descartarRascunho(() => {
                tela.alterado = false
                ServicosDaTela.avisar("Rascunho excluído.", "ok")
                ServicosDaTela.voltar()
            }, true)
        }, "perigo")
    }

    function passar(nova_) {
        if (alterado || nova || rascunho)
            return salvar(() => tela.mudarSituacao(nova_))
        mudarSituacao(nova_)
    }

    function mudarSituacao(nova_) {
        const r = Api.gravar("os_situacao", { id: osId, situacao: nova_ })
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        preencher(r.dados)
        ServicosDaTela.avisar(nova_ === "encerrar" ? "Ordem encerrada." : nova_ === "aprovada" ? "Aprovada: o carro está em serviço." : nova_ === "pronta" ? "Pronta! Avise o cliente." : "A ordem voltou para orçamento.", "ok")
    }

    function entregar() {
        if (!itens.length) {
            emEdicao = true
            parte = "pecas"
            ServicosDaTela.avisar("Acrescente uma peça ou um serviço para receber.", "info")
            return
        }
        if (alterado || nova)
            return salvar(() => ServicosDaTela.abrir("TelaVender", { osId: tela.osId }))
        ServicosDaTela.abrir("TelaVender", { osId: osId })
    }

    function imprimir() {
        if (alterado || nova)
            return salvar(() => tela.imprimirSalva())
        imprimirSalva()
    }

    function imprimirSalva() {
        Api.imprimir("os", osId, r => {
            if (!r)
                return
            if (!r.ok)
                ServicosDaTela.avisar(r.erro, "erro")
            else if (r.dados.impresso)
                ServicosDaTela.avisar("Enviado para a impressora.", "ok")
        })
    }

    function whatsapp() {
        const r = Api.chamar("os_calcular", entrada())
        const fone = r.ok ? r.dados.numeroWhatsapp : ""
        if (!fone)
            return
        const carro = [veiculo.texto, placa.texto].filter(x => !!x).join(" ")
        const msg = "Olá, " + (cliente.texto.split(" ")[0] || "") + "! Aqui é da " + (daLoja.loja || "loja")
                    + ". O seu carro" + (carro ? " (" + carro + ")" : "") + " está pronto."
                    + " Total: R$ " + r.dados.total + ". Pode vir buscar quando quiser."
        Qt.openUrlExternally("https://wa.me/" + fone + "?text=" + encodeURIComponent(msg))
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
        esperaCli.stop()
        clienteId = c.id
        cliente.texto = c.nome
        if (!telefone.texto || telefone.texto === telefoneSugerido) {
            telefone.texto = c.telefone || ""
            telefoneSugerido = telefone.texto
        }
        achados = []
        mudou()
        defeito.focar()
    }

    // Placa conhecida: traz o carro e o cliente.
    function conferirPlaca() {
        const chavePlaca = p => (p || "").replace(/[^0-9A-Za-z]/g, "").toUpperCase()
        const p = chavePlaca(placa.texto)
        if (p.length < 7) {
            historico = []
            return
        }
        const lista = Api.chamar("os_listar", {quais:"todas", texto:p})
        historico = lista.ok ? lista.dados.itens.filter(o => o.numero > 0 && o.id !== osId && chavePlaca(o.placa) === p) : []
        if (cliente.texto !== "")
            return
        const r = Api.chamar("os_placa", { texto: placa.texto })
        if (r.ok && r.dados) {
            clienteId = r.dados.clienteId
            cliente.texto = r.dados.cliente
            if (!telefone.texto || telefone.texto === telefoneSugerido) {
                telefone.texto = r.dados.telefone
                telefoneSugerido = telefone.texto
            }
            if (!veiculo.texto)
                veiculo.texto = r.dados.veiculo
            placa.texto = r.dados.placa
            mudou()
            ServicosDaTela.avisar("Carro conhecido: " + r.dados.cliente + ".", "info")
        }
    }

    function aoEsc() {
        if (itemAberto) {
            if (itemMudou() && guardarRascunhoAgora()?.ok && ServicosDaTela.abismoServe)
                ServicosDaTela.avisar("O item ficou guardado.", "info", {
                    autor:tela, assunto:"continuarItem:" + osId, botao:"Continuar",
                    acao:() => { if (tela.edicaoItem) tela.abrirItem() }
                })
            voltarAosItens(edicaoItem.indice < 0 ? itens.length : edicaoItem.indice)
            return
        }
        conferirAlteracao()
        if (saida.opened)
            return
        if (trabalhoDesativadoId !== "") {
            const desc = [veiculo.texto.trim(), placa.texto.trim(), cliente.texto.trim()].filter(x => !!x).join(" · ") || "OS"
            ServicosDaTela.confirmarSaidaTrabalhoDesativado(desc, () => { alterado = false; ServicosDaTela.voltar() })
        } else if (alterado && !travada)
            saida.open()
        else
            ServicosDaTela.voltar()
    }

    Timer { id: espera; interval: 300; onTriggered: tela.recalcular() }
    Timer { id: esperaCli; interval: 200; onTriggered: tela.buscarCliente() }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta && !tela.resumo
        onActivated: tela.itemAberto ? tela.concluirItem() : tela.salvar()
    }

    component ProximaEtapa: Botao {
        // Rascunho: o mesmo que a Nova OS (salva com número e aprova).
        text: tela.ficha?.podeEncerrar && !tela.itens.length ? "Conferir e encerrar"
            : tela.situacao === "orcamento" || tela.rascunho ? "Cliente aprovou" : tela.situacao === "aprovada" ? "Ficou pronta" : "Entregar e receber"
        icone: tela.situacao === "pronta" ? "check" : "direita"
        tipo: "principal"
        enabled: !(tela.ficha?.encomendasPagas?.length && !tela.itens.length)
                 && (tela.situacao === "pronta" || (!tela.nova && !tela.rascunho) || tela.itens.length > 0)
        onClicked: {
            if (tela.ficha?.podeEncerrar && !tela.itens.length)
                ServicosDaTela.confirmar("Encerrar a ordem?", "O cliente desistiu do que faltava entregar. Confira se ficou tudo certo. A ordem será encerrada sem nova cobrança.",
                                       "Encerrar", () => tela.passar("encerrar"))
            else if (tela.situacao === "pronta")
                tela.entregar()
            else if (tela.nova || tela.rascunho)
                tela.passar("aprovada")
            else
                tela.passar(tela.situacao === "orcamento" ? "aprovada" : "pronta")
        }
    }

    // Reserve o lugar da seta ao focar a placa. Na parte de peças, se não
    // couber uma linha inteira e o total, o cabeçalho rola com a página.
    Binding {
        target: cabecalho
        property: "parent"
        when: !cabecalho.separado
        value: paginaOrdem.contentItem
    }
    Cabecalho {
        id: cabecalho
        readonly property real fim: y + height + corpoOrdem.spacing
        readonly property bool separado: fim <= tela.height / 2
            && (!listaItens.visible || fim + listaItens.Layout.preferredHeight + peDaOs.implicitHeight <= tela.height)
        // A ficha para no meio da janela larga; a seta e o título ficam no canto, como em todas as telas (D-V1).
        x: Tema.medida.margem
        y: Tema.fino ? Tema.margem - Tema.e3 : Tema.medida.topo
        width: tela.width - 2 * x
        height: implicitHeight
        // Revisão 24 (A3): a OS que não abriu fica sem ficha até a tela voltar; o título não lê o que não existe.
        titulo: tela.nova ? "Nova OS" : !tela.ficha ? "OS"
                : tela.rascunho ? "Rascunho de OS" + (tela.ficha.placa ? " · " + tela.ficha.placa : "")
                : "OS " + tela.ficha.numero + " · " + (tela.ficha.veiculo || tela.ficha.placa || tela.ficha.caixa || "Oficina")
        subtitulo: ["Oficina", tela.ficha?.caixa || tela.daLoja.caixa].filter(Boolean).join(" · ")
        Rotulo {
            readonly property bool estadoDoTopo: true
            visible: tela.alterado && tela.rascunhoStatus !== "" && tela.rascunhoStatus !== avisoDaEdicao.dito
            text: tela.rascunhoStatus
            color: tela.rascunhoFalhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
            Layout.alignment: Qt.AlignVCenter
            Layout.rightMargin: Tema.e1
        }
        Rotulo {
            readonly property bool estadoDoTopo: true
            visible: tela.alterado && !avisoDaEdicao.noAbismo
            text: "Não salvo"
            color: Tema.vermelhoNo(palette.window)
            Layout.alignment: Qt.AlignVCenter
            Layout.rightMargin: Tema.e1
        }
        Botao {
            visible: tela.rascunho
            text: "Excluir rascunho"
            tipo: "discreto"
            onClicked: tela.excluirRascunho()
        }
        Botao {
            visible: !tela.nova && !tela.travada && !tela.rascunho && !apagar.visible
            text: "Cancelar OS"
            tipo: "discreto"
            onClicked: tela.cancelarOrdem(false)
        }
        Botao {
            id: apagar
            visible: !tela.nova && tela.situacao === "orcamento" && !!tela.daLoja.usuario?.gerente
            text: "Apagar orçamento"
            tipo: "perigoSuave"
            onClicked: tela.cancelarOrdem(true)
        }
        Botao {
            visible: tela.nova || tela.rascunho
            text: "Salvar rascunho"
            ToolTip.text: "Fica na Oficina, em Abertas, para qualquer caixa continuar."
            ToolTip.visible: hovered
            tipo: "secundario"
            onClicked: if (!tela.salvarRascunho() && saida.bloqueio) saida.open()
        }
        Botao {
            visible: tela.resumo && !tela.travada
            text: "Alterar"
            tipo: "secundario"
            onClicked: {
                tela.emEdicao = true
                if (tela.parte === "carro") placa.focar()
            }
        }
        Botao {
            text: "Imprimir"
            icone: "impressora"
            tipo: "secundario"
            onClicked: tela.imprimir()
        }
        Botao {
            id: salvarNoAlto
            ToolTip.text: "Vira orçamento, com número."
            ToolTip.visible: hovered && (tela.nova || tela.rascunho)
            visible: !tela.resumo && !tela.itemAberto
            text: "Salvar"
            icone: "check"
            atalho: "F2"
            tipo: tela.situacao === "pronta" ? "secundario" : "principal"
            onClicked: tela.salvar()
        }
    }

    Flickable {
        ArrastoLista {}
        id: paginaOrdem
        objectName: "rolagemDaOrdem"
        anchors.fill: parent
        anchors.topMargin: cabecalho.separado ? cabecalho.fim : 0
        contentWidth: width
        contentHeight: corpoOrdem.y + corpoOrdem.height
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height
        clip: true
        ScrollBar.vertical: ScrollBar {}
        SeguirFoco { id: focoOrdem; rolagem: paginaOrdem }
        onContentHeightChanged: Qt.callLater(focoOrdem.conferir)
        onHeightChanged: Qt.callLater(focoOrdem.conferir)
    }

    ColumnLayout {
        id: corpoOrdem
        parent: paginaOrdem.contentItem
        x: (paginaOrdem.width - width) / 2
        y: cabecalho.separado ? 0 : cabecalho.fim
        width: Math.min(Tema.medida.ficha, paginaOrdem.width - 2 * Tema.medida.margem)
        // D20, caso F. A folga do pé já está dentro da página.
        height: Math.max(paginaOrdem.height - y, implicitHeight)
        spacing: Tema.baixo ? Tema.e2 : Tema.e3

        Pilulas {
            objectName: "abasDaOrdem"
            nome: "O que mostrar"
            Layout.fillWidth: true
            modelo: [{ id:"carro", nome:"Carro e cliente" },
                     { id:"pecas", nome:"Peças e serviços" + (tela.itens.length ? " · " + tela.itens.length : "") }]
            atual: tela.parte
            onEscolhido: id => {
                if (id === "carro" && tela.itemAberto)
                    tela.voltarAosItens(listaItens.currentIndex)
                tela.parte = id
            }
        }
        GridLayout {
            Layout.fillWidth: true
            columns: width < Tema.medida.janelinhaMaxima ? 1 : 3
            columnSpacing: Tema.e2
            rowSpacing: Tema.e1
            visible: !tela.nova && !tela.rascunho && tela.parte === "carro"
            Etapas {
                visible: tela.situacao !== "cancelada" && !tela.rascunho
                modelo: [{ id: "orcamento", nome: "Orçamento" }, { id: "aprovada", nome: "Em serviço" },
                         { id: "pronta", nome: "Pronta" }, { id: "entregue", nome: "Entregue" }]
                atual: tela.situacao
            }
            Nota {
                visible: tela.situacao === "cancelada"
                text: "Cancelada" + (tela.ficha?.motivoCancelamento ? " · " + tela.ficha.motivoCancelamento : "")
                color: Tema.erro
                Layout.fillWidth: true
            }
            Chip { texto: tela.ficha?.atrasada ? "Passou da previsão" : ""; funcao: "erro" }
            RowLayout {
                visible: !tela.itemAberto && tela.situacao !== "cancelada"
                spacing: Tema.e1
                Botao {
                    visible: tela.situacao === "aprovada" || tela.situacao === "pronta"
                    text: "Voltar etapa"
                    tipo: "discreto"
                    pequeno: true
                    onClicked: tela.passar(tela.situacao === "pronta" ? "aprovada" : "orcamento")
                }
                ProximaEtapa { visible: tela.situacao === "aprovada" || (!tela.resumo && !tela.travada) }
                Chip {
                    texto: !tela.resumo ? "" : tela.situacao === "pronta" ? "Pronta para entrega"
                           : tela.situacao === "entregue" ? "OS entregue" : "Orçamento"
                    funcao: tela.situacao === "orcamento" ? "atencao" : "certo"
                }
            }
        }
        Flow {
            Layout.fillWidth: true
            visible: (tela.nova || tela.rascunho) && tela.parte === "carro"
            spacing: Tema.e2
            Nota { text: "Salve para virar orçamento e ganhar um número." }
            ProximaEtapa { visible: tela.itens.length > 0 && !tela.itemAberto; pequeno: true }
        }
        Repeater {
            model: tela.ficha?.encomendasPagas || []
            delegate: Botao {
                required property var modelData
                objectName: "jaPagaNaOrdem"
                Layout.fillWidth: true
                tipo: "secundario"
                text: "Encomenda nº " + modelData.numero + " já paga · " + modelData.quantidade
                      + " × " + modelData.descricao + " · Ver entrega"
                onClicked: ServicosDaTela.abrir("TelaEstoque", { secao:"encomendas", alvo:"encomenda:" + modelData.id })
            }
        }
        TextoErro { text: tela.erro; Layout.fillWidth: true }
        Nota {
            readonly property bool ehAviso: true
            ProtecaoAviso {}
            objectName: "gerenteNoDesconto"
            visible: !tela.travada && (tela.itemAberto ? !!tela.previaItem?.calculo?.exigeGerente : !!tela.calc?.exigeGerente)
            text: "O desconto passou do limite. Peça a senha de um gerente."
            Layout.fillWidth: true
        }
        // Também na ordem que só abriu: a antiga, salva antes de uma regra, já diz o que corrigir.
        TextoErro { text: tela.travada ? "" : tela.erroCalculo || tela.calc?.erro || ""; Layout.fillWidth: true }
        // ---------- Carro, cliente e o problema ----------
        Flickable {
            ArrastoLista { id: arrastoCarro }
            id: rolagemCarro
            objectName: "rolagemDoCarro"
            visible: tela.parte === "carro"
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: Tema.medida.linhaDupla * 2
            contentWidth: width
            // 016 T011 (revisão 16, caso D): a folga do fim depois do conteúdo, como nas outras rolagens.
            contentHeight: colunaCarro.implicitHeight + Tema.margem
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height
            FolgaDoFim { objectName: "fimDeRolagemDoCarro"; y: colunaCarro.implicitHeight }
            SeguirFoco { rolagem: rolagemCarro }
            ScrollBar.vertical: ScrollBar {}
            ColumnLayout {
                id: colunaCarro
                width: parent.width
                spacing: Tema.medida.entreCartoes
                GridLayout {
                    id: lado
                    visible: !tela.resumo
                    Layout.fillWidth: true
                    columns: width < Tema.medida.janelinhaMaxima ? 1 : 2
                    columnSpacing: Tema.medida.entreCartoes
                    rowSpacing: columnSpacing
                    uniformCellWidths: true
                    Faixa {
                        Layout.alignment: Qt.AlignTop
                        preenchimento: Tema.medio ? Tema.e4 : Tema.e6
                        titulo: "Carro e cliente"
                        Layout.fillWidth: true
                        Linha {
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: placa
                                rotulo: "Placa"
                                dica: "ABC1D23"
                                Accessible.description: "Comece pela placa: se o carro já veio antes, o Rustinho preenche o resto."
                                maiusculas: true
                                maximo: 8
                                erro: tela.campoErro === "placa" ? " " : ""
                                Layout.preferredWidth: Tema.medida.aba * 3
                                onEditado: { tela.historico = []; tela.mudou() }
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
                                Layout.preferredWidth: Tema.medida.aba * 2
                                onEditado: tela.mudou()
                                onConfirmado: cliente.focar()
                            }
                        }
                        Campo {
                            id: cliente
                            pesquisa: true
                            rotulo: tela.clienteId ? "Cliente (cadastrado)" : "Cliente"
                            icone: "pessoa"
                            dica: "Nome, CPF, telefone ou placa"
                            maximo: 100
                            erro: tela.campoErro === "cliente" ? " " : ""
                            Layout.fillWidth: true
                            Keys.onDownPressed: if (resultados.count) resultados.forceActiveFocus()
                            onEditado: {
                                // Redigitar o mesmo nome recupera o vínculo original.
                                tela.clienteId = tela.ficha && texto.trim() === tela.ficha.cliente.trim() ? tela.ficha.clienteId : ""
                                tela.achados = []
                                if (telefone.texto === tela.telefoneSugerido && !tela.clienteId)
                                    telefone.texto = ""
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
                        ListaBase {
                            id: resultados
                            visible: count > 0
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.min(contentHeight, Tema.medida.linhaDupla * 3)
                            model: tela.achados
                            delegate: LinhaBase {
                                required property var modelData
                                required property int index
                                ordemDaLinha: index
                                nomeDaLinha: [modelData.nome, modelData.telefone, modelData.veiculos].filter(Boolean).join(" · ")
                                onAbriuLinha: tela.escolherCliente(modelData)
                                Dado { text: nomeDaLinha }
                            }
                        }
                        Linha {
                            Layout.fillWidth: true
                            Campo {
                                id: telefone
                                rotulo: "Celular (para avisar)"
                                dica: "(15) 91234-0000"
                                maximo: 20
                                Layout.fillWidth: true
                                onEditado: { tela.telefoneSugerido = ""; tela.mudou() }
                                onConfirmado: defeito.focar()
                            }
                            Selecao {
                                id: mecanico
                                rotulo: "Mecânico"
                                modelo: ["—"].concat(tela.mecanicos.map(m => m.nome))
                                Layout.fillWidth: true
                                onEscolhido: tela.mudou()
                            }
                        }
                        Campo {
                            id: previsao
                            rotulo: "Previsão"
                            dica: "dd/mm/aaaa"
                            maximo: 10
                            Layout.fillWidth: true
                            onEditado: tela.mudou()
                        }
                        Flow {
                            spacing: Tema.e1
                            Layout.fillWidth: true
                            Repeater {
                                model: [["Hoje", 0], ["Amanhã", 1], ["Em 2 dias", 2], ["Em 1 semana", 7]]
                                delegate: Botao {
                                    required property var modelData
                                    pequeno: true
                                    tipo: "secundario"
                                    text: modelData[0]
                                    onClicked: {
                                        const d = new Date()
                                        d.setDate(d.getDate() + modelData[1])
                                        previsao.texto = Qt.formatDate(d, "dd/MM/yyyy")
                                        tela.mudou()
                                    }
                                }
                            }
                        }
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignTop
                        spacing: Tema.e3
                        Faixa {
                            preenchimento: Tema.medio ? Tema.e4 : Tema.e6
                            titulo: "O que o cliente falou"
                            Layout.fillWidth: true
                            AreaTexto {
                                Component.onCompleted: entrada.Layout.preferredHeight = Qt.binding(() => Math.max(Tema.medida.campo, entrada.implicitHeight))
                                id: defeito
                                corretor: "os_salvar"
                                valorEnviado: d => d.id === tela.osId && d.defeito
                                participa: tela.visible
                                dica: "Ex.: barulho ao frear, luz da injeção acesa"
                                Layout.fillWidth: true
                                onEditado: tela.mudou()
                            }
                        }
                        Faixa {
                            preenchimento: Tema.medio ? Tema.e4 : Tema.e6
                            titulo: "Serviço"
                            Layout.fillWidth: true
                            Rotulo { text: "Diagnóstico (o que o mecânico achou)" }
                            AreaTexto {
                                Component.onCompleted: entrada.Layout.preferredHeight = Qt.binding(() => Math.max(Tema.medida.campo, entrada.implicitHeight))
                                id: diagnostico
                                corretor: "os_salvar"
                                valorEnviado: d => d.id === tela.osId && d.diagnostico
                                participa: tela.visible
                                dica: "Ex.: pastilhas no fim e disco riscado"
                                Layout.fillWidth: true
                                onEditado: tela.mudou()
                            }
                            Rotulo { text: "Observações (saem na OS impressa)" }
                            AreaTexto {
                                Component.onCompleted: entrada.Layout.preferredHeight = Qt.binding(() => Math.max(Tema.medida.campo, entrada.implicitHeight))
                                id: observacoes
                                corretor: "os_salvar"
                                valorEnviado: d => d.id === tela.osId && d.observacoes
                                participa: tela.visible
                                dica: "Ex.: cliente pediu para guardar as peças velhas"
                                Layout.fillWidth: true
                                onEditado: tela.mudou()
                            }
                        }
                        LinkAcao {
                            text: "Ver peças e serviços"
                            Layout.alignment: Qt.AlignRight
                            onClicked: tela.parte = "pecas"
                        }
                    }
                }
                GridLayout {
                    id: resumoOs
                    objectName: "resumoDaOs"
                    visible: tela.resumo
                    Layout.fillWidth: true
                    columns: width < Tema.medida.janelinhaMaxima ? 1 : 2
                    uniformCellWidths: true
                    columnSpacing: Tema.medida.entreCartoes
                    rowSpacing: columnSpacing
                    readonly property var f: tela.ficha || ({})
                    Faixa {
                        titulo: "Carro e cliente"
                        espacamento: 0
                        preenchimento: Tema.medio ? Tema.e4 : Tema.e6
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignTop
                        Repeater {
                            model: [
                                ["Veículo", [resumoOs.f.veiculo,resumoOs.f.placa].filter(Boolean).join(" · ")],
                                ["Km", resumoOs.f.km], ["Cliente", resumoOs.f.cliente], ["Celular", resumoOs.f.telefone],
                                ["Mecânico", resumoOs.f.mecanico], ["Previsão", tela.travada ? "" : resumoOs.f.previsao],
                                ["Aberta", [resumoOs.f.criadoEm, resumoOs.f.criadoPor].filter(Boolean).join(" · ")],
                                ["Aprovada em", ["pronta","entregue"].includes(tela.situacao) ? resumoOs.f.aprovadaEm : ""],
                                ["Pronta em", ["pronta","entregue"].includes(tela.situacao) ? resumoOs.f.prontaEm : ""],
                                ["Entregue em", tela.situacao === "entregue" ? resumoOs.f.entregueEm : ""]
                            ]
                            LinhaRotuloValor {
                                required property var modelData
                                visible: !!modelData[1]
                                rotulo: modelData[0]
                                valor: modelData[1] || ""
                                Layout.fillWidth: true
                            }
                        }
                        LinkAcao {
                            visible: tela.situacao === "entregue" && !!resumoOs.f.vendaId
                            text: "Ver a venda " + (resumoOs.f.vendaNumero || "")
                            onClicked: ServicosDaTela.abrir("TelaVenda", {vendaId:resumoOs.f.vendaId})
                        }
                        Botao {
                            visible: tela.situacao === "pronta"
                            enabled: !!tela.calc?.numeroWhatsapp
                            motivoDesabilitado: "Falta o celular do cliente."
                            text: "Avisar no WhatsApp"
                            icone: "mensagem"
                            tipo: "secundario"
                            pequeno: true
                            onClicked: tela.whatsapp()
                        }
                    }
                    Faixa {
                        titulo: "Serviço"
                        emDestaque: true
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignTop
                        Dado { text: resumoOs.f.defeito || ""; visible: text !== "" }
                        Dado { text: resumoOs.f.diagnostico || ""; visible: text !== "" }
                        Nota { text: resumoOs.f.observacoes || ""; visible: text !== ""; Layout.fillWidth: true }
                        LinhaRotuloValor {
                            rotulo: "Total"
                            valor: tela.calc ? "R$ " + tela.calc.total : "—"
                            forte: true
                            Layout.fillWidth: true
                        }
                        ProximaEtapa { visible: !tela.travada; Layout.fillWidth: true }
                        LinkAcao { text: "Ver peças e serviços"; onClicked: tela.parte = "pecas" }
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: Tema.e3
                    visible: tela.historico.length > 0
                    Rotulo { text: "Este carro já veio" }
                    Repeater {
                        model: tela.historico
                        delegate: LinkAcao {
                            PointHandler { onGrabChanged: (t, p) => arrastoCarro.observar(t, p) }
                            required property var modelData
                            readonly property var h: modelData
                            text: "OS " + h.numero + " (" + (h.caixa ? h.caixa + ", " : "") + h.quando + ")"
                            onClicked: ServicosDaTela.abrir("TelaOrdem", {osId:h.id})
                        }
                    }
                }
            }
        }

        Faixa {
            id: editor
            preenchimento: Tema.medio ? Tema.e4 : Tema.e6
            objectName: "editorDaOs"
            visible: tela.parte === "pecas" && tela.itemAberto
            readonly property var e: tela.edicaoItem?.dados || ({})
            readonly property var c: tela.previaItem?.linha || ({})
            readonly property bool novo: tela.edicaoItem?.indice < 0
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignHCenter
            titulo: (novo ? "Adicionar " : "Alterar ") + (e.tipo === "peca" ? "peça" : "serviço")
            subtitulo: [c.codigo, c.estoque ? "tem " + c.estoque + " " + c.unidade : ""].filter(Boolean).join(" · ")
            Pilulas {
                visible: editor.novo
                nome: "Tipo de item"
                modelo: [{id:"peca", nome:"Peça"}, {id:"servico", nome:"Serviço"}]
                atual: editor.e.tipo || "servico"
                onEscolhido: id => {
                    if (id !== atual) {
                        if (id === "peca") escolher.abrirCom("", "")
                        else tela.trocarItem("")
                    }
                }
            }
            LinkAcao {
                visible: !!editor.e.produtoId
                text: editor.e.tipo === "peca" ? "Trocar a peça" : "Trocar o serviço"
                onClicked: escolher.abrirCom("", "")
            }
            Campo {
                id: descricaoServico
                corretor: "os_salvar"
                valorEnviado: d => d.id === tela.osId && d.itens.find(i => i.tipo === "servico" && i.descricao === texto)?.descricao
                participa: tela.visible
                property string confirmada: ""
                rotulo: "Descrição"
                texto: tela.edicaoItem ? editor.e.descricao || "" : confirmada
                somenteLeitura: !!editor.e.produtoId
                dica: "O que vai ser feito (ex.: troca de pastilhas)"
                sugestoes: somenteLeitura ? [] : tela.servicosComuns
                maximo: 120
                Layout.fillWidth: true
                onEditado: tela.editarItem("descricao", texto)
                onConfirmado: qtdItem.focar()
            }
            Linha {
                Layout.fillWidth: true
                Campo {
                    id: qtdItem
                    rotulo: "Quantidade"
                    texto: editor.e.quantidade || ""
                    numerico: true
                    maximo: 8
                    sufixo: editor.e.tipo === "servico" ? "×" : editor.c.unidade || ""
                    Layout.fillWidth: true
                    onEditado: tela.editarItem("quantidade", texto)
                    onConfirmado: precoItem.focar()
                }
                Campo {
                    id: precoItem
                    rotulo: "Preço"
                    texto: editor.e.preco || ""
                    prefixo: "R$"
                    numerico: true
                    maximo: 12
                    dica: "valor"
                    Layout.fillWidth: true
                    onEditado: tela.editarItem("preco", texto)
                    onConfirmado: descontoItem.focar()
                }
                Campo {
                    id: descontoItem
                    rotulo: "Desconto do item"
                    texto: editor.e.desconto || ""
                    dica: "R$ ou %"
                    numerico: true
                    maximo: 10
                    Layout.fillWidth: true
                    onEditado: tela.editarItem("desconto", texto)
                    onConfirmado: confirmarItem.forceActiveFocus()
                }
            }
            TextoErro { text: tela.previaItem?.erro || ""; Layout.fillWidth: true }
            LinhaRotuloValor {
                visible: descontoItem.texto.trim().endsWith("%") && !tela.previaItem?.erro
                objectName: "equivalenteDoItem"
                rotulo: "Desconto"
                valor: Tema.sigiloTexto("− R$ " + (editor.c.desconto || "0,00"))
                Layout.fillWidth: true
            }
            LinhaRotuloValor {
                rotulo: editor.e.tipo === "peca" ? "Peça" : "Mão de obra"
                valor: editor.c.total ? "R$ " + editor.c.total : "—"
                forte: true
                Layout.fillWidth: true
            }
            Flow {
                spacing: Tema.e2
                Layout.fillWidth: true
                Botao {
                    id: confirmarItem
                    text: !tela.nova && !tela.rascunho ? "Salvar" : editor.novo ? "Adicionar" : "Pronto"
                    atalho: "F2"
                    onClicked: tela.concluirItem()
                }
                Botao {
                    text: editor.novo ? "Descartar item" : "Tirar"
                    tipo: "perigoSuave"
                    onClicked: {
                        const i = tela.edicaoItem.indice
                        if (i >= 0) tela.tirar(i)
                        tela.edicaoItem = null
                        tela.mudou(true)
                        tela.voltarAosItens(Math.max(0,i))
                    }
                }
            }
        }
        ColumnLayout {
            visible: tela.parte === "pecas" && !tela.itemAberto
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0
            Linha {
                colunasEstreito: 2
                Layout.fillWidth: true
                Layout.bottomMargin: Tema.e2
                spacing: Tema.e2
                visible: !tela.resumo
                Rotulo {
                    visible: !Tema.estreito && listaItens.count
                    text: "Peças e mão de obra"
                    font: Tema.letra.tituloCartao
                    Layout.fillWidth: true
                }
                Botao {
                    visible: !tela.edicaoItem
                    text: "Peça ou serviço"
                    icone: Tema.fino ? "" : "mais"
                    pequeno: Tema.fino
                    tipo: "secundario"
                    onClicked: escolher.abrirCom("", "")
                }
                Botao {
                    id: avulso
                    visible: !tela.edicaoItem
                    text: "Serviço avulso"
                    icone: Tema.fino ? "" : "mais"
                    pequeno: Tema.fino
                    onClicked: tela.abrirItem(-1)
                }
                Botao {
                    id: continuar
                    visible: !!tela.edicaoItem
                    text: "Continuar item"
                    onClicked: tela.abrirItem()
                }
                LinkAcao {
                    visible: !!tela.retirado && !tela.edicaoItem && !ServicosDaTela.abismoServe
                    text: "Desfazer"
                    descricao: "Devolver o último item à ordem"
                    onClicked: tela.desfazer()
                }
            }
            CabecalhoLista {
                visible: listaItens.count && !Tema.estreito
                Layout.fillWidth: true
                colunasDaLista: [
                    {titulo:"Peça ou serviço"}, {titulo:"Qtd.", largura:listaItens.qtd, direita:true},
                    {titulo:"Preço", largura:listaItens.valor, direita:true},
                    {titulo:"Desconto", largura:listaItens.valor, direita:true},
                    {titulo:"Total", largura:listaItens.valor, direita:true},
                    ...(tela.resumo ? [] : [{titulo:"", largura:listaItens.acao}])
                ]
            }
            ListaBase {
                id: listaItens
                objectName: "listaDeItensDaOs"
                Layout.fillWidth: true
                Layout.fillHeight: true
                // A sobra é toda dela; o espaço depois do pé só cresce quando a lista já mostra tudo.
                Layout.verticalStretchFactor: 1
                readonly property real qtd: Tema.medida.linhaDupla
                readonly property real valor: Tema.medida.aba * (width < 400 ? 2 : 3)
                readonly property real acao: Tema.medida.alvo
                readonly property real menorAltura: (Tema.estreito && count ? Tema.medida.linhaDupla + Tema.e5 : Tema.medida.linhaDupla) + Tema.margem
                readonly property real alturaPedida: Math.max(menorAltura, footerItem ? footerItem.alturaDoConvite : 0)
                Layout.minimumHeight: peDaOs.acimaDoCorte ? Math.min(menorAltura, peDaOs.sobraDaLista)
                    : Math.max(menorAltura, tela.corte - peDaOs.comecoDaLista)
                Layout.preferredHeight: alturaPedida
                Layout.maximumHeight: Math.min(peDaOs.acimaDoCorte ? peDaOs.sobraDaLista : Infinity,
                    count ? Math.max(contentHeight, menorAltura) : alturaPedida + Tema.margem)
                Keys.onDeletePressed: if (currentIndex >= 0 && !tela.resumo && !tela.edicaoItem) tela.tirar(currentIndex)
                model: tela.itens.length
                // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
                // Sem itens, o convite fica no meio do que se vê dela: com avisos na tela, até o corte. O que não couber rola.
                footer: Item {
                    readonly property real alturaDoConvite: ordemVazia.visible ? ordemVazia.implicitHeight : 0
                    readonly property real ateOCorte: tela.corte - peDaOs.comecoDaLista
                    readonly property real vista: ateOCorte > Tema.medida.alvo && ateOCorte < listaItens.height ? ateOCorte : listaItens.height
                    width: listaItens.width
                    height: fimDosItens.height + (ordemVazia.visible
                        ? Math.max(alturaDoConvite + listaItens.height - vista, listaItens.height - fimDosItens.height) : 0)
                    ColumnLayout {
                        id: ordemVazia
                        width: Math.min(parent.width - Tema.e5 * 2, Tema.medida.janelinha)
                        visible: listaItens.count === 0
                        x: (parent.width - width) / 2
                        y: Math.max(0, (parent.vista - implicitHeight) / 2)
                        spacing: Tema.e2
                        Titulo {
                            text: "Peças e mão de obra"
                            font: Tema.letra.tituloCartao
                            horizontalAlignment: Text.AlignHCenter
                            Layout.fillWidth: true
                        }
                        Nota {
                            text: tela.ficha?.podeEncerrar ? "Não falta nada para entregar. A venda já feita continua igual."
                                : tela.resumo ? "Nenhum item nesta ordem." : "Busque uma peça ou serviço, ou cadastre um serviço pela busca. Para mão de obra sem cadastro, escolha Serviço avulso. As peças saem do estoque na entrega."
                            horizontalAlignment: Text.AlignHCenter
                            Layout.fillWidth: true
                        }
                        ProximaEtapa {
                            visible: !!tela.ficha?.podeEncerrar && !tela.edicaoItem
                            Layout.alignment: Qt.AlignHCenter
                        }
                        Flow {
                            visible: !tela.resumo && !tela.edicaoItem
                            spacing: Tema.e1
                            Layout.fillWidth: true
                            Repeater {
                                model: tela.servicosComuns.slice(0, 6)
                                Botao {
                                    required property var modelData
                                    pequeno: true
                                    text: "+ " + modelData
                                    tipo: "secundario"
                                    onClicked: tela.abrirItem(-1, modelData)
                                }
                            }
                        }
                    }
                    FolgaDoFim {
                        id: fimDosItens
                        objectName: "fimDeListaDeItensDaOs"
                        width: parent.width
                        anchors.bottom: parent.bottom
                        // Na ordem vazia, a folga só ocupa o que sobrar depois do último atalho inteiro.
                        height: ordemVazia.visible ? Math.min(Tema.margem, Math.max(0, parent.vista - Tema.medida.alvo)) : Tema.margem
                    }
                }
                delegate: LinhaBase {
                    id: li
                    objectName: "linhaDeItemDaOs"
                    espacoDasColunas: width < 360 ? Tema.e1 : Tema.medida.vaoLinha
                    required property int index
                    readonly property var e: tela.itens[index] || ({})
                    readonly property var c: tela.calc && tela.calc.itens[index] ? tela.calc.itens[index] : ({})
                    readonly property bool servico: e.tipo === "servico"
                    readonly property string total: li.c.total ? "R$ " + li.c.total : "—"
                    readonly property string detalhe: [li.servico ? "Serviço" : "Peça", li.c.codigo ? "cód. " + li.c.codigo : "",
                        li.c.estoque ? "tem " + li.c.estoque + " " + (li.c.unidade || "") : ""].filter(Boolean).join(" · ")
                    ordemDaLinha: index
                    duasLinhas: true
                    nomeDaLinha: [e.descricao, detalhe, e.quantidade, e.preco, e.desconto, total, c.erro].filter(Boolean).join(", ")
                    onAbriuLinha: tela.abrirItem(index)
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        Dado { objectName: "pecaDoItemDaOs"; visible: !!li.e.produtoId; text: li.e.descricao || li.c.descricao || "" }
                        Dado { objectName: "descricaoDoItemDaOs"; visible: !li.e.produtoId; text: li.e.descricao || li.c.descricao || "" }
                        Dado { text: li.detalhe; font: Tema.letra.apoio; color: li.c.falta ? Tema.erro : li.corDoApoio }
                        Dado {
                            visible: Tema.estreito
                            text: (li.e.quantidade || "—") + " × R$ " + (li.e.preco || "—") + (li.e.desconto ? " · desconto " + li.e.desconto : "")
                            font: Tema.letra.apoio
                        }
                        Dado { text: li.c.erro || ""; visible: !!text; color: Tema.erro }
                    }
                    Dado { visible: !Tema.estreito; text: li.e.quantidade || ""; largura: listaItens.qtd }
                    Dado { visible: !Tema.estreito; text: "R$ " + (li.e.preco || "—"); largura: listaItens.valor }
                    Dado { visible: !Tema.estreito; text: li.e.desconto || "—"; largura: listaItens.valor }
                    ColumnLayout {
                        Layout.preferredWidth: listaItens.valor
                        Layout.maximumWidth: listaItens.valor
                        spacing: 0
                        Dado { objectName: "totalDoItemDaOs"; text: li.total; horizontalAlignment: Text.AlignRight }
                        Dado {
                            objectName: "reaisDoItem"
                            visible: (li.e.desconto || "").trim().endsWith("%") && !li.c.erro
                            text: visible ? Tema.sigiloTexto("− R$ " + (li.c.desconto || "0,00")) : ""
                            font: Tema.letra.apoio
                            horizontalAlignment: Text.AlignRight
                        }
                    }
                    botoesDaLinha: Botao {
                        objectName: "lixeiraDoItemDaOs"
                        visible: !tela.resumo
                        enabled: !tela.edicaoItem
                        activeFocusOnTab: li.entraNoTab
                        tipo: "discreto"
                        pequeno: true
                        icone: "lixeira"
                        Accessible.name: "Tirar " + (li.e.descricao || "item")
                        onClicked: tela.tirar(li.index)
                    }
                }
            }
            Item {
                id: peDaOs
                Layout.topMargin: Tema.e2
                objectName: "peDaOs"
                readonly property int folga: acimaDoCorte ? Tema.alturaSombraCartao : Math.max(Tema.margem, Tema.alturaSombraCartao)
                readonly property bool compacto: width < Tema.medida.janelinhaMaxima
                readonly property real miolo: totaisOs.implicitHeight + Tema.e2
                // O corte do vão dos avisos não parte o total nem o desconto: se passaria por eles, o pé inteiro fica logo
                // acima dele, e a lista cede o lugar. Só não sobe quando não sobraria lista nenhuma.
                readonly property real comecoDaLista: cabecalho.fim + parent.y + listaItens.y
                readonly property real sobraDaLista: tela.corte - comecoDaLista - miolo - Tema.alturaSombraCartao - Tema.e3
                readonly property bool acimaDoCorte: tela.corte > 0 && sobraDaLista >= Tema.medida.alvo
                Layout.fillWidth: true
                implicitHeight: miolo + folga
                GridLayout {
                    id: totaisOs
                    objectName: "cartaoDosTotaisDaOs"
                    width: parent.width
                    // Na grade estreita, distribua a folga do pé nas duas fileiras e conserve a margem da sombra.
                    height: peDaOs.compacto ? peDaOs.height - Tema.alturaSombraCartao : implicitHeight
                    columns: peDaOs.compacto ? 2 : 4
                    uniformCellWidths: true
                    columnSpacing: Tema.e3
                    rowSpacing: Tema.e2
                    CartaoNumero { rotulo: "Peças"; valor: tela.calc?.pecas || "—"; Layout.fillWidth: true; Layout.fillHeight: true }
                    CartaoNumero { rotulo: "Mão de obra"; valor: tela.calc?.servicos || "—"; Layout.fillWidth: true; Layout.fillHeight: true }
                    Faixa {
                        preenchimento: Tema.e3
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Campo {
                            id: desconto
                            rotulo: "Desconto"
                            dica: "R$ ou %"
                            numerico: true
                            maximo: 10
                            somenteLeitura: tela.resumo
                            Layout.fillWidth: true
                            onEditado: tela.mudou(true)
                        }
                    }
                    Faixa {
                        preenchimento: Tema.e3
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        emDestaque: true
                        espacamento: 0
                        Rotulo { text: "Total" }
                        Nota {
                            objectName: "reaisDoTotal"
                            visible: desconto.texto.trim().endsWith("%") && !!tela.calc && !tela.calc.erro
                            text: visible ? Tema.sigiloTexto("− R$ " + tela.calc.desconto) : ""
                        }
                        Dado {
                            objectName: "totalDaOrdem"
                            text: tela.calc ? "R$ " + tela.calc.total : "—"
                            font: peDaOs.compacto ? Tema.letra.tituloCartao : Tema.letra.numero
                        }
                    }
                }
            }
            Item { Layout.fillHeight: true; Layout.preferredHeight: 0 }
        }
        Nota {
            visible: !!tela.ficha?.conferenciaAcertos
            text: tela.ficha?.conferenciaAcertos?.reconferir
                  ? "As escolhas foram anuladas porque os gerentes discordaram. Confira as devoluções de novo. Não devolva o dinheiro de novo."
                  : tela.ficha?.conferenciaAcertos?.quantidade > 2
                  ? "Confira uma devolução por vez. Estorne o que o cliente não recebeu. Se recebeu a mais, registre a perda."
                  : "A diferença foi devolvida duas vezes? Se o cliente recebeu uma vez, estorne só o registro que ficou a mais."
            Layout.fillWidth: true
        }
        Repeater {
            model: tela.ficha?.acertos || []
            delegate: Rectangle {
                id: registroAcerto
                required property var modelData
                required property int index
                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                color: Tema.faixa((index + 1) % 2 === 0)
                palette.window: Tema.superficie(color)
                radius: Tema.raioCampo
                Layout.fillWidth: true
                implicitHeight: conteudoDoAcerto.implicitHeight + Tema.e3
                ColumnLayout {
                    id: conteudoDoAcerto
                    x: Tema.e2
                    y: Tema.e1
                    width: registroAcerto.width - Tema.e4
                    Nota {
                        objectName: "acertoDaOrdem"
                        Layout.fillWidth: true
                        readonly property var acerto: registroAcerto.modelData
                        text: "Diferença devolvida · R$ " + acerto.valor + " · " + acerto.nomeForma
                              + " · " + acerto.caixa + " · " + acerto.quando + " · " + acerto.quem
                              + (acerto.usoCancelado && tela.ficha?.conferenciaAcertos
                                 ? "\nEste vale foi usado em uma venda cancelada." : "")
                              + (acerto.valeUsado && tela.ficha?.conferenciaAcertos
                                 ? "\nEste vale já foi usado. Confira a outra devolução. Não devolva o dinheiro de novo." : "")
                              + (acerto.conferidoEm ? "\n" + (acerto.situacao === "perda" ? "Perda registrada" : "Estornada")
                                 + " · " + acerto.conferidoEm + " · " + acerto.conferidoPor : "")
                    }
                    Botao {
                        visible: !!tela.ficha?.conferenciaAcertos && registroAcerto.modelData.situacao === "devolvido"
                                 && !registroAcerto.modelData.valeUsado
                        objectName: "estornarAcerto_" + registroAcerto.modelData.id
                        text: "Estornar esta devolução"
                        tipo: "secundario"
                        onClicked: tela.conferirDevolucoes(registroAcerto.modelData)
                    }
                    Botao {
                        visible: tela.ficha?.conferenciaAcertos?.quantidade > 2 && registroAcerto.modelData.situacao === "devolvido"
                        objectName: "perdaAcerto_" + registroAcerto.modelData.id
                        text: "O cliente recebeu este valor a mais"
                        tipo: "secundario"
                        onClicked: tela.conferirDevolucoes(registroAcerto.modelData, true)
                    }
                }
            }
        }
        Botao {
            visible: !!tela.ficha?.conferenciaAcertos && !(tela.ficha.conferenciaAcertos.quantidade > 2)
            objectName: "confirmarPerda"
            text: "O cliente recebeu as duas vezes"
            tipo: "secundario"
            onClicked: tela.conferirDevolucoes(null)
        }
        Item { Layout.fillHeight: true; visible: tela.itemAberto }
    }

    component Dado: Text {
        property real largura: -1
        Layout.fillWidth: largura < 0
        Layout.preferredWidth: largura
        Layout.maximumWidth: largura < 0 ? Infinity : largura
        horizontalAlignment: largura < 0 ? Text.AlignLeft : Text.AlignRight
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font: Tema.letra.lista
        color: Tema.tintaNo(palette.window)
    }

    EscolherPeca {
        id: escolher
        paraOrdem: true
        titulo: "Qual é a peça ou serviço?"
        onNovoServico: tela.cadastrarServico()
        onEscolhida: id => tela.trocarItem(id)
    }

    Painel {
        id: saida
        objectName: "saidaDaOrdem"
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Sair da OS?"
        // O motivo do bloqueio do rascunho (vazio = sem bloqueio) e o
        // requisito que o núcleo mandou.
        property string bloqueio: ""
        property string campoBloqueio: ""
        width: Math.min(Tema.medida.janelinha, Tema.largura - Tema.e3 * 2)
        padding: Tema.estreito ? Tema.e4 : Tema.e6
        onOpened: anotar.forceActiveFocus()
        onClosed: bloqueio = ""
        contentItem: ColumnLayout {
            spacing: Tema.e3
            Text {
                text: "Os campos preenchidos e os itens ainda não foram salvos. Anote para continuar depois neste caixa."
                color: Tema.tintaNo(palette.window)
                font: Tema.letra.corpo
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Text {
                visible: saida.bloqueio !== ""
                text: saida.bloqueio
                textFormat: Text.PlainText
                color: Tema.vermelhoNo(palette.window)
                font: Tema.letra.corpo
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Flow {
                spacing: Tema.e2
                Layout.fillWidth: true
                Layout.topMargin: Tema.e1
                layoutDirection: Qt.RightToLeft
                Botao {
                    visible: saida.bloqueio === "" && !tela.edicaoItem && (tela.nova || tela.rascunho)
                    text: "Salvar rascunho"
                    icone: "check"
                    tipo: "principal"
                    onClicked: {
                        if (tela.salvarRascunho()) {
                            saida.close()
                            ServicosDaTela.voltar()
                        }
                    }
                }
                Botao {
                    id: anotar
                    text: "Anotar"
                    tipo: "secundario"
                    onClicked: {
                        const r = tela.guardarRascunhoAgora(true)
                        if (r?.ok) {
                            saida.close()
                            tela.alterado = false
                            ServicosDaTela.voltar()
                        } else ServicosDaTela.avisar(r?.erro || "Não foi possível anotar.", "erro")
                    }
                }
                Botao {
                    visible: !tela.nova && !tela.rascunho && !tela.edicaoItem
                    text: "Salvar"
                    onClicked: {
                        saida.close()
                        tela.salvar(() => ServicosDaTela.voltar())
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
                            ServicosDaTela.voltar()
                        })
                    }
                }
            }
        }
    }

    function cancelarOrdem(apagarOrcamento, rec) {
        const campos = {id: osId, apagar: apagarOrcamento, versao: ficha.atualizadoEm}
        const podeApagar = situacao === "orcamento" && !!daLoja.usuario?.gerente
        if (travada || rascunho || (rec && (rec.estado.versao !== campos.versao || apagarOrcamento !== podeApagar))) {
            ServicosDaTela.avisar(situacao === "cancelada" ? "Esta ordem já foi cancelada." : "Esta ordem mudou. Confira a ficha.", "info")
            return
        }
        const botao = apagarOrcamento ? "Apagar orçamento" : "Cancelar OS"
        const numero = ficha.numero + (ficha.caixa ? " · " + ficha.caixa : "")
        pergunta.perguntar((apagarOrcamento ? "Apagar o orçamento da OS " : "Cancelar a OS ") + numero + "?",
            apagarOrcamento ? "Sai de Abertas e fica em Todas como cancelada. O histórico é mantido."
                            : "Nada sai do estoque. A OS fica na lista como cancelada.",
            botao, (m, pronto, dados) => {
                if (apagarOrcamento) {
                    if (!tela.daLoja.usuario?.gerente || tela.situacao !== "orcamento")
                        return {ok:false, erro:"Só o gerente pode apagar um orçamento."}
                    const atual = Api.chamar("os_abrir", {id:tela.osId})
                    if (!atual.ok) return atual
                    if (atual.dados.situacao !== "orcamento" || atual.dados.atualizadoEm !== campos.versao)
                        return {ok:false, erro:"A ordem mudou. Abra de novo para conferir."}
                }
                return Api.gravar("os_cancelar", dados)
            }, "", "", {comando: "os_cancelar", nome: botao, campos: campos}, rec)
    }

    PerguntaMotivo {
        id: pergunta
        onFeito: {
            tela.descartarRascunho(() => {
                ServicosDaTela.avisar("OS cancelada.", "ok")
                tela.carregar()
            }, true)
        }
    }

    StackView.onActivated: {
        if (ServicosDaTela.retornandoDeF11)
            return
        if (!tela.nova && !tela.alterado && !tela.itemAberto) {
            const editava = tela.emEdicao
            const r = Api.chamar("os_abrir", { id: osId })
            if (r.ok) {
                preencher(r.dados)
                tela.emEdicao = editava && !tela.travada
                if (anotacao) {
                    cancelarOrdem(anotacao.estado.apagar, anotacao)
                    anotacao = null
                }
            }
        }
    }
    Component.onCompleted: carregar()
}
