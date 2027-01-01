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
    // Orçamento a carregar ao abrir (vindo da tela de orçamentos).
    property string orcamentoId: ""
    // Encomenda a vender na entrega (vinda de Estoque › Encomendas).
    property string encomendaId: ""
    property string encomendaCarregada: ""
    property var linhaEncomenda: null
    property string pedidoPrimeiro: ""
    property var pedidoAlternativo: null
    property string entregaConfirmada: ""
    onCarrinhoChanged: entregaConfirmada = ""
    // Ordem de serviço a entregar (vinda da Oficina).
    property string osId: ""
    property string osCarregada: ""
    property string descontoCombinado: ""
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
    property var buscasAnteriores: null
    BuscasDaTela {
        id: buscas
        nomeDaTela: "busca/TelaVender"
        onBuscaReposta: tela.buscar(true)
    }
    StackView.onRemoved: buscas.sair()
    Component.onCompleted: {
        buscas.iniciarBalcao(busca, "vender", buscasAnteriores, rascunhoRecuperado, trabalhoDesativadoId,
                            !!(osId || encomendaId || orcamentoId || valeId))
        if (busca.texto !== "")
            tela.buscar(true)
    }
    property alias trabalhoDesativadoId: registro.trabalhoDesativadoId
    property string inicioGerente: ""
    // Conferência do gerente: o que veio preenchido no pagamento e no orçamento abertos do rascunho. Abrir ou reabrir
    // a janelinha traz sempre isso, nunca o total cheio no lugar; a mudança do gerente se mede a partir daí.
    property var pagamentoDoRascunho: null
    property var orcamentoDoRascunho: null
    // Se a OS mudou ou a leitura falhou, o pagamento ainda não pôde abrir.
    property var pagamentoPendente: null
    property alias rascunhoId: registro.rascunhoId
    // Persiste no retrato quando o carrinho vazio sai dos Rascunhos e é remontado.
    property string origemTrabalhoId: ""
    // A versão do carrinho guardado que esta tela viu; o núcleo recusa gravar por cima de outra.
    property string rascunhoResumo: ""
    property bool mudancaPendente: false
    property bool exigeConferencia: false
    property bool conferenciaAceita: false
    property alias rascunhoStatus: registro.rascunhoStatus
    property alias rascunhoFalhou: registro.rascunhoFalhou
    // FALHA-04: chave da venda (e do orçamento) que está sendo montada; a
    // mesma em cada nova tentativa; nova quando começa outra (limparVenda).
    property string chaveVenda: Api.novaChave()
    property string chaveOrcamento: Api.novaChave()
    property var calculo: null
    onCalculoChanged: {
        descontoTotal.erro = calculo ? calculo.erroDesconto || "" : ""
        if (descontoCombinado && calculo && calculo.desconto !== undefined && !calculo.erroDesconto)
            descontoTotal.texto = calculo.desconto
    }
    property var resultados: []
    property bool haMaisResultados: false
    property bool buscaRecolhida: false
    readonly property var listaResultados: painelBusca.lista
    readonly property bool buscando: !buscaRecolhida && resultadosDe !== "" && resultadosDe === separarQuantidade(busca.texto).texto
    readonly property bool abrirCaixa: !!caixaEstado && !caixaAberto && !vendeNaGaveta
    readonly property real larguraTotal: Tema.largura >= Tema.medida.ficha - Tema.medida.linhaDupla * 2
                                         ? Tema.medida.janelinhaLista / 2 + Tema.e3 : Tema.medida.janelinhaLista / 2 - Tema.e5
    property var caixaEstado: null
    property string clienteId: ""
    property string clienteNome: ""
    property var clientesAchados: []
    property string clienteNaoEncontrado: ""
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
    readonly property bool compacta: !Tema.estreito && Tema.medio
    readonly property bool baixa: !Tema.estreito && Tema.altura < Tema.medida.janelinhaLista
    // Com o vão dos avisos aberto, a tela fica mais baixa e se parte nesta altura. Sem ele, 0.
    readonly property real corte: ServicosDaTela.abismoServe && height < Tema.altura - 1 ? ServicosDaTela.corteDosAvisos : 0

    // ---------- Dados ----------

    function entrada(pagamentos) {
        const dados = {
            itens: carrinho,
            tabela: 1,
            clienteId: clienteId,
            clienteNome: clienteId ? "" : clienteNome,
            desconto: descontoCombinado || descontoTotal.texto,
            pagamentos: pagamentos || [],
            observacoes: "",
            orcamentoId: orcamentoCarregado,
            validadeDias: 0,
            parcelas: parseInt(campoParcelas.texto) || 1,
            primeiroVencimento: campoVencimento.texto,
            cheques: painelCheque.dados(),
            encomendaId: encomendaCarregada || (pedidoAlternativo?.tipo === "encomenda" ? pedidoAlternativo.id : ""),
            linhaEncomenda: linhaEncomenda,
            pedidoPrimeiro: pedidoPrimeiro,
            entregaConfirmada: entregaConfirmada,
            osId: osCarregada || (pedidoAlternativo?.tipo === "os" ? pedidoAlternativo.id : ""),
            trabalhoId: trabalhoDesativadoId || rascunhoId,
            conferido: conferenciaAceita
        }
        // "" significaria "linha ausente": sem versão vista, o campo não vai.
        if ((trabalhoDesativadoId !== "" || rascunhoId !== "") && rascunhoResumo !== "")
            dados.resumoEsperado = rascunhoResumo
        return dados
    }

    function pedidoConferido(pagamentos) {
        const pedido = entrada(pagamentos)
        if (pagamentos && receber.opened && receber.calc?.crediario)
            pedido.vencimentosConferidos = receber.calc.crediario.parcelas.map(p => p.vencimento)
        if (calculo) {
            pedido.totalConferido = pagamentos && receber.opened ? receber.total : calculo.total
            pedido.descontoConferido = calculo.desconto
            pedido.itensConferidos = calculo.itens.map(i => ({
                produtoId: i.produtoId, quantidade: i.quantidade, preco: i.preco, desconto: i.desconto, total: i.total
            }))
        }
        return pedido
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
        else {
            calculo = null
            ServicosDaTela.avisar(r.erro, "erro")
        }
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
               || !!pagamentoPendente || receber.estaAlterado()
               || (origem.base !== null ? !igualAOrigem
                   : carrinho.length > 0 || campoCliente.texto.trim() !== "" || descontoTotal.texto.trim() !== "")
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
                                                total: receber.totalConferido}) : pagamentoPendente,
            desconto: descontoTotal.texto,
            parcelas: campoParcelas.texto,
            primeiroVencimento: campoVencimento.texto,
            orcamentoCarregado: orcamentoCarregado,
            encomendaCarregada: encomendaCarregada,
            linhaEncomenda: linhaEncomenda,
            pedidoPrimeiro: pedidoPrimeiro,
            pedidoAlternativo: pedidoAlternativo,
            encomendaNumero: encomendaNumero,
            encomendaCaixa: encomendaCaixa,
            osCarregada: osCarregada,
            descontoCombinado: descontoCombinado,
            osNumero: osNumero,
            osCaixa: osCaixa,
            itemAtual: itemAtual,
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
        linhaEncomenda = est.linhaEncomenda ?? null
        pedidoPrimeiro = est.pedidoPrimeiro || ""
        pedidoAlternativo = est.pedidoAlternativo || null
        encomendaNumero = est.encomendaNumero || 0
        encomendaCaixa = est.encomendaCaixa || ""
        osCarregada = est.osCarregada || ""
        descontoCombinado = est.descontoCombinado || ""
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
        calculo = null
        if (carrinho.length > 0) {
            const r = Api.chamar("venda_calcular", entrada())
            if (r.ok)
                calculo = r.dados
            else
                ServicosDaTela.avisar(r.erro, "erro")
            tirarApagadas()
        }
        pagamentoPendente = est.pagamentoEmEdicao || null
        if (pagamentoPendente && carrinho.length > 0 && calculo && receber.abrirCom(calculo.total, pagamentoPendente))
            pagamentoPendente = null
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
        linhaEncomenda = null
        carrinho = fica
        itemAtual = carrinho.length - 1
        calculo = null
        if (carrinho.length > 0) {
            const r = Api.chamar("venda_calcular", entrada())
            if (r.ok)
                calculo = r.dados
        }
        ServicosDaTela.avisar(nomes.length === 1
                      ? "A peça “" + nomes[0] + "” foi apagada e saiu do carrinho."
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
        ServicosDaTela.confirmarComManter(
            "Carrinho alterado",
            "A versão guardada mudou. Confira-a antes de continuar. O que está nesta tela não será gravado por cima dela.",
            "Abrir versão guardada",
            () => {
                const aplicar = r => {
                    if (!r.ok || !r.dados || !r.dados.estado || !r.dados.resumo) {
                        ServicosDaTela.avisar(r.erro || "Este carrinho já não está guardado. Volte e comece outro.", "erro")
                        return
                    }
                    const pagamentoAberto = receber.opened
                    if (caixaOrcamento.opened)
                        caixaOrcamento.close()
                    if (pagamentoAberto)
                        receber.close()
                    restaurarRetrato(r.dados.estado)
                    if (pagamentoAberto)
                        ServicosDaTela.avisar(receber.opened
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
                        ServicosDaTela.chamarGerente("trabalho_gerente_abrir", {
                            id: trabalhoDesativadoId, motivo: "Conferir carrinho atualizado"
                        }, aplicar)
                    else
                        aplicar(Api.chamar("trabalho_abrir", { id: rascunhoId }))
                }

                let guardou = false
                try {
                    if (trabalhoDesativadoId === "" && rascunhoId !== "") {
                        guardou = ServicosDaTela.preservarCopiaDeTrabalho({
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
                    ServicosDaTela.confirmarComManter(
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

    AvisoDaEdicao { id: avisoDaEdicao; trabalho: registro }
    RascunhoDaTela.Registro {
        id: registro
        retrato: () => tela.coletarRetrato()
        tipo: "venda"
        alvoId: tela.osCarregada || tela.encomendaCarregada || tela.orcamentoCarregado || ""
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
                        ServicosDaTela.avisar(r.erro, "erro")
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
            titulo: "Carrinho (" + qtd + cli + tot + ")",
            chaveOperacao: chaveVenda,
            exigeConferencia: exigeConferencia,
            anotar: anotar === true
        }
        if (rascunhoId !== "")
            pedido.resumoEsperado = rascunhoResumo
        const r = registro.guardar(pedido)
        if (r.ok && r.dados) {
            if (origemTrabalhoId === "")
                origemTrabalhoId = rascunhoId
            rascunhoResumo = r.dados.resumoSha256 || ""
            // Recriado depois de apagado em outro caixa: passa a pedir a conferência sem precisar reabrir.
            if (r.dados.exigeConferencia && !exigeConferencia) {
                exigeConferencia = true
                conferenciaAceita = false
            }
        } else if (r.campo === "resumoEsperado") {
            resolverMudanca()
        } else if (!avisoDaEdicao.noAbismo) {
            ServicosDaTela.avisar(r.erro || "Não foi possível guardar o carrinho.", "erro")
        }
        return r.ok && !!r.dados
    }

    function concluirRascunho() {
        timerRascunhoVenda.stop()
        const r = registro.concluir("Venda concluída ou orçamento salvo pelo gerente", false, rascunhoResumo)
        if (r && !r.ok)
            ServicosDaTela.avisar(r.erro, "erro")
        rascunhoResumo = ""
    }

    function descartarRascunho(depois) {
        timerRascunhoVenda.stop()
        if (trabalhoDesativadoId !== "") {
            const desc = campoCliente.texto.trim() || "Venda em andamento"
            ServicosDaTela.descartarTrabalhoDesativado(trabalhoDesativadoId, desc, () => {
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
                    ServicosDaTela.avisar(r.erro, "erro")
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

    RascunhoDaTela.Relogio {
        id: timerRascunhoVenda
        onVez: tela.guardarRascunhoAgora()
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
                ServicosDaTela.avisar(r.erro, "erro")
                return false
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
            if (ServicosDaTela.temRolagemPorIndice)
                ServicosDaTela.rolarAteIndice(listaCarrinho, itemAtual, ListView.Contain)
            else
                listaCarrinho.positionViewAtIndex(itemAtual, ListView.Contain)
        })
        return true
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
        if (buscaRecolhida || (buscas.textoReposto && listaResultados.currentIndex < 0)) {
            buscar(true)
            buscaRecolhida = false
            return
        }
        const r = Api.chamar("produto_por_codigo", { texto: p.texto })
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        const comparando = avisadoRepetido === p.texto && resultadosDe === p.texto
        if (comparando && r.dados.repetidos <= 1 && resultados.length > 1) {
            avisadoRepetido = ""
            resultadosDe = ""
            resultados = []
            espera.stop()
            buscar()
            ServicosDaTela.avisar("O código mudou. Confira a lista antes de continuar.", "erro")
            return
        }
        if (r.ok && r.dados.id) {
            if (adicionar(r.dados.id, p.quantidade))
                limparBusca()
            return
        }
        if (r.dados.repetidos > 1 && (!comparando || resultados.length !== r.dados.opcoes.length
                || resultados.some((x,i) => x.id !== r.dados.opcoes[i].id))) {
            espera.stop()
            laya.largar()
            haMaisResultados = false
            resultados = r.dados.opcoes
            resultadosDe = p.texto
            listaResultados.currentIndex = 0
            avisadoRepetido = p.texto
            ServicosDaTela.avisar("O código “" + p.texto + "” é de " + r.dados.repetidos + " peças. Escolha na lista qual é.", "erro")
            return
        }
        if (r.ok && r.dados.esperando > 0 && avisadoRepetido !== p.texto) {
            espera.stop()
            buscar()
            avisadoRepetido = p.texto
            ServicosDaTela.avisar("Confira o código “" + p.texto + "”. Escolha a peça pelo nome.", "erro")
            return
        }
        if (resultadosDe === p.texto && resultados.length > 0 && listaResultados.currentIndex >= 0) {
            escolherResultado(listaResultados.currentIndex)
            return
        }
        // 025: a lista só tem as parecidas, e nenhuma vem marcada.
        if (resultadosDe === p.texto && resultados.length > 0 && resultados.every(x => x.achou === "Parecida")) {
            ServicosDaTela.avisar("Só achei peças parecidas. Escolha uma na lista.", "erro")
            return
        }
        espera.stop()
        buscar()
    }

    function escolherResultado(indice) {
        const p = separarQuantidade(busca.texto)
        if (p.texto !== resultadosDe || indice < 0 || indice >= resultados.length || !buscando || laya.acabouDeTrocar())
            return
        const id = resultados[indice].id
        if (!adicionar(id, p.quantidade))
            return
        laya.aprender(resultadosDe, id)
        limparBusca()
    }

    // 025: com a lista na tela, o Laya arruma as primeiras e põe as parecidas no fim. A lista de um código repetido, ou que
    // espera conferência, fica como está.
    LayaNaBusca { id: laya }
    function pedirAoLaya(texto) {
        laya.pedir(texto, false, r => {
            if (resultadosDe !== texto || separarQuantidade(busca.texto).texto !== texto || avisadoRepetido === texto)
                return
            const atual = listaResultados.currentIndex
            const marcada = atual >= 0 && laya.marcou ? resultados[atual].id : ""
            resultados = laya.arrumar(resultados, r)
            // Se a busca comum não achou nada, só há parecidas: quem escolhe uma é a pessoa, e não o Enter.
            listaResultados.currentIndex = marcada !== "" ? resultados.findIndex(x => x.id === marcada)
                                         : atual === 0 ? 0 : -1
        })
    }

    function buscar(retomando, digitando) {
        laya.largar()
        buscaRecolhida = !!retomando && buscas.textoReposto && (!buscasAnteriores || !!carrinho.length)
        const p = separarQuantidade(busca.texto)
        if (p.texto.length < 2) {
            resultados = []
            resultadosDe = ""
            return
        }
        const dados = { texto: p.texto, inativas: false, limite: 30 }
        if (digitando) {
            Api.consultar(laya.canal, "produtos_buscar", dados, r => {
                if (separarQuantidade(busca.texto).texto === p.texto)
                    mostrarBusca(r, p.texto, false)
            })
        } else {
            mostrarBusca(Api.chamar("produtos_buscar", dados), p.texto, retomando)
        }
    }

    function mostrarBusca(r, texto, retomando) {
        if (r.ok) {
            haMaisResultados = !!r.dados.temMais
            resultados = r.dados.itens
            resultadosDe = texto
            listaResultados.currentIndex = !retomando && resultados.length > 0 ? 0 : -1
            pedirAoLaya(texto)
        } else {
            resultados = []
            resultadosDe = ""
            listaResultados.currentIndex = -1
            ServicosDaTela.avisar(r.erro, "erro")
        }
    }

    function limparBusca() {
        laya.largar()
        buscaRecolhida = false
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
            ServicosDaTela.avisar("Escolha o cliente, para avisar quando a peça chegar.", "info")
    }

    function removerItem(i) {
        linhaEncomenda = null
        pedidoPrimeiro = ""
        pedidoAlternativo = null
        const lista = carrinho.slice()
        lista.splice(i, 1)
        carrinho = lista
        itemAtual = i < itemAtual ? itemAtual - 1 : Math.min(itemAtual, lista.length - 1)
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
        linhaEncomenda = null
        pedidoPrimeiro = ""
        pedidoAlternativo = null
        encomendaNumero = 0
        encomendaCaixa = ""
        osCarregada = ""
        descontoCombinado = ""
        osNumero = 0
        osCaixa = ""
        valeTroca = null
        pagamentoPendente = null
        itemAtual = -1
        limparBusca()
    }

    function limparVenda() {
        concluirRascunho()
        limparCamposVenda()
    }

    function sugestaoVale(saldo, total) {
        return JSON.parse(Sistema.sugerir_vale(String(saldo || ""), String(total || "")))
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
        if (busca.texto !== "" && ServicosDaTela.limparBuscaAntes(daSeta)) {
            limparBusca()
        } else if (trabalhoDesativadoId !== "") {
            guardarRascunhoAgora()
            ServicosDaTela.confirmarSaidaTrabalhoDesativado(campoCliente.texto.trim() || "Venda em andamento", () => ServicosDaTela.voltar(), rascunhoFalhou)
        } else if (temRascunhoSignificativo()) {
            ServicosDaTela.confirmarDescarteOuAnotar("Descartar alterações da venda?",
                "Anotar guarda a venda nos Rascunhos para terminar depois.",
                () => tela.descartarRascunho(() => tela.limparCamposVenda()),
                () => tela.guardarRascunhoAgora(false, true))
        } else {
            if (rascunhoId !== "")
                guardarRascunhoAgora()
            if (!mudancaPendente)
                ServicosDaTela.voltar()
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
        clienteNaoEncontrado = ""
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
        clienteNaoEncontrado = r.ok && !clientesAchados.length && !clienteId ? t : ""
    }

    function escolherCliente(c) {
        esperaCliente.stop()
        clienteNaoEncontrado = ""
        clienteId = c.id
        clienteNome = c.nome
        campoCliente.texto = c.nome
        clientesAchados = []
        recalcular()
    }

    // ---------- Receber ----------

    function conferirFormas() {
        if (formas.length > 0) return true
        const f = Api.chamar("formas_pagamento")
        if (!f.ok || !f.dados.length) {
            ServicosDaTela.avisar(f.erro || "Não foi possível consultar as formas de pagamento.", "erro")
            return false
        }
        formas = f.dados
        return true
    }

    function abrirReceber() {
        if (carrinho.length === 0 && !abrirCaixa) {
            ServicosDaTela.avisar("Passe ou busque pelo menos uma peça.", "erro")
            busca.focar()
            return
        }
        if (!caixaAberto) {
            // 016 T086 (dono, 10/12): sem o botão "Caixa", o Receber conduz ao Caixa pela navegação guiada; aberto
            // o caixa, volta aqui e o recebimento abre com o carrinho como estava. Fora da gaveta não há o que abrir
            // aqui (o caixa da loja abre no outro computador): só o aviso calmo.
            // Revisão Sonnet (10/12): com outra janelinha aberta, a guia não
            // abre por baixo dela; e, se a situação do caixa ainda não foi lida, ela é lida de novo antes de decidir.
            if (ServicosDaTela.temJanelinhaAberta)
                return
            if (!caixaEstado) {
                carregarCaixa()
                if (!caixaEstado) {
                    ServicosDaTela.avisar("Não deu para conferir o caixa agora. Tente de novo em instantes.", "erro")
                    return
                }
                if (caixaAberto)
                    return abrirReceber()
            }
            if (vendeNaGaveta)
                ServicosDaTela.avisar(motivoSemCaixa, "info")
            else
                ServicosDaTela.guiar("requisito:caixa.aberto", carrinho.length ? "Conte o troco da gaveta para receber esta venda."
                                                                              : "Conte o troco da gaveta para abrir o caixa.", satisfeito => {
                    // A situação do caixa é lida de novo aqui, sem depender da ordem da volta da tela.
                    tela.carregarCaixa()
                    if (satisfeito && tela.caixaAberto && tela.carrinho.length)
                        tela.abrirReceber()
                    else
                        tela.focarBusca()
                }, carrinho.length ? "Caixa aberto. Confira o recebimento e conclua a venda." : "Caixa aberto.")
            return
        }
        // F2 também deve confirmar o campo ainda em edição antes de calcular o pagamento.
        busca.entrada.forceActiveFocus()
        // Um erro tem de levar ao item ou ao desconto, mesmo com a busca cobrindo o carrinho.
        if (buscando) {
            buscaRecolhida = true
            listaResultados.currentIndex = -1
        }
        recalcular()
        if (calculo && calculo.itens.some(i => i.erro)) {
            itemAtual = calculo.itens.findIndex(i => i.erro)
            listaCarrinho.irParaLinha(itemAtual, true)
            listaCarrinho.positionViewAtIndex(itemAtual, ListView.Contain)
            ServicosDaTela.avisar("Corrija o item destacado no carrinho.", "erro")
            return
        }
        if (calculo && calculo.erroDesconto) {
            ServicosDaTela.avisar(calculo.erroDesconto, "erro")
            descontoTotal.focarSempre()
            return
        }
        if (calculo && calculo.erroEncomenda) {
            ServicosDaTela.avisar(calculo.erroEncomenda, "erro")
            campoCliente.focar()
            return
        }
        if (!calculo) return
        if (calculo.escolhaEntrega && linhaEncomenda === null) {
            linhaDaEncomenda.abrirEscolha()
            return
        }
        if (calculo.escolherPedido && !pedidoPrimeiro) {
            escolherPedido.abrirEscolha()
            return
        }
        if (calculo.confirmarEntrega && calculo.confirmarEntrega !== entregaConfirmada) {
            const falta = calculo.confirmarEntrega
            ServicosDaTela.confirmar("Entregou toda a quantidade?", falta + "\nConfirme apenas se o cliente recebeu tudo.",
                             "Entreguei tudo", () => {
                tela.entregaConfirmada = falta
                tela.abrirReceber()
            })
            return
        }
        if (receber.abrirCom(calculo.total, pagamentoPendente))
            pagamentoPendente = null
    }

    function confirmarCarrinhoAntigo(continuar) {
        if (!exigeConferencia || conferenciaAceita)
            return false
        ServicosDaTela.confirmarComManter(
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
        ServicosDaTela.chamarGerente("venda_concluir", pedidoConferido(pagamentos), r => tela.aposConcluir(r, encomendas), chaveVenda)
    }

    function aposConcluir(r, encomendas) {
        if (!r.ok) {
            receber.erro = r.erro
            if (r.campo === "vencimentosConferidos")
                receber.atualizar()
            if (r.campo === "totalConferido") {
                recalcular()
                if (calculo && receber.opened) {
                    receber.total = calculo.total
                    receber.atualizar()
                }
            }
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
        const e = pedidoConferido()
        e.validadeDias = dias
        e.observacoes = observacoes
        ServicosDaTela.chamarGerente("orcamento_salvar", e, r => tela.aposOrcamento(r), chaveOrcamento)
    }

    function aposOrcamento(r) {
        if (!r.ok) {
            if (r.campo === "totalConferido")
                recalcular()
            ServicosDaTela.avisar(r.erro, "erro")
            if (r.campo === "resumoEsperado")
                resolverMudanca()
            return
        }
        caixaOrcamento.close()
        limparVenda()
        ServicosDaTela.avisar("Orçamento " + r.dados.numero + " salvo.", "ok")
        tela.imprimir("orcamento", r.dados.id)
    }

    function imprimir(tipo, id) {
        Api.imprimir(tipo, id, r => ServicosDaTela.avisarImpressao(r))
    }

    Timer {
        id: espera
        interval: 140
        onTriggered: tela.buscar(false, true)
    }
    Timer {
        id: esperaCliente
        interval: 200
        onTriggered: tela.buscarCliente()
    }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta
        onActivated: tela.abrirReceber()
    }
    Shortcut {
        sequence: "F6"
        enabled: tela.StackView.status === StackView.Active && tela.carrinho.length > 0 && !ServicosDaTela.temJanelinhaAberta
        onActivated: caixaOrcamento.abrirCom()
    }

    // Setas mexem nos resultados enquanto se digita na busca.
    Keys.onDownPressed: if (resultados.length > 0) { buscaRecolhida = false; laya.andar(listaResultados, 1) }
    Keys.onUpPressed: if (resultados.length > 0) { buscaRecolhida = false; laya.andar(listaResultados, -1) }

    // ---------- Tela ----------

    ColumnLayout {
        id: colunaDaTela
        anchors.fill: parent
        anchors.margins: Tema.medida.margem
        anchors.topMargin: Tema.medida.topo
        // 016 T011 (D20, caso F): o pé encosta na borda; a folga fica por dentro dele.
        anchors.bottomMargin: 0
        spacing: Tema.baixo ? Tema.e1 : Tema.medio ? Tema.e3 : Tema.medida.entreCartoes

        // Topo igual ao do Receber (pílula unida "Vender / Receber"): o
        // olho junto dos botões (016 T080). Sem o botão "Caixa" (016 T086, dono,
        // 10/12): com o caixa fechado, o "Receber" leva ao Caixa pela navegação
        // guiada. 016, item 5: o topo comum (TopoComSeta), com o título à
        // direita da seta.
        TopoComSeta {
            id: topoDaVenda
            Layout.fillWidth: true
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
                       : tela.caixaEstado.caixa + " · Caixa fechado"
            onVoltar: ServicosDaTela.retornar(true)
            Chip {
                texto: tela.valeTroca ? "Vale-troca nº " + tela.valeTroca.numero + " · R$ " + Tema.valor(tela.valeTroca.saldo) + " (vai no Receber)" : ""
                funcao: "certo"
                width: Math.min(implicitWidth, tela.width - 2 * Tema.medida.margem)
            }
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.rascunhoStatus !== "" && tela.rascunhoStatus !== avisoDaEdicao.dito && (!tela.igualAOrigem || tela.rascunhoFalhou)
                text: tela.rascunhoStatus
                color: tela.rascunhoFalhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
            }
            // 016 T080: o olho, só com o ícone, junto dos botões (antes, no canto do topo).
            Olho {}
        }

        Linha {
            visible: !!tela.calculo && (!!tela.calculo.escolhaEntrega || !!tela.calculo.avisoEntrega || !!tela.calculo.escolherPedido)
            Layout.fillWidth: true
            Selecao {
                id: escolherPedido
                objectName: "pedidoPrimeiro"
                visible: !!tela.calculo?.escolherPedido
                Layout.fillWidth: true
                tituloDaEscolha: "Qual pedido recebe a peça primeiro?"
                readonly property var alternativas: tela.pedidoAlternativo ? [tela.pedidoAlternativo] : tela.calculo?.outrosPedidos || []
                readonly property string origem: tela.osCarregada ? "os" : "encomenda"
                modelo: alternativas.length ? ["Escolha o pedido",
                    origem === "os" ? "Ordem de serviço nº " + tela.osNumero : "Encomenda nº " + tela.encomendaNumero]
                    .concat(alternativas.map(p => (p.tipo === "os" ? "Ordem de serviço nº " : "Encomenda nº ") + p.numero))
                    : ["Escolha o pedido", "Ordem de serviço", "Encomenda"]
                function sincronizar() {
                    indice = !tela.pedidoPrimeiro ? 0 : alternativas.length ? (tela.pedidoPrimeiro === origem ? 1 : 2)
                             : tela.pedidoPrimeiro === "os" ? 1 : 2
                }
                onModeloChanged: Qt.callLater(sincronizar)
                onEscolhido: {
                    const n = indice
                    const outro = alternativas[n-2]
                    tela.pedidoPrimeiro = alternativas.length ? (n === 0 ? "" : n === 1 ? origem : outro.tipo)
                                                             : ["","os","encomenda"][n]
                    tela.pedidoAlternativo = outro || null
                    tela.recalcular()
                }
            }
            Selecao {
                id: linhaDaEncomenda
                objectName: "linhaDaEncomenda"
                visible: !!tela.calculo && !!tela.calculo.escolhaEntrega
                tituloDaEscolha: "Qual item do carrinho corresponde a “" + (tela.calculo?.escolhaEntrega || "") + "”?"
                readonly property var opcoes: (tela.calculo?.itens || []).map((item, i) => ({
                    indice:i, texto:(i+1) + " · " + item.descricao + " · " + item.quantidade + " " + item.unidade,
                    peca:!item.servico && !item.apagada
                })).filter(o => o.peca)
                modelo: ["Escolher item da encomenda", "Vender sem entregar"].concat(opcoes.map(o => o.texto))
                Layout.fillWidth: true
                onModeloChanged: Qt.callLater(sincronizar)
                function sincronizar() {
                    indice = tela.linhaEncomenda === null ? 0 : tela.linhaEncomenda === -1 ? 1
                             : Math.max(0,opcoes.findIndex(o=>o.indice === tela.linhaEncomenda) + 2)
                }
                onEscolhido: {
                    tela.linhaEncomenda = indice === 0 ? null : indice === 1 ? -1 : opcoes[indice - 2].indice
                    tela.pedidoPrimeiro = ""
                    tela.pedidoAlternativo = null
                    tela.recalcular()
                }
            }
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                visible: text !== ""
                text: tela.calculo?.avisoEntrega || ""
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
            }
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
                    tela.descartarRascunho(() => ServicosDaTela.substituir("TelaReceber", buscas.passar()))
                else if (tela.temRascunhoSignificativo())
                    ServicosDaTela.confirmarComOutro("Ir para Receber?", "Anotar guarda a venda nos Rascunhos para terminar depois.",
                        "Descartar", () => tela.descartarRascunho(() => ServicosDaTela.substituir("TelaReceber", buscas.passar())),
                        "Anotar", () => {
                            if (tela.guardarRascunhoAgora(false, true))
                                ServicosDaTela.substituir("TelaReceber", buscas.passar())
                        })
                else {
                    if (tela.rascunhoId !== "")
                        tela.guardarRascunhoAgora()
                    ServicosDaTela.substituir("TelaReceber", buscas.passar())
                }
            }
        }

        RowLayout {
            id: meioDaTela
            spacing: Tema.medida.entreCartoes
            Layout.fillWidth: true
            Layout.fillHeight: true

            // ---------- Busca e carrinho ----------
            ColumnLayout {
                visible: !Tema.estreito || !tela.verLateral
                spacing: Tema.baixo ? Tema.e1 : Tema.e3
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                Layout.fillHeight: true

                Campo {
                    id: busca
                    icone: "busca"
                    camera: true
                    tamanhoFonte: Tema.letra.lista.pixelSize
                    dica: Tema.estreito ? "Código, nome ou carro" : "Buscar peça por código, nome ou carro"
                    Layout.fillWidth: true
                    onEditado: { tela.buscaRecolhida = false; buscas.textoReposto = false; espera.restart() }
                    onConfirmado: tela.confirmarBusca()
                }

                ResultadosBalcao {
                    id: painelBusca
                    visible: tela.buscando
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    itens: tela.resultados
                    haMais: tela.haMaisResultados
                    termo: tela.resultadosDe
                    onEscolher: i => tela.escolherResultado(i)
                    onLimpar: tela.limparBusca()
                }
                SuperficieCartao {
                    id: quadroCarrinho
                    visible: !tela.buscando
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.preferredHeight: quadroCarrinho.Layout.maximumHeight
                    Layout.maximumHeight: listaCarrinho.count ? cabecalhoCarrinho.height + margem + listaCarrinho.contentHeight
                                                              : Tema.medida.janelinhaLista / 2
                    readonly property real margem: cabecalhoCarrinho.visible ? 0 : Tema.raioCartao
                    CabecalhoLista {
                        id: cabecalhoCarrinho
                        width: parent.width
                        visible: listaCarrinho.count > 0 && !listaCarrinho.estreita
                        height: visible ? implicitHeight : 0
                        colunasDaLista: [
                            {largura: Tema.medida.folgaLinha}, {titulo: "Peça"},
                            {titulo: "Qtd.", largura: 2 * Tema.medida.campo, direita: true},
                            {titulo: "Preço R$", largura: 2 * Tema.medida.linha, direita: true},
                            {titulo: "Desconto", largura: 2 * Tema.medida.rotuloValor, direita: true},
                            {titulo: "Total R$", largura: 2 * Tema.medida.linha, direita: true},
                            {largura: Tema.medida.alvo}
                        ]
                    }
                    ListaBase {
                        id: listaCarrinho
                        objectName: "listaDoCarrinho"
                        footer: FolgaDoFim { objectName: "fimDeListaDoCarrinho" }
                        anchors.fill: parent
                        anchors.topMargin: cabecalhoCarrinho.height + quadroCarrinho.margem
                        // As duas vistas do carrinho precisam arredondar cada
                        // linha no mesmo pixel, também nas escalas fracionárias.
                        readonly property real inicioVisivel: mapToItem(null, 0, 0).y - contentY
                        reuseItems: true
                        readonly property bool estreita: Tema.estreito || width < Tema.medida.janelinhaMaxima - Tema.e6
                        // Manter as linhas durante a edição de um desconto, inclusive o foco e o cursor.
                        model: tela.calculo ? tela.calculo.itens.length : 0
                        onCountChanged: irParaLinha(tela.itemAtual, true)
                        readonly property int itemAtual: tela.itemAtual
                        onItemAtualChanged: irParaLinha(itemAtual, true)
                        // O vão pode encolher a lista de novo enquanto o primeiro aviso ainda está em movimento.
                        // Depois de assentar, acertar só o campo em edição, sem tentar encaixar a linha inteira.
                        onHeightChanged: if (tela.corte > 0 && activeFocus) Qt.callLater(mostrarCampo)
                        function mostrarCampo() {
                            const c = ServicosDaTela.activeFocusItem
                            if (!activeFocus || !(c instanceof TextInput) || height < c.height)
                                return
                            const y = c.mapToItem(listaCarrinho, 0, 0).y
                            if (y < 0)
                                contentY = Math.max(originY, contentY + y - Tema.e2)
                            else if (y + c.height > height)
                                contentY = Math.min(originY + contentHeight - height, contentY + y + c.height - height + Tema.e2)
                        }
                        // O Qt retém a linha atual fora da vista. Soltar o editor ainda na peça de origem,
                        // antes de reciclar o campo ou a lixeira para outra peça.
                        onContentYChanged: {
                            const l = currentItem
                            if (l && l.activeFocus && !l.cursorNaLinha && (l.y + l.height <= contentY || l.y >= contentY + height)) {
                                l.recolherCursor()
                                currentIndex = -1
                            }
                        }
                        delegate: LinhaCarrinho {
                            id: linhaDaVenda
                            required property int index
                            width: listaCarrinho.width
                            transform: Translate {
                                y: {
                                    if (!linhaDaVenda.layer.enabled)
                                        return 0
                                    const d = linhaDaVenda.Screen.devicePixelRatio
                                    const topo = (listaCarrinho.inicioVisivel + linhaDaVenda.y) * d
                                    return (Math.round(topo) - topo) / d
                                }
                            }
                            estreita: listaCarrinho.estreita
                            item: tela.calculo && tela.calculo.itens[index] ? tela.calculo.itens[index] : ({})
                            entrada: tela.carrinho[index] || ({})
                            indice: index
                            atual: tela.itemAtual === index
                            onMudou: (campo, valor) => tela.mudarItem(index, campo, valor)
                            onRemover: tela.removerItem(index)
                            onAbrirPeca: if (item.produtoId) ServicosDaTela.abrir("TelaPeca", { produtoId: item.produtoId })
                            onEncomendar: tela.alternarEncomenda(index)
                        }

                    }
                    EstadoVazio {
                        anchors.fill: parent
                        visible: !tela.carrinho.length
                        icone: height > 4 * Tema.medida.linha ? "carrinho" : ""
                        titulo: "Carrinho vazio"
                        texto: height > 3 * Tema.medida.linha ? "Digite o nome da peça ou passe o leitor de código de barras." : ""
                        acao: height > 2 * Tema.medida.linha ? "Buscar peça" : ""
                        comoLink: true
                        onAcionado: tela.focarBusca()
                    }
                }
                RowLayout {
                    id: atalhos
                    visible: !tela.buscando && !Tema.celular
                    Layout.fillWidth: true
                    // O vão de aviso pode cortar a fileira dos atalhos. Reservar o espaço dele acima dos links.
                    readonly property real fim: tela.height - (colunaDaTela.y + meioDaTela.y) - height - Tema.e2
                    readonly property real corte: tela.corte - colunaDaTela.y - meioDaTela.y
                    Layout.bottomMargin: Tema.e2 + (corte > 0 && corte <= fim + height && corte >= fim ? fim + height - corte + Tema.e2 : 0)
                    spacing: Tema.e2
                    Botao {
                        visible: !Tema.fino
                        text: "F11 · Buscar peça"
                        tipo: "discreto"
                        pequeno: true
                        onClicked: ServicosDaTela.abrirBuscaLivreF11()
                    }
                    Text {
                        visible: atalhos.width >= Tema.medida.janelinha
                        text: "3* antes do código = 3 unidades"
                        font: Tema.letra.apoio
                        color: Tema.tintaSuave
                    }
                    Item { Layout.fillWidth: true }
                    LinkAcao {
                        id: botaoOrcamento
                        objectName: "salvarOrcamento"
                        text: "Salvar como orçamento"
                        leftPadding: Tema.medida.subaba
                        Text { text: "F6"; font: Tema.letra.rotulo; color: botaoOrcamento.cor; anchors.verticalCenter: parent.verticalCenter }
                        descricao: "F6 · Salvar como orçamento"
                        enabled: tela.carrinho.length > 0
                        onClicked: caixaOrcamento.abrirCom()
                    }
                }
                Item { Layout.fillHeight: true; Layout.preferredHeight: 0; visible: !tela.buscando }
            }

            // ---------- Cliente e total ----------
            // No celular, fica numa "página" à parte (botão no rodapé).
            // 016 T011 (D20, caso F): o total é o pé e encosta na borda; a folga do fim fica por dentro dele. Quando a coluna não
            // cabe (janela baixa, avisos abertos), o total e os botões ficam presos embaixo, inteiros, e o que rola é o resto.
            Item {
                id: ladoDoTotal
                // A sombra dos cartões passa da coluna: quem corta é a moldura da rolagem, mais larga que ela.
                readonly property real beirada: Tema.estreito ? 0 : Tema.sombraCartao.desfoque
                // O corte do vão, contado daqui, e a distância que os botões guardam dele.
                readonly property real corte: tela.corte > 0 ? tela.corte - colunaDaTela.y - meioDaTela.y - y : 0
                readonly property real folga: Tema.e2
                // O total (numa linha só ou embaixo do rótulo) e a altura do pé inteiro.
                readonly property real emLinha: Math.ceil(letraDoTotal.height)
                readonly property real emPilha: rotuloDoTotal.implicitHeight + faixaDoTotal.espacamento + emLinha
                readonly property real alto: emPilha + botaoReceber.height + faixaDoTotal.espacamento
                                             + (Tema.celular ? Tema.toqueMinimo + faixaDoTotal.espacamento : 0)
                // Onde fica cada parte do pé, e até onde vai o que rola. `emLinha`: "Total a pagar" ao lado do valor.
                readonly property var pe: {
                    const e = faixaDoTotal.espacamento, dentro = faixaDoTotal.preenchimento
                    const receber = alto - emPilha - e
                    // No próprio cartão: onde o pé começa e o que sobra embaixo dele, com a janela inteira.
                    const fundo = Math.max(Tema.margem, dentro + e) + Tema.alturaSombraCartao
                    const comeco = beirada + colunaDoTotal.implicitHeight - fundo - alto
                    const sobra = height + (corte > 0 ? Tema.altura - tela.height : 0) - comeco - alto
                    // Se o corte atravessa os campos acima do total, deixe a pessoa rolar até o desconto inteiro.
                    if (sobra >= fundo && (corte <= 0 || corte >= comeco - folga)) {
                        // Cabe: só o que o corte partiria desce para baixo dele, com o que vem depois.
                        const l = []
                        let y = comeco
                        for (const a of [emPilha, receber]) {
                            if (corte > 0 && y < corte + folga && y + a > corte - folga)
                                y = corte + folga
                            l.push(y)
                            y += a + e
                        }
                        if (corte === 0 || y - e + folga + Tema.alturaSombraCartao <= height)
                            return { preso: false, emLinha: false, total: l[0], receber: l[1], topo: height, rola: height }
                    }
                    // Preso embaixo. Encurtar o total antes de tirar o cliente da vista.
                    for (const total of [emPilha, emLinha]) {
                        const l = empilhar([total, receber], sobra >= fundo ? sobra : Tema.margem)
                        const topo = l[0] - dentro, rola = corte > 0 && l[0] > corte ? corte : topo - colunaDoTotal.spacing
                        if (total === emLinha || rola - beirada >= 2 * Tema.medida.linha)
                            return { preso: true, emLinha: total === emLinha, total: l[0], receber: l[1], topo: topo, rola: rola }
                    }
                }
                // De baixo para cima, sem partir nada: o que não cabe embaixo do corte acaba logo acima dele. `margem`: a folga
                // do pé da tela, que diminui se for para mais um botão caber embaixo.
                function empilhar(partes, margem) {
                    const e = faixaDoTotal.espacamento, lugares = []
                    let y = height - margem
                    if (corte > 0) {
                        let soma = folga
                        for (let i = partes.length - 1; i > 0 && corte + soma + partes[i] + folga + Tema.alturaSombraCartao <= height; --i)
                            soma += partes[i] + e
                        y = Math.max(y, corte + soma - e)
                    }
                    for (let i = partes.length - 1; i >= 0; --i) {
                        if (corte > 0 && y > corte - folga && y - partes[i] < corte + (i > 0 ? folga : faixaDoTotal.preenchimento))
                            y = corte - folga
                        lugares[i] = y - partes[i]
                        y = lugares[i] - e
                    }
                    return lugares
                }
                visible: !tela.buscando && (!Tema.estreito || tela.verLateral)
                Layout.leftMargin: -beirada
                Layout.rightMargin: -beirada
                Layout.topMargin: -beirada
                Layout.preferredWidth: Tema.estreito ? -1 : tela.larguraTotal + 2 * beirada
                Layout.maximumWidth: Tema.estreito ? Number.POSITIVE_INFINITY : tela.larguraTotal + 2 * beirada
                Layout.fillWidth: Tema.estreito
                Layout.fillHeight: true
            Item {
                width: parent.width
                height: ladoDoTotal.pe.rola
                clip: ladoDoTotal.pe.preso
            Flickable {
                ArrastoLista {}
                id: rolagemDoTotal
                objectName: "rolagemDoTotal"
                anchors { fill: parent; leftMargin: ladoDoTotal.beirada; rightMargin: ladoDoTotal.beirada; topMargin: ladoDoTotal.beirada }
                contentWidth: width
                contentHeight: !ladoDoTotal.pe.preso ? height
                               : colunaDoTotal.implicitHeight - ladoDoTotal.alto
                interactive: contentHeight > height
                boundsBehavior: Flickable.StopAtBounds
                SeguirFoco { rolagem: rolagemDoTotal }
            ColumnLayout {
                id: colunaDoTotal
                width: rolagemDoTotal.width
                spacing: tela.baixa ? Tema.e2 : Tema.medida.entreCartoes

                Faixa {
                    RowLayout {
                        Layout.fillWidth: true
                        Text { text: "Cliente"; font: Tema.letra.tituloCartao; color: Tema.tinta; Layout.fillWidth: true }
                        Chip { texto: tela.clienteId ? "Cadastrado" : "Opcional"; funcao: tela.clienteId ? "certo" : "neutro" }
                    }
                    preenchimento: tela.baixa ? Tema.e3 : tela.compacta || Tema.estreito ? Tema.e5 : Tema.e6
                    espacamento: tela.baixa ? Tema.e1 : Tema.e3
                    Layout.fillWidth: true
                    Campo {
                        id: campoCliente
                        pesquisa: true
                        dica: "Nome, CPF, telefone ou placa"
                        Layout.fillWidth: true
                        onEditado: {
                            tela.atualizarClienteDigitado()
                            esperaCliente.restart()
                            timerRascunhoVenda.restart()
                        }
                    }
                    LinkAcao {
                        id: cadastrarCliente
                        visible: tela.clienteNaoEncontrado !== "" && tela.clienteNaoEncontrado === campoCliente.texto.trim()
                        descricao: "Cadastrar “" + tela.clienteNaoEncontrado + "”"
                        text: tamanhoDoNome.advanceWidth + Tema.medida.alvo <= campoCliente.width ? descricao : "Cadastrar cliente"
                        TextMetrics { id: tamanhoDoNome; font: cadastrarCliente.font; text: cadastrarCliente.descricao }
                        Layout.maximumWidth: campoCliente.width
                        onClicked: {
                            if (tela.guardarRascunhoAgora())
                                ServicosDaTela.abrir("TelaPessoa", {papel: "cliente"})
                        }
                    }
                    Repeater {
                        model: tela.clientesAchados
                        delegate: Rectangle {
                            required property var modelData
                            Layout.fillWidth: true
                            implicitHeight: Math.max(Tema.medida.linha, dadosCliente.implicitHeight + 2 * Tema.e1)
                            color: sobreCliente.hovered ? Tema.selecao : Tema.zebra
                            ColumnLayout {
                                id: dadosCliente
                                anchors.centerIn: parent
                                width: Math.max(0, parent.width - 2 * Tema.e2)
                                spacing: 0
                                Text {
                                    text: modelData.nome
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font.family: Tema.texto
                                    font.weight: Font.DemiBold
                                    font.pixelSize: Tema.letra.apoio.pixelSize
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: [Tema.sigilo(modelData.documento), modelData.telefone, modelData.veiculos].filter(x => !!x).join(" · ")
                                    textFormat: Text.PlainText
                                    color: Tema.tintaSuave
                                    font.family: Tema.texto
                                    font.pixelSize: Tema.letra.apoio.pixelSize
                                    wrapMode: Text.Wrap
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
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }

                Item {
                    id: peDaVenda
                    objectName: "peDaVenda"
                    palette.window: Tema.fundo
                    Layout.fillWidth: true
                    implicitHeight: faixaDoTotal.implicitHeight + Tema.alturaSombraCartao
                    implicitWidth: faixaDoTotal.implicitWidth
                    Faixa {
                        objectName: "peDaVendaCartao"
                        anchors.fill: parent
                        anchors.bottomMargin: Tema.alturaSombraCartao
                        id: faixaDoTotal
                        emDestaque: true
                        RowLayout {
                            Layout.fillWidth: true
                            Text { text: "Total"; font: Tema.letra.tituloCartao; color: Tema.tinta; Layout.fillWidth: true }
                            Text {
                                text: tela.calculo ? tela.textoQuantidade() : ""
                                textFormat: Text.PlainText
                                font: Tema.letra.apoio
                                color: Tema.tintaSuave
                            }
                        }
                        preenchimento: tela.baixa ? Tema.e3 : tela.compacta || Tema.estreito ? Tema.e5 : Tema.e6
                        espacamento: tela.baixa ? Tema.e1 : tela.compacta ? Tema.e3 : Tema.e4
                        Repeater {
                            model: tela.calculo ? [
                                ["Subtotal", "R$ " + tela.calculo.subtotal],
                                ["Desconto nos itens", tela.calculo.descontoItens !== "0,00" ? "− R$ " + tela.calculo.descontoItens : ""]
                            ].filter((l, i) => l[0] && (l[1] !== "" || i === 0)) : [["Subtotal", "R$ 0,00"]]
                            delegate: RowLayout {
                                required property var modelData
                                Layout.fillWidth: true
                                Text {
                                    text: modelData[0]
                                    textFormat: Text.PlainText
                                    color: Tema.tintaSuave
                                    font.family: Tema.texto
                                    font.pixelSize: Tema.letra.corpo.pixelSize
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: modelData[1]
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font.family: Tema.texto
                                    font.pixelSize: Tema.letra.corpo.pixelSize
                                }
                            }
                        }
                        Campo {
                            id: descontoTotal
                            rotulo: "Desconto na venda"
                            dica: "R$ ou %"
                            numerico: true
                            maximo: 10
                            Layout.fillWidth: true
                            onEditado: {
                                tela.descontoCombinado = ""
                                tela.recalcular()
                            }
                        }
                        Nota {
                            objectName: "reaisDoTotal"
                            visible: descontoTotal.texto.trim().endsWith("%") && !!tela.calculo && !tela.calculo.erroDesconto
                            text: visible ? Tema.sigiloTexto("Desconto de R$ " + tela.calculo.desconto) : ""
                            Layout.fillWidth: true
                        }
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            objectName: "gerenteNoDesconto"
                            visible: !!tela.calculo && !!tela.calculo.exigeGerente
                            text: "O desconto passou do limite. Peça a senha de um gerente."
                            Layout.fillWidth: true
                        }
                        Item { Layout.fillHeight: true }
                        // O lugar do total e dos botões (`pe`), que ficam fora da rolagem.
                        Item {
                            id: lugarDoPe
                            Layout.fillWidth: true
                            Layout.preferredHeight: ladoDoTotal.alto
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
            Item {
                id: peDoTotal
                x: ladoDoTotal.beirada + faixaDoTotal.preenchimento
                width: parent.width - 2 * x
                height: parent.height
                palette.window: faixaDoTotal.color
                Item {
                    objectName: "peDaVendaPreso"
                    visible: ladoDoTotal.pe.preso
                    // A sombra cai no papel de parede. A paleta do texto acima é a de dentro do cartão.
                    palette.window: Tema.fundo
                    x: -faixaDoTotal.preenchimento
                    y: ladoDoTotal.pe.topo
                    width: rolagemDoTotal.width
                    height: parent.height - y
                    SuperficieCartao {
                        objectName: "peDaVendaPresoCartao"
                        emDestaque: true
                        anchors.fill: parent
                        anchors.bottomMargin: Tema.alturaSombraCartao
                    }
                }
                FontMetrics { id: letraDoTotal; font: valorDoTotal.font }
                GridLayout {
                    y: ladoDoTotal.pe.total
                    width: parent.width
                    columns: ladoDoTotal.pe.emLinha ? 2 : 1
                    rowSpacing: faixaDoTotal.espacamento
                    columnSpacing: Tema.e3
                    Rotulo { id: rotuloDoTotal; text: "Total a pagar"; color: Tema.tintaSuave }
                    Text {
                        id: valorDoTotal
                        text: "R$ " + (tela.calculo ? tela.calculo.total : "0,00")
                        textFormat: Text.PlainText
                        color: Tema.acao
                        font.family: Tema.texto
                        font.weight: Font.Bold
                        font.pixelSize: tela.baixa ? Tema.letra.numero.pixelSize : tela.compacta ? Tema.letra.tituloJanelinha.pixelSize : Tema.letra.titulo.pixelSize
                        fontSizeMode: Text.HorizontalFit
                        minimumPixelSize: Tema.raioCartao
                        horizontalAlignment: ladoDoTotal.pe.emLinha ? Text.AlignRight : Text.AlignLeft
                        Layout.fillWidth: true
                    }
                }
                Botao {
                    id: botaoReceber
                    objectName: "receberNoTotal"
                    y: ladoDoTotal.pe.receber
                    width: parent.width
                    text: tela.abrirCaixa ? "Abrir caixa" : "Receber"
                    icone: tela.abrirCaixa ? "caixa" : "nota"
                    atalho: "F2"
                    motivoDesabilitado: "Passe ou busque pelo menos uma peça."
                    font.pixelSize: Tema.letra.lista.pixelSize
                    // 016 T086: com o caixa fechado também (leva a abri-lo).
                    enabled: tela.abrirCaixa || tela.carrinho.length > 0
                    onClicked: tela.abrirReceber()
                }
                Botao {
                    visible: Tema.celular
                    y: botaoReceber.y + botaoReceber.height + faixaDoTotal.espacamento
                    width: parent.width
                    text: "Salvar como orçamento"
                    tipo: "secundario"
                    enabled: tela.carrinho.length > 0
                    onClicked: caixaOrcamento.abrirCom()
                }
            }
            }
        }
        // Celular: total sempre à vista, com o botão de receber.
        Item {
            objectName: "peDaVendaEstreita"
            visible: Tema.estreito && !tela.verLateral && !tela.buscando
            Layout.fillWidth: true
            // O corte do vão não parte o total nem o Receber: o pé sobe para cima dele.
            readonly property real embaixo: tela.corte > 0 ? tela.height - tela.corte : 0
            readonly property real fim: height - rodapeLinha.y - rodapeLinha.height
            Layout.bottomMargin: embaixo > fim && embaixo < height - rodapeLinha.y ? embaixo - fim : 0
            implicitHeight: rodapeLinha.implicitHeight + Tema.e5 + Tema.margem
            SuperficieCartao {
                objectName: "peDaVendaEstreitaCartao"
                anchors.fill: parent
                anchors.bottomMargin: Tema.alturaSombraCartao
                radius: Tema.raio
                RowLayout {
                    id: rodapeLinha
                    x: Tema.e3
                    width: parent.width - 2 * x
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.verticalCenterOffset: (Tema.alturaSombraCartao - Tema.margem) / 2
                    spacing: Tema.e2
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
                            font.pixelSize: Tema.letra.numero.pixelSize
                            fontSizeMode: Text.HorizontalFit
                            minimumPixelSize: Tema.letra.corpo.pixelSize
                            Layout.fillWidth: true
                        }
                        Text {
                            text: (tela.clienteId || campoCliente.texto ? campoCliente.texto : "Cliente e desconto") + "  ›"
                            textFormat: Text.PlainText
                            color: Tema.verdeEscuro
                            font.family: Tema.texto
                            font.weight: Font.DemiBold
                            font.pixelSize: Tema.letra.apoio.pixelSize
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }
                    Botao {
                        text: tela.abrirCaixa ? "Abrir caixa" : "Receber"
                        icone: tela.abrirCaixa ? "caixa" : "nota"
                        altura: Tema.medida.seta
                        enabled: tela.abrirCaixa || tela.carrinho.length > 0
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
        width: Math.min(Tema.medida.janelinhaMaxima, Tema.largura - 2 * Tema.e3)
        property string formaAtiva: "dinheiro"

        function moverForma(origem, passo) {
            const botoes = Array.from(faixaFormas.children).filter(b => b.visible && b.enabled && b.clicked)
            const n = botoes.indexOf(origem) + passo
            if (n >= 0 && n < botoes.length)
                botoes[n].forceActiveFocus(Qt.TabFocusReason)
        }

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
                // O aviso fica dentro do Receber, junto do pagamento a refazer: ele já está aberto (abrirCom).
                const msgVale = "O vale-troca guardado não está mais disponível. Escolha outra forma para o valor de R$ " + valorVale + "."
                receber.erro = msgVale
                receber.erroVale = msgVale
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
            if (!tela.conferirFormas()) return false
            const veio = estado || (tela.trabalhoDesativadoId !== "" ? tela.pagamentoDoRascunho : null)
            const rv = Api.chamar("vales_abertos", { id: tela.clienteId })
            if (!rv.ok && (tela.valeTroca || veio?.vale?.valor)) {
                ServicosDaTela.avisar(rv.erro, "erro")
                return false
            }
            receber.total = total
            receber.totalConferido = total
            receber.erro = ""
            receber.erroVale = ""
            formaAtiva = "dinheiro"
            for (let i = 0; i < repFormas.count; i++)
                repFormas.itemAt(i).campo.texto = ""
            campoParcelas.texto = "1"
            campoVencimento.texto = ""
            painelCheque.limpar()
            tela.vales = rv.ok ? rv.dados : []
            campoVale.texto = ""
            let iv = tela.valeTroca ? tela.vales.findIndex(v => v.id === tela.valeTroca.id) : -1
            if (iv < 0 && tela.valeTroca && !estado)
                ServicosDaTela.avisar("Não encontrei o vale desta troca. Confira o pagamento.", "erro")
            if (!tela.valeTroca && tela.clienteId)
                iv = tela.vales.findIndex(v => v.clienteId === tela.clienteId)
            escolhaVale.indice = Math.max(0, iv)
            receber.open()
            const dinheiro = repFormas.itemAt(0)
            if (iv >= 0 && tela.valeTroca) {
                // Veio da troca: o vale já entra; o resto fica no dinheiro.
                const sugestao = tela.sugestaoVale(tela.vales[iv].saldo, total)
                campoVale.texto = sugestao.vale
                dinheiro.campo.texto = sugestao.dinheiro
            } else {
                dinheiro.campo.texto = total
            }
            inicioPagamento.fixar(dadosPagamento())
            if (veio)
                restaurarPagamento(veio)
            atualizar()
            // Um rascunho dividido reabre todos os valores, inclusive o que foi deixado pela metade.
            if (!dinheiro.campo.texto && campoVale.texto) {
                formaAtiva = "vale"
                campoVale.focar()
            } else {
                // Se só havia Pix, por exemplo, retomar no Pix. Dinheiro continua a um toque.
                let primeira = dinheiro
                for (let i = 0; i < repFormas.count; ++i) {
                    const linha = repFormas.itemAt(i)
                    if (linha.campo.texto && !linha.campo.somenteLeitura) {
                        primeira = linha
                        break
                    }
                }
                formaAtiva = primeira.forma
                primeira.campo.focar()
            }
            return true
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
            campoParcelas.erro = ""
            const r = Api.chamar("venda_calcular", tela.entrada(pagamentos()))
            if (!r.ok) {
                calc = null
                erro = r.erro
                timerRascunhoVenda.restart()
                return
            }
            if (!calc && !erroVale)
                erro = ""
            calc = r.dados
            if (erroVale !== "" && calc.falta === "0,00") {
                if (erro === erroVale)
                    erro = ""
                erroVale = ""
            }
            if (calc.falta === "0,00" && calc.troco === "0,00")
                totalConferido = total
            if (tela.carrinho.length > 0)
                timerRascunhoVenda.restart()
        }

        // Com o total mudado, o troco pode ser só a diferença para o total antigo: pergunta antes de o dinheiro sair. A
        // resposta vale só para esta tentativa: se a venda não for concluída (o carrinho não pôde ser guardado, o Pix a
        // mais recusado), o aviso continua na janelinha e no rascunho, e a próxima tentativa pergunta de novo.
        function concluir() {
            if (!calc) {
                atualizar()
                return
            }
            if (calc.crediario && calc.crediario.valor !== "0,00" && (!/^\d+$/.test(campoParcelas.texto) || Number(campoParcelas.texto) < 1)) {
                campoParcelas.erro = "Informe o número de parcelas."
                campoParcelas.focarSempre()
                return
            }
            if (avisoTotal === "" || calc.troco === "0,00") {
                tela.concluir(pagamentos())
                return
            }
            ServicosDaTela.confirmarComManter("Dar R$ " + calc.troco + " de troco?", avisoTotal, "Concluir venda",
                                              () => tela.concluir(pagamentos()), "perigo", "Conferir o pagamento")
        }

        // Calcule sem mexer nos campos. Se a consulta falhar, o pagamento digitado fica inteiro.
        function faltaCom(lista) {
            const r = Api.chamar("venda_calcular", tela.entrada(lista))
            if (r.ok) return r.dados.falta
            calc = null
            erro = r.erro
            return null
        }
        function completarVale() {
            const falta = faltaCom(pagamentos().filter(p => p.forma !== "vale"))
            if (falta === null) return
            const saldo = tela.vales[escolhaVale.indice].saldo
            formaAtiva = "vale"
            campoVale.texto = tela.sugestaoVale(saldo, falta).vale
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
        function completar(linha, naEntrega) {
            let falta = faltaCom(pagamentos().filter(p => p.forma !== linha.forma))
            if (falta === null) return
            if (naEntrega) {
                campoParcelas.texto = "1"
            } else if (falta === "0,00") {
                falta = faltaCom(pagamentos().filter(p => p.forma === "vale"))
                if (falta === null) return
                for (let i = 0; i < repFormas.count; i++)
                    repFormas.itemAt(i).campo.texto = ""
            }
            formaAtiva = linha.forma
            linha.campo.texto = falta
            atualizar()
            if (!naEntrega) linha.campo.focar()
        }

        contentItem: ColumnLayout {
            spacing: tela.baixa || Tema.estreito ? Tema.e1 : Tema.e3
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
                SeguirFoco { rolagem: rolagemReceber }
                Layout.fillWidth: true
                Layout.fillHeight: true
                // Só uma linha de cada vez na janela baixa com avisos: maior, o "Concluir venda" sai do cartão.
                Layout.minimumHeight: Math.min(mioloReceber.implicitHeight, Tema.medida.linhaDupla)

                ColumnLayout {
                    id: mioloReceber
                    x: rolagemReceber.folga
                    width: rolagemReceber.width - 2 * rolagemReceber.folga
                    spacing: tela.baixa || Tema.estreito ? Tema.e1 : Tema.e3
                SuperficieCartao {
                    visible: !!tela.calculo && tela.calculo.encomendas > 0
                    Layout.fillWidth: true
                    radius: Tema.raioCampo
                    implicitHeight: linhaSinal.implicitHeight + 2 * Tema.e2
                    RowLayout {
                        id: linhaSinal
                        x: Tema.e4
                        y: Tema.e2
                        width: parent.width - 2 * x
                        spacing: Tema.e2
                        Nota {
                            text: "Tem encomenda. Recebeu um sinal? Digite o sinal na forma usada e deixe o resto para a entrega (fica no Receber)."
                            font.pixelSize: Tema.letra.apoio.pixelSize
                            Layout.fillWidth: true
                        }
                        Botao {
                            text: "Resto na entrega"
                            tipo: "secundario"
                            altura: Tema.medida.aba
                            onClicked: {
                                for (let i = 0; i < repFormas.count; i++) {
                                    const l = repFormas.itemAt(i)
                                    if (l.forma === "crediario")
                                        receber.completar(l, true)
                                }
                            }
                        }
                    }
                }
                Flow {
                    id: faixaFormas
                    Layout.fillWidth: true
                    spacing: Tema.e2
                    Repeater {
                        id: botoesFormas
                        model: tela.formas
                        delegate: Botao {
                            id: botaoDaForma
                            required property int index
                            required property var modelData
                            readonly property var linha: repFormas.count > index ? repFormas.itemAt(index) : null
                            text: modelData.nome + (modelData.disponivel ? "" : " · em breve")
                            tipo: receber.formaAtiva === modelData.forma ? "principal" : "secundario"
                            altura: Tema.medida.aba
                            enabled: modelData.disponivel
                            icone: !cheio && linha && linha.campo.texto !== "" ? "check" : ""
                            Keys.onRightPressed: receber.moverForma(botaoDaForma, 1)
                            Keys.onLeftPressed: receber.moverForma(botaoDaForma, -1)
                            onClicked: {
                                if (linha && receber.formaAtiva === linha.forma && linha.campo.texto === "")
                                    receber.formaAtiva = ""
                                else if (linha)
                                    receber.completar(linha)
                            }
                        }
                    }
                    Botao {
                        id: botaoDoVale
                        text: "Vale-troca"
                        visible: tela.vales.length > 0
                        tipo: receber.formaAtiva === "vale" ? "principal" : "secundario"
                        altura: Tema.medida.aba
                        Keys.onLeftPressed: receber.moverForma(botaoDoVale, -1)
                        onClicked: receber.completarVale()
                    }
                }
                // Vale-troca (só quando há vale com saldo)
                Linha {
                    visible: tela.vales.length > 0 && (campoVale.texto !== "" || receber.formaAtiva === "vale" || tela.vales.length > 1)
                    spacing: Tema.e3
                    Layout.fillWidth: true
                    Selecao {
                        id: escolhaVale
                        // Revisão 33, B4: a janelinha diz o que se escolhe (antes abria com o "Escolha" genérico).
                        tituloDaEscolha: "Qual vale-troca usar"
                        modelo: tela.vales.map(v => Tema.sigiloTexto(v.rotulo))
                        Layout.fillWidth: true
                        onEscolhido: receber.atualizar()
                    }
                    Campo {
                        id: campoVale
                        rotulo: "Vale-troca"
                        prefixo: "R$"
                        numerico: true
                        maximo: 14
                        Layout.preferredWidth: Tema.medida.janelinha / 3
                        onEditado: receber.atualizar()
                        onConfirmado: receber.seguinte(campoVale)
                    }
                }
                GridLayout {
                    Layout.fillWidth: true
                    columns: Tema.fino ? 1 : 2
                    columnSpacing: Tema.e4
                    rowSpacing: Tema.e2
                    uniformCellWidths: true
                    Repeater {
                        id: repFormas
                        model: tela.formas
                        delegate: Campo {
                            id: valor
                            required property var modelData
                            required property int index
                            readonly property string forma: modelData.forma
                            readonly property var campo: valor
                            rotulo: modelData.nome
                            visible: texto !== "" || receber.formaAtiva === forma
                            prefixo: "R$"
                            numerico: true
                            maximo: 14
                            somenteLeitura: !modelData.disponivel
                            Layout.fillWidth: true
                            onEditado: receber.atualizar()
                            onConfirmado: receber.seguinte(valor)
                            entrada.onActiveFocusChanged: if (entrada.activeFocus) receber.formaAtiva = forma
                            // Pelo teclado, Tab continua indo ao botão da próxima forma.
                            entrada.KeyNavigation.tab: index + 1 < botoesFormas.count ? botoesFormas.itemAt(index + 1) : null
                        }
                    }
                }
                Nota {
                    visible: receber.opened && !!receber.calc && receber.pagamentos().length === 1
                    text: "Toque em outra forma para dividir o pagamento."
                    font: Tema.letra.apoio
                    Layout.fillWidth: true
                }
                // Crediário: parcelas e vencimentos
                SuperficieCartao {
                    id: painelCred
                    readonly property var cred: receber.calc ? receber.calc.crediario : null
                    visible: !!cred && cred.valor !== "0,00"
                    Layout.fillWidth: true
                    radius: Tema.raioCampo
                    implicitHeight: colunaCred.implicitHeight + 2 * Tema.e3
                    ColumnLayout {
                        id: colunaCred
                        x: Tema.e4
                        y: Tema.e3
                        width: parent.width - 2 * x
                        spacing: Tema.e2
                        Chip {
                            readonly property var credito: painelCred.cred
                            texto: credito?.disponivel == null ? ""
                                  : credito.excesso ? "Passa do limite em R$ " + Tema.valor(credito.excesso)
                                  : credito.disponivel ? "Limite disponível R$ " + Tema.valor(credito.disponivel)
                                  : "Sem limite de crédito"
                            funcao: credito?.excesso ? "atencao" : credito?.disponivel ? "certo" : "neutro"
                            Layout.maximumWidth: colunaCred.width
                        }
                        RowLayout {
                            spacing: Tema.e2
                            Layout.fillWidth: true
                            Rotulo {
                                text: tela.clienteNome || "Crediário"
                                Layout.fillWidth: true
                                visible: !Tema.fino
                            }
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
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: campoParcelas
                                rotulo: "Parcelas"
                                sufixo: "×"
                                numerico: true
                                maximo: 2
                                Layout.preferredWidth: 2 * Tema.medida.linha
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
                        ColumnLayout {
                            spacing: Tema.e2
                            Layout.fillWidth: true
                            Repeater {
                                model: painelCred.cred ? painelCred.cred.parcelas : []
                                delegate: Text {
                                    required property var modelData
                                    text: modelData.numero + "ª  " + modelData.vencimento + "  R$ " + modelData.valor
                                    textFormat: Text.PlainText
                                    color: Tema.tintaNo(palette.window)
                                    font.family: Tema.texto
                                    font.pixelSize: Tema.letra.apoio.pixelSize
                                }
                            }
                        }
                        Repeater {
                            model: painelCred.cred ? painelCred.cred.avisos : []
                            delegate: Text {
                                readonly property bool ehAviso: true
                                ProtecaoAviso {}
                                required property var modelData
                                text: Tema.sigiloTexto(modelData)
                                textFormat: Text.PlainText
                                color: Tema.vermelhoNo(palette.window)
                                font.family: Tema.texto
                                font.weight: Font.DemiBold
                                font.pixelSize: Tema.letra.apoio.pixelSize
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
                            color: Tema.vermelhoNo(palette.window)
                            font.family: Tema.texto
                            font.weight: Font.DemiBold
                            font.pixelSize: Tema.letra.apoio.pixelSize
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
                Text {
                    text: "Total informado"
                    font: Tema.letra.corpo
                    color: Tema.tintaNo(palette.window)
                    Layout.fillWidth: true
                }
                Text {
                    text: receber.calc?.pago ? "R$ " + receber.calc.pago : "—"
                    textFormat: Text.PlainText
                    font: Tema.letra.tituloCartao
                    color: Tema.tintaNo(palette.window)
                }
            }
            RowLayout {
                Layout.fillWidth: true
                Text {
                    readonly property bool ehAviso: true
                    ProtecaoAviso { visible: parent.falta }
                    readonly property bool falta: !!receber.calc && receber.calc.falta !== "0,00"
                    text: !receber.calc ? "" : falta ? "Falta R$ " + receber.calc.falta
                          : "Troco R$ " + receber.calc.troco
                    textFormat: Text.PlainText
                    color: falta ? Tema.vermelhoNo(palette.window) : Tema.verdeEscuroNo(palette.window)
                    font.family: Tema.texto
                    font.weight: Font.Bold
                    font.pixelSize: Tema.letra.numero.pixelSize
                    fontSizeMode: Text.HorizontalFit
                    minimumPixelSize: Tema.letra.corpo.pixelSize
                    Layout.fillWidth: true
                }
            }
            Text {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                visible: text !== ""
                text: [receber.avisoTotal, receber.erro].filter(t => t !== "").join("\n")
                textFormat: Text.PlainText
                color: Tema.vermelhoNo(palette.window)
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: Tema.letra.corpo.pixelSize
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Linha {
                Layout.alignment: Qt.AlignRight
                spacing: Tema.e2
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
        cor: Tema.cartao
        contentItem: ColumnLayout {
            spacing: Tema.e3
            Chip { texto: "Pagamento registrado."; funcao: "certo" }
            Text {
                visible: !!tela.ultimaVenda && tela.ultimaVenda.troco !== "0,00"
                text: tela.ultimaVenda ? "Troco R$ " + tela.ultimaVenda.troco : ""
                textFormat: Text.PlainText
                color: Tema.verdeEscuroNo(palette.window)
                font.family: Tema.texto
                font.weight: Font.Bold
                font.pixelSize: Tema.medida.aba
                Layout.fillWidth: true
                fontSizeMode: Text.HorizontalFit
                minimumPixelSize: Tema.letra.tituloCartao.pixelSize
            }
            Nota {
                text: tela.ultimaVenda ? "Total R$ " + tela.ultimaVenda.total + " · " + tela.ultimaVenda.pagamentos.map(p => p.nome).join(" + ") : ""
                font.pixelSize: Tema.letra.corpo.pixelSize
                Layout.fillWidth: true
            }
            Nota {
                visible: tela.encomendasNaVenda > 0
                text: tela.encomendasNaVenda === 1 ? "Encomenda anotada. Ela aparece em Estoque › Encomendas para pedir ao fornecedor."
                                                   : tela.encomendasNaVenda + " encomendas anotadas. Elas aparecem em Estoque › Encomendas."
                font.pixelSize: Tema.letra.corpo.pixelSize
                Layout.fillWidth: true
            }
            Nota {
                visible: !!tela.ultimaVenda && tela.ultimaVenda.parcelas.length > 0
                text: !tela.ultimaVenda || tela.ultimaVenda.parcelas.length === 0 ? ""
                      : "Crediário em " + tela.ultimaVenda.parcelas.length + "× · 1ª vence " + tela.ultimaVenda.parcelas[0].vencimento
                        + ". Imprima o comprovante para o cliente assinar."
                font.pixelSize: Tema.letra.corpo.pixelSize
                Layout.fillWidth: true
            }
            Linha {
                Layout.alignment: Qt.AlignRight
                Layout.topMargin: Tema.e2
                spacing: Tema.e2
                Botao {
                    text: "Imprimir comprovante"
                    icone: "impressora"
                    tipo: "secundario"
                    onClicked: tela.imprimir("venda", tela.ultimaVenda.id)
                }
                Botao {
                    id: botaoNova
                    text: "Nova venda"
                    icone: "mais"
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

        RascunhoDaTela.ComparacaoDaFicha { id: inicioOrcamento }
        readonly property bool alterado: inicioOrcamento.mudou(dados())
        function dados() {
            return {validadeDias: validade.texto, observacoes: obsOrcamento.texto}
        }
        function abrirCom(estado) {
            if (opened && !estado)
                return
            if (!estado && tela.pagamentoPendente) {
                ServicosDaTela.avisar("Confira o pagamento em Receber antes de fazer um orçamento.", "erro")
                return
            }
            const loja = ServicosDaTela.estado
            validade.erro = ""
            validade.texto = String(loja.validadeOrcamento || 7)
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
            spacing: tela.baixa || Tema.estreito ? Tema.e1 : Tema.e4
            Text {
                text: tela.clienteNome || "Balcão"
                textFormat: Text.PlainText
                font: Tema.letra.tituloCartao
                color: Tema.tintaNo(palette.window)
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            Nota {
                text: (tela.clienteNome ? "" : "Dá para escolher no quadro Cliente. ")
                      + "O orçamento não mexe no estoque; depois ele vira venda com um clique."
                Layout.fillWidth: true
            }
            // Em janela baixa, a data desce e dá lugar às observações ao lado do prazo.
            GridLayout {
                columns: 2
                rowSpacing: tela.baixa || Tema.estreito ? Tema.e1 : Tema.e4
                columnSpacing: Tema.e2
                Layout.fillWidth: true
                Campo {
                    id: validade
                    Layout.row: 0
                    Layout.column: 0
                    Layout.alignment: Qt.AlignTop
                    onEditado: { erro = ""; timerRascunhoVenda.restart() }
                    rotulo: "Válido por"
                    sufixo: "dias"
                    numerico: true
                    maximo: 3
                    Layout.preferredWidth: 2 * Tema.medida.linhaDupla
                    onConfirmado: obsOrcamento.focar()
                }
                Text {
                    objectName: "dataDaValidade"
                    text: {
                        const dias = validade.texto.trim()
                        if (!/^\d+$/.test(dias) || Number(dias) < 1 || Number(dias) > 365) return ""
                        const ate = new Date()
                        ate.setDate(ate.getDate() + Number(dias))
                        return "até " + Qt.formatDate(ate, "dd/MM/yyyy")
                    }
                    textFormat: Text.PlainText
                    color: Tema.tintaNo(palette.window)
                    font: Tema.letra.corpo
                    Layout.row: tela.baixa ? 1 : 0
                    Layout.column: tela.baixa ? 0 : 1
                    Layout.fillWidth: !tela.baixa
                    Layout.alignment: Qt.AlignBottom
                    Layout.bottomMargin: Tema.e3
                    wrapMode: Text.Wrap
                }
                AreaTexto {
                    id: obsOrcamento
                    corretor: "orcamento_salvar"
                    valorEnviado: d => d.observacoes
                    onEditado: timerRascunhoVenda.restart()
                    rotulo: "Observações"
                    dica: "Ex.: prazo de entrega, peça sob encomenda"
                    Layout.row: tela.baixa ? 0 : 1
                    Layout.column: tela.baixa ? 1 : 0
                    Layout.rowSpan: tela.baixa ? 2 : 1
                    Layout.columnSpan: tela.baixa ? 1 : 2
                    Layout.fillWidth: true
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: Tema.e2
                Text {
                    text: "Total   R$ " + (tela.calculo?.total || "0,00")
                    textFormat: Text.PlainText
                    font: Tema.letra.tituloCartao
                    color: Tema.tintaNo(palette.window)
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
                Botao {
                    text: "Salvar e imprimir"
                    icone: "impressora"
                    onClicked: {
                        const dias = validade.texto.trim()
                        if (!/^\d+$/.test(dias) || Number(dias) < 1 || Number(dias) > 365) {
                            validade.erro = "Use de 1 a 365 dias."
                            validade.focarSempre()
                            return
                        }
                        tela.salvarOrcamento(Number(dias), obsOrcamento.texto)
                    }
                }
            }
        }
        onClosed: busca.focar()
    }

    StackView.onActivated: {
        if (ServicosDaTela.retornandoDeF11)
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
                ServicosDaTela.avisar(r.erro, "erro")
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
                ServicosDaTela.avisar(r.erro, "erro")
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
                descontoCombinado = r.dados.desconto || ""
                osNumero = r.dados.numero
                osCaixa = r.dados.caixa || ""
                orcamentoCarregado = ""
            } else {
                ServicosDaTela.avisar(r.erro, "erro")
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
        else if (clienteNaoEncontrado !== "" && campoCliente.texto.trim() === clienteNaoEncontrado)
            buscarCliente()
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
        if (!ServicosDaTela.retornandoDeF11)
            busca.focar()
    }
}
