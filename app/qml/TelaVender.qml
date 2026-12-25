import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Templates as T
import QtQuick.Layouts
import rustinho

// Vender: leitor de código de barras ou busca, carrinho, cliente e receber.
FocusScope {
    id: tela
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Vender"
    // Celular: mostra a parte do cliente e total no lugar do carrinho.
    property bool verLateral: false
    readonly property var janela: ApplicationWindow.window
    // Orçamento a carregar ao abrir (vindo da tela de orçamentos).
    property string orcamentoId: ""
    // Encomenda a vender na entrega (vinda de Estoque › Encomendas).
    property string encomendaId: ""
    property string encomendaCarregada: ""
    // Ordem de serviço a entregar (vinda da Oficina).
    property string osId: ""
    property string osCarregada: ""
    property int osNumero: 0
    // FALHA-02: o caixa da OS (o número é por caixa).
    property string osCaixa: ""
    // Vale-troca que veio da troca (Trocas e devoluções → Trocar agora).
    property string valeId: ""
    property var valeTroca: null
    // Vales com saldo (aparecem no Receber).
    property var vales: []
    property int encomendaNumero: 0
    // 0915-M: o caixa da encomenda (o número pode repetir entre caixas sem rede).
    property string encomendaCaixa: ""
    property int encomendasNaVenda: 0

    property var carrinho: []        // [{produtoId, quantidade, preco, desconto}]
    // R2 (REC-1 / REC-2): retrato único da venda em andamento (carrinho, cliente, desconto).
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""
    property string inicioGerente: ""
    // Conferência do gerente: o que veio preenchido no pagamento e no orçamento abertos do rascunho. Abrir ou reabrir
    // a janelinha traz sempre isso, nunca o total cheio no lugar; a mudança do gerente se mede a partir daí.
    property var pagamentoDoRascunho: null
    property var orcamentoDoRascunho: null
    property string rascunhoId: ""
    // Persiste no retrato quando o carrinho vazio sai dos Rascunhos e é remontado.
    property string origemTrabalhoId: ""
    // A versão do carrinho guardado que esta tela viu; o núcleo recusa gravar por cima de outra.
    property string rascunhoResumo: ""
    property bool mudancaPendente: false
    property bool exigeConferencia: false
    property bool conferenciaAceita: false
    property string rascunhoStatus: ""
    property bool rascunhoFalhou: false
    // FALHA-04: chave da venda (e do orçamento) que está sendo montada; a
    // mesma em cada nova tentativa; nova quando começa outra (limparVenda).
    property string chaveVenda: Api.novaChave()
    property string chaveOrcamento: Api.novaChave()
    property var calculo: null
    property var resultados: []
    property var caixaEstado: null
    property string clienteId: ""
    property string clienteNome: ""
    property var clientesAchados: []
    property string orcamentoCarregado: ""
    property int itemAtual: -1
    property var formas: []
    property var ultimaVenda: null
    // 016 T076 (D-T076): com o caixa da loja toda, fora da gaveta, este computador vende no caixa aberto da gaveta.
    readonly property bool vendeNaGaveta: !!caixaEstado && !caixaEstado.aberto && !!caixaEstado.lojaToda
                                          && !caixaEstado.souGaveta
    readonly property string nomeDaGaveta: vendeNaGaveta && caixaEstado.gaveta ? caixaEstado.gaveta.nome : ""
    readonly property bool caixaAberto: !!caixaEstado && (caixaEstado.aberto || (vendeNaGaveta && !!caixaEstado.caixaDaLoja))
    // D-T076-P2: sem a abertura da gaveta recebida, não vende, e a tela diz por quê com calma.
    readonly property string motivoSemCaixa: vendeNaGaveta
        ? "O caixa da loja ainda não foi aberto no " + nomeDaGaveta + ". Assim que ele abrir lá e chegar aqui, este computador pode vender."
        : "Abra o caixa antes de vender."
    // VIS33-05 (7.2): janela baixa (1366 × 768, 1280 × 760): a coluna do
    // cliente e do total fica mais compacta, para o "Salvar como orçamento"
    // caber inteiro com peças no carrinho.
    readonly property bool compacta: !Tema.estreito && Tema.altura < 820
    // 016 T011 (D20): janela mais baixa ainda (1024 × 600): mais compacta, para o "Salvar como orçamento" caber
    // com o carrinho vazio; com peças, a coluna rola (nada fica fora de alcance).
    readonly property bool baixa: !Tema.estreito && Tema.altura < 680

    // ---------- Dados ----------

    function entrada(pagamentos) {
        const dados = {
            itens: carrinho,
            tabela: 1,
            clienteId: clienteId,
            clienteNome: clienteId ? "" : clienteNome,
            desconto: descontoTotal.texto,
            pagamentos: pagamentos || [],
            observacoes: "",
            orcamentoId: orcamentoCarregado,
            validadeDias: 0,
            parcelas: parseInt(campoParcelas.texto) || 1,
            primeiroVencimento: campoVencimento.texto,
            cheques: painelCheque.dados(),
            encomendaId: encomendaCarregada,
            osId: osCarregada,
            trabalhoId: trabalhoDesativadoId || rascunhoId,
            conferido: conferenciaAceita
        }
        // "" significaria "linha ausente": sem versão vista, o campo não vai.
        if ((trabalhoDesativadoId !== "" || rascunhoId !== "") && rascunhoResumo !== "")
            dados.resumoEsperado = rascunhoResumo
        return dados
    }

    function recalcular() {
        if (carrinho.length === 0) {
            calculo = null
            if ((rascunhoId !== "" || temRascunhoSignificativo()) && trabalhoDesativadoId === "" && !mudancaPendente)
                timerRascunhoVenda.restart()
            return
        }
        const r = Api.chamar("venda_calcular", entrada())
        if (r.ok)
            calculo = r.dados
        else
            janela.avisar(r.erro, "erro")
        if (!mudancaPendente)
            timerRascunhoVenda.restart()
    }

    // Ao abrir uma OS, encomenda ou orçamento já existe uma origem persistida.
    // O pagamento explícito ainda exige a gravação e a conferência da versão.
    // Parcelas e vencimento pertencem ao painel de pagamento (pagamentoEmEdicao): abrir o painel não muda a venda.
    RascunhoDaTela.ComparacaoDaFicha { id: origem }
    function dadosDaVenda() {
        return {carrinho: carrinho.map(i => Object.assign({}, i, {encomendar: !!i.encomendar})),
                clienteId: clienteId, cliente: campoCliente.texto, desconto: descontoTotal.texto}
    }
    readonly property bool igualAOrigem: !!origem.base && !origem.mudou(dadosDaVenda())

    function temRascunhoSignificativo() {
        return caixaOrcamento.opened && caixaOrcamento.alterado
               || receber.opened && receber.estaAlterado()
               || (origem.base !== null ? !igualAOrigem : carrinho.length > 0)
    }

    function coletarRetrato() {
        return {
            carrinho: carrinho,
            clienteId: clienteId,
            clienteNome: clienteNome,
            campoClienteTexto: campoCliente.texto,
            baseVenda: origem.base,
            orcamentoEmEdicao: caixaOrcamento.opened && caixaOrcamento.alterado
                               ? Object.assign(caixaOrcamento.dados(), {base: inicioOrcamento.base}) : null,
            // 019 volta 4: o pagamento em andamento (formas, vale, crediário e cheques) vai inteiro aos Rascunhos.
            pagamentoEmEdicao: receber.opened && receber.estaAlterado()
                               ? Object.assign(receber.dadosPagamento(),
                                               {base: inicioPagamento.base,
                                                total: receber.totalConferido}) : null,
            desconto: descontoTotal.texto,
            parcelas: campoParcelas.texto,
            primeiroVencimento: campoVencimento.texto,
            orcamentoCarregado: orcamentoCarregado,
            encomendaCarregada: encomendaCarregada,
            encomendaNumero: encomendaNumero,
            encomendaCaixa: encomendaCaixa,
            osCarregada: osCarregada,
            osNumero: osNumero,
            osCaixa: osCaixa,
            itemAtual: itemAtual,
            busca: busca.texto,
            chaveVenda: chaveVenda,
            chaveOrcamento: chaveOrcamento,
            origemTrabalhoId: origemTrabalhoId
        }
    }

    function restaurarRetrato(est) {
        if (!est || typeof est !== "object")
            return
        origem.fixar(est.baseVenda || null)
        carrinho = Array.isArray(est.carrinho) ? est.carrinho : []
        clienteId = est.clienteId || ""
        clienteNome = est.clienteNome || ""
        campoCliente.texto = est.campoClienteTexto ?? clienteNome
        if (campoCliente.texto.trim() !== clienteNome.trim())
            atualizarClienteDigitado()
        descontoTotal.texto = est.desconto || ""
        if (est.parcelas !== undefined)
            campoParcelas.texto = String(est.parcelas ?? "")
        if (est.primeiroVencimento !== undefined)
            campoVencimento.texto = est.primeiroVencimento || ""
        orcamentoCarregado = est.orcamentoCarregado || ""
        encomendaCarregada = est.encomendaCarregada || ""
        encomendaNumero = est.encomendaNumero || 0
        encomendaCaixa = est.encomendaCaixa || ""
        osCarregada = est.osCarregada || ""
        osNumero = est.osNumero || 0
        osCaixa = est.osCaixa || ""
        itemAtual = typeof est.itemAtual === "number" ? est.itemAtual : (carrinho.length - 1)
        if (typeof est.chaveVenda === "string" && est.chaveVenda !== "")
            chaveVenda = est.chaveVenda
        if (typeof est.chaveOrcamento === "string" && est.chaveOrcamento !== "")
            chaveOrcamento = est.chaveOrcamento
        origemTrabalhoId = est.origemTrabalhoId || rascunhoId || origemTrabalhoId
        if (trabalhoDesativadoId !== "") {
            pagamentoDoRascunho = est.pagamentoEmEdicao || null
            orcamentoDoRascunho = est.orcamentoEmEdicao || null
        }
        if (est.orcamentoEmEdicao)
            caixaOrcamento.abrirCom(est.orcamentoEmEdicao)
        else if (caixaOrcamento.opened)
            caixaOrcamento.close()
        if (carrinho.length > 0) {
            const r = Api.chamar("venda_calcular", entrada())
            if (r.ok)
                calculo = r.dados
            tirarApagadas()
        }
        if (est.pagamentoEmEdicao && carrinho.length > 0 && calculo)
            receber.abrirCom(calculo.total, est.pagamentoEmEdicao)
        else if (receber.opened)
            receber.close()
    }

    // 016 T094 (D-T094 do dono, 13/12): a peça apagada depois de o carrinho ser guardado sai dele, com um aviso
    // simples. O núcleo também recusa vendê-la (o item vem com erro), então nada sai do estoque.
    function tirarApagadas() {
        if (!calculo || !calculo.itens || calculo.itens.length !== carrinho.length)
            return
        const nomes = []
        const fica = []
        for (let i = 0; i < carrinho.length; i++) {
            if (calculo.itens[i].apagada)
                nomes.push(calculo.itens[i].descricao)
            else
                fica.push(carrinho[i])
        }
        if (nomes.length === 0)
            return
        carrinho = fica
        itemAtual = carrinho.length - 1
        calculo = null
        if (carrinho.length > 0) {
            const r = Api.chamar("venda_calcular", entrada())
            if (r.ok)
                calculo = r.dados
        }
        janela.avisar(nomes.length === 1
                      ? "A peça \"" + nomes[0] + "\" foi apagada e saiu do carrinho."
                      : "Estas peças foram apagadas e saíram do carrinho: " + nomes.join(", ") + ".", "info")
        if (!mudancaPendente)
            timerRascunhoVenda.restart()
    }

    // A versão guardada mudou em outro caixa: nada desta tela é gravado por cima; a pessoa escolhe.
    function resolverMudanca(reabrir) {
        timerRascunhoVenda.stop()
        if (mudancaPendente && reabrir !== true)
            return
        mudancaPendente = true
        rascunhoFalhou = true
        rascunhoStatus = "Carrinho alterado em outro caixa"
        janela.confirmarComManter(
            "Carrinho alterado",
            "A versão guardada mudou. Confira-a antes de continuar. O que está nesta tela não será gravado por cima dela.",
            "Abrir versão guardada",
            () => {
                const aplicar = r => {
                    if (!r.ok || !r.dados || !r.dados.estado || !r.dados.resumo) {
                        janela.avisar(r.erro || "Este carrinho já não está guardado. Volte e comece outro.", "erro")
                        return
                    }
                    const pagamentoAberto = receber.opened
                    if (caixaOrcamento.opened)
                        caixaOrcamento.close()
                    if (pagamentoAberto)
                        receber.close()
                    restaurarRetrato(r.dados.estado)
                    if (pagamentoAberto)
                        janela.avisar(receber.opened
                                      ? "Carrinho atualizado. Confira o total e os pagamentos."
                                      : "Carrinho atualizado. Abra Receber de novo para conferir o total e os pagamentos.", "info")
                    rascunhoId = r.dados.resumo.id
                    rascunhoResumo = r.dados.resumo.resumoSha256 || ""
                    exigeConferencia = !!r.dados.resumo.exigeConferencia
                    conferenciaAceita = false
                    rascunhoStatus = "Rascunho retomado"
                    rascunhoFalhou = false
                    mudancaPendente = false
                    timerRascunhoVenda.stop()
                    if (trabalhoDesativadoId !== "")
                        inicioGerente = JSON.stringify(coletarRetrato())
                }
                const abrirGuardada = () => {
                    if (trabalhoDesativadoId !== "")
                        janela.chamarGerente("trabalho_gerente_abrir", {
                            id: trabalhoDesativadoId, motivo: "Conferir carrinho atualizado"
                        }, aplicar)
                    else
                        aplicar(Api.chamar("trabalho_abrir", { id: rascunhoId }))
                }

                let guardou = false
                try {
                    if (trabalhoDesativadoId === "" && rascunhoId !== "") {
                        guardou = janela.copiasDeTrabalho.preservar({
                            id: rascunhoId,
                            tipo: "venda",
                            alvoId: osCarregada || encomendaCarregada || orcamentoCarregado || "",
                            titulo: "Carrinho",
                            estado: coletarRetrato(),
                            chaveOperacao: chaveVenda,
                            exigeConferencia: exigeConferencia
                        })
                    }
                } catch (e) {
                    guardou = false
                }

                if (!guardou || receber.opened || caixaOrcamento.opened) {
                    const perda = !guardou
                        ? "Não foi possível garantir uma cópia das alterações desta tela. Se abrir a versão guardada, essas alterações serão perdidas."
                        : "O carrinho ficou guardado. Os dados do pagamento ou do orçamento serão perdidos ao abrir a outra versão."
                    janela.confirmarComManter(
                        "Abrir e perder alterações?",
                        perda,
                        "Descartar e abrir",
                        abrirGuardada,
                        "perigo",
                        "Ficar nesta tela")
                    return
                }

                abrirGuardada()
            }, "principal", "Ficar nesta tela")
    }

    function guardarRascunhoAgora(efetivar, anotar) {
        timerRascunhoVenda.stop()
        if (trabalhoDesativadoId !== "") {
            // Parcelas e vencimento são do painel de pagamento: abrir o painel os refaz, e a mudança neles já conta em
            // pagamentoEmEdicao enquanto ele está aberto.
            const semPainel = r => JSON.stringify(Object.assign(r, {parcelas: "", primeiroVencimento: ""}))
            rascunhoFalhou = inicioGerente !== "" && semPainel(coletarRetrato()) !== semPainel(JSON.parse(inicioGerente))
            return true
        }
        if (mudancaPendente) {
            resolverMudanca(true)
            return false
        }
        if (rascunhoId !== "" && rascunhoResumo === "") {
            resolverMudanca()
            return false
        }
        if (!temRascunhoSignificativo() && !efetivar) {
            // Apenas a igualdade com a origem retira a edição, inclusive com zero itens.
            if (!rascunhoId) {
                rascunhoStatus = ""
                rascunhoFalhou = false
            }
            if (rascunhoId !== "") {
                if (origemTrabalhoId === "")
                    origemTrabalhoId = rascunhoId
                const r = Api.chamar("trabalho_concluir", {
                    id: rascunhoId,
                    tipo: "venda",
                    alvoId: osCarregada || encomendaCarregada || orcamentoCarregado || "",
                    resumoEsperado: rascunhoResumo
                })
                if (!r.ok) {
                    if (r.campo === "resumoEsperado")
                        resolverMudanca()
                    else {
                        rascunhoFalhou = true
                        janela.avisar(r.erro, "erro")
                    }
                    return false
                }
                rascunhoId = ""
                rascunhoResumo = ""
                if (!exigeConferencia && r.dados && r.dados.removido === true) {
                    origemTrabalhoId = ""
                    chaveVenda = Api.novaChave()
                    chaveOrcamento = Api.novaChave()
                }
                conferenciaAceita = false
                rascunhoStatus = ""
                rascunhoFalhou = false
            }
            return false
        }
        if (origemTrabalhoId === "" && rascunhoId !== "")
            origemTrabalhoId = rascunhoId
        const qtd = carrinho.length + (carrinho.length === 1 ? " item" : " itens")
        const cli = campoCliente.texto.trim() !== "" ? (" · " + campoCliente.texto.trim()) : ""
        const tot = calculo && calculo.total ? (" · R$ " + calculo.total) : ""
        const pedido = {
            id: rascunhoId,
            tipo: "venda",
            alvoId: osCarregada || encomendaCarregada || orcamentoCarregado || "",
            titulo: "Carrinho (" + qtd + cli + tot + ")",
            estado: coletarRetrato(),
            chaveOperacao: chaveVenda,
            exigeConferencia: exigeConferencia,
            anotar: anotar === true
        }
        if (rascunhoId !== "")
            pedido.resumoEsperado = rascunhoResumo
        const r = Api.chamar("trabalho_guardar", pedido)
        if (r.ok && r.dados) {
            rascunhoId = r.dados.id || rascunhoId
            if (origemTrabalhoId === "")
                origemTrabalhoId = rascunhoId
            rascunhoResumo = r.dados.resumoSha256 || ""
            // Recriado depois de apagado em outro caixa: passa a pedir a conferência sem precisar reabrir.
            if (r.dados.exigeConferencia && !exigeConferencia) {
                exigeConferencia = true
                conferenciaAceita = false
            }
            rascunhoStatus = "Guardado às " + (r.dados.guardadoHora || "")
            rascunhoFalhou = false
        } else if (r.campo === "resumoEsperado") {
            resolverMudanca()
        } else {
            rascunhoStatus = "Não foi possível guardar"
            rascunhoFalhou = true
            janela.avisar(r.erro || "Não foi possível guardar o carrinho.", "erro")
        }
        return r.ok && !!r.dados
    }

    function concluirRascunho() {
        timerRascunhoVenda.stop()
        if (trabalhoDesativadoId !== "") {
            janela.chamarGerente("trabalho_gerente_concluir", {
                id: trabalhoDesativadoId,
                motivo: "Venda concluída ou orçamento salvo pelo gerente"
            }, () => {})
            trabalhoDesativadoId = ""
        } else if (rascunhoId !== "") {
            const pedido = {
                id: rascunhoId,
                tipo: "venda",
                alvoId: osCarregada || encomendaCarregada || orcamentoCarregado || ""
            }
            if (rascunhoResumo !== "")
                pedido.resumoEsperado = rascunhoResumo
            const r = Api.chamar("trabalho_concluir", pedido)
            if (!r.ok)
                janela.avisar(r.erro, "erro")
        }
        rascunhoId = ""
        rascunhoResumo = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
    }

    function descartarRascunho(depois) {
        timerRascunhoVenda.stop()
        if (trabalhoDesativadoId !== "") {
            const desc = campoCliente.texto.trim() || "Venda em andamento"
            janela.descartarTrabalhoDesativado(trabalhoDesativadoId, desc, () => {
                trabalhoDesativadoId = ""
                rascunhoId = ""
                rascunhoResumo = ""
                rascunhoStatus = ""
                rascunhoFalhou = false
                if (depois)
                    depois()
            })
            return
        }
        if (mudancaPendente) {
            // A pessoa confirmou limpar a tela; a versão do outro caixa fica intacta.
            rascunhoId = ""
            rascunhoResumo = ""
            mudancaPendente = false
            rascunhoStatus = ""
            rascunhoFalhou = false
            if (depois)
                depois()
            return
        }
        if (rascunhoId !== "") {
            const r = Api.chamar("trabalho_descartar", {
                id: rascunhoId,
                resumoEsperado: rascunhoResumo,
                motivo: "Venda limpa ou descartada na tela"
            })
            if (!r.ok) {
                if (r.campo === "resumoEsperado")
                    resolverMudanca()
                else
                    janela.avisar(r.erro, "erro")
                return
            }
        }
        rascunhoId = ""
        rascunhoResumo = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
        if (depois)
            depois()
    }

    Timer {
        id: timerRascunhoVenda
        interval: 600
        onTriggered: tela.guardarRascunhoAgora()
    }

    function carregarCaixa() {
        const r = Api.chamar("caixa_estado")
        if (r.ok)
            caixaEstado = r.dados
    }

    function separarQuantidade(texto) {
        // "3*7891234567895" ou "3 * filtro" = 3 unidades
        const m = texto.match(/^\s*(\d+(?:[.,]\d+)?)\s*\*\s*(.+)$/)
        return m ? { quantidade: m[1], texto: m[2].trim() } : { quantidade: "1", texto: texto.trim() }
    }

    function adicionar(produtoId, quantidade) {
        const lista = carrinho.slice()
        const i = lista.findIndex(x => x.produtoId === produtoId && x.preco === "" && x.desconto === "")
        if (i >= 0) {
            // H13 (dev.3.3, 2.2): a soma é do núcleo, com a mesma leitura de
            // todo o resto ("1.5" + 1 = 2,5); a tela lia o ponto como milhar.
            const r = Api.chamar("numero_somar", { tipo: "quantidade", somar: [lista[i].quantidade || "0", quantidade], subtrair: [] })
            if (!r.ok) {
                janela.avisar(r.erro, "erro")
                return
            }
            lista[i] = Object.assign({}, lista[i], { quantidade: r.dados.texto })
            itemAtual = i
        } else {
            lista.push({ produtoId: produtoId, quantidade: quantidade, preco: "", desconto: "" })
            itemAtual = lista.length - 1
        }
        carrinho = lista
        recalcular()
        Qt.callLater(() => {
            if (janela && typeof janela.rolarAteIndice === "function")
                janela.rolarAteIndice(listaCarrinho, itemAtual, ListView.Contain)
            else
                listaCarrinho.positionViewAtIndex(itemAtual, ListView.Contain)
        })
    }

    // Texto da lista que está na tela (a pessoa já viu) e o código repetido
    // já avisado.
    property string resultadosDe: ""
    property string avisadoRepetido: ""

    // Enter na busca: código exato de uma peça só (leitor) entra direto. Senão,
    // entra a peça marcada na lista, mas só se a lista deste texto já estava na
    // tela; se não estava, mostra a lista e espera o próximo Enter. Código de
    // mais de uma peça: mostra as peças e avisa; nunca escolhe sozinho.
    function confirmarBusca() {
        const p = separarQuantidade(busca.texto)
        if (p.texto === "")
            return
        const r = Api.chamar("produto_por_codigo", { texto: p.texto })
        if (r.ok && r.dados.id) {
            adicionar(r.dados.id, p.quantidade)
            limparBusca()
            return
        }
        if (r.ok && r.dados.repetidos > 1 && avisadoRepetido !== p.texto) {
            espera.stop()
            buscar()
            avisadoRepetido = p.texto
            janela.avisar("O código “" + p.texto + "” é de " + r.dados.repetidos + " peças. Escolha na lista qual é.", "erro")
            return
        }
        if (r.ok && r.dados.esperando > 0 && avisadoRepetido !== p.texto) {
            espera.stop()
            buscar()
            avisadoRepetido = p.texto
            janela.avisar("O código “" + p.texto + "” ainda não foi confirmado pelo caixa que distribui os códigos. Escolha a peça na lista pelo nome.", "erro")
            return
        }
        if (resultadosDe === p.texto && resultados.length > 0 && listaResultados.currentIndex >= 0) {
            adicionar(resultados[listaResultados.currentIndex].id, p.quantidade)
            limparBusca()
            return
        }
        espera.stop()
        buscar()
        if (resultados.length === 0)
            janela.avisar("Nenhuma peça com “" + p.texto + "”.", "erro")
    }

    function buscar() {
        const p = separarQuantidade(busca.texto)
        if (p.texto.length < 2) {
            resultados = []
            resultadosDe = ""
            return
        }
        const r = Api.chamar("produtos_buscar", { texto: p.texto, inativas: false, limite: 30 })
        if (r.ok) {
            resultados = r.dados.itens
            resultadosDe = p.texto
            listaResultados.currentIndex = resultados.length > 0 ? 0 : -1
        }
    }

    function limparBusca() {
        busca.texto = ""
        resultados = []
        resultadosDe = ""
        avisadoRepetido = ""
        busca.focar()
    }

    function mudarItem(i, campo, valor) {
        const lista = carrinho.slice()
        lista[i] = Object.assign({}, lista[i])
        lista[i][campo] = valor
        carrinho = lista
        recalcular()
    }

    function alternarEncomenda(i) {
        const lista = carrinho.slice()
        lista[i] = Object.assign({}, lista[i], { encomendar: !lista[i].encomendar })
        carrinho = lista
        recalcular()
        if (lista[i].encomendar && !clienteId)
            janela.avisar("Escolha o cliente, para avisar quando a peça chegar.", "info")
    }

    function removerItem(i) {
        const lista = carrinho.slice()
        lista.splice(i, 1)
        carrinho = lista
        itemAtual = Math.min(itemAtual, lista.length - 1)
        recalcular()
        busca.focar()
    }

    function limparCamposVenda() {
        origem.fixar(null)
        exigeConferencia = false
        conferenciaAceita = false
        rascunhoResumo = ""
        origemTrabalhoId = ""
        mudancaPendente = false
        chaveVenda = Api.novaChave()
        chaveOrcamento = Api.novaChave()
        carrinho = []
        calculo = null
        clienteId = ""
        clienteNome = ""
        campoCliente.texto = ""
        descontoTotal.texto = ""
        orcamentoCarregado = ""
        encomendaCarregada = ""
        encomendaNumero = 0
        encomendaCaixa = ""
        osCarregada = ""
        osNumero = 0
        osCaixa = ""
        valeTroca = null
        itemAtual = -1
        limparBusca()
    }

    function limparVenda() {
        concluirRascunho()
        limparCamposVenda()
    }

    // "1.234,56" → centavos, e de volta (sem ponto de milhar).
    function centavos(t) {
        const v = parseFloat(String(t || "").replace(/\./g, "").replace(",", "."))
        return isNaN(v) ? 0 : Math.round(v * 100)
    }
    function reais(c) {
        return (c / 100).toFixed(2).replace(".", ",")
    }

    // A seta e o Esc fazem o mesmo (D-V3: limparBuscaAntes só limparia a
    // busca antes se a regra mudasse em Main). No celular, com o cliente e
    // o total na tela, os dois voltam ao carrinho (o botão "Voltar ao
    // carrinho" saiu na correção definitiva do botão de retorno). Com a
    // venda alterada, os dois perguntam: Anotar guarda nos Rascunhos e volta;
    // Descartar limpa a venda e continua nesta tela.
    function aoEsc(daSeta) {
        if (Tema.estreito && verLateral) {
            verLateral = false
            return
        }
        if (busca.texto !== "" && janela.limparBuscaAntes(daSeta)) {
            limparBusca()
        } else if (trabalhoDesativadoId !== "") {
            guardarRascunhoAgora()
            janela.confirmarSaidaTrabalhoDesativado(campoCliente.texto.trim() || "Venda em andamento", () => janela.voltar(), rascunhoFalhou)
        } else if (temRascunhoSignificativo()) {
            ServicosDaTela.confirmarDescarteOuAnotar("Descartar alterações da venda?",
                "Anotar guarda a venda nos Rascunhos para terminar depois.",
                () => tela.descartarRascunho(() => tela.limparCamposVenda()),
                () => tela.guardarRascunhoAgora(false, true))
        } else {
            if (rascunhoId !== "")
                guardarRascunhoAgora()
            if (!mudancaPendente)
                janela.voltar()
        }
    }

    // "3 unidades"; com KG, metro ou unidades diferentes, conta os itens.
    function textoQuantidade() {
        const itens = calculo ? calculo.itens.filter(i => !i.servico) : []
        const contaItens = itens.some(i => i.fracionada) || new Set(itens.map(i => i.unidade)).size > 1
        if (contaItens)
            return itens.length === 1 ? "1 item" : itens.length + " itens"
        return calculo.quantidadeItens === "1" ? "1 unidade" : calculo.quantidadeItens + " unidades"
    }

    function focarBusca() {
        busca.focar()
    }

    // ---------- Cliente ----------

    function atualizarClienteDigitado() {
        const t = campoCliente.texto.trim()
        if (t !== clienteNome.trim())
            clienteId = origem.base && t === origem.base.cliente.trim() ? origem.base.clienteId : ""
        clienteNome = t
        clientesAchados = []
    }

    function buscarCliente() {
        const t = campoCliente.texto.trim()
        if (t.length < 2) {
            clientesAchados = []
            return
        }
        const r = Api.chamar("pessoas_buscar", { texto: t, papel: "cliente", inativos: false, limite: 6 })
        clientesAchados = r.ok ? r.dados.itens : []
    }

    function escolherCliente(c) {
        esperaCliente.stop()
        clienteId = c.id
        clienteNome = c.nome
        campoCliente.texto = c.nome
        clientesAchados = []
        recalcular()

    }

    // ---------- Receber ----------

    function abrirReceber() {
        if (carrinho.length === 0) {
            janela.avisar("Passe ou busque pelo menos uma peça.", "erro")
            busca.focar()
            return
        }
        if (!caixaAberto) {
            // 016 T086 (dono, 10/12): sem o botão "Caixa", o Receber conduz ao Caixa pela navegação guiada; aberto
            // o caixa, volta aqui e o recebimento abre com o carrinho como estava. Fora da gaveta não há o que abrir
            // aqui (o caixa da loja abre no outro computador): só o aviso calmo.
            // Revisão Sonnet (10/12): com outra janelinha aberta (o F2 continua valendo sobre ela), a guia não
            // abre por baixo dela; e, se a situação do caixa ainda não foi lida, ela é lida de novo antes de decidir.
            if (janela.temJanelinhaAberta)
                return
            if (!caixaEstado) {
                carregarCaixa()
                if (!caixaEstado) {
                    janela.avisar("Não deu para conferir o caixa agora. Tente de novo em instantes.", "info")
                    return
                }
                if (caixaAberto)
                    return abrirReceber()
            }
            if (vendeNaGaveta)
                janela.avisar(motivoSemCaixa, "info")
            else
                janela.guiar("requisito:caixa.aberto", "", satisfeito => {
                    // A situação do caixa é lida de novo aqui, sem depender da ordem da volta da tela.
                    tela.carregarCaixa()
                    if (satisfeito && tela.caixaAberto)
                        tela.abrirReceber()
                }, "Caixa aberto. Confira o recebimento e conclua a venda.")
            return
        }
        recalcular()
        if (calculo && calculo.itens.some(i => i.erro)) {
            janela.avisar("Corrija o item marcado em rosa.", "erro")
            return
        }
        if (calculo && calculo.erroEncomenda) {
            janela.avisar(calculo.erroEncomenda, "erro")
            campoCliente.focar()
            return
        }
        receber.abrirCom(calculo.total)
    }

    function confirmarCarrinhoAntigo(continuar) {
        if (!exigeConferencia || conferenciaAceita)
            return false
        janela.confirmarComManter(
            "Conferir carrinho",
            "Este carrinho pode já ter sido vendido. Confira em Trocas e devoluções antes de continuar.",
            "Já conferi, continuar",
            () => {
                conferenciaAceita = true
                continuar()
            }, "principal", "Voltar")
        return true
    }

    function concluir(pagamentos) {
        // Perguntar antes de guardar: "Voltar" não pode sobrescrever o que chegou de outro caixa.
        if (confirmarCarrinhoAntigo(() => concluir(pagamentos)))
            return
        // B1: a venda vai ligada ao trabalho guardado; sem guardar, não conclui.
        if (!guardarRascunhoAgora(true)) {
            receber.erro = "Não foi possível guardar o carrinho."
            return
        }
        // Depois de guardar: é o salvamento que descobre que o carrinho foi recriado.
        if (confirmarCarrinhoAntigo(() => concluir(pagamentos)))
            return
        const encomendas = calculo ? calculo.encomendas : 0
        const r = Api.gravar("venda_concluir", entrada(pagamentos), chaveVenda)
        if (!r.ok) {
            receber.erro = r.erro
            if (r.campo === "resumoEsperado")
                resolverMudanca()
            return
        }
        receber.close()
        encomendasNaVenda = encomendas
        ultimaVenda = r.dados
        limparVenda()
        carregarCaixa()
        concluida.open()
    }

    function salvarOrcamento(dias, observacoes) {
        if (confirmarCarrinhoAntigo(() => salvarOrcamento(dias, observacoes)))
            return
        if (!guardarRascunhoAgora(true))
            return
        if (confirmarCarrinhoAntigo(() => salvarOrcamento(dias, observacoes)))
            return
        const e = entrada()
        e.validadeDias = dias
        e.observacoes = observacoes
        const r = Api.gravar("orcamento_salvar", e, chaveOrcamento)
        if (!r.ok) {
            janela.avisar(r.erro, "erro")
            if (r.campo === "resumoEsperado")
                resolverMudanca()
            return
        }
        caixaOrcamento.close()
        limparVenda()
        janela.avisar("Orçamento " + r.dados.numero + " salvo.", "ok")
        tela.imprimir("orcamento", r.dados.id)
    }

    function imprimir(tipo, id) {
        const r = JSON.parse(Sistema.imprimir(tipo, id))
        if (!r.ok)
            janela.avisar(r.erro, "erro")
        else if (r.dados.impresso)
            janela.avisar("Enviado para a impressora.", "ok")
    }

    Timer {
        id: espera
        interval: 140
        onTriggered: tela.buscar()
    }
    Timer {
        id: esperaCliente
        interval: 200
        onTriggered: tela.buscarCliente()
    }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !receber.opened && !concluida.opened
        onActivated: tela.abrirReceber()
    }
    Shortcut {
        sequence: "F6"
        enabled: tela.StackView.status === StackView.Active && tela.carrinho.length > 0
        onActivated: caixaOrcamento.abrirCom()
    }

    // Setas mexem nos resultados enquanto se digita na busca.
    Keys.onDownPressed: if (resultados.length > 0) listaResultados.currentIndex = Math.min(listaResultados.currentIndex + 1, listaResultados.count - 1)
    Keys.onUpPressed: if (resultados.length > 0) listaResultados.currentIndex = Math.max(listaResultados.currentIndex - 1, 0)

    // ---------- Tela ----------

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.margem - 4
        anchors.topMargin: Tema.margem - 16
        // 016 T011 (D20, caso F): o pé encosta na borda; a folga fica por dentro dele.
        anchors.bottomMargin: 0
        spacing: 12

        // Topo igual ao do Receber (pílula unida "Vender / Receber"): o
        // olho junto dos botões (016 T080). Sem o botão "Caixa" (016 T086, dono,
        // 10/12): com o caixa fechado, o "Receber" leva ao Caixa pela navegação
        // guiada. 016, item 5: o topo comum (TopoComSeta), com o título à
        // direita da seta.
        TopoComSeta {
            id: topoDaVenda
            // A seta de retorno no mesmo lugar das telas com Cabecalho (esta
            // coluna começa 4 px mais à esquerda e mais acima) e pelo mesmo
            // caminho do Esc (V-2/V-3). No celular (Android), sem a seta
            // (pedido do proprietário, 18/11/2026): o "voltar" do Android faz
            // o mesmo.
            Layout.fillWidth: true
            Layout.topMargin: 4
            Layout.leftMargin: 4
            titulo: tela.osCarregada ? "Entregar OS nº " + tela.osNumero + (tela.osCaixa ? " (" + tela.osCaixa + ")" : "")
                    : tela.encomendaCarregada ? "Vender encomenda nº " + tela.encomendaNumero + (tela.encomendaCaixa ? " (" + tela.encomendaCaixa + ")" : "")
                    : tela.orcamentoCarregado ? "Vender orçamento" : "Vender / Receber"
            subtitulo: !tela.caixaEstado ? ""
                       : tela.caixaEstado.aberto
                       ? tela.caixaEstado.caixa + " · aberto por " + tela.caixaEstado.resumo.sessao.abertoPor
                         + " às " + Qt.formatTime(new Date(tela.caixaEstado.resumo.sessao.abertoEm), "HH:mm")
                       // 016 T076: fora da gaveta, o caixa da loja (o do computador da gaveta).
                       : tela.vendeNaGaveta
                       ? tela.caixaEstado.caixa + " · " + (tela.caixaEstado.caixaDaLoja
                           ? "caixa da loja no " + tela.nomeDaGaveta + ", aberto por " + tela.caixaEstado.caixaDaLoja.abertoPor
                             + " às " + Qt.formatTime(new Date(tela.caixaEstado.caixaDaLoja.abertoEm), "HH:mm")
                           : "o caixa da loja ainda não foi aberto no " + tela.nomeDaGaveta)
                       : tela.caixaEstado.caixa + " · caixa fechado: o Receber leva você a abri-lo"
            onVoltar: tela.janela.retornar(true)
            complemento: Rectangle {
                visible: !!tela.valeTroca
                radius: height / 2
                color: Tema.verde
                implicitHeight: 30
                implicitWidth: textoVale.implicitWidth + 24
                width: implicitWidth
                height: implicitHeight
                Text {
                    id: textoVale
                    anchors.centerIn: parent
                    text: tela.valeTroca ? "Vale-troca nº " + tela.valeTroca.numero + " · R$ " + tela.valeTroca.saldo + " (vai no Receber)" : ""
                    textFormat: Text.PlainText
                    color: Tema.verdeEscuro
                    font.family: Tema.texto
                    font.weight: Font.DemiBold
                    font.pixelSize: 14
                }
            }
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.rascunhoStatus !== "" && (!tela.igualAOrigem || tela.rascunhoFalhou)
                text: tela.rascunhoStatus
                color: tela.rascunhoFalhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
            }
            // 016 T080: o olho, só com o ícone, junto dos botões (antes, no canto do topo).
            Olho {}
        }

        Pilulas {
            nome: "Vender ou Receber"
            visible: !tela.osCarregada && !tela.encomendaCarregada && !tela.orcamentoCarregado
            modelo: [{ id: "vender", nome: "Vender" }, { id: "receber", nome: "Receber" }]
            atual: "vender"
            onEscolhido: id => {
                if (id !== "receber")
                    return
                if (tela.trabalhoDesativadoId !== "")
                    tela.descartarRascunho(() => tela.janela.substituir("TelaReceber", {}))
                else if (tela.carrinho.length > 0)
                    tela.janela.confirmar("Ir para Receber?", "Os itens do carrinho serão tirados. Nada foi gravado ainda.",
                                          "Ir para Receber", () => tela.descartarRascunho(() => tela.janela.substituir("TelaReceber", {})), "perigo")
                else {
                    if (tela.rascunhoId !== "")
                        tela.guardarRascunhoAgora()
                    tela.janela.substituir("TelaReceber", {})
                }
            }
        }

        RowLayout {
            spacing: 18
            Layout.fillWidth: true
            Layout.fillHeight: true

            // ---------- Busca e carrinho ----------
            ColumnLayout {
                visible: !Tema.estreito || !tela.verLateral
                spacing: 10
                Layout.fillWidth: true
                Layout.fillHeight: true

                Campo {
                    id: busca
                    icone: "busca"
                    camera: true
                    altura: 56
                    tamanhoFonte: 20
                    dica: Tema.estreito ? "Código, nome ou carro" : "Passe o leitor ou digite qualquer código, nome, modelo ou carro (3* antes = 3 unidades)"
                    Layout.fillWidth: true
                    onEditado: espera.restart()
                    onConfirmado: tela.confirmarBusca()
                }

                Item {
                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    // Carrinho
                    ColumnLayout {
                        anchors.fill: parent
                        spacing: 6

                        RowLayout {
                            visible: tela.carrinho.length > 0 && !listaCarrinho.estreita
                            spacing: 12
                            Layout.fillWidth: true
                            Layout.leftMargin: 16
                            Layout.rightMargin: 12
                            Item { Layout.preferredWidth: 26 }
                            Rotulo { text: "Peça"; Layout.fillWidth: true }
                            Rotulo { text: "Qtd."; Layout.preferredWidth: 96 }
                            Rotulo { text: "Preço"; Layout.preferredWidth: 118 }
                            Rotulo { text: "Desconto"; Layout.preferredWidth: 92 }
                            Rotulo { text: "Total"; horizontalAlignment: Text.AlignRight; Layout.preferredWidth: 116 }
                            Item { Layout.preferredWidth: 36 }
                        }

                        ListView {
                            ArrastoLista {}
                            id: listaCarrinho
                            objectName: "listaDoCarrinho"
                            // Ao lado do total, na janela média, sobra pouco: as colunas tomariam o lugar do nome.
                            readonly property bool estreita: Tema.estreito || width < 740
                            // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
                            footer: FolgaDoFim { objectName: "fimDeListaDoCarrinho" }
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            spacing: 6
                            model: tela.calculo ? tela.calculo.itens : []
                            boundsBehavior: Flickable.StopAtBounds
                            ScrollBar.vertical: ScrollBar {}
                            delegate: LinhaCarrinho {
                                required property var modelData
                                required property int index
                                width: listaCarrinho.width
                                estreita: listaCarrinho.estreita
                                item: modelData
                                entrada: tela.carrinho[index] || ({})
                                indice: index
                                atual: tela.itemAtual === index
                                onMudou: (campo, valor) => tela.mudarItem(index, campo, valor)
                                onRemover: tela.removerItem(index)
                                onSelecionar: tela.itemAtual = index
                                onAbrirPeca: if (modelData.produtoId) tela.janela.abrir("TelaPeca", { produtoId: modelData.produtoId })
                                onEncomendar: tela.alternarEncomenda(index)
                            }

                            // Meio da tela limpo, sem mensagem nem ícone (0.9.15): com o
                            // caixa fechado, o "Receber" leva a abri-lo (016 T086).
                        }
                    }

                    // Resultados da busca (por cima do carrinho)
                    SuperficieCartao {
                        visible: tela.resultados.length > 0 && busca.texto.trim() !== ""
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        height: Math.min(listaResultados.contentHeight + 12, parent.height)
                        radius: Tema.raio
                        z: 10

                        ListView {
                            ArrastoLista {}
                            id: listaResultados
                            objectName: "listaDeResultados"
                            // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
                            footer: FolgaDoFim { objectName: "fimDeListaDeResultados" }
                            anchors.fill: parent
                            anchors.margins: 6
                            clip: true
                            spacing: 2
                            model: tela.resultados
                            currentIndex: -1
                            highlightMoveDuration: 0
                            boundsBehavior: Flickable.StopAtBounds
                            ScrollBar.vertical: ScrollBar {}
                            onCurrentIndexChanged: if (currentIndex >= 0) janela.rolarAteIndice(listaResultados, currentIndex, ListView.Contain)
                            delegate: Rectangle {
                                id: faixaDaLista
                                required property var modelData
                                required property int index
                                readonly property bool atual: listaResultados.currentIndex === index
                                readonly property bool estreita: Tema.estreito || width < 600
                                width: listaResultados.width
                                height: 54
                                radius: Tema.raioCampo
                                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                                readonly property bool par: (index + 1) % 2 === 0
                                color: atual ? Tema.atual : sobre.hovered ? (Tema.roxo ? Qt.darker(Tema.faixa(faixaDaLista.par), 1.05) : Tema.azul) : Tema.faixa(faixaDaLista.par)
                                palette.window: Tema.superficie(color)
                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 12
                                    spacing: faixaDaLista.estreita ? 8 : 14
                                    Text {
                                        text: modelData.codigo
                                        textFormat: Text.PlainText
                                        color: atual ? Tema.tintaAtual : Tema.tintaSuaveDaFaixa(faixaDaLista.par)
                                        font.family: Tema.texto
                                        font.weight: Font.DemiBold
                                        font.pixelSize: 14
                                        visible: !faixaDaLista.estreita
                                        Layout.preferredWidth: 64
                                    }
                                    ColumnLayout {
                                        spacing: 0
                                        Layout.fillWidth: true
                                        Item {
                                            Layout.fillWidth: true
                                            implicitHeight: nomeVenda.implicitHeight
                                            Text {
                                                id: nomeVenda
                                                width: Math.min(implicitWidth, parent.width - (achouVenda.visible ? achouVenda.implicitWidth + 8 : 0))
                                                text: modelData.nome
                                                textFormat: Text.PlainText
                                                color: atual ? Tema.tintaAtual : Tema.tintaDaFaixa(faixaDaLista.par)
                                                font.family: Tema.titulo
                                                font.weight: Font.Bold
                                                font.pixelSize: 19
                                                elide: Text.ElideRight
                                            }
                                            Balao {
                                                id: achouVenda
                                                x: nomeVenda.width + 8
                                                anchors.verticalCenter: nomeVenda.verticalCenter
                                                texto: modelData.achou || ""
                                                escuro: atual
                                            }
                                        }
                                        Text {
                                            // Na estreita, o "oferta" vem aqui: ao lado do preço, tomava o lugar do nome.
                                            text: [faixaDaLista.estreita && modelData.oferta ? "oferta" : "", faixaDaLista.estreita ? modelData.codigo : "", faixaDaLista.estreita ? modelData.local : "", modelData.marca, modelData.codigoOriginal, modelData.aplicacoes].filter(x => !!x).join("  ·  ")
                                            textFormat: Text.PlainText
                                            color: atual ? Tema.claroSuave(0.75) : Tema.tintaSuaveDaFaixa(faixaDaLista.par)
                                            font.family: Tema.serifa
                                            font.italic: true
                                            font.pixelSize: 13
                                            elide: Text.ElideRight
                                            Layout.fillWidth: true
                                        }
                                    }
                                    Text {
                                        text: modelData.local
                                        textFormat: Text.PlainText
                                        color: atual ? Tema.tintaAtual : Tema.tintaSuaveDaFaixa(faixaDaLista.par)
                                        font.family: Tema.texto
                                        font.pixelSize: 14
                                        elide: Text.ElideRight
                                        visible: !faixaDaLista.estreita
                                        Layout.preferredWidth: 90
                                    }
                                    Rectangle {
                                        radius: height / 2
                                        color: modelData.estoqueBaixo && !atual ? Tema.rosa : "transparent"
                                        implicitWidth: Math.max(faixaDaLista.estreita ? 0 : 80, txtEst.implicitWidth + 16)
                                        implicitHeight: txtEst.implicitHeight + 6
                                        Text {
                                            id: txtEst
                                            anchors.centerIn: parent
                                            text: modelData.servico ? "serviço" : modelData.estoque + " " + modelData.unidade
                                            textFormat: Text.PlainText
                                            color: modelData.estoqueBaixo ? (atual ? Tema.vermelhoSobre : Tema.vermelho) : (atual ? Tema.tintaAtual : Tema.tinta)
                                            font.family: Tema.texto
                                            font.weight: Font.Bold
                                            font.pixelSize: 15
                                        }
                                    }
                                    Text {
                                        text: (modelData.oferta && !faixaDaLista.estreita ? "oferta  " : "") + (modelData.preco ? "R$ " + modelData.preco : "—")
                                        textFormat: Text.PlainText
                                        color: atual ? Tema.tintaAtual : Tema.tintaDaFaixa(faixaDaLista.par)
                                        font.family: Tema.texto
                                        font.weight: Font.Bold
                                        font.pixelSize: faixaDaLista.estreita ? 16 : 18
                                        horizontalAlignment: Text.AlignRight
                                        // O preço alto em oferta alarga a coluna; não passa por cima do estoque.
                                        Layout.preferredWidth: faixaDaLista.estreita ? -1 : Math.max(110, implicitWidth)
                                    }
                                }
                                HoverHandler { id: sobre; cursorShape: Qt.PointingHandCursor }
                                PressaoLinha { id: pressaoLinha1 }
                                TapHandler {
                                    onTapped: p => {
                                        if (!pressaoLinha1.clique(p)) return
                                        tela.adicionar(modelData.id, tela.separarQuantidade(busca.texto).quantidade)
                                        tela.limparBusca()
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ---------- Cliente e total ----------
            // No celular, fica numa "página" à parte (botão no rodapé).
            // 016 T011 (D20, caso F): o total é o pé e encosta na borda; a folga do fim fica por dentro dele. A coluna
            // rola quando não cabe na janela: em 1024 × 600 com peças no carrinho os botões ficavam fora da tela.
            Flickable {
                ArrastoLista {}
                id: rolagemDoTotal
                objectName: "rolagemDoTotal"
                visible: !Tema.estreito || tela.verLateral
                Layout.preferredWidth: Tema.estreito ? -1 : 340
                Layout.maximumWidth: Tema.estreito ? Number.POSITIVE_INFINITY : 340
                Layout.fillWidth: Tema.estreito
                Layout.fillHeight: true
                contentWidth: width
                contentHeight: colunaDoTotal.height
                clip: contentHeight > height
                interactive: contentHeight > height
                boundsBehavior: Flickable.StopAtBounds
            ColumnLayout {
                id: colunaDoTotal
                width: rolagemDoTotal.width
                height: Math.max(implicitHeight, rolagemDoTotal.height)
                spacing: tela.baixa ? 6 : tela.compacta ? 8 : 12

                Faixa {
                    titulo: "Cliente"
                    subtitulo: tela.clienteId ? "cadastrado" : "opcional"
                    preenchimento: tela.baixa ? 12 : tela.compacta ? 16 : (Tema.estreito ? 16 : 22)
                    espacamento: tela.baixa ? 6 : tela.compacta ? 8 : 14
                    Layout.fillWidth: true
                    Campo {
                        id: campoCliente
                        dica: "Nome, CPF, telefone ou placa"
                        icone: "pessoa"
                        Layout.fillWidth: true
                        onEditado: {
                            tela.atualizarClienteDigitado()
                            esperaCliente.restart()
                            timerRascunhoVenda.restart()
                        }
                    }
                    Repeater {
                        model: tela.clientesAchados
                        delegate: Rectangle {
                            required property var modelData
                            Layout.fillWidth: true
                            implicitHeight: 40
                            radius: Tema.raioCampo
                            color: sobreCliente.hovered ? Tema.azul : Tema.vela(0.4)
                            ColumnLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                spacing: 0
                                Text {
                                    text: modelData.nome
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font.family: Tema.texto
                                    font.weight: Font.DemiBold
                                    font.pixelSize: 14
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: [Tema.sigilo(modelData.documento), modelData.telefone, modelData.veiculos].filter(x => !!x).join(" · ")
                                    textFormat: Text.PlainText
                                    color: Tema.tintaSuave
                                    font.family: Tema.texto
                                    font.pixelSize: 12
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                            }
                            HoverHandler { id: sobreCliente; cursorShape: Qt.PointingHandCursor }
                            PressaoLinha { id: pressaoLinha2 }
                            TapHandler { onTapped: p => { if (pressaoLinha2.clique(p)) tela.escolherCliente(modelData) } }
                        }
                    }
                    Text {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: !!tela.calculo && tela.calculo.erroEncomenda !== ""
                        text: "Para encomendar, escolha o cliente cadastrado."
                        color: Tema.vermelho
                        font.family: Tema.texto
                        font.weight: Font.DemiBold
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }

                Item {
                    objectName: "peDaVenda"
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    implicitHeight: faixaDoTotal.implicitHeight + Tema.alturaSombraCartao
                    implicitWidth: faixaDoTotal.implicitWidth
                    Faixa {
                        objectName: "peDaVendaCartao"
                        anchors.fill: parent
                        anchors.bottomMargin: Tema.alturaSombraCartao
                        id: faixaDoTotal
                        titulo: "Total"
                        corTitulo: Tema.verdeEscuro
                        preenchimento: tela.baixa ? 12 : tela.compacta ? 16 : (Tema.estreito ? 16 : 22)
                        espacamento: tela.baixa ? 6 : tela.compacta ? 8 : 14
                        Repeater {
                            model: tela.calculo ? [
                                [tela.textoQuantidade(), ""],
                                ["Subtotal", "R$ " + tela.calculo.subtotal],
                                ["Desconto nos itens", tela.calculo.descontoItens !== "0,00" ? "− R$ " + tela.calculo.descontoItens : ""]
                            ].filter((l, i) => l[0] && (l[1] !== "" || i === 0)) : []
                            delegate: RowLayout {
                                required property var modelData
                                Layout.fillWidth: true
                                Text {
                                    text: modelData[0]
                                    textFormat: Text.PlainText
                                    color: Tema.tintaSuave
                                    font.family: Tema.texto
                                    font.pixelSize: 15
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: modelData[1]
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font.family: Tema.texto
                                    font.pixelSize: 15
                                }
                            }
                        }
                        Campo {
                            id: descontoTotal
                            rotulo: "Desconto na venda"
                            dica: "R$ ou %"
                            numerico: true
                            maximo: 10
                            erro: tela.calculo ? tela.calculo.erroDesconto : ""
                            Layout.fillWidth: true
                            onEditado: if (tela.carrinho.length > 0) timerRascunhoVenda.restart()
                            onConfirmado: tela.recalcular()
                            onSaiu: tela.recalcular()
                        }
                        Item { Layout.fillHeight: true }
                        Rotulo { text: "Total a pagar"; color: Tema.verdeEscuro }
                        Text {
                            text: "R$ " + (tela.calculo ? tela.calculo.total : "0,00")
                            textFormat: Text.PlainText
                            color: Tema.tinta
                            font.family: Tema.texto
                            font.weight: Font.Bold
                            font.pixelSize: tela.baixa ? 30 : tela.compacta ? 36 : 46
                            fontSizeMode: Text.HorizontalFit
                            minimumPixelSize: 24
                            Layout.fillWidth: true
                        }
                        Botao {
                            text: "Receber"
                            icone: "check"
                            atalho: "F2"
                            altura: tela.baixa ? 42 : tela.compacta ? 46 : 52
                            font.pixelSize: 18
                            // 016 T086: com o caixa fechado também (leva a abri-lo).
                            enabled: tela.carrinho.length > 0
                            Layout.fillWidth: true
                            onClicked: tela.abrirReceber()
                        }
                        Botao {
                            text: "Salvar como orçamento"
                            tipo: "secundario"
                            atalho: "F6"
                            enabled: tela.carrinho.length > 0
                            Layout.fillWidth: true
                            onClicked: caixaOrcamento.abrirCom()
                        }
                        // A folga do fim por dentro do pé: o último botão termina Tema.margem antes da borda.
                        Item {
                            Layout.preferredHeight: Math.max(0, Tema.margem - faixaDoTotal.preenchimento - faixaDoTotal.espacamento)
                        }
                    }
                }
            }
            }
        }
        // Celular: total sempre à vista, com o botão de receber.
        Item {
            objectName: "peDaVendaEstreita"
            visible: Tema.estreito && !tela.verLateral
            Layout.fillWidth: true
            implicitHeight: rodapeLinha.implicitHeight + 20 + Tema.margem
            SuperficieCartao {
                objectName: "peDaVendaEstreitaCartao"
                anchors.fill: parent
                anchors.bottomMargin: Tema.alturaSombraCartao
                radius: Tema.raio
                RowLayout {
                    id: rodapeLinha
                    x: 12
                    width: parent.width - 24
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.verticalCenterOffset: (Tema.alturaSombraCartao - Tema.margem) / 2
                    spacing: 10
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        // A15 (0.9.18): o total e o "Cliente e desconto ›" juntos
                        // abrem o cliente e o desconto (antes, só o texto de baixo:
                        // 20 dp de altura para o dedo).
                        PressaoLinha { id: pressaoLinha3 }
                        TapHandler { onTapped: p => { if (pressaoLinha3.clique(p)) tela.verLateral = true } }
                        Text {
                            text: "R$ " + (tela.calculo ? tela.calculo.total : "0,00")
                            textFormat: Text.PlainText
                            color: Tema.tinta
                            font.family: Tema.texto
                            font.weight: Font.Bold
                            font.pixelSize: 26
                            fontSizeMode: Text.HorizontalFit
                            minimumPixelSize: 16
                            Layout.fillWidth: true
                        }
                        Text {
                            text: (tela.clienteId || campoCliente.texto ? campoCliente.texto : "Cliente e desconto") + "  ›"
                            textFormat: Text.PlainText
                            color: Tema.verdeEscuro
                            font.family: Tema.texto
                            font.weight: Font.DemiBold
                            font.pixelSize: 14
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }
                    Botao {
                        text: "Receber"
                        icone: "check"
                        altura: 48
                        enabled: tela.carrinho.length > 0
                        onClicked: tela.abrirReceber()
                    }
                }
            }
        }
    }

    // ---------- Receber ----------
    Painel {
        id: receber
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Receber R$ " + receber.total
        tamanhoTitulo: 34
        property string total: "0,00"
        property string erro: ""
        // O aviso do vale-troca sumido (restaurarPagamento) sai sozinho quando o pagamento fecha (nada falta).
        property string erroVale: ""
        // O total para o qual os valores foram preenchidos (vai no rascunho). Se a venda mudou de total depois, o
        // pagamento do rascunho volta com o aviso, que só sai quando os valores fecham com o total novo.
        property string totalConferido: total
        readonly property string avisoTotal: totalConferido === total ? ""
            : "O total da venda mudou de R$ " + totalConferido + " para R$ " + total
              + " depois que este pagamento foi preenchido. Confira o valor de cada forma."
        property var calc: null
        width: Math.min(660, Tema.largura - 24)

        RascunhoDaTela.ComparacaoDaFicha { id: inicioPagamento }
        // A comparação usa as mesmas chaves do núcleo: "valor" é dinheiro, "parcelas" e "quantidade" são números.
        function dadosPagamento() {
            const formas = []
            for (let i = 0; i < repFormas.count; i++) {
                const l = repFormas.itemAt(i)
                if (l)
                    formas.push({forma: l.forma, valor: l.campo.texto})
            }
            const vale = tela.vales.length > 0 && tela.vales[escolhaVale.indice] ? tela.vales[escolhaVale.indice].id : ""
            return {formas: formas, vale: {valor: campoVale.texto, valeId: vale},
                    parcelas: campoParcelas.texto, primeiroVencimento: campoVencimento.texto,
                    cheques: semPrazo(painelCheque.retrato())}
        }
        // As pílulas do prazo só resumem quantidade e "bom para": voltar os dois ao que era não deixa mudança.
        function semPrazo(c) {
            delete c.prazo
            return c
        }
        function estaAlterado() {
            return opened && inicioPagamento.mudou(dadosPagamento())
        }
        function restaurarPagamento(est) {
            totalConferido = est.total || total
            const formas = Array.isArray(est.formas) ? est.formas : []
            for (let i = 0; i < repFormas.count; i++) {
                const l = repFormas.itemAt(i)
                const f = formas.find(x => x && x.forma === l.forma)
                l.campo.texto = f ? String(f.valor ?? "") : ""
            }
            const vale = est.vale || {}
            // Só o MESMO vale recebe o valor guardado; nunca outro vale (nem de outro cliente).
            const valorVale = String(vale.valor ?? "").trim()
            const iv = vale.valeId ? tela.vales.findIndex(v => v.id === vale.valeId) : -1
            if (iv >= 0)
                escolhaVale.indice = iv
            campoVale.texto = iv >= 0 ? valorVale : ""
            if (iv < 0 && valorVale !== "") {
                // O aviso fica também dentro do Receber, junto do pagamento a refazer.
                const msgVale = "O vale-troca guardado não está mais disponível. Escolha outra forma para o valor de R$ " + valorVale + "."
                receber.erro = msgVale
                receber.erroVale = msgVale
                ServicosDaTela.avisar(msgVale, "info")
            }
            campoParcelas.texto = String(est.parcelas ?? "1")
            campoVencimento.texto = est.primeiroVencimento ?? ""
            painelCheque.restaurar(est.cheques)
            if (tela.trabalhoDesativadoId !== "")
                inicioPagamento.fixar(dadosPagamento())
            else if (est.base)
                inicioPagamento.fixar(est.base)
        }
        voltarUmPasso: () => {
            if (!estaAlterado())
                return false
            const fechar = () => {
                close()
                if (tela.rascunhoId !== "" || tela.temRascunhoSignificativo())
                    tela.guardarRascunhoAgora()
            }
            if (tela.trabalhoDesativadoId !== "") {
                ServicosDaTela.confirmarComManter("Descartar o pagamento?",
                    "O rascunho original será mantido.", "Descartar", fechar, "perigo", "Continuar editando")
            } else {
                ServicosDaTela.confirmarDescarteOuAnotar("Descartar o pagamento?",
                    "Anotar guarda a venda e o pagamento nos Rascunhos para terminar depois.",
                    fechar, () => {
                        if (!tela.guardarRascunhoAgora(false, true))
                            return false
                        close()
                        return true
                    })
            }
            return true
        }

        function abrirCom(total, estado) {
            receber.total = total
            receber.totalConferido = total
            receber.erro = ""
            receber.erroVale = ""
            for (let i = 0; i < repFormas.count; i++)
                repFormas.itemAt(i).campo.texto = ""
            campoParcelas.texto = "1"
            campoVencimento.texto = ""
            painelCheque.limpar()
            const rv = Api.chamar("vales_abertos", { id: tela.clienteId })
            tela.vales = rv.ok ? rv.dados : []
            campoVale.texto = ""
            let iv = tela.valeTroca ? tela.vales.findIndex(v => v.id === tela.valeTroca.id) : -1
            if (iv < 0 && tela.clienteId)
                iv = tela.vales.findIndex(v => v.clienteId === tela.clienteId)
            escolhaVale.indice = Math.max(0, iv)
            receber.open()
            const dinheiro = repFormas.itemAt(0)
            if (iv >= 0 && tela.valeTroca) {
                // Veio da troca: o vale já entra; o resto fica no dinheiro.
                const usar = Math.min(tela.centavos(tela.vales[iv].saldo), tela.centavos(total))
                campoVale.texto = tela.reais(usar)
                const resto = tela.centavos(total) - usar
                dinheiro.campo.texto = resto > 0 ? tela.reais(resto) : ""
            } else {
                dinheiro.campo.texto = total
            }
            inicioPagamento.fixar(dadosPagamento())
            const veio = estado || (tela.trabalhoDesativadoId !== "" ? tela.pagamentoDoRascunho : null)
            if (veio)
                restaurarPagamento(veio)
            atualizar()
            dinheiro.campo.focar()
        }

        function pagamentos() {
            const lista = []
            for (let i = 0; i < repFormas.count; i++) {
                const l = repFormas.itemAt(i)
                if (l.campo.texto.trim() !== "")
                    lista.push({ forma: l.forma, valor: l.campo.texto })
            }
            if (tela.vales.length > 0 && campoVale.texto.trim() !== "")
                lista.push({ forma: "vale", valor: campoVale.texto, valeId: tela.vales[escolhaVale.indice].id })
            return lista
        }

        function atualizar() {
            const r = Api.chamar("venda_calcular", tela.entrada(pagamentos()))
            if (r.ok)
                calc = r.dados
            if (erroVale !== "" && r.ok && calc && calc.falta === "0,00") {
                if (erro === erroVale)
                    erro = ""
                erroVale = ""
            }
            if (r.ok && calc.falta === "0,00" && calc.troco === "0,00")
                totalConferido = total
            if (tela.carrinho.length > 0)
                timerRascunhoVenda.restart()
        }

        // Com o total mudado, o troco pode ser só a diferença para o total antigo: pergunta antes de o dinheiro sair. A
        // resposta vale só para esta tentativa: se a venda não for concluída (o carrinho não pôde ser guardado, o Pix a
        // mais recusado), o aviso continua na janelinha e no rascunho, e a próxima tentativa pergunta de novo.
        function concluir() {
            if (avisoTotal === "" || !calc || calc.troco === "0,00") {
                tela.concluir(pagamentos())
                return
            }
            ServicosDaTela.confirmarComManter("Dar R$ " + calc.troco + " de troco?", avisoTotal, "Concluir venda",
                                              () => tela.concluir(pagamentos()), "perigo", "Conferir o pagamento")
        }

        // Clicar no nome da forma põe nela o que falta. Se nada falta (o
        // valor veio todo em dinheiro), leva o total para esta forma.
        function completarVale() {
            campoVale.texto = ""
            atualizar()
            const saldo = tela.centavos(tela.vales[escolhaVale.indice].saldo)
            const falta = calc ? tela.centavos(calc.falta) : 0
            campoVale.texto = tela.reais(Math.min(saldo, falta))
            atualizar()
            campoVale.focar()
        }

        // R8 (D-AUD-8, decisão do proprietário de 25/11/2026: "aceito o clique adicional"): nos campos de valor, o
        // Enter (às vezes o do leitor de código de barras) nunca conclui a venda. Ele passa para o campo seguinte que
        // já tem valor (o pagamento dividido) e, sem outro, para o "Concluir", que só conclui com outro Enter ali (ou
        // o clique): um Enter a mais por venda (M-N1 da revisão R2: antes, um Enter por forma de pagamento).
        function seguinte(atual) {
            const campos = []
            if (campoVale.visible)
                campos.push(campoVale)
            for (let i = 0; i < repFormas.count; i++) {
                const c = repFormas.itemAt(i).campo
                if (c && c.visible && !c.somenteLeitura)
                    campos.push(c)
            }
            const k = campos.indexOf(atual)
            for (let i = k + 1; k >= 0 && i < campos.length; i++) {
                if (campos[i].texto.trim() !== "") {
                    campos[i].focar()
                    return
                }
            }
            botaoConcluir.forceActiveFocus()
        }
        function completar(linha) {
            linha.campo.texto = ""
            atualizar()
            if (calc && calc.falta === "0,00") {
                for (let i = 0; i < repFormas.count; i++)
                    repFormas.itemAt(i).campo.texto = ""
                atualizar()
            }
            linha.campo.texto = calc ? calc.falta : ""
            atualizar()
            linha.campo.focar()
        }

        contentItem: ColumnLayout {
            spacing: 12
            // H06 (7.2): o miolo rola quando a janelinha não cabe na janela
            // (crediário em 1366 × 768, celular); o que falta, o erro e o
            // "Concluir venda" ficam sempre à vista, embaixo.
            Flickable {
                ArrastoLista {}
                id: rolagemReceber
                // A área que rola corta o que passa dela: vai até onde chegam o anel dos campos e a sombra das pílulas.
                readonly property real folga: Tema.sombraLeve.desfoque
                Layout.leftMargin: -folga
                Layout.rightMargin: -folga
                clip: true
                contentWidth: width
                contentHeight: mioloReceber.implicitHeight
                implicitWidth: mioloReceber.implicitWidth + 2 * folga
                implicitHeight: mioloReceber.implicitHeight
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumHeight: Math.min(mioloReceber.implicitHeight, 120)

                ColumnLayout {
                    id: mioloReceber
                    x: rolagemReceber.folga
                    width: rolagemReceber.width - 2 * rolagemReceber.folga
                    spacing: 12
                Nota {
                    text: "Clique no nome da forma para pôr nela o que falta. Dá para dividir entre várias."
                    font.pixelSize: 14
                    Layout.fillWidth: true
                }
                SuperficieCartao {
                    visible: !!tela.calculo && tela.calculo.encomendas > 0
                    Layout.fillWidth: true
                    radius: Tema.raioCampo
                    implicitHeight: linhaSinal.implicitHeight + 16
                    RowLayout {
                        id: linhaSinal
                        x: 14
                        y: 8
                        width: parent.width - 24
                        spacing: 10
                        Nota {
                            text: "Tem encomenda. Recebeu um sinal? Digite o sinal na forma usada e deixe o resto para a entrega (fica no Receber)."
                            font.pixelSize: 14
                            Layout.fillWidth: true
                        }
                        Botao {
                            text: "Resto na entrega"
                            tipo: "secundario"
                            altura: 36
                            onClicked: {
                                for (let i = 0; i < repFormas.count; i++) {
                                    const l = repFormas.itemAt(i)
                                    if (l.forma === "crediario") {
                                        campoParcelas.texto = "1"
                                        l.campo.texto = ""
                                        receber.atualizar()
                                        l.campo.texto = receber.calc ? receber.calc.falta : ""
                                        receber.atualizar()
                                    }
                                }
                            }
                        }
                    }
                }
                // Vale-troca (só quando há vale com saldo)
                Linha {
                    visible: tela.vales.length > 0
                    spacing: 12
                    Layout.fillWidth: true
                    Botao {
                        text: "Vale-troca"
                        tipo: "secundario"
                        Layout.preferredWidth: 220
                        onClicked: receber.completarVale()
                    }
                    Selecao {
                        id: escolhaVale
                        // Revisão 33, B4: a janelinha diz o que se escolhe (antes abria com o "Escolha" genérico).
                        tituloDaEscolha: "Qual vale-troca usar"
                        modelo: tela.vales.map(v => v.rotulo)
                        Layout.fillWidth: true
                        onEscolhido: receber.atualizar()
                    }
                    Campo {
                        id: campoVale
                        prefixo: "R$"
                        numerico: true
                        maximo: 14
                        Layout.preferredWidth: 150
                        onEditado: receber.atualizar()
                        onConfirmado: receber.seguinte(campoVale)
                    }
                }
                Repeater {
                    id: repFormas
                    model: tela.formas
                    delegate: Linha {
                        required property var modelData
                        readonly property string forma: modelData.forma
                        property alias campo: valor
                        spacing: 12
                        Layout.fillWidth: true
                        Botao {
                            text: modelData.nome + (modelData.disponivel ? "" : " · em breve")
                            tipo: "secundario"
                            enabled: modelData.disponivel
                            Layout.preferredWidth: 220
                            onClicked: receber.completar(parent)
                        }
                        Campo {
                            id: valor
                            prefixo: "R$"
                            numerico: true
                            maximo: 14
                            somenteLeitura: !modelData.disponivel
                            Layout.fillWidth: true
                            onEditado: receber.atualizar()
                            onConfirmado: receber.seguinte(valor)
                        }
                    }
                }
                // Crediário: parcelas e vencimentos
                SuperficieCartao {
                    id: painelCred
                    readonly property var cred: receber.calc ? receber.calc.crediario : null
                    visible: !!cred && cred.valor !== "0,00"
                    Layout.fillWidth: true
                    radius: Tema.raioCampo
                    implicitHeight: colunaCred.implicitHeight + 24
                    ColumnLayout {
                        id: colunaCred
                        x: 14
                        y: 12
                        width: parent.width - 28
                        spacing: 8
                        RowLayout {
                            spacing: 10
                            Layout.fillWidth: true
                            Rotulo { text: "Crediário"; Layout.fillWidth: true }
                            Pilulas {
                                nome: "Prazo do crediário"
                                numeroPara: campoParcelas
                                pequenas: true
                                modelo: [{ id: "1", nome: "30" }, { id: "2", nome: "30/60" }, { id: "3", nome: "30/60/90" }]
                                // Só fica acesa a que diz a verdade: com a data digitada, ou no dia do convênio do cliente, nenhuma.
                                atual: {
                                    const p = painelCred.cred ? painelCred.cred.parcelas[0] : null
                                    return campoVencimento.texto !== "" || (p && p.vencimento !== painelCheque.daqui30())
                                           ? "" : campoParcelas.texto
                                }
                                onEscolhido: id => {
                                    campoParcelas.texto = id
                                    campoVencimento.texto = ""
                                    receber.atualizar()
                                }
                            }
                        }
                        Linha {
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: campoParcelas
                                rotulo: "Parcelas"
                                sufixo: "×"
                                numerico: true
                                maximo: 2
                                Layout.preferredWidth: 110
                                onEditado: receber.atualizar()
                            }
                            Campo {
                                id: campoVencimento
                                rotulo: "1º vencimento"
                                dica: "Vazio: daqui a 30 dias (ou o dia do convênio)"
                                maximo: 10
                                Layout.fillWidth: true
                                onEditado: receber.atualizar()
                            }
                        }
                        Flow {
                            spacing: 14
                            Layout.fillWidth: true
                            Repeater {
                                model: painelCred.cred ? painelCred.cred.parcelas : []
                                delegate: Text {
                                    required property var modelData
                                    text: modelData.numero + "ª  " + modelData.vencimento + "  R$ " + modelData.valor
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font.family: Tema.texto
                                    font.pixelSize: 14
                                }
                            }
                        }
                        Repeater {
                            model: painelCred.cred ? painelCred.cred.avisos : []
                            delegate: Text {
                                readonly property bool ehAviso: true
                                ProtecaoAviso {}
                                required property var modelData
                                text: "⚠ " + modelData
                                textFormat: Text.PlainText
                                color: Tema.vermelho
                                font.family: Tema.texto
                                font.weight: Font.DemiBold
                                font.pixelSize: 14
                                wrapMode: Text.WordWrap
                                Layout.fillWidth: true
                            }
                        }
                        Text {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            visible: text !== ""
                            text: painelCred.cred ? painelCred.cred.erro : ""
                            textFormat: Text.PlainText
                            color: Tema.vermelho
                            font.family: Tema.texto
                            font.weight: Font.DemiBold
                            font.pixelSize: 14
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                    }
                }
                PainelCheques {
                    id: painelCheque
                    calc: receber.calc ? receber.calc.cheques : null
                    Layout.fillWidth: true
                    onMudou: receber.atualizar()
                }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 6
                Text {
                    readonly property bool ehAviso: true
                    ProtecaoAviso { visible: parent.falta }
                    readonly property bool falta: !!receber.calc && receber.calc.falta !== "0,00"
                    text: !receber.calc ? "" : falta ? "Falta R$ " + receber.calc.falta
                          : receber.calc.troco !== "0,00" ? "Troco R$ " + receber.calc.troco : "Valor certo"
                    textFormat: Text.PlainText
                    color: falta ? Tema.vermelho : Tema.verdeEscuro
                    font.family: Tema.texto
                    font.weight: Font.Bold
                    font.pixelSize: 30
                    Layout.fillWidth: true
                }
            }
            Text {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                visible: text !== ""
                text: [receber.avisoTotal, receber.erro].filter(t => t !== "").join("\n")
                textFormat: Text.PlainText
                color: Tema.vermelho
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: 15
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Linha {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao {
                    id: botaoConcluir
                    text: "Concluir venda"
                    icone: "check"
                    atalho: "Enter"
                    onClicked: receber.concluir()
                }
            }
        }
        onClosed: busca.focar()
    }

    // ---------- Venda concluída ----------
    Painel {
        id: concluida
        soInforma: true
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: tela.ultimaVenda ? "Venda " + tela.ultimaVenda.numero + " concluída" : ""
        tamanhoTitulo: 34
        width: Math.min(520, Tema.largura - 24)
        padding: 32
        cor: Tema.cartao
        contentItem: ColumnLayout {
            spacing: 12
            Text {
                visible: !!tela.ultimaVenda && tela.ultimaVenda.troco !== "0,00"
                text: tela.ultimaVenda ? "Troco R$ " + tela.ultimaVenda.troco : ""
                textFormat: Text.PlainText
                color: Tema.verdeEscuro
                font.family: Tema.texto
                font.weight: Font.Bold
                font.pixelSize: 44
            }
            Nota {
                text: tela.ultimaVenda ? "Total R$ " + tela.ultimaVenda.total + " · " + tela.ultimaVenda.pagamentos.map(p => p.nome).join(" + ") : ""
                font.pixelSize: 16
                Layout.fillWidth: true
            }
            Nota {
                visible: tela.encomendasNaVenda > 0
                text: tela.encomendasNaVenda === 1 ? "Encomenda anotada. Ela aparece em Estoque › Encomendas para pedir ao fornecedor."
                                                   : tela.encomendasNaVenda + " encomendas anotadas. Elas aparecem em Estoque › Encomendas."
                font.pixelSize: 16
                Layout.fillWidth: true
            }
            Nota {
                visible: !!tela.ultimaVenda && tela.ultimaVenda.parcelas.length > 0
                text: !tela.ultimaVenda || tela.ultimaVenda.parcelas.length === 0 ? ""
                      : "Crediário em " + tela.ultimaVenda.parcelas.length + "× · 1ª vence " + tela.ultimaVenda.parcelas[0].vencimento
                        + ". Imprima o comprovante para o cliente assinar."
                font.pixelSize: 16
                Layout.fillWidth: true
            }
            Linha {
                Layout.alignment: Qt.AlignRight
                Layout.topMargin: 8
                spacing: 10
                Botao {
                    text: "Imprimir comprovante"
                    tipo: "secundario"
                    onClicked: tela.imprimir("venda", tela.ultimaVenda.id)
                }
                Botao {
                    id: botaoNova
                    text: "Nova venda"
                    atalho: "Enter"
                    onClicked: concluida.close()
                }
            }
        }
        onOpened: botaoNova.forceActiveFocus()
        onClosed: busca.focar()
    }

    // ---------- Salvar orçamento ----------
    Painel {
        id: caixaOrcamento
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Salvar como orçamento"
        tamanhoTitulo: 32
        width: Math.min(520, Tema.largura - 24)

        RascunhoDaTela.ComparacaoDaFicha { id: inicioOrcamento }
        readonly property bool alterado: inicioOrcamento.mudou(dados())
        function dados() {
            return {validadeDias: String(parseInt(validade.texto) || 0), observacoes: obsOrcamento.texto}
        }
        function abrirCom(estado) {
            if (opened && !estado)
                return
            validade.texto = String(tela.janela.estado.validadeOrcamento || 7)
            obsOrcamento.texto = ""
            inicioOrcamento.fixar(dados())
            const veio = estado || (tela.trabalhoDesativadoId !== "" ? tela.orcamentoDoRascunho : null)
            if (veio) {
                validade.texto = String(veio.validadeDias)
                obsOrcamento.texto = veio.observacoes
                if (tela.trabalhoDesativadoId !== "")
                    inicioOrcamento.fixar(dados())
                else if (veio.base)
                    inicioOrcamento.fixar(veio.base)
            }
            open()
            validade.focar()
        }
        voltarUmPasso: () => {
            if (!alterado)
                return false
            const fechar = () => {
                close()
                if (tela.rascunhoId !== "" || tela.temRascunhoSignificativo())
                    tela.guardarRascunhoAgora()
            }
            if (tela.trabalhoDesativadoId !== "") {
                ServicosDaTela.confirmarComManter("Descartar alterações do orçamento?",
                    "O rascunho original será mantido.", "Descartar", fechar, "perigo", "Continuar editando")
            } else {
                ServicosDaTela.confirmarDescarteOuAnotar("Descartar alterações do orçamento?",
                    "Anotar guarda o orçamento nos Rascunhos para terminar depois.",
                    fechar, () => {
                        if (!tela.guardarRascunhoAgora(false, true))
                            return false
                        close()
                        return true
                    })
            }
            return true
        }

        contentItem: ColumnLayout {
            spacing: 14
            Nota {
                text: (tela.clienteNome ? "Para " + tela.clienteNome + ". " : "Sem cliente (dá para escolher na faixa Cliente). ")
                      + "O orçamento não mexe no estoque; depois ele vira venda com um clique."
                Layout.fillWidth: true
            }
            Linha {
                spacing: 10
                Campo {
                    id: validade
                    onEditado: timerRascunhoVenda.restart()
                    rotulo: "Válido por"
                    sufixo: "dias"
                    numerico: true
                    maximo: 3
                    Layout.preferredWidth: 140
                }
            }
            AreaTexto {
                id: obsOrcamento
                corretor: "orcamento_salvar"
                valorEnviado: d => d.observacoes
                onEditado: timerRascunhoVenda.restart()
                rotulo: "Observações"
                dica: "Ex.: prazo de entrega, peça sob encomenda"
                Layout.fillWidth: true
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                Botao {
                    text: "Salvar e imprimir"
                    icone: "check"
                    onClicked: tela.salvarOrcamento(parseInt(validade.texto) || 0, obsOrcamento.texto)
                }
            }
        }
        onClosed: busca.focar()
    }

    StackView.onActivated: {
        if (janela && janela.retornandoDeF11)
            return
        carregarCaixa()
        const f = Api.chamar("formas_pagamento")
        if (f.ok)
            formas = f.dados
        const abrindoOrigem = encomendaId || orcamentoId || osId
        if (encomendaId !== "") {
            const r = Api.chamar("encomenda_para_venda", { id: encomendaId })
            encomendaId = ""
            if (r.ok) {
                carrinho = r.dados.itens
                clienteId = r.dados.clienteId
                clienteNome = r.dados.clienteNome
                encomendaCarregada = r.dados.encomendaId
                encomendaNumero = r.dados.numero
                encomendaCaixa = r.dados.caixa || ""
                orcamentoCarregado = ""
            } else {
                janela.avisar(r.erro, "erro")
            }
        }
        if (orcamentoId !== "") {
            const r = Api.chamar("orcamento_carregar", { id: orcamentoId })
            orcamentoId = ""
            if (r.ok) {
                carrinho = r.dados.itens
                clienteId = r.dados.clienteId
                clienteNome = r.dados.clienteNome
                descontoTotal.texto = r.dados.desconto
                orcamentoCarregado = r.dados.orcamentoId
            } else {
                janela.avisar(r.erro, "erro")
            }
        }
        if (osId !== "") {
            const r = Api.chamar("os_para_venda", { id: osId })
            osId = ""
            if (r.ok) {
                carrinho = r.dados.itens
                clienteId = r.dados.clienteId
                clienteNome = r.dados.clienteNome
                descontoTotal.texto = r.dados.desconto
                osCarregada = r.dados.osId
                osNumero = r.dados.numero
                osCaixa = r.dados.caixa || ""
                orcamentoCarregado = ""
                encomendaCarregada = ""
            } else {
                janela.avisar(r.erro, "erro")
            }
        }
        if (valeId !== "") {
            const rv = Api.chamar("vales_abertos", { id: "" })
            const achou = rv.ok ? rv.dados.find(v => v.id === valeId) : null
            valeId = ""
            if (achou) {
                valeTroca = achou
                if (achou.clienteId && carrinho.length === 0) {
                    clienteId = achou.clienteId
                    clienteNome = achou.cliente
                    campoCliente.texto = clienteNome
                }
            }
        }
        if (abrindoOrigem)
            campoCliente.texto = clienteNome
        if (abrindoOrigem && carrinho.length && !rascunhoId)
            origem.fixar(dadosDaVenda())
        recalcular()
        if (rascunhoRecuperado && rascunhoRecuperado.estado) {
            const rec = rascunhoRecuperado
            rascunhoRecuperado = null
            rascunhoId = rec.resumo ? (rec.resumo.id || "") : ""
            rascunhoResumo = rec.resumo ? (rec.resumo.resumoSha256 || "") : ""
            exigeConferencia = !!(rec.resumo && rec.resumo.exigeConferencia)
            conferenciaAceita = false
            restaurarRetrato(rec.estado)
            rascunhoStatus = rec.resumo && rec.resumo.atualizadoTexto ? ("Rascunho retomado (" + rec.resumo.atualizadoTexto + ")") : "Rascunho retomado"
            rascunhoFalhou = false
        }
        if (trabalhoDesativadoId !== "" && inicioGerente === "")
            inicioGerente = JSON.stringify(coletarRetrato())
        if (!janela || !janela.retornandoDeF11)
            busca.focar()
    }
}
