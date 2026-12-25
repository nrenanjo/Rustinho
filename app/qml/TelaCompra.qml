import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Uma compra: conferir os itens da nota e lançar no estoque.
FocusScope {
    id: tela
    property string parte: "itens"
    readonly property var janela: ApplicationWindow.window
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

    // A nota lida de novo (na volta de outra tela, com a peça apagada) mostra o que está gravado, menos o frete e as
    // opções que a pessoa mudou e a nota ainda não recebeu: esses continuam na tela.
    function trocarCompra(dados) {
        const frete = rascunho && freteMudou() ? freteExtra.texto : null
        const precos = rascunho && atualizar.checked !== compra.atualizarPrecos ? atualizar.checked : null
        const parcelas = rascunho && gerarPagar.checked !== compra.gerarPagar ? gerarPagar.checked : null
        compra = dados
        devolverRecusadas()
        if (!rascunho)
            return
        if (frete !== null)
            freteExtra.texto = frete
        if (precos !== null)
            atualizar.checked = precos
        if (parcelas !== null)
            gerarPagar.checked = parcelas
    }

    function carregar() {
        chaveLancar = Api.novaChave()
        const r = Api.chamar("compra_abrir", { id: compraId })
        if (r.ok) {
            trocarCompra(r.dados)
            if (rascunho && !comparacao.base)
                comparacao.fixar(dadosDaConferencia())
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
            janela.avisar(r.erro, "erro")
            janela.voltar()
        }
    }

    function coletarRetrato() {
        return {
            compraId: compraId,
            baseConferencia: comparacao.base,
            parte: parte,
            freteExtra: freteExtra.texto,
            atualizarPrecos: atualizar.checked,
            observacoes: observacoes.texto,
            gerarPagar: gerarPagar.checked,
            quantidades: quantidades,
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
        if (typeof est.freteExtra === "string")
            freteExtra.texto = est.freteExtra
        if (typeof est.atualizarPrecos === "boolean")
            atualizar.checked = est.atualizarPrecos
        if (typeof est.observacoes === "string")
            observacoes.texto = est.observacoes
        if (typeof est.gerarPagar === "boolean")
            gerarPagar.checked = est.gerarPagar
        if (rascunho && est.quantidades && typeof est.quantidades === "object") {
            const q = {}
            for (const it of compra.itens)
                if (typeof est.quantidades[it.id] === "string" && !quantidadeEmBranco(est.quantidades[it.id])
                        && est.quantidades[it.id] !== it.fator)
                    q[it.id] = est.quantidades[it.id]
            quantidades = q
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
        if (r.ok && r.dados) {
            rascunhoId = r.dados.id || rascunhoId
            rascunhoStatus = "Guardado às " + (r.dados.guardadoHora || "")
            rascunhoFalhou = false
        } else {
            rascunhoStatus = "Não foi possível guardar"
            rascunhoFalhou = true
        }
        return r.ok && !!r.dados
    }

    function concluirRascunho() {
        timerRascunhoCompra.stop()
        if (trabalhoDesativadoId !== "") {
            janela.chamarGerente("trabalho_gerente_concluir", {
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

    Timer {
        id: timerRascunhoCompra
        interval: 600
        // Na conferência do gerente, a pausa só confere: gravar aqui levaria para a nota o que ainda está sendo digitado.
        onTriggered: {
            if (tela.trabalhoDesativadoId !== "")
                tela.conferirPerdaDoGerente()
            else
                tela.guardarRascunhoAgora()
        }
    }

    // Monta o que a tela decidiu, com uma mudança opcional num item.
    function entrada(indice, mudanca) {
        const itens = compra.itens.map((it, i) => {
            const base = { id: it.id, acao: it.acao, produtoId: it.peca ? it.peca.id : "",
                           fator: quantidades[it.id] ?? it.fator, baixarPreco: it.peca ? it.peca.baixarPreco : false }
            return i === indice ? Object.assign(base, mudanca) : base
        })
        return {
            id: compra.id,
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
        if (r.campo === "pecaApagada") {
            const atual = Api.chamar("compra_abrir", { id: compra.id })
            if (atual.ok) {
                trocarCompra(atual.dados)
                const i = compra.itens.findIndex(it => it.acao === ""
                    && it.motivoPendencia.indexOf("foi apagada") >= 0)
                if (i >= 0)
                    Qt.callLater(() => lista.positionViewAtIndex(i, ListView.Contain))
                janela.avisar(r.erro, "erro")
            } else {
                janela.avisar("A peça foi apagada. Feche e abra esta compra para escolher outra.", "erro")
            }
            return
        }
        if (r.campo === "freteExtra")
            freteExtra.erro = r.erro
        if (janela.ehReferenciaInconsistente(r) && referenciaOferecida && !explicita) {
            janela.avisar(r.erro, "erro")
            return
        }
        if (janela.ehReferenciaInconsistente(r))
            referenciaOferecida = true
        // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
        if (!janela.oferecerReferencia(r, null))
            janela.avisar(r.erro, "erro")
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

    function lancar() {
        if (!rascunho)
            return
        // PEND-09 / D7: sem a autorização comprovada, não lança.
        if (!compra.podeLancar) {
            janela.avisar(compra.motivoBloqueio, "erro")
            return
        }
        if (compra.pendentes > 0) {
            janela.avisar("Decida o que fazer com " + (compra.pendentes === 1 ? "o item marcado" : "os " + compra.pendentes + " itens marcados") + " em rosa.", "erro")
            const i = compra.itens.findIndex(it => it.acao === "")
            if (i >= 0) {
                if (janela && typeof janela.rolarAteIndice === "function")
                    janela.rolarAteIndice(lista, i, ListView.Contain)
                else
                    lista.positionViewAtIndex(i, ListView.Contain)
            }
            return
        }
        const mudaram = levarQuantidades()
        if (!mudaram)
            return
        const partes = []
        const entram = compra.itens.length - compra.ignorados
        partes.push(entram + (entram === 1 ? " item entra" : " itens entram") + " no estoque")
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
        janela.confirmar("Lançar a NF " + compra.numero + "?", partes.join("; ") + ".", "Lançar no estoque", () => {
            // 0915-N / D-09: se a compra muda o preço de venda de uma peça
            // cadastrada, pede a senha do gerente (com estes dados).
            janela.chamarGerente("compra_lancar", entrada(-1, {}), r => {
                if (r.ok) {
                    tela.concluirRascunho()
                    compra = r.dados.compra
                    const s = r.dados.resumo
                    janela.avisar("Compra lançada: " + s.itensEstoque + " itens no estoque"
                                  + (s.pecasNovas > 0 ? ", " + s.pecasNovas + " peças novas" : "")
                                  + (s.precosAtualizados > 0 ? ", " + s.precosAtualizados + " preços atualizados" : "")
                                  + (s.parcelasPagar > 0 ? ", " + s.parcelasPagar + (s.parcelasPagar === 1 ? " parcela" : " parcelas") + " no A pagar" : "") + ".", "ok")
                } else {
                    mostrarErro(r, true)
                }
            }, chaveLancar)
        })
    }

    onCompraIdChanged: { if (conferencia) conferencia.cancelarAperto() }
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
                janela.avisar(conferencia.situacao === "autorizada" ? "Conferência registrada. A compra já pode ser lançada."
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
            } else if (janela.ehReferenciaInconsistente(r)) {
                // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                // M-7 da revisão: a senha do gerente não fica guardada na janelinha durante a guia (na volta, pede de
                // novo).
                senhaConferencia.texto = ""
                // S-1 da 2ª re-revisão: a janelinha da conferência não tem onde mostrar o erro; o motivo vai na oferta.
                if (!janela.oferecerReferencia(r, conferencia, undefined, true))
                    janela.avisar(r.erro, "erro")
            } else {
                janela.avisar(r.erro, "erro")
            }
        })
    }

    function estornar() {
        motivoEstorno.texto = ""
        motivoEstorno.erro = ""
        caixaEstorno.open()
    }

    function descartar() {
        const temProvisorias = !!compra && (compra.temProvisoriasDescartaveis === true
                || (compra.temProvisoriasDescartaveis === undefined
                    && (compra.itens || []).some(it => it.achadoPor === "importacao")))
        const detalhe = temProvisorias
                ? "Nada foi para o estoque ainda. Peças provisórias criadas só por esta importação (sem uso ou edição) também serão removidas. Você pode importar o XML de novo depois."
                : "Nada foi para o estoque ainda. Você pode importar o XML de novo depois."
        janela.confirmar("Descartar esta importação?", detalhe,
                         "Descartar", () => {
            const r = Api.chamar("compra_descartar", { id: compra.id })
            if (r.ok) {
                tela.concluirRascunho()
                janela.avisar("Importação descartada.", "ok")
                janela.voltar()
            } else {
                janela.avisar(r.erro, "erro")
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
            janela.confirmarSaidaTrabalhoDesativado(desc, () => janela.voltar(), perdas.length > 0,
                perdas.concat("O que já foi gravado continua na nota, em Compras.").join(" "))
        } else if (rascunho && alterado) {
            ServicosDaTela.confirmarDescarteOuAnotar("Descartar alterações da conferência?", textoDoDescarte(),
                () => tela.descartarRascunho(() => janela.voltar()),
                () => tela.guardarRascunhoAgora(true))
        } else {
            janela.voltar()
        }
    }

    function primeiraPalavra(texto) {
        const p = (texto || "").split(" ").filter(x => x.length > 2)
        return p.length > 0 ? p[0].toLowerCase() : ""
    }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && tela.rascunho
        onActivated: tela.lancar()
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.margem
        anchors.topMargin: Tema.margem - 12
        anchors.bottomMargin: 0
        spacing: 12

        Cabecalho {
            sensivel: true
            titulo: tela.compra ? "NF " + tela.compra.numero + " · " + tela.compra.fornecedor : ""
            subtitulo: {
                if (!tela.compra)
                    return ""
                const c = tela.compra
                let s = "Emitida em " + c.emissao + " · " + c.itens.length + (c.itens.length === 1 ? " item" : " itens") + " · R$ " + Tema.valor(c.total)
                if (c.situacao === "lancada")
                    s += " · lançada" + (c.lancadaPor ? " por " + c.lancadaPor : "") + " em " + Qt.formatDateTime(new Date(c.lancadaEm), "dd/MM/yyyy 'às' HH:mm")
                else if (c.situacao === "estornada")
                    s += " · estornada"
                return s
            }
            Layout.fillWidth: true
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.rascunho && tela.rascunhoStatus !== ""
                text: tela.rascunhoStatus
                color: tela.rascunhoFalhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: 6
            }
            Botao {
                visible: tela.rascunho
                text: "Descartar"
                tipo: "discreto"
                onClicked: tela.descartar()
            }
            Botao {
                visible: !!tela.compra && tela.compra.situacao === "lancada"
                text: "Estornar"
                tipo: "discreto"
                onClicked: tela.estornar()
            }
            Botao {
                visible: !!tela.compra && tela.compra.situacao === "lancada"
                text: "Etiquetas"
                icone: "impressora"
                tipo: "secundario"
                onClicked: tela.janela.abrir("TelaEtiquetas", { compraId: tela.compraId })
            }
            Botao {
                visible: tela.rascunho
                text: "Lançar no estoque"
                icone: "check"
                atalho: "F2"
                onClicked: tela.lancar()
            }
        }

        // Celular: uma parte de cada vez, escolhida nas pílulas.
        Pilulas {
            nome: "O que mostrar"
            visible: Tema.estreito && (true)
            modelo: [{ id: "itens", nome: "Itens" }, { id: "nota", nome: "Nota e custos" }]
            atual: tela.parte
            onEscolhido: id => {
                tela.parte = id
            }
        }

        RowLayout {
            spacing: 18
            Layout.fillWidth: true
            Layout.fillHeight: true

            // Itens
            ListView {
                ArrastoLista {}
                visible: !Tema.estreito || tela.parte === "itens"
                id: lista
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 8
                model: tela.compra ? tela.compra.itens : []
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                onMovementStarted: tela.listaRolada = true
                header: Item {
                    width: lista.width
                    height: (avisoTopo.visible ? avisoTopo.height + 10 : 0) + (avisoConferencia.visible ? avisoConferencia.height + 10 : 0)
                    onHeightChanged: if (!tela.listaRolada) Qt.callLater(() => lista.positionViewAtBeginning())
                    // PEND-09: assinatura do emitente e autorização da SEFAZ (uma faixa só).
                    SuperficieCartao {
                        id: avisoConferencia
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: !!tela.compra && (tela.compra.assinaturaTexto !== "" || tela.compra.autorizacaoTexto !== "")
                        y: avisoTopo.visible ? avisoTopo.height + 10 : 0
                        width: parent.width
                        height: faixaNota.implicitHeight + 20
                        radius: Tema.raioCampo
                        readonly property bool aguardando: !!tela.compra && tela.compra.autorizacao === "aguardando"
                        readonly property bool negada: !!tela.compra && tela.compra.autorizacao === "negada"
                        GridLayout {
                            id: faixaNota
                            x: 14
                            y: 10
                            width: parent.width - 28
                            columns: Tema.estreito ? 1 : 2
                            columnSpacing: 12
                            rowSpacing: 8
                            ColumnLayout {
                                spacing: 2
                                Layout.fillWidth: true
                                Text {
                                    visible: text !== ""
                                    text: tela.compra ? tela.compra.assinaturaTexto : ""
                                    textFormat: Text.PlainText
                                    color: Tema.tintaSuave
                                    font.family: Tema.texto
                                    font.pixelSize: 14
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                                Text {
                                    visible: text !== ""
                                    text: tela.compra ? tela.compra.autorizacaoTexto : ""
                                    textFormat: Text.PlainText
                                    color: avisoConferencia.negada ? Tema.vermelho : Tema.tinta
                                    font.family: Tema.texto
                                    font.weight: avisoConferencia.aguardando || avisoConferencia.negada ? Font.DemiBold : Font.Normal
                                    font.pixelSize: 14
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                            }
                            Botao {
                                visible: tela.rascunho && avisoConferencia.aguardando
                                text: "Registrar conferência…"
                                tipo: "secundario"
                                onClicked: tela.abrirConferencia()
                            }
                        }
                    }
                    SuperficieCartao {
                        id: avisoTopo
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: !!tela.compra && (tela.compra.avisoDestinatario !== "" || tela.compra.situacao === "estornada")
                        width: parent.width
                        height: textoAviso.implicitHeight + 20
                        radius: Tema.raioCampo
                        readonly property bool soLembrete: !!tela.compra && tela.compra.situacao !== "estornada"
                                                           && tela.compra.avisoDestinatario.indexOf("Preencha") === 0
                        color: soLembrete ? Tema.cartao : Tema.cartaoDestaque
                        Text {
                            id: textoAviso
                            x: 14
                            y: 10
                            width: parent.width - 28
                            text: tela.compra ? (tela.compra.situacao === "estornada"
                                                 ? "Esta compra foi estornada: as peças saíram do estoque. O custo das peças não voltou ao valor de antes."
                                                 : tela.compra.avisoDestinatario) : ""
                            textFormat: Text.PlainText
                            color: avisoTopo.soLembrete ? Tema.tintaSuave : Tema.vermelho
                            font.family: Tema.texto
                            font.weight: Font.DemiBold
                            font.pixelSize: 15
                            wrapMode: Text.WordWrap
                        }
                    }
                }
                delegate: LinhaItemCompra {
                    required property var modelData
                    required property int index
                    width: lista.width
                    item: modelData
                    fatorDigitado: tela.quantidades[modelData.id]
                    editavel: tela.rascunho
                    precosFicam: !atualizar.checked
                    onEscolherPeca: {
                        tela.itemEscolhendo = index
                        escolher.abrirCom(modelData.descricao + "  ·  cód. " + modelData.codigoFornecedor, tela.primeiraPalavra(modelData.descricao))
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
                    onAbrirPeca: (produtoId) => tela.janela.abrir("TelaPeca", { produtoId: produtoId })
                }
            }

            // Resumo
            Flickable {
                ArrastoLista {}
                visible: !Tema.estreito || tela.parte === "nota"
                Layout.preferredWidth: Tema.estreito ? -1 : 380
                Layout.fillWidth: Tema.estreito
                Layout.fillHeight: true
                clip: true
                contentHeight: lado.implicitHeight + 20
                boundsBehavior: Flickable.StopAtBounds

                ColumnLayout {
                    id: lado
                    width: parent.width
                    spacing: 14

                    Faixa {
                        id: paraLancar
                        readonly property bool ehAviso: true
                        ProtecaoAviso { parent: paraLancar; visible: paraLancar.falta }
                        visible: tela.rascunho
                        // PEND-09: sem a autorização comprovada também falta algo.
                        readonly property bool falta: !!tela.compra && (tela.compra.pendentes > 0 || !tela.compra.podeLancar)
                        titulo: "Para lançar"
                        color: falta ? Tema.cartaoDestaque : Tema.cartao
                        corTitulo: falta ? Tema.vermelho : Tema.verdeEscuro
                        Layout.fillWidth: true
                        Text {
                            text: !tela.compra ? "" : tela.compra.pendentes > 0
                                  ? (tela.compra.pendentes === 1 ? "Falta decidir 1 item" : "Faltam decidir " + tela.compra.pendentes + " itens")
                                  : !tela.compra.podeLancar
                                    ? (tela.compra.autorizacao === "negada" ? "Não pode ser lançada" : "Falta a conferência da autorização")
                                    : "Tudo pronto"
                            textFormat: Text.PlainText
                            color: Tema.tinta
                            font.family: Tema.titulo
                            font.weight: Font.Bold
                            font.pixelSize: 26
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                        }
                        Nota {
                            text: !tela.compra ? "" : [
                                      (tela.compra.itens.length - tela.compra.pendentes - tela.compra.novas - tela.compra.ignorados) + " ligados a peças",
                                      tela.compra.novas + " novas", tela.compra.ignorados + " fora do estoque"].join(" · ")
                            font.pixelSize: 14
                            Layout.fillWidth: true
                        }
                        Nota {
                            visible: tela.rascunho && !!tela.compra && tela.compra.pendentes > 0 && tela.compra.autorizacao === "aguardando"
                            text: "Também falta conferir a autorização da nota no portal da NF-e."
                            color: Tema.vermelho
                            font.pixelSize: 14
                            Layout.fillWidth: true
                        }
                        Botao {
                            visible: tela.rascunho && !!tela.compra && tela.compra.autorizacao === "aguardando"
                            text: "Conferir autorização…"
                            tipo: tela.compra && tela.compra.pendentes === 0 ? "principal" : "secundario"
                            onClicked: tela.abrirConferencia()
                        }
                        Botao {
                            visible: tela.rascunho && !!tela.compra && tela.compra.pendentes > 0
                            text: "Conferir pendências (" + (tela.compra ? tela.compra.pendentes : 0) + ")"
                            tipo: "secundario"
                            // T038 (D22): o assistente abre filtrado por esta nota.
                            onClicked: pendenciasXml.abrirPendencias(tela.compra ? tela.compra.chave : "")
                        }
                    }

                    Faixa {
                        titulo: "Custos"
                        Layout.fillWidth: true
                        Campo {
                            id: freteExtra
                            rotulo: "Frete pago à parte"
                            prefixo: "R$"
                            numerico: true
                            maximo: 14
                            dica: "Ex.: conhecimento da transportadora"
                            somenteLeitura: !tela.rascunho
                            Layout.fillWidth: true
                            onEditado: if (tela.rascunho) tela.editarConferencia()
                            onConfirmado: tela.gravar(-1, {})
                            onSaiu: if (tela.rascunho && tela.freteMudou()) tela.gravar(-1, {})
                        }
                        Nota {
                            text: "É dividido entre as peças pelo valor de cada uma, e entra no custo."
                            font.pixelSize: 13
                            Layout.fillWidth: true
                        }
                        Marcar {
                            id: atualizar
                            enabled: tela.rascunho
                            text: "Atualizar o preço de revenda pelo % de lucro de cada peça"
                            Layout.fillWidth: true
                            onToggled: tela.gravar(-1, {})
                        }
                        RowLayout {
                            // OLHO-1: o custo some com o título com o olho fechado.
                            visible: !Tema.oculto
                            Layout.fillWidth: true
                            Layout.topMargin: 4
                            Rotulo { text: "Custo das peças"; Layout.fillWidth: true }
                            Text {
                                text: tela.compra ? "R$ " + Tema.valor(tela.compra.custoTotal) : ""
                                textFormat: Text.PlainText
                                color: Tema.tinta
                                font.family: Tema.texto
                                font.weight: Font.Bold
                                font.pixelSize: 18
                            }
                        }
                    }

                    Faixa {
                        titulo: "Pagamento"
                        espacamento: 6
                        Layout.fillWidth: true
                        Repeater {
                            model: tela.compra ? tela.compra.duplicatas : []
                            delegate: Rectangle {
                                id: faixaDaLista
                                required property var modelData
                                Layout.fillWidth: true
                                required property int index
                                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                                readonly property bool par: (index + 1) % 2 === 0
                                color: Tema.faixa(faixaDaLista.par)
                                palette.window: Tema.superficie(color)
                                radius: Tema.raioCampo
                                implicitHeight: conteudoDaFaixa.implicitHeight + 8
                                implicitWidth: conteudoDaFaixa.implicitWidth + 16
                                Text {
                                    id: conteudoDaFaixa
                                    x: 8
                                    y: 4
                                    width: faixaDaLista.width - 16
                                    text: modelData
                                    textFormat: Text.PlainText
                                    color: Tema.tintaDaFaixa(faixaDaLista.par)
                                    font.family: Tema.texto
                                    font.pixelSize: 14
                                }
                            }
                        }
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            visible: !!tela.compra && tela.compra.duplicatas.length === 0
                            text: "A nota não traz parcelas. Se for a prazo, lance no Financeiro (A pagar)."
                            font.pixelSize: 13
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
                                font.pixelSize: 14
                                Layout.fillWidth: true
                            }
                            Botao {
                                text: "Ver"
                                tipo: "discreto"
                                onClicked: tela.janela.abrir("TelaFinanceiro", {})
                            }
                        }
                    }

                    Faixa {
                        titulo: "A nota"
                        espacamento: 6
                        Layout.fillWidth: true
                        Repeater {
                            model: tela.compra ? [
                                ["Fornecedor", tela.compra.fornecedor, ""],
                                ["CNPJ", tela.compra.fornecedorDocumento, "doc"],
                                ["Cidade", tela.compra.fornecedorCidade, ""],
                                ["Natureza", tela.compra.natureza, ""],
                                ["Produtos", tela.compra.totalProdutos, "R$"],
                                ["Frete", tela.compra.frete, "R$"],
                                ["IPI", tela.compra.ipi, "R$"],
                                ["ICMS-ST", tela.compra.icmsSt, "R$"],
                                ["Desconto", tela.compra.desconto, "R$"],
                                ["Total", tela.compra.total, "R$"]
                            ].filter(l => l[1] !== "" && l[1] !== "0,00")
                             .map(l => [l[0], l[2] === "R$" ? "R$ " + Tema.valor(l[1]) : l[2] === "doc" ? Tema.sigilo(l[1]) : l[1]]) : []
                            delegate: RowLayout {
                                required property var modelData
                                spacing: 10
                                Layout.fillWidth: true
                                Rotulo { text: modelData[0]; Layout.preferredWidth: 100 }
                                Text {
                                    text: modelData[1]
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font.family: Tema.texto
                                    font.pixelSize: 14
                                    font.weight: modelData[0] === "Total" ? Font.Bold : Font.Normal
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                            }
                        }
                        Text {
                            visible: !!tela.compra && tela.compra.chave !== ""
                            text: tela.compra ? tela.compra.chave.replace(/([A-Za-z0-9]{4})(?=[A-Za-z0-9])/g, "$1 ") : ""
                            textFormat: Text.PlainText
                            color: Tema.tintaSuave
                            font.family: Tema.texto
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                            Layout.topMargin: 4
                        }
                    }

                    Faixa {
                        titulo: "Observações"
                        Layout.fillWidth: true
                        AreaTexto {
                            id: observacoes
                            corretor: "compra_lancar"
                            valorEnviado: d => d.observacoes
                            dica: "Ex.: faltou 1 jogo de pastilha, fornecedor vai mandar"
                            Layout.fillWidth: true
                            onEditado: if (tela.rascunho) tela.editarConferencia()
                        }
                        Botao {
                            visible: tela.rascunho
                            text: "Guardar observação"
                            tipo: "secundario"
                            onClicked: if (tela.gravar(-1, {})) tela.janela.avisar("Observação guardada.", "ok")
                        }
                    }
                }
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

    ImportarCadastros {
        id: pendenciasXml
        onImportou: tela.carregar()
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
                    Rotulo { text: "Chave de acesso"; color: Tema.apagado; Layout.fillWidth: true }
                    Botao {
                        visible: !!tela.compra && tela.compra.chave !== ""
                        text: "Copiar chave"
                        tipo: "secundario"
                        onClicked: {
                            chaveSemEspacos.selectAll()
                            chaveSemEspacos.copy()
                            chaveSemEspacos.deselect()
                            tela.janela.avisar("Chave de acesso copiada.", "ok")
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
                    color: Tema.tinta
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
                color: Tema.vermelho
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
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Estornar a compra?"
        // Como antes (o padrão do Popup): fecha também com um clique fora.
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        width: Math.min(480, Tema.largura - 24)
        contentItem: ColumnLayout {
            spacing: 14
            Nota {
                text: "As peças desta nota saem do estoque. O custo e os preços não voltam ao que eram."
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
                        tela.janela.chamarGerente("compra_estornar", { id: tela.compra.id, motivo: motivoEstorno.texto }, r => {
                            if (r.ok) {
                                tela.compra = r.dados
                                caixaEstorno.close()
                                tela.janela.avisar("Compra estornada.", "ok")
                            } else {
                                motivoEstorno.erro = r.erro
                                // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                                tela.janela.oferecerReferencia(r, caixaEstorno)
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
            quantidades = ({})
            Qt.callLater(() => janela.rolarSuave(lista, lista.originY))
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
        // Os avisos do topo (CNPJ, assinatura e autorização) são o cabeçalho
        // da lista e ganham altura depois dos itens: com uma lista mais alta
        // que a tela (no celular, com os botões da decisão embaixo do texto,
        // PEND-17), ela abria rolada, com os avisos escondidos em cima. Na
        // primeira abertura, a lista começa do começo, com os avisos.
        Qt.callLater(() => janela.rolarSuave(lista, lista.originY))
    }
    StackView.onActivated: {
        if (janela && janela.retornandoDeF11)
            return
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
        lista.forceActiveFocus()
    }
}
