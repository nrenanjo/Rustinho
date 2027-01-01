import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Uma compra: conferir os itens da nota e lançar no estoque.
FocusScope {
    id: tela
    property var anotacao: null
    property string parte: "itens"
    property int itemAberto: -1
    readonly property bool aguardando: rascunho && compra.autorizacao === "aguardando"
    readonly property bool negada: rascunho && compra.autorizacao === "negada"
    readonly property real folga: Tema.medio || Tema.estreito ? Tema.e4 : Tema.e6

    // O foco pode sair antes do clique. Nesse caso a recusa já está na tela, e uma nova tentativa seria outra gravação.
    function podeTrocarItem() {
        if (!rascunho || itemAberto < 0 || !compra.itens[itemAberto])
            return true
        const i = itemAberto, id = compra.itens[i].id, linha = lista.itemAtIndex(i)
        if (linha && linha.digitandoFator && recusadas[id] === undefined)
            linha.confirmarFator()
        else if (quantidades[id] !== undefined && recusadas[id] === undefined)
            return gravar(i, { fator: quantidades[id] })
        if (recusadas[id] === undefined && quantidades[id] === undefined)
            return true
        lista.currentIndex = i
        if (linha)
            linha.focarFator()
        return false
    }

    function abrirItem(indice) {
        if (indice !== itemAberto && !podeTrocarItem())
            return
        parte = "itens"
        itemAberto = indice
        lista.currentIndex = indice
        Qt.callLater(() => {
            if (itemAberto === indice && indice >= 0) {
                lista.forceLayout()
                lista.positionViewAtIndex(indice, lista.posicaoDoItem(indice))
            }
        })
    }

    function mudarParte(id) {
        if (parte === id || (parte === "itens" && !podeTrocarItem()))
            return
        parte = id
        if (parte === "nota")
            rolagemDoResumo.forceActiveFocus()
        else
            lista.forceActiveFocus()
    }
    Shortcut {
        sequence: "Ctrl+Tab"
        enabled: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta
        onActivated: tela.mudarParte(tela.parte === "itens" ? "nota" : "itens")
    }
    property string compraId: ""
    property bool abrirConferenciaAoAbrir: false
    property bool primeiraAtivacao: true
    // Até a pessoa rolar a lista, ela fica no começo, com os avisos do topo à vista: o cabeçalho ganha altura
    // depois da primeira rolagem (a largura chega depois), e a lista ficava rolada (BUG-20261208-L5CN).
    property bool listaRolada: false
    property var compra: null
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: compra ? "NF " + compra.numero : "Compra"
    // FALHA-04: chave do lançamento desta compra (nova ao carregar de novo).
    property string chaveLancar: Api.novaChave()
    property int itemEscolhendo: -1
    readonly property bool rascunho: !!compra && compra.situacao === "rascunho"
    // R2 (REC-1 / REC-2): retrato único da conferência de nota de compra em andamento.
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""
    // Conferência do gerente: o que veio no rascunho continua nele; só o que o gerente digitou por cima pode se perder.
    property var retratoDoRascunho: null
    // As quantidades digitadas que a nota ainda não recebeu, pelo id do item: a que está sendo digitada e a que ficou de
    // fora porque a nota recusou outra coisa. Vão junto da próxima gravação e do rascunho.
    property var quantidades: ({})
    property var vencimentos: []
    // As que a nota recusou e continuam no campo, pelo id do item: o motivo da recusa. Qualquer outra gravação que passe, ou a
    // saída da tela, devolve o campo ao que está na nota.
    property var recusadas: ({})
    // O item cuja quantidade a última gravação recusou.
    property int itemRecusado: -1
    property alias rascunhoId: comparacao.rascunhoId
    property alias rascunhoStatus: comparacao.rascunhoStatus
    property alias rascunhoFalhou: comparacao.rascunhoFalhou
    property alias alterado: comparacao.alterado
    RascunhoDaTela.ComparacaoDaFicha { id: comparacao }
    AvisoDaEdicao { id: avisoDaEdicao; trabalho: comparacao }

    function dadosDaConferencia() {
        const dados = entrada(-1, {})
        delete dados.trabalhoId
        return dados
    }

    function conferirAlteracao() {
        if (!rascunho)
            alterado = false
        else
            comparacao.conferir(dadosDaConferencia(), "compra", compra.id, trabalhoDesativadoId)
    }

    function editarConferencia() {
        conferirAlteracao()
        if (alterado || trabalhoDesativadoId !== "")
            timerRascunhoCompra.restart()
        else
            timerRascunhoCompra.stop()
    }

    // Na releitura, só o que a pessoa ainda não gravou prevalece sobre a nota de outro caixa.
    function trocarCompra(dados, jaAvisado) {
        const frete = rascunho && freteMudou() ? freteExtra.texto : null
        const anotacao = rascunho && observacaoFalta() ? observacoes.texto : null
        const precos = rascunho && atualizar.checked !== compra.atualizarPrecos ? atualizar.checked : null
        const parcelas = rascunho && gerarPagar.checked !== compra.gerarPagar ? gerarPagar.checked : null
        let mudou = -1
        if (rascunho) {
            const anteriores = referenciasDasPecas()
            const q = {}, recusas = {}
            let quantidadeMudou = false
            dados.itens.forEach((it, i) => {
                if (!mesmaEscolha(anteriores[it.id], it)) {
                    if (mudou < 0)
                        mudou = i
                    if (quantidades[it.id] !== undefined)
                        quantidadeMudou = true
                    return
                }
                if (quantidades[it.id] !== undefined)
                    q[it.id] = quantidades[it.id]
                if (recusadas[it.id] !== undefined)
                    recusas[it.id] = recusadas[it.id]
            })
            quantidades = q
            recusadas = recusas
            if (quantidadeMudou && !jaAvisado)
                avisarTrocaDePeca()
        }
        compra = dados
        devolverRecusadas()
        observacoes.texto = rascunho && anotacao !== null ? anotacao : compra.observacoes
        if (!rascunho)
            return mudou
        if (frete !== null)
            freteExtra.texto = frete
        if (precos !== null)
            atualizar.checked = precos
        if (parcelas !== null)
            gerarPagar.checked = parcelas
        return mudou
    }

    function carregar() {
        chaveLancar = Api.novaChave()
        const r = Api.chamar("compra_abrir", { id: compraId })
        if (r.ok) {
            const primeira = !compra
            trocarCompra(r.dados)
            if (primeira && rascunho)
                itemAberto = compra.itens.findIndex(it => it.acao === "")
            if (rascunho && !comparacao.base)
                comparacao.fixar(dadosDaConferencia())
            if (anotacao) {
                estornar(anotacao)
                anotacao = null
            }
            if (rascunhoRecuperado && rascunhoRecuperado.estado) {
                const rec = rascunhoRecuperado
                rascunhoRecuperado = null
                rascunhoId = rec.resumo ? (rec.resumo.id || "") : ""
                if (rec.estado.baseConferencia)
                    comparacao.fixar(rec.estado.baseConferencia)
                restaurarRetrato(rec.estado)
                retratoDoRascunho = coletarRetrato()
                alterado = rascunho && comparacao.mudou(dadosDaConferencia())
                rascunhoStatus = !alterado ? "" : rec.resumo && rec.resumo.atualizadoTexto ? ("Rascunho retomado (" + rec.resumo.atualizadoTexto + ")") : "Rascunho retomado"
                rascunhoFalhou = false
            }
        } else {
            ServicosDaTela.avisar(r.erro, "erro")
            ServicosDaTela.voltar()
        }
    }

    function coletarRetrato() {
        return {
            compraId: compraId,
            baseConferencia: comparacao.base,
            parte: parte,
            itemAbertoId: compra.itens[itemAberto]?.id || "",
            resumoY: rolagemDoResumo.contentY,
            freteExtra: freteExtra.texto,
            atualizarPrecos: atualizar.checked,
            observacoes: observacoes.texto,
            gerarPagar: gerarPagar.checked,
            quantidades: quantidades,
            pecasDasQuantidades: referenciasDasPecas(quantidades),
            vencimentos: vencimentos,
            rolagemY: lista.contentY,
            chaveLancar: chaveLancar
        }
    }

    function restaurarRetrato(est) {
        if (!est || typeof est !== "object")
            return
        if (typeof est.chaveLancar === "string" && est.chaveLancar !== "")
            chaveLancar = est.chaveLancar
        if (typeof est.parte === "string" && est.parte !== "")
            parte = est.parte
        if (typeof est.itemAbertoId === "string")
            itemAberto = compra.itens.findIndex(it => it.id === est.itemAbertoId)
        if (typeof est.resumoY === "number")
            Qt.callLater(() => rolagemDoResumo.contentY = Math.max(0, Math.min(est.resumoY, rolagemDoResumo.contentHeight - rolagemDoResumo.height)))
        if (typeof est.freteExtra === "string")
            freteExtra.texto = est.freteExtra
        if (typeof est.atualizarPrecos === "boolean")
            atualizar.checked = est.atualizarPrecos
        if (typeof est.observacoes === "string")
            observacoes.texto = est.observacoes
        if (typeof est.gerarPagar === "boolean")
            gerarPagar.checked = est.gerarPagar
        if (rascunho && Array.isArray(est.vencimentos))
            vencimentos = est.vencimentos.slice()
        if (rascunho && est.quantidades && typeof est.quantidades === "object") {
            const q = {}
            const base = est.baseConferencia || {}
            let referencias = est.pecasDasQuantidades || base.escolhasConferidas
            if (!referencias && Array.isArray(base.itens)) {
                referencias = {}
                for (const original of base.itens)
                    referencias[original.id] = [original.acao, original.produtoId || ""]
            }
            let mudou = false
            for (const it of compra.itens) {
                if (it.conserto)
                    continue
                if (est.quantidades[it.id] !== undefined && referencias
                        && !mesmaEscolha(referencias[it.id], it)) {
                    mudou = true
                    continue
                }
                if (typeof est.quantidades[it.id] === "string" && !quantidadeEmBranco(est.quantidades[it.id])
                        && est.quantidades[it.id] !== it.fator)
                    q[it.id] = est.quantidades[it.id]
            }
            quantidades = q
            if (mudou)
                avisarTrocaDePeca()
        }
        if (typeof est.rolagemY === "number")
            Qt.callLater(() => { lista.contentY = Math.max(0, Math.min(est.rolagemY, Math.max(0, lista.contentHeight - lista.height))) })
    }

    function guardarRascunhoAgora(anotar) {
        timerRascunhoCompra.stop()
        conferirAlteracao()
        if (trabalhoDesativadoId !== "") {
            // A conferência do gerente não guarda rascunho. O que está com o cursor vai para a nota, como ao sair do campo;
            // do que faltar ou for recusado, a troca de usuário, o F11 e o fechar avisam.
            const ficou = !rascunho || gravarOQueFoiDigitado()
            conferirPerdaDoGerente()
            if (!ficou) {
                rascunhoStatus = ""
                rascunhoFalhou = true
            }
            return
        }
        if (!rascunho || !alterado)
            return
        const r = Api.chamar("trabalho_guardar", {
            id: rascunhoId,
            tipo: "compra",
            alvoId: compra.id,
            titulo: "NF " + compra.numero + " · " + compra.fornecedor,
            estado: coletarRetrato(),
            baseAtualizadoEm: compra.revisaoBase || "",
            chaveOperacao: chaveLancar,
            anotar: anotar === true
        })
        return comparacao.anotarResposta(r)
    }

    function concluirRascunho() {
        timerRascunhoCompra.stop()
        if (trabalhoDesativadoId !== "") {
            ServicosDaTela.chamarGerente("trabalho_gerente_concluir", {
                id: trabalhoDesativadoId,
                motivo: "Compra lançada ou encerrada pelo gerente"
            }, () => {})
            trabalhoDesativadoId = ""
        } else if (rascunhoId !== "" || (compra && compra.id)) {
            Api.chamar("trabalho_concluir", {
                id: rascunhoId,
                tipo: "compra",
                alvoId: compra ? compra.id : compraId
            })
        }
        rascunhoId = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
    }

    function descartarRascunho(depois) {
        timerRascunhoCompra.stop()
        if (trabalhoDesativadoId !== "") {
            const desc = compra ? ("NF " + compra.numero + " · " + compra.fornecedor) : "Compra em conferência"
            ServicosDaTela.descartarTrabalhoDesativado(trabalhoDesativadoId, desc, () => {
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
            const r = Api.chamar("trabalho_descartar", { id: rascunhoId, motivo: "Conferência de nota encerrada na tela" })
            if (!r.ok) {
                ServicosDaTela.avisar(r.erro, "erro")
                return
            }
        }
        rascunhoId = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
        if (depois)
            depois()
    }

    RascunhoDaTela.Relogio {
        id: timerRascunhoCompra
        // Na conferência do gerente, a pausa só confere: gravar aqui levaria para a nota o que ainda está sendo digitado.
        onVez: {
            if (tela.trabalhoDesativadoId !== "")
                tela.conferirPerdaDoGerente()
            else
                tela.guardarRascunhoAgora()
        }
    }

    function escolha(it) {
        return [it.acao, it.peca ? it.peca.id : ""]
    }

    function referenciasDasPecas(pendentes) {
        const referencias = {}
        for (const it of compra.itens)
            if (!pendentes || pendentes[it.id] !== undefined)
                referencias[it.id] = escolha(it)
        return referencias
    }

    function mesmaEscolha(antes, it) {
        const atual = escolha(it)
        return antes && antes[0] === atual[0] && antes[1] === atual[1]
    }

    function avisarTrocaDePeca() {
        ServicosDaTela.avisar("Uma peça mudou. A quantidade digitada para a peça anterior não foi aplicada. Confira o item.", "erro")
    }

    // Monta o que a tela decidiu, com uma mudança opcional num item.
    function entrada(indice, mudanca) {
        const fatoresEditados = []
        const escolhasConferidas = {}
        const baixasConferidas = {}
        const escolhida = indice >= 0 && mudanca.baixarPreco !== undefined ? compra.itens[indice].peca : null
        const destino = mudanca.produtoId ? compra.itens.find(it => it.peca && it.peca.id === mudanca.produtoId) : null
        const itens = compra.itens.map((it, i) => {
            escolhasConferidas[it.id] = escolha(it)
            if (it.acao === "ligar" && it.peca)
                baixasConferidas[it.id] = !!it.peca.baixarPreco
            if (quantidades[it.id] !== undefined || (i === indice && mudanca.fator !== undefined))
                fatoresEditados.push(it.id)
            const base = { id: it.id, acao: it.acao, produtoId: it.peca ? it.peca.id : "",
                           fator: quantidades[it.id] ?? it.fator, baixarPreco: it.peca ? it.peca.baixarPreco : false }
            if (escolhida && escolhida.id && base.produtoId === escolhida.id)
                base.baixarPreco = mudanca.baixarPreco
            if (i === indice && mudanca.produtoId !== undefined)
                base.baixarPreco = !!(destino && destino.peca.baixarPreco)
            return i === indice ? Object.assign(base, mudanca) : base
        })
        return {
            id: compra.id,
            fatoresEditados: fatoresEditados,
            escolhasConferidas: escolhasConferidas,
            baixasConferidas: baixasConferidas,
            vencimentos: vencimentos,
            trabalhoId: trabalhoDesativadoId || rascunhoId,
            freteExtra: freteExtra.texto,
            atualizarPrecos: atualizar.checked,
            observacoes: observacoes.texto,
            gerarPagar: gerarPagar.checked,
            itens: itens
        }
    }

    // O campo em branco (para o núcleo, "R$" e "%" sozinhos também são) não é uma quantidade: vale a que está na nota.
    function quantidadeEmBranco(valor) {
        return valor.replace(/R\$|%|\s/g, "") === ""
    }

    // A quantidade digitada fica guardada até a nota receber. A que a própria nota recusou não acompanha as outras
    // gravações (elas seriam recusadas também).
    function guardarQuantidade(indice, valor) {
        const it = compra.itens[indice], q = Object.assign({}, quantidades)
        if (recusadas[it.id] !== undefined) {
            // A recusa sai numa cópia: no Qt 6.8.3, a mesma chave que sai e volta muitas vezes ao mesmo objeto derruba o programa.
            const r = Object.assign({}, recusadas)
            delete r[it.id]
            recusadas = r
        }
        if (valor === undefined || valor === it.fator || quantidadeEmBranco(valor))
            delete q[it.id]
        else
            q[it.id] = valor
        quantidades = q
    }

    // O Enter ou a saída do campo da quantidade. Em branco, o campo volta ao que está na nota, e a pessoa fica sabendo.
    function gravarQuantidade(indice, valor) {
        if (!quantidadeEmBranco(valor)) {
            gravar(indice, { fator: valor })
            return
        }
        devolverQuantidade(indice)
        editarConferencia()
        ServicosDaTela.avisar("A quantidade ficou em branco e continua como está na nota: " + compra.itens[indice].fator + ".", "info")
    }

    // O campo volta à quantidade que está na nota, e a digitada deixa de esperar.
    function devolverQuantidade(indice) {
        guardarQuantidade(indice, undefined)
        const linha = lista.itemAtIndex(indice)
        if (linha)
            linha.desfazerFator()
    }
    function devolverRecusadas() {
        compra.itens.forEach((it, i) => { if (recusadas[it.id] !== undefined) devolverQuantidade(i) })
    }

    // As quantidades que não valeram dão um aviso só: a fila guarda 3, e o texto igual (duas linhas com a mesma descrição)
    // não repete. De uma, o aviso é a frase dela; de várias, diz quantas e o nome da primeira da nota.
    function avisarSemQuantidade(quais) {
        if (quais.length === 0)
            return
        const primeira = quais.reduce((a, b) => b.linha < a.linha ? b : a)
        ServicosDaTela.avisar(quais.length === 1 ? primeira.frase
                              : quais.length + " peças ficaram sem a quantidade digitada: vale a da nota. A primeira é " + primeira.nome + ".",
                              quais.some(q => q.recusada) ? "erro" : "info")
    }

    // Grava o rascunho (cada escolha já fica salva). `semQuantidade`: a saída da tela junta aqui as quantidades que não
    // valeram, para dizer todas num aviso só.
    function gravar(indice, mudanca, explicita, semQuantidade) {
        const anterior = compra.itens[indice]
        if ((mudanca.acao === "ligar" || mudanca.acao === "nova")
                && anterior?.peca && anterior.peca.id !== mudanca.produtoId
                && anterior.achadoPor === "fornecedor" && anterior.fator !== "1"
                && mudanca.fator === undefined && quantidades[anterior.id] === undefined) {
            const usar = fator => tela.gravar(indice, Object.assign({}, mudanca, { fator: fator }))
            ServicosDaTela.confirmarComOutro("Quantas peças vêm em cada " + anterior.unidade + "?",
                "A quantidade de " + anterior.fator + " veio da peça anterior. Confira a embalagem da nova peça.",
                "Manter " + anterior.fator, () => usar(anterior.fator), "Usar 1", () => usar("1"))
            return false
        }
        const devolvidas = semQuantidade || []
        const y = lista.contentY
        const daQuantidade = mudanca.fator !== undefined ? indice : -1
        let r, recusado
        for (;;) {
            r = Api.chamar("compra_atualizar", entrada(indice, mudanca))
            recusado = r.ok ? null : /^itens\.(\d+)\.fator$/.exec(r.campo || "")
            itemRecusado = recusado ? parseInt(recusado[1]) : -1
            const it = compra.itens[itemRecusado], espera = it ? quantidades[it.id] : undefined
            // A nota recusou uma quantidade que só esperava no campo (veio de um lembrete), e a pessoa fazia outra coisa: o
            // campo volta ao que está na nota, com o aviso, e a ação segue. O Lançar para, para a pessoa conferir.
            if (explicita || itemRecusado === daQuantidade || espera === undefined)
                break
            devolverQuantidade(itemRecusado)
            devolvidas.push({linha: itemRecusado, nome: it.descricao, recusada: false,
                             frase: it.descricao + ": a quantidade digitada (" + espera + ") não pode ser usada e continua como está na nota: "
                                    + it.fator + "."})
        }
        if (!semQuantidade)
            avisarSemQuantidade(devolvidas)
        if (r.ok) {
            quantidades = ({})
            compra = r.dados
            devolverRecusadas()
            Qt.callLater(() => lista.contentY = Math.min(y, Math.max(0, lista.contentHeight - lista.height)))
        } else {
            if (recusado) {
                guardarQuantidade(itemRecusado, undefined)
                // Numa nota com vários itens, a recusa diz de qual peça é: a linha pode estar fora da vista.
                if (compra.itens.length > 1)
                    r.erro = compra.itens[itemRecusado].descricao + ": " + r.erro
                recusadas[compra.itens[itemRecusado].id] = r.erro
            }
            if (mudanca.fator !== undefined && itemRecusado !== indice)
                guardarQuantidade(indice, mudanca.fator)
            if (!recusado || !semQuantidade)
                mostrarErro(r, explicita)
        }
        editarConferencia()
        return r.ok
    }

    // B-8 da revisão (C8): na compra em edição, cada campo grava; a oferta do caso 7 aparece uma vez por tela (as
    // seguintes só avisam), em vez de a cada campo.
    property bool referenciaOferecida: false
    // N-5 da re-revisão: a regra de "uma vez por tela" vale só para a gravação campo a campo; a ação explícita
    // (lançar) sempre oferece "Ver o registro" (`explicita`).
    function mostrarErro(r, explicita) {
        // 016 T094 (B6): a ficha ficou velha. Recarrega e leva ao item que pede outra peça.
        if (r.campo === "pecaApagada" || r.campo === "escolhaMudou") {
            const atual = Api.chamar("compra_abrir", { id: compra.id })
            if (atual.ok) {
                const mudou = trocarCompra(atual.dados, true)
                const i = mudou >= 0 ? mudou : compra.itens.findIndex(it => it.acao === ""
                    && it.motivoPendencia.indexOf("foi apagada") >= 0)
                if (i >= 0)
                    abrirItem(i)
                ServicosDaTela.avisar(r.erro, "erro")
            } else {
                ServicosDaTela.avisar("Feche e abra esta compra para conferir a peça e a quantidade.", "erro")
            }
            return
        }
        if (r.campo === "freteExtra") {
            parte = "nota"
            freteExtra.erro = r.erro
        }
        if (ServicosDaTela.ehReferenciaInconsistente(r) && referenciaOferecida && !explicita) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        if (ServicosDaTela.ehReferenciaInconsistente(r))
            referenciaOferecida = true
        // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
        if (!ServicosDaTela.oferecerReferencia(r, null))
            ServicosDaTela.avisar(r.erro, "erro")
    }

    // O Lançar confirma o que a pessoa vê: a quantidade do campo que ainda não está na nota vai para ela antes da pergunta,
    // e a linha passa a dizer quantas peças entram. Devolve os itens que mudaram e entram, ou null se a nota recusou.
    function levarQuantidades() {
        for (let i = 0; i < lista.count; i++) {
            const linha = lista.itemAtIndex(i), it = compra.itens[i]
            if (!linha || linha.fatorNoCampo === it.fator)
                continue
            if (quantidadeEmBranco(linha.fatorNoCampo))
                gravarQuantidade(i, linha.fatorNoCampo)
            else if (quantidades[it.id] === undefined)
                guardarQuantidade(i, linha.fatorNoCampo)
        }
        const ids = Object.keys(quantidades)
        if (ids.length === 0)
            return []
        if (!gravar(-1, {}, true)) {
            devolverRecusadas()
            return null
        }
        return compra.itens.filter(it => ids.includes(it.id) && it.acao !== "ignorar")
    }

    function avisoDasParcelas() {
        if (!compra?.parcelasDivergentes)
            return ""
        const diferenca = compra.diferencaParcelas || ""
        if (!diferenca)
            return "A soma das parcelas difere do total da compra. Peça ao gerente para conferir."
        const abaixo = diferenca.startsWith("-")
        return "Compra de R$ " + Tema.valor(compra.totalComprado) + ". As parcelas somam R$ "
               + Tema.valor(abaixo ? diferenca.slice(1) : diferenca) + (abaixo ? " a menos" : " a mais")
               + ". Confira com o gerente antes de manter as parcelas da nota."
    }

    function lancar() {
        if (!rascunho)
            return
        // PEND-09 / D7: sem a autorização comprovada, não lança.
        if (!compra.podeLancar) {
            ServicosDaTela.avisar(compra.motivoBloqueio, "erro")
            return
        }
        if (compra.pendentes > 0) {
            ServicosDaTela.avisar("Decida o que fazer com " + (compra.pendentes === 1 ? "o item destacado." : "os " + compra.pendentes + " itens destacados."), "erro")
            const i = compra.itens.findIndex(it => it.acao === "")
            if (i >= 0) {
                abrirItem(i)
                const posicao = lista.posicaoDoItem(i)
                if (ServicosDaTela.temRolagemPorIndice && posicao !== ListView.End)
                    ServicosDaTela.rolarAteIndice(lista, i, posicao)
                else
                    lista.positionViewAtIndex(i, posicao)
            }
            return
        }
        const semData = (compra.semVencimento || []).find(i => !(vencimentos[i] || "").trim())
        if (semData !== undefined) {
            parte = "nota"
            const campo = datasPendentes.itemAt(compra.semVencimento.indexOf(semData))
            if (campo)
                campo.focarSempre()
            ServicosDaTela.avisar("Informe o vencimento da parcela " + (semData + 1) + ".", "erro")
            return
        }
        const mudaram = levarQuantidades()
        if (!mudaram)
            return
        const partes = []
        const entram = compra.itens.length - compra.ignorados
        partes.push(entram === 0 ? "nenhum item entra no estoque" : entram + (entram === 1 ? " item entra" : " itens entram") + " no estoque")
        const novasPorCadastrar = compra.itens.filter(it => it.acao === "nova" && !it.peca).length
        const novasImportacao = compra.itens.filter(it => it.acao === "nova" && !!it.peca && it.achadoPor === "importacao").length
        if (novasPorCadastrar > 0)
            partes.push(novasPorCadastrar + (novasPorCadastrar === 1 ? " peça nova será cadastrada" : " peças novas serão cadastradas"))
        if (novasImportacao > 0)
            partes.push(novasImportacao + (novasImportacao === 1 ? " peça nova da importação será confirmada" : " peças novas da importação serão confirmadas"))
        if (mudaram.length > 3)
            partes.push("as " + mudaram.length + " quantidades que você digitou já estão na nota")
        else
            for (const it of mudaram)
                partes.push(it.descricao + ": " + it.fator + (it.fator === "1" ? " peça" : " peças") + " em cada " + it.unidade
                            + ", " + it.quantidadePecas + " no estoque")
        // A peça nova nasce com o preço do lucro sugerido, venha por onde vier; sem lucro na tabela (ou sem custo), fica
        // sem preço, e a confirmação diz quantas ficam assim.
        const entramComPeca = compra.itens.filter(it => it.acao === "ligar" || it.acao === "nova")
        const semPreco = entramComPeca.filter(it => it.peca ? !it.peca.precoNovo : it.novaSemPreco === true).length
        if (entramComPeca.length > semPreco)
            partes.push(atualizar.checked ? "os preços de revenda seguem o % de lucro de cada peça" : "os preços de revenda não mudam")
        if (semPreco > 0)
            partes.push(semPreco === 1 ? "1 peça fica sem preço de revenda" : semPreco + " peças ficam sem preço de revenda")
        const consertos = compra.itens.filter(it => it.conserto).length
        const fora = compra.ignorados - consertos
        if (fora > 0)
            partes.push(fora === 1 ? "1 item fica fora do estoque" : fora + " itens ficam fora do estoque")
        const parcelas = gerarPagar.checked && compra.duplicatas ? compra.duplicatas.length : 0
        if (parcelas)
            partes.push(parcelas + (parcelas === 1 ? " parcela vai" : " parcelas vão") + " para o A pagar")
        if (consertos)
            partes.push(consertos + (consertos === 1 ? " item de conserto fica" : " itens de conserto ficam")
                        + " fora do estoque e do valor da compra")
        if (compra.parcelasDivergentes)
            partes.push(avisoDasParcelas().slice(0, -1))
        const aviso = compra.avisoOperacao ? compra.avisoOperacao + "\n\n" : ""
        ServicosDaTela.confirmar("Lançar a NF " + compra.numero + "?", aviso + partes.join("; ") + ".", entram === 0 ? "Lançar sem peças" : "Lançar no estoque", () => {
            // 0915-N / D-09: se a compra muda o preço de venda de uma peça
            // cadastrada, pede a senha do gerente (com estes dados).
            ServicosDaTela.chamarGerente("compra_lancar", entrada(-1, {}), r => {
                if (r.ok) {
                    tela.concluirRascunho()
                    compra = r.dados.compra
                    const s = r.dados.resumo
                    const semAviso = s.encomendas > 0 ? encomendasDaNota().filter(e => e.semAviso).length : 0
                    const quantos = (n, um, varios) => n + " " + (n === 1 ? um : varios)
                    ServicosDaTela.avisar("Compra lançada: " + (s.itensEstoque === 0 ? "nenhum item" : quantos(s.itensEstoque, "item", "itens")) + " no estoque"
                                  + (s.pecasNovas > 0 ? ", " + quantos(s.pecasNovas, "peça nova", "peças novas") : "")
                                  + (s.precosAtualizados > 0 ? ", " + quantos(s.precosAtualizados, "preço atualizado", "preços atualizados") : "")
                                  + (s.parcelasPagar > 0 ? ", " + quantos(s.parcelasPagar, "parcela", "parcelas") + " no A pagar" : "") + "."
                                  + (semAviso ? " " + quantos(semAviso, "encomenda chegou. Avise o cliente.", "encomendas chegaram. Avise os clientes.") : ""), "ok")
                } else {
                    mostrarErro(r, true)
                }
            }, chaveLancar)
        })
    }

    onCompraIdChanged: { if (conferencia) conferencia.cancelarAperto() }
    readonly property bool perguntarFornecedor: rascunho && !negada && (compra.fornecedoresPossiveis || []).length > 0

    function responderFornecedor(id) {
        const r = Api.chamar("compra_atualizar", { id: compra.id, respostaFornecedor: id })
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        perguntaFornecedor.close()
        trocarCompra(r.dados)
        if (!alterado)
            comparacao.fixar(dadosDaConferencia())
    }

    function abrirConferencia() {
        conferencia.cancelarAperto()
        conferencia.situacao = "autorizada"
        protocoloConferido.texto = ""
        protocoloConferido.erro = ""
        quandoConferido.texto = Qt.formatDateTime(new Date(), "dd/MM/yyyy HH:mm")
        quandoConferido.erro = ""
        senhaConferencia.texto = ""
        senhaConferencia.erro = ""
        conferencia.gerentes = []
        conferencia.open()
        protocoloConferido.focar()
    }

    function registrarConferencia() {
        const dados = {
            id: compra.id, situacao: conferencia.situacao, protocolo: protocoloConferido.texto,
            conferidoEm: quandoConferido.texto, senha: senhaConferencia.texto
        }
        Api.comGerenteEscolhido(dados, conferencia.gerentes, escolhaDoGerenteConferencia.indice)
        senhaConferencia.texto = ""
        Api.chamarAperto(conferencia, "compra_conferir_autorizacao", dados, r => {
            if (r.ok) {
                trocarCompra(r.dados)
                conferencia.close()
                ServicosDaTela.avisar(conferencia.situacao === "autorizada" ? "Conferência registrada. A compra já pode ser lançada."
                                                                    : "Conferência registrada: esta nota não pode ser lançada.", "ok")
                return
            }
            // Parecer 71, B-4: erro no protocolo ou na data não obriga a digitar a senha de novo (como antes do aperto
            // em segundo plano); nos demais casos a senha sai do campo.
            if (r.campo === "protocolo") {
                senhaConferencia.texto = dados.senha
                protocoloConferido.erro = r.erro
                protocoloConferido.focar()
            } else if (r.campo === "conferidoEm") {
                senhaConferencia.texto = dados.senha
                quandoConferido.erro = r.erro
                quandoConferido.focar()
            } else if (r.campo === "senha") {
                senhaConferencia.erro = r.erro
                senhaConferencia.focar()
                senhaConferencia.entrada.selectAll()
            } else if (r.campo === "gerente") {
                // T023 (parecer 116, M-3): acima de 8 gerentes, a lista aparece aqui mesmo, e a senha vai com o nome.
                conferencia.gerentes = Api.gerentesParaEscolher()
                escolhaDoGerenteConferencia.indice = -1
                senhaConferencia.erro = r.erro
                senhaConferencia.focar()
            } else if (ServicosDaTela.ehReferenciaInconsistente(r)) {
                // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                // M-7 da revisão: a senha do gerente não fica guardada na janelinha durante a guia (na volta, pede de
                // novo).
                senhaConferencia.texto = ""
                // S-1 da 2ª re-revisão: a janelinha da conferência não tem onde mostrar o erro; o motivo vai na oferta.
                if (!ServicosDaTela.oferecerReferencia(r, conferencia, undefined, true))
                    ServicosDaTela.avisar(r.erro, "erro")
            } else {
                ServicosDaTela.avisar(r.erro, "erro")
            }
        })
    }

    function encomendasDaNota() {
        const r = Api.chamar("compra_abrir", {id: compra.id, comEncomendas: true})
        if (!r.ok)
            ServicosDaTela.avisar(r.erro, "erro")
        return r.ok ? r.dados.encomendas || [] : []
    }

    function estornar(rec) {
        if (compra?.situacao !== "lancada") {
            ServicosDaTela.avisar(compra?.situacao === "estornada" ? "Esta compra já foi estornada."
                                 : "Não dá para estornar esta compra agora. Confira a nota.", "info")
            return
        }
        if (!guardaEstorno.prepararOperacao(rec))
            return
        motivoEstorno.texto = rec?.estado.motivo || ""
        guardaEstorno.iniciarCampos()
        motivoEstorno.erro = ""
        caixaEstorno.encomendas = encomendasDaNota()
        caixaEstorno.open()
    }

    function descartar() {
        const temProvisorias = !!compra && (compra.temProvisoriasDescartaveis === true
                || (compra.temProvisoriasDescartaveis === undefined
                    && (compra.itens || []).some(it => it.achadoPor === "importacao")))
        const detalhe = temProvisorias
                ? "Nada foi para o estoque ainda. Peças provisórias criadas só por esta importação (sem uso ou edição) também serão removidas. Você pode importar o XML de novo depois."
                : "Nada foi para o estoque ainda. Você pode importar o XML de novo depois."
        ServicosDaTela.confirmar("Descartar esta importação?", detalhe,
                         "Descartar", () => {
            const r = Api.chamar("compra_descartar", { id: compra.id })
            if (r.ok) {
                tela.concluirRascunho()
                ServicosDaTela.avisar("Importação descartada.", "ok")
                ServicosDaTela.voltar()
            } else {
                ServicosDaTela.avisar(r.erro, "erro")
            }
        }, "perigo")
    }

    function freteMudou() {
        return !comparacao.iguais(freteExtra.texto, compra.freteExtra, "freteExtra")
    }

    // A observação digitada só vai para a nota com o "Guardar observação" ou junto de outra gravação.
    function observacaoFalta() {
        return observacoes.texto.trim() !== compra.observacoes.trim()
    }

    // Sair do campo da quantidade de um item ou do frete grava (e leva a observação junto), e a pergunta do Esc tira o
    // foco dele: grava antes, para a pergunta já dizer como ficou. Devolve false quando a tela fica: a quantidade foi
    // recusada (o aviso diz por quê, e o campo volta ao que está na nota) ou a falha ofereceu o "Ver o registro". Se a
    // nota recusou outra coisa, a quantidade continua no campo e a pergunta diz que ela falta.
    // O clique na seta tira o cursor do campo antes de chegar aqui: a quantidade que a nota já recusou e ficou no campo vale
    // como a que está com o cursor, para a seta e o Esc fazerem o mesmo.
    function gravarOQueFoiDigitado() {
        let indice = -1
        for (let i = 0; i < lista.count && indice < 0; i++) {
            const linha = lista.itemAtIndex(i)
            if (!linha || !linha.digitandoFator)
                continue
            if (quantidadeEmBranco(linha.fatorNoCampo))
                linha.desfazerFator()
            else
                indice = i
        }
        const jaOferecida = referenciaOferecida
        const comCursor = indice >= 0 || (freteExtra.entrada.activeFocus && freteMudou())
        const semQuantidade = []
        const gravou = comCursor && gravar(indice, indice < 0 ? {} : {fator: lista.itemAtIndex(indice).fatorNoCampo}, false, semQuantidade)
        const devolvidas = semQuantidade.length
        if (!gravou)
            compra.itens.forEach((it, i) => {
                if (recusadas[it.id] !== undefined)
                    semQuantidade.push({linha: i, nome: it.descricao, frase: recusadas[it.id], recusada: true})
            })
        avisarSemQuantidade(semQuantidade)
        if (gravou)
            return true
        if (semQuantidade.length === devolvidas)
            return referenciaOferecida === jaOferecida
        // Todas voltam ao que está na nota.
        devolverRecusadas()
        return false
    }

    // O que vai para a nota e o que ainda falta. Na conferência do gerente, só falta o que ele mudou: o que veio no
    // rascunho continua guardado nele. `perda` é a frase da saída do gerente.
    function partesDaNota() {
        const r = trabalhoDesativadoId !== "" ? retratoDoRascunho : null
        const quantas = Object.keys(quantidades).filter(id => !r || quantidades[id] !== r.quantidades[id]).length
        const frete = freteMudou() && !(r && comparacao.iguais(freteExtra.texto, r.freteExtra, "freteExtra"))
        const observacao = observacaoFalta() && !(r && observacoes.texto.trim() === r.observacoes.trim())
        const opcoes = (atualizar.checked !== compra.atualizarPrecos && !(r && atualizar.checked === r.atualizarPrecos))
                       || (gerarPagar.checked !== compra.gerarPagar && !(r && gerarPagar.checked === r.gerarPagar))
        const partes = [{nome: "escolhas"}]
        if (vencimentos.some((v, i) => v && (!r || !r.vencimentos || v !== r.vencimentos[i])))
            partes.push({falta: "os vencimentos digitados", perda: "Os vencimentos digitados serão perdidos."})
        if (quantas === 1)
            partes.push({falta: "a quantidade digitada",
                         perda: "A quantidade que você digitou e ainda não está na nota será perdida."})
        else if (quantas > 1)
            partes.push({falta: "as quantidades digitadas",
                         perda: "As quantidades que você digitou e ainda não estão na nota serão perdidas."})
        partes.push({nome: "frete", falta: frete ? "o frete digitado" : "",
                     perda: "O frete que você digitou e ainda não está na nota será perdido."},
                    {nome: "observações", falta: observacao ? "a observação digitada" : "",
                     perda: "A observação que você digitou e não guardou será perdida."},
                    {nome: "demais opções", falta: opcoes ? "as opções marcadas" : "",
                     perda: "As opções que você marcou e ainda não estão na nota serão perdidas."})
        return partes
    }

    // A troca de usuário, o F11 e o fechar perguntam antes quando o que o gerente digitou não está guardado em lugar nenhum.
    function conferirPerdaDoGerente() {
        const falta = rascunho && partesDaNota().some(p => p.falta)
        if (falta !== rascunhoFalhou)
            rascunhoStatus = falta ? "Há mudanças que ainda não estão na nota" : ""
        rascunhoFalhou = falta
    }

    // A pergunta de descartar diz o que já está na nota e o que se perde.
    function textoDoDescarte() {
        const partes = partesDaNota()
        const juntar = l => l.length < 2 ? l.join("") : l.slice(0, -1).join(", ") + " e " + l[l.length - 1]
        const falta = partes.filter(p => p.falta)
        return "O que já foi gravado (" + juntar(partes.filter(p => !p.falta).map(p => p.nome)) + ") continua na nota, em Compras. "
             + (falta.length > 0 ? "Descartar perde só o que falta gravar: " + juntar(falta.map(p => p.falta)) + ". "
                                 : "Descartar só tira o lembrete dos Rascunhos. ")
             + "Anotar guarda tudo num lembrete nos Rascunhos."
    }

    function aoEsc() {
        if (rascunho && !gravarOQueFoiDigitado())
            return
        conferirAlteracao()
        if (trabalhoDesativadoId !== "") {
            const desc = compra ? ("NF " + compra.numero + " · " + compra.fornecedor) : "Compra em conferência"
            // As escolhas do gerente já foram para a nota; a observação espera o "Guardar observação".
            const perdas = rascunho ? partesDaNota().filter(p => p.falta).map(p => p.perda) : []
            ServicosDaTela.confirmarSaidaTrabalhoDesativado(desc, () => ServicosDaTela.voltar(), perdas.length > 0,
                perdas.concat("O que já foi gravado continua na nota, em Compras.").join(" "))
        } else if (rascunho && alterado) {
            ServicosDaTela.confirmarDescarteOuAnotar("Descartar alterações da conferência?", textoDoDescarte(),
                () => tela.descartarRascunho(() => ServicosDaTela.voltar()),
                () => tela.guardarRascunhoAgora(true))
        } else {
            ServicosDaTela.voltar()
        }
    }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta && tela.rascunho
        onActivated: tela.lancar()
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.medida.margem
        anchors.topMargin: Tema.fino ? Tema.e3 : Tema.medida.topo
        anchors.bottomMargin: Tema.e3
        spacing: Tema.medio || Tema.estreito ? Tema.e2 : Tema.e3

        Cabecalho {
            sensivel: true
            titulo: tela.compra ? "NF " + tela.compra.numero + (tela.perguntarFornecedor ? "" : " · " + tela.compra.fornecedor) : ""
            subtitulo: {
                const c = tela.compra
                if (!c)
                    return ""
                if (c.situacao === "lancada")
                    return "Lançada" + (c.lancadaEm ? " em " + Qt.formatDateTime(new Date(c.lancadaEm), "dd/MM/yyyy 'às' HH:mm") : "")
                           + (c.lancadaPor ? " por " + c.lancadaPor : "")
                const estado = c.situacao === "estornada" ? "Estornada" : tela.negada ? "Bloqueada"
                        : c.pendentes ? "falta decidir " + c.pendentes : !c.podeLancar ? "falta a conferência" : "Pronta para lançar"
                return [c.emissao, c.itens.length + (c.itens.length === 1 ? " item" : " itens"), estado].filter(Boolean).join(" · ")
            }
            Layout.fillWidth: true
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.rascunho && tela.rascunhoStatus !== "" && tela.rascunhoStatus !== avisoDaEdicao.dito
                text: tela.rascunhoStatus
                color: tela.rascunhoFalhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: Tema.e2
            }
            Botao {
                visible: tela.rascunho
                text: "Descartar"
                tipo: "perigoSuave"
                onClicked: tela.descartar()
            }
            Botao {
                visible: !!tela.compra && tela.compra.situacao === "lancada"
                text: "Estornar"
                tipo: "perigoSuave"
                onClicked: tela.estornar()
            }
            Botao {
                visible: !!tela.compra && tela.compra.situacao === "lancada" && tela.compra.entraNoEstoque !== false
                text: "Etiquetas"
                icone: "impressora"
                tipo: "secundario"
                onClicked: ServicosDaTela.abrir("TelaEtiquetas", { compraId: tela.compraId })
            }
            Botao {
                visible: tela.rascunho
                text: tela.perguntarFornecedor && Tema.estreito ? "Lançar" : "Lançar no estoque"
                icone: "check"
                atalho: "F2"
                onClicked: tela.lancar()
            }
        }

        RowLayout {
            visible: tela.perguntarFornecedor
            Layout.maximumWidth: Math.max(0, parent.width)
            Layout.alignment: Qt.AlignLeft
            spacing: Tema.e2
            Text {
                text: tela.compra?.fornecedor || ""
                textFormat: Text.PlainText
                color: Tema.tinta
                font: Tema.letra.corpo
                wrapMode: Text.Wrap
                Layout.fillWidth: true
                Layout.minimumWidth: 0
            }
            Botao {
                id: conferirFornecedor
                text: "Conferir fornecedor"
                pequeno: true
                tipo: "secundario"
                onClicked: perguntaFornecedor.open()
            }
        }
        Pilulas {
            objectName: "partesDaCompra"
            nome: "O que mostrar"
            modelo: [{ id: "itens", nome: "Itens" }, { id: "nota", nome: "Nota e custos" }]
            atual: tela.parte
            onEscolhido: id => tela.mudarParte(id)
        }
        TrabalhoParado {
            visible: tela.aguardando
            frase: "Confira a autorização da nota no portal da NF-e."
            Botao {
                text: "Registrar conferência"
                pequeno: true
                tipo: "secundario"
                onClicked: tela.abrirConferencia()
            }
        }
        Nota {
            id: avisoTopo
            readonly property bool ehAviso: true
            ProtecaoAviso {}
            readonly property string especial: tela.rascunho ? (tela.compra?.avisoOperacao || "") : ""
            visible: text !== ""
            text: tela.compra ? (tela.compra.situacao === "estornada"
                    ? [tela.compra.entraNoEstoque === false
                       ? (tela.compra.parcelasEstorno === 0
                          ? "Compra estornada. Nada mudou no estoque nem no A pagar."
                          : "Compra estornada. Só as contas a pagar foram canceladas. Nenhuma peça entrou no estoque.")
                       : "Esta compra foi estornada: as peças saíram do estoque. O custo das peças não voltou ao valor de antes.",
                       tela.compra.avisoEstorno].filter(Boolean).join("\n")
                    : [tela.negada ? "Esta nota não pode ser lançada." : "", tela.negada ? tela.compra.motivoBloqueio : "",
                       tela.compra.avisoDestinatario, especial].filter(Boolean).join("\n")) : ""
            color: !tela.negada && !especial && text.startsWith("Preencha") ? Tema.tintaSuave : Tema.vermelho
            font: Tema.letra.corpo
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }

        Item {
            visible: tela.parte === "itens"
            Layout.fillWidth: true
            Layout.fillHeight: true
            SuperficieCartao {
                width: parent.width
                readonly property real topo: colunas.visible ? colunas.height : Tema.raioCartao
                height: Math.min(parent.height, topo + Tema.raioCartao + Math.max(Tema.medida.linhaDupla, lista.contentHeight))
                CabecalhoLista {
                    id: colunas
                    visible: !Tema.estreito && width >= Tema.medida.janelinhaMaxima
                    width: parent.width
                    colunasDaLista: [
                        {titulo: tela.rascunho ? "Item da nota" : "Peça"},
                        {titulo: tela.rascunho ? "Qtd." : "Entrada", largura: Tema.medida.folgaLinha * 5},
                        Tema.oculto ? null : {titulo: "Custo por peça R$", largura: Tema.e5 * 8, direita: true},
                        tela.rascunho ? {titulo: "Identificação", largura: Tema.e5 * 15} : null,
                        {titulo: "Total R$", largura: Tema.medida.folgaLinha * 6, direita: true}
                    ].filter(Boolean)
                }
                ListaBase {
                    id: lista
                    objectName: "itensDaCompra"
                    anchors.fill: parent
                    anchors.topMargin: parent.topo
                    anchors.bottomMargin: Tema.raioCartao
                    model: tela.compra ? tela.compra.itens : []
                    footer: null
                    onMovementStarted: tela.listaRolada = true
                    // Com a pergunta do fornecedor, a linha aberta pode ser mais alta
                    // que a lista. Nesse caso mostre o código e os botões no fim dela.
                    function posicaoDoItem(i) {
                        if (Tema.largura < 800 || !tela.perguntarFornecedor || tela.compra.itens[i]?.acao !== "")
                            return ListView.Contain
                        const linha = itemAtIndex(i)
                        return !linha || linha.height > height ? ListView.End : ListView.Contain
                    }
                    function mostrarPendencia() {
                        const i = tela.itemAberto
                        if (!visible || Tema.largura < 800 || !tela.perguntarFornecedor || tela.listaRolada
                                || tela.retratoDoRascunho || i < 0 || tela.compra.itens[i]?.acao !== "")
                            return
                        forceLayout()
                        positionViewAtIndex(i, posicaoDoItem(i))
                    }
                    onHeightChanged: Qt.callLater(mostrarPendencia)
                    onWidthChanged: Qt.callLater(mostrarPendencia)
                    delegate: LinhaItemCompra {
                        required property var modelData
                        required property int index
                        ordemDaLinha: index
                        expandida: tela.itemAberto === index
                        onAbriuLinha: {
                            if (!tela.rascunho && peca && !ignorado)
                                abrirPeca(peca.id)
                            else if (expandida && abriuPelaTecla && editavel && !item.conserto)
                                escolherPeca()
                            else if (expandida && tela.podeTrocarItem())
                                tela.itemAberto = -1
                            else if (!expandida)
                                tela.abrirItem(index)
                        }
                        item: modelData
                        fatorDigitado: tela.quantidades[modelData.id]
                        editavel: tela.rascunho
                        precosFicam: !atualizar.checked
                        onEscolherPeca: {
                            tela.itemEscolhendo = index
                            escolher.abrirPorDescricao(modelData.descricao + "  ·  cód. " + modelData.codigoFornecedor, modelData.descricao)
                        }
                        onCadastrarNova: tela.gravar(index, { acao: "nova", produtoId: "" })
                        onNaoLancar: tela.gravar(index, { acao: "ignorar", produtoId: "" })
                        onFatorEditado: (valor) => {
                            if (tela.rascunho) {
                                tela.guardarQuantidade(index, valor)
                                tela.editarConferencia()
                            }
                        }
                        onFatorMudou: (valor) => tela.gravarQuantidade(index, valor)
                        onBaixarPrecoMudou: (baixar) => tela.gravar(index, { baixarPreco: baixar })
                        onAbrirPeca: (produtoId) => ServicosDaTela.abrir("TelaPeca", { produtoId: produtoId })
                    }
                }
            }
        }
        Flickable {
            ArrastoLista {}
            id: rolagemDoResumo
            SeguirFoco { rolagem: rolagemDoResumo }
            visible: tela.parte === "nota"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            ScrollBar.vertical: ScrollBar {}
            contentHeight: lado.implicitHeight + Tema.e5
            boundsBehavior: Flickable.StopAtBounds

            GridLayout {
                id: lado
                width: parent.width
                columns: Tema.estreito ? 1 : 2
                uniformCellWidths: true
                columnSpacing: Tema.medida.entreCartoes
                rowSpacing: Tema.medida.entreCartoes
                ColumnLayout {
                    spacing: Tema.medida.entreCartoes
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.alignment: Qt.AlignTop
                    Faixa {
                        preenchimento: tela.folga
                        titulo: "Custos"
                        Layout.fillWidth: true
                        Campo {
                            id: freteExtra
                            rotulo: "Frete pago à parte"
                            prefixo: "R$"
                            numerico: true
                            maximo: 14
                            dica: "0,00"
                            somenteLeitura: !tela.rascunho
                            Layout.fillWidth: true
                            onEditado: if (tela.rascunho) tela.editarConferencia()
                            onConfirmado: tela.gravar(-1, {})
                            onSaiu: if (tela.rascunho && tela.freteMudou()) tela.gravar(-1, {})
                        }
                        Nota {
                            text: "É dividido entre as peças pelo valor de cada uma, e entra no custo."
                            font.pixelSize: Tema.letra.apoio.pixelSize
                            Layout.fillWidth: true
                        }
                        Marcar {
                            id: atualizar
                            enabled: tela.rascunho
                            text: "Atualizar o preço de revenda pelo % de lucro de cada peça"
                            Layout.fillWidth: true
                            onToggled: tela.gravar(-1, {})
                        }
                        Nota {
                            readonly property int mantidas: !tela.rascunho || atualizar.checked || Tema.oculto ? 0
                                : new Set(tela.compra.itens.filter(i => i.acao === "ligar" && i.peca?.custoSubiu)
                                    .map(i => i.peca.id)).size
                            visible: mantidas > 0
                            text: mantidas + (mantidas === 1 ? " peça fica" : " peças ficam") + " com a revenda de hoje."
                            Layout.fillWidth: true
                        }
                        RowLayout {
                            // OLHO-1: o custo some com o título com o olho fechado.
                            visible: !Tema.oculto
                            Layout.fillWidth: true
                            Layout.topMargin: Tema.e1
                            Rotulo { text: "Custo das peças"; Layout.fillWidth: true }
                            Text {
                                text: tela.compra ? "R$ " + Tema.valor(tela.compra.custoTotal || "0,00") : ""
                                textFormat: Text.PlainText
                                color: Tema.tinta
                                font.family: Tema.texto
                                font.weight: Font.Bold
                                font.pixelSize: Tema.letra.tituloCartao.pixelSize
                            }
                        }
                    }

                    Faixa {
                        preenchimento: tela.folga
                        titulo: "A nota"
                        espacamento: Tema.e1
                        Layout.fillWidth: true
                        Nota {
                            text: [tela.compra?.assinaturaTexto, tela.compra?.autorizacaoTexto].filter(Boolean).join("\n")
                            visible: text !== ""
                            Layout.fillWidth: true
                        }
                        Repeater {
                            model: tela.compra ? [
                                ["Emissão", tela.compra.emissao, ""],
                                ["Fornecedor", tela.compra.fornecedor, ""],
                                ["CNPJ", tela.compra.fornecedorDocumento, "doc"],
                                ["Cidade", tela.compra.fornecedorCidade, ""],
                                ["Série", tela.compra.serie, ""],
                                ["Natureza", tela.compra.natureza, ""],
                                ["Produtos", tela.compra.totalProdutos, "R$"],
                                ["Frete", tela.compra.frete, "R$"],
                                ["IPI", tela.compra.ipi, "R$"],
                                ["ICMS-ST", tela.compra.icmsSt, "R$"],
                                ["Desconto", tela.compra.desconto, "R$"],
                                ["Outras despesas", tela.compra.outras, "R$"],
                                ["Total", tela.compra.total, "R$"]
                            ].filter(l => l[1] && (l[1] !== "0,00" || l[0] === "Total"))
                             .map(l => [l[0], l[2] === "R$" ? "R$ " + Tema.valor(l[1]) : l[2] === "doc" ? Tema.sigilo(l[1]) : l[1]]) : []
                            delegate: RowLayout {
                                id: dado
                                required property var modelData
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                Layout.minimumHeight: Tema.medida.rotuloValor
                                Text {
                                    textFormat: Text.PlainText
                                    text: dado.modelData[0]
                                    color: Tema.tintaSuave
                                    font: Tema.letra.corpo
                                    wrapMode: Text.Wrap
                                    Layout.preferredWidth: Tema.medida.folgaLinha * 5
                                }
                                Text {
                                    text: dado.modelData[1]
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font: dado.modelData[0] === "Total" ? Tema.letra.tituloCartao : Tema.letra.corpo
                                    horizontalAlignment: Text.AlignRight
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                }
                            }
                        }
                        TextEdit {
                            visible: text !== ""
                            readOnly: true
                            selectByMouse: true
                            text: (tela.compra?.chave || "").replace(/([A-Za-z0-9]{4})(?=[A-Za-z0-9])/g, "$1 ")
                            textFormat: TextEdit.PlainText
                            color: Tema.tintaSuave
                            font: Tema.letra.apoio
                            wrapMode: TextEdit.Wrap
                            Layout.fillWidth: true
                        }
                        LinkAcao {
                            visible: !!tela.compra?.chave
                            text: "Copiar chave"
                            onClicked: {
                                chaveSemEspacos.selectAll()
                                chaveSemEspacos.copy()
                                chaveSemEspacos.deselect()
                                ServicosDaTela.avisar("Chave de acesso copiada.", "ok")
                            }
                        }
                    }

                }
                ColumnLayout {
                    spacing: Tema.medida.entreCartoes
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.alignment: Qt.AlignTop
                    Faixa {
                        preenchimento: tela.folga
                        titulo: "Pagamento"
                        espacamento: Tema.e1
                        Layout.fillWidth: true
                        Repeater {
                            model: tela.compra ? tela.compra.duplicatas : []
                            delegate: LinhaBase {
                                id: faixaDaLista
                                required property var modelData
                                required property int index
                                ordemDaLinha: index
                                recebeTrave: false
                                nomeDaLinha: Tema.sigiloTexto(modelData)
                                Layout.fillWidth: true
                                Text {
                                    text: faixaDaLista.nomeDaLinha
                                    textFormat: Text.PlainText
                                    color: faixaDaLista.corDoTexto
                                    font: Tema.letra.corpo
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                            }
                        }
                        Repeater {
                            id: datasPendentes
                            model: tela.rascunho ? (tela.compra.semVencimento || []) : []
                            delegate: Campo {
                                id: dataParcela
                                required property int modelData
                                rotulo: "Vencimento da parcela " + (modelData + 1)
                                dica: "dd/mm/aaaa"
                                maximo: 10
                                texto: tela.vencimentos[modelData] || ""
                                Layout.fillWidth: true
                                onEditado: {
                                    const datas = tela.compra.duplicatas.map((_, i) => tela.vencimentos[i] || "")
                                    datas[modelData] = texto
                                    tela.vencimentos = datas
                                    tela.editarConferencia()
                                }
                            }
                        }
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            visible: tela.rascunho && !!tela.compra.parcelasDivergentes
                            text: tela.avisoDasParcelas()
                            Layout.fillWidth: true
                        }
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            visible: !!tela.compra && tela.compra.duplicatas.length === 0
                            text: "A nota não traz parcelas. Se for a prazo, lance no Financeiro (A pagar)."
                            font.pixelSize: Tema.letra.apoio.pixelSize
                            Layout.fillWidth: true
                        }
                        Marcar {
                            id: gerarPagar
                            visible: !!tela.compra && tela.compra.duplicatas.length > 0 && tela.rascunho
                            text: "Lançar as parcelas no A pagar"
                            Layout.fillWidth: true
                            onToggled: tela.gravar(-1, {})
                        }
                        RowLayout {
                            visible: !!tela.compra && tela.compra.parcelasPagar > 0
                            Layout.fillWidth: true
                            Nota {
                                text: tela.compra ? tela.compra.parcelasPagar + (tela.compra.parcelasPagar === 1 ? " parcela" : " parcelas") + " no A pagar" : ""
                                font.pixelSize: Tema.letra.apoio.pixelSize
                                Layout.fillWidth: true
                            }
                            Botao {
                                text: "Ver no A pagar"
                                tipo: "discreto"
                                onClicked: ServicosDaTela.abrir("TelaFinanceiro", { secao: "pagar", comDestino: true })
                            }
                        }
                    }

                    Faixa {
                        preenchimento: tela.folga
                        titulo: "Observações"
                        Layout.fillWidth: true
                        AreaTexto {
                            id: observacoes
                            entrada.readOnly: !tela.rascunho
                            corretor: "compra_lancar"
                            valorEnviado: d => d.observacoes
                            dica: "Ex.: faltou 1 jogo de pastilha, fornecedor vai mandar"
                            Layout.fillWidth: true
                            onEditado: if (tela.rascunho) tela.editarConferencia()
                        }
                        LinkAcao {
                            visible: tela.rascunho
                            text: "Guardar observação"
                            enabled: tela.rascunho && tela.observacaoFalta()
                            onClicked: if (tela.gravar(-1, {})) ServicosDaTela.avisar("Observação guardada.", "ok")
                        }
                    }
                    Faixa {
                        titulo: "Histórico"
                        preenchimento: tela.folga
                        espacamento: 0
                        Layout.fillWidth: true
                        Nota { visible: !historico.count; text: "Nada registrado ainda." }
                        Repeater {
                            id: historico
                            model: tela.compra?.historico || []
                            delegate: LinhaBase {
                                id: evento
                                required property var modelData
                                required property int index
                                ordemDaLinha: index
                                recebeTrave: false
                                Layout.fillWidth: true
                                nomeDaLinha: [quando.text, oQue.text, detalhes.text].filter(Boolean).join(", ")
                                ColumnLayout {
                                    spacing: Tema.e1
                                    Layout.fillWidth: true
                                    Text {
                                        id: quando
                                        text: Qt.formatDateTime(new Date(evento.modelData.quando), "dd/MM/yyyy 'às' HH:mm")
                                              + " · " + (evento.modelData.usuario || "alguém")
                                        textFormat: Text.PlainText
                                        font: Tema.letra.apoio
                                        color: evento.corDoApoio
                                        wrapMode: Text.Wrap
                                        Layout.fillWidth: true
                                    }
                                    Text {
                                        id: oQue
                                        text: Tema.sigiloTexto(evento.modelData.descricao || "")
                                        textFormat: Text.PlainText
                                        font: Tema.letra.rotulo
                                        color: evento.corDoTexto
                                        wrapMode: Text.Wrap
                                        Layout.fillWidth: true
                                    }
                                    Nota {
                                        id: detalhes
                                        text: (evento.modelData.detalhes || []).map(d => Tema.sigiloTexto(d)).join("\n")
                                        visible: text !== ""
                                        font: Tema.letra.apoio
                                        color: evento.corDoApoio
                                        wrapMode: Text.Wrap
                                        Layout.fillWidth: true
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        GridLayout {
            visible: !!tela.compra && tela.parte === "itens"
            columns: Tema.estreito ? 1 : 2
            columnSpacing: Tema.e4
            rowSpacing: 0
            Layout.fillWidth: true
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Tema.e1
                RowLayout {
                    spacing: Tema.e3
                    Layout.fillWidth: true
                    Text { text: "Total da nota"; color: Tema.tinta; font: Tema.letra.corpo }
                    Text {
                        objectName: "totalDaNota"
                        textFormat: Text.PlainText
                        text: tela.compra ? "R$ " + Tema.valor(tela.compra.total) : ""
                        color: Tema.tinta
                        font: Tema.letra.numero
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                }
                Nota {
                    visible: tela.rascunho
                    text: !tela.compra ? "" : [
                        (tela.compra.itens.length - (tela.compra.pendentes || 0) - (tela.compra.novas || 0) - (tela.compra.ignorados || 0)) + " ligados a peças",
                        (tela.compra.novas || 0) + " novas", (tela.compra.ignorados || 0) + " fora do estoque"].join(" · ")
                    font: Tema.letra.apoio
                    Layout.fillWidth: true
                }
            }
            LinkAcao {
                visible: tela.rascunho && !!tela.compra && tela.compra.pendentes > 0
                text: "Conferir pendências (" + (tela.compra ? tela.compra.pendentes : 0) + ")"
                // T038 (D22): o assistente abre filtrado por esta nota.
                onClicked: ServicosDaTela.abrir("TelaPendenciasXml", { chaveNfe: (tela.compra && tela.compra.chave) || "" })
            }
            LinkAcao {
                visible: !tela.rascunho && tela.compra?.parcelasPagar > 0
                text: "Ver no A pagar"
                onClicked: ServicosDaTela.abrir("TelaFinanceiro", { secao: "pagar", comDestino: true })
            }
        }
    }

    // Auxiliar invisível para copiar os 44 dígitos puros (sem espaços) para colar no portal da NF-e.
    TextEdit {
        id: chaveSemEspacos
        x: -1000
        y: -1000
        width: 1
        height: 1
        opacity: 0
        readOnly: true
        text: tela.compra ? tela.compra.chave : ""
    }

    EscolherPeca {
        id: escolher
        onEscolhida: (produtoId) => tela.gravar(tela.itemEscolhendo, { acao: "ligar", produtoId: produtoId })
    }

    Painel {
        id: perguntaFornecedor
        objectName: "perguntaFornecedor"
        readonly property color tintaDaPergunta: noVao ? Tema.tintaDoAbismo : Tema.tintaNo(Tema.superficie(cor))
        titulo: "É o mesmo fornecedor?"
        tamanhoTitulo: 26
        width: Math.min(Tema.medida.janelinhaLista, Tema.largura - 24)
        onOpened: {
            fichas.contentY = 0
            focarNaSeta()
        }
        contentItem: ColumnLayout {
            spacing: Tema.e4
            MioloDaJanelinha {
                id: fichas
                espacoDoMiolo: Tema.e4
                Text {
                    text: "Na nota, " + (tela.compra?.fornecedor || "") + " · " + Tema.sigilo(tela.compra?.fornecedorDocumento || "")
                    textFormat: Text.PlainText
                    color: perguntaFornecedor.tintaDaPergunta
                    font: Tema.letra.corpo
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
                Repeater {
                    model: tela.compra?.fornecedoresPossiveis || []
                    delegate: RowLayout {
                        id: opcao
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: Tema.e3
                        ColumnLayout {
                            spacing: Tema.e1
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            Text {
                                text: opcao.modelData.nome
                                textFormat: Text.PlainText
                                color: perguntaFornecedor.tintaDaPergunta
                                font: Tema.letra.tituloCartao
                                wrapMode: Text.Wrap
                                Layout.fillWidth: true
                            }
                            Text {
                                readonly property var f: opcao.modelData
                                text: [f.cidade, Tema.sigilo(f.telefone || ""),
                                       f.pecas + (f.pecas === 1 ? " peça com código" : " peças com código")].filter(Boolean).join(" · ")
                                textFormat: Text.PlainText
                                color: perguntaFornecedor.tintaDaPergunta
                                font: Tema.letra.corpo
                                wrapMode: Text.Wrap
                                Layout.fillWidth: true
                            }
                        }
                        Botao {
                            text: "É este"
                            onClicked: tela.responderFornecedor(opcao.modelData.id)
                            onActiveFocusChanged: if (activeFocus) {
                                const y = opcao.mapToItem(fichas.contentItem, 0, 0).y
                                if (y < fichas.contentY)
                                    fichas.contentY = y
                                else if (y + opcao.height > fichas.contentY + fichas.height)
                                    fichas.contentY = y + opcao.height - fichas.height
                            }
                        }
                    }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: Tema.e3
                Text {
                    text: "Se lançar sem escolher, a nota fica com outro fornecedor."
                    color: perguntaFornecedor.tintaDaPergunta
                    font: Tema.letra.corpo
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
                Botao {
                    text: "É outro"
                    tipo: "secundario"
                    onClicked: tela.responderFornecedor("")
                }
            }
        }
    }

    // D7 (provisória, até o PEND-15): conferência humana do gerente no portal.
    Painel {
        id: conferencia
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Conferência no portal da NF-e"
        tamanhoTitulo: 28
        property string situacao: "autorizada"
        readonly property bool bloqueia: situacao !== "autorizada"
        // Parecer 73, N-6: a senha devolvida ao campo depois de um erro de protocolo ou de data não fica guardada
        // na janelinha fechada.
        onClosed: senhaConferencia.texto = ""
        width: Math.min(520, Tema.largura - 24)
        // T023 (parecer 116, M-3): os gerentes para escolher (só quando o núcleo pede o nome).
        property var gerentes: []
        contentItem: ColumnLayout {
            spacing: 14
            Nota {
                text: "Consulte esta chave no portal da NF-e e registre o que ele mostra. É uma conferência humana do gerente, não uma prova automática da SEFAZ."
                font.pixelSize: 15
                Layout.fillWidth: true
            }
            ColumnLayout {
                spacing: 4
                Layout.fillWidth: true
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    Rotulo { text: "Chave de acesso"; color: Tema.apagadoNo(palette.window); Layout.fillWidth: true }
                    Botao {
                        visible: !!tela.compra && tela.compra.chave !== ""
                        text: "Copiar chave"
                        tipo: "secundario"
                        onClicked: {
                            chaveSemEspacos.selectAll()
                            chaveSemEspacos.copy()
                            chaveSemEspacos.deselect()
                            ServicosDaTela.avisar("Chave de acesso copiada.", "ok")
                            if (!conferencia.bloqueia)
                                protocoloConferido.focar()
                        }
                    }
                }
                // Quebra a linha no celular; dá para selecionar e copiar.
                TextEdit {
                    id: chaveConferencia
                    text: tela.compra ? tela.compra.chave.replace(/([A-Za-z0-9]{4})(?=[A-Za-z0-9])/g, "$1 ") : ""
                    readOnly: true
                    selectByMouse: true
                    color: Tema.tintaNo(palette.window)
                    font.family: Tema.texto
                    font.pixelSize: 16
                    wrapMode: TextEdit.Wrap
                    Layout.fillWidth: true
                }
            }
            Pilulas {
                nome: "Situação da nota"
                modelo: [{ id: "autorizada", nome: "Autorizada" }, { id: "rejeitada", nome: "Rejeitada" },
                         { id: "cancelada", nome: "Cancelada" }, { id: "denegada", nome: "Denegada" }]
                atual: conferencia.situacao
                pequenas: true
                onEscolhido: id => conferencia.situacao = id
                Layout.fillWidth: true
            }
            Campo {
                id: protocoloConferido
                visible: !conferencia.bloqueia
                rotulo: "Protocolo de autorização"
                numerico: true
                maximo: 20
                Layout.fillWidth: true
                onConfirmado: quandoConferido.focar()
            }
            Nota {
                visible: conferencia.bloqueia
                text: "A nota ficará bloqueada: não poderá entrar no estoque nem no financeiro."
                color: Tema.vermelhoNo(palette.window)
                font.pixelSize: 15
                Layout.fillWidth: true
            }
            Campo {
                id: quandoConferido
                rotulo: "Data e hora da conferência"
                dica: "dd/mm/aaaa hh:mm"
                maximo: 16
                Layout.fillWidth: true
                onConfirmado: senhaConferencia.focar()
            }
            Selecao {
                id: escolhaDoGerenteConferencia
                objectName: "gerenteEscolhido"
                visible: conferencia.gerentes.length > 0
                rotulo: "Seu nome"
                modelo: conferencia.gerentes.map(g => g.nome)
                Layout.fillWidth: true
            }
            Campo {
                id: senhaConferencia
                rotulo: "Senha do gerente"
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: tela.registrarConferencia()
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao {
                    text: conferencia.bloqueia ? "Registrar e bloquear" : "Registrar"
                    icone: conferencia.bloqueia ? "" : "check"
                    tipo: conferencia.bloqueia ? "perigo" : "principal"
                    onClicked: tela.registrarConferencia()
                }
            }
        }
    }

    Painel {
        id: caixaEstorno
        property alias erro: motivoEstorno.erro
        readonly property var guardaDoPainel: guardaEstorno
        RascunhoDaTela {
            id: guardaEstorno
            janelinhaVinculada: caixaEstorno
            comando: "compra_estornar"
            ondeDescarta: "Estornar compra"
            camposDoPainel: () => ({id: tela.compraId, motivo: motivoEstorno.texto})
            temOQueGuardar: () => motivoEstorno.texto.trim() !== ""
        }
        voltarUmPasso: () => guardaEstorno.sairDoPainel()
        onAboutToHide: if (!ServicosDaTela.fechandoParaGuia) guardaEstorno.pararCampos()
        property var encomendas: []
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Estornar a compra?"
        width: Math.min(Tema.medida.janelinha, Tema.largura - 2 * Tema.e3)
        contentItem: ColumnLayout {
            enabled: !guardaEstorno.desativadoId
            spacing: Tema.medida.entreNumeros
            Nota {
                text: tela.compra?.entraNoEstoque === false
                      ? (tela.compra.parcelasEstorno === 0
                         ? "A compra será estornada sem alterar o estoque ou o A pagar."
                         : "Esta compra não pôs peças no estoque: saem só as contas a pagar dela.")
                      : "As peças desta nota saem do estoque. O custo e os preços não voltam ao que eram."
                Layout.fillWidth: true
            }
            Nota {
                visible: text !== ""
                text: {
                    const n = caixaEstorno.encomendas.length, p = tela.compra?.parcelasPagar || 0
                    return [p > 0 ? p + (p === 1 ? " parcela sai" : " parcelas saem") + " do A pagar." : "",
                            n === 1 ? "A encomenda " + caixaEstorno.encomendas[0].numero + " volta a esperar."
                                  : n > 1 ? n + " encomendas voltam a esperar." : ""].filter(Boolean).join("\n")
                }
                Layout.fillWidth: true
            }
            // O que conferir antes: a nota lançada em dois caixas, a remessa que ficou sem as peças por causa desta.
            Text {
                objectName: "avisoDoEstorno"
                visible: text !== ""
                text: tela.compra?.avisoEstorno || ""
                textFormat: Text.PlainText
                color: Tema.tintaNo(palette.window)
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: 15
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Campo {
                id: motivoEstorno
                corretor: "compra_estornar"
                valorEnviado: d => d.motivo
                rotulo: "Motivo"
                dica: "Ex.: nota devolvida ao fornecedor"
                maximo: 120
                Layout.fillWidth: true
                onConfirmado: botaoEstornar.clicked()
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                Botao {
                    id: botaoEstornar
                    text: "Estornar"
                    tipo: "perigo"
                    onClicked: {
                        const dados = guardaEstorno.pedido(guardaEstorno.camposDoPainel())
                        if (!dados) return
                        ServicosDaTela.chamarGerente("compra_estornar", dados, r => {
                            if (r.ok) {
                                tela.compra = r.dados
                                guardaEstorno.operacaoFeita()
                                caixaEstorno.close()
                                ServicosDaTela.avisar("Compra estornada.", "ok")
                            } else {
                                motivoEstorno.erro = r.erro
                                // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                                ServicosDaTela.oferecerReferencia(r, caixaEstorno)
                            }
                        })
                    }
                }
            }
        }
        onOpened: motivoEstorno.focar()
    }

    onCompraChanged: {
        if (!compra)
            return
        if (compra.situacao !== "rascunho") {
            itemAberto = -1
            quantidades = ({})
            vencimentos = []
            Qt.callLater(() => ServicosDaTela.rolarSuave(lista, lista.originY))
        }
        if (!freteExtra.entrada.activeFocus)
            freteExtra.texto = compra.freteExtra
        atualizar.checked = compra.atualizarPrecos
        gerarPagar.checked = compra.gerarPagar
        if (observacoes.texto === "")
            observacoes.texto = compra.observacoes
    }

    Component.onCompleted: {
        carregar()
        Qt.callLater(() => {
            lista.currentIndex = itemAberto >= 0 ? itemAberto : lista.count ? 0 : -1
            lista.mostrarPendencia()
            if (!retratoDoRascunho && itemAberto < 0)
                ServicosDaTela.rolarSuave(lista, lista.originY)
        })
    }
    StackView.onActivated: {
        if (ServicosDaTela.retornandoDeF11)
            return
        const primeira = primeiraAtivacao
        if (primeiraAtivacao)
            primeiraAtivacao = false
        else if (compra)
            carregar()
        if (abrirConferenciaAoAbrir) {
            abrirConferenciaAoAbrir = false
            if (compra && compra.situacao === "rascunho" && compra.autorizacao === "aguardando") {
                Qt.callLater(() => tela.abrirConferencia())
                return
            }
        }
        if (primeira && perguntarFornecedor)
            Qt.callLater(() => {
                if (tela.StackView.status === StackView.Active && tela.perguntarFornecedor && !ServicosDaTela.temJanelinhaAberta) {
                    conferirFornecedor.forceActiveFocus()
                    perguntaFornecedor.open()
                }
            })
        if (parte === "nota")
            rolagemDoResumo.forceActiveFocus()
        else
            lista.forceActiveFocus()
    }
}
