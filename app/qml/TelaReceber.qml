import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Templates as T
import QtQuick.Layouts
import rustinho

// Receber: quem deve no crediário, as parcelas de cada um e o pagamento.
FocusScope {
    id: tela
    property var anotacao: null
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Receber"
    // Cliente a abrir direto (vindo de outra tela).
    property string clienteInicial: ""
    property string buscaInicial: ""

    property var painel: null
    property var conta: null          // conta do cliente escolhido
    property string clienteId: ""
    property var marcadas: []         // ids das parcelas escolhidas
    property bool todas: false        // mostrar pagas e canceladas
    property var formas: []
    property bool buscou: false
    // R2 (REC-1 / REC-2): retrato único do recebimento / lançamento de dívida em andamento.
    property var rascunhoRecuperado: null
    property bool comDestino: false
    property var buscasAnteriores: null
    BuscasDaTela {
        id: buscas
        nomeDaTela: "busca/TelaVender"
        onBuscaReposta: tela.carregarPainel()
    }
    StackView.onRemoved: {
        // Os painéis ficam sobre a janela, fora da pilha. A entrada já pode
        // aparecer antes da destruição da tela que saiu.
        for (const painel of [motivo, pagar, feito, lancar])
            if (painel.visible) painel.close()
        buscas.sair()
    }
    Component.onCompleted: {
        buscas.iniciarBalcao(busca, "receber", buscasAnteriores, rascunhoRecuperado, trabalhoDesativadoId,
                            comDestino || (clienteInicial !== "" && !rascunhoRecuperado?.estado), buscaInicial)
    }
    property alias trabalhoDesativadoId: registro.trabalhoDesativadoId
    property string inicioGerente: ""
    // Conferência do gerente: o preenchimento que veio na janelinha aberta do rascunho. Abrir ou reabrir a janelinha
    // traz sempre ele, nunca o valor cheio no lugar; a mudança do gerente se mede a partir dele.
    property var pagarDoRascunho: null
    property var lancarDoRascunho: null
    property alias rascunhoId: registro.rascunhoId
    // Revisão 11, 2.3.A: a cópia de um trabalho guarda o ID da origem; o recebimento dela é o mesmo do original.
    property string origemTrabalhoId: ""
    property alias rascunhoStatus: registro.rascunhoStatus
    property alias rascunhoFalhou: registro.rascunhoFalhou
    // 016 T088: a situação do caixa deste computador, com a mesma regra da venda (TelaVender): o recebimento do
    // crediário pede o caixa aberto aqui, ou o caixa da loja aberto na gaveta.
    property var caixaEstado: null
    readonly property bool vendeNaGaveta: !!caixaEstado && !caixaEstado.aberto && !!caixaEstado.lojaToda
                                          && !caixaEstado.souGaveta
    readonly property bool caixaAberto: !!caixaEstado && (caixaEstado.aberto || (vendeNaGaveta && !!caixaEstado.caixaDaLoja))

    function coletarRetrato() {
        return {
            origemTrabalhoId: origemTrabalhoId,
            clienteId: clienteId,
            marcadas: marcadas,
            todas: todas,
            pagarAberto: pagar.emUso,
            pagar: pagar.emUso ? Object.assign({
                valor: valor.texto,
                juros: juros.texto,
                desconto: desconto.texto,
                forma: pagar.forma,
                chave: pagar.chave,
                cheques: chequesReceber.retrato(),
                saldo: pagar.saldoConferido
            }, desconto.texto.includes("%") ? {
                baseDesconto: pagar.baseDesconto, conferirPorcentagem: pagar.conferirPorcentagem
            } : {}) : null,
            lancarAberto: lancar.emUso,
            lancar: lancar.emUso ? {
                cliente: lancar.cliente,
                clienteNome: lancar.clienteNome,
                campoCliente: campoCliente.texto,
                descricao: descricao.texto,
                valor: valorDivida.texto,
                parcelas: parcelas.texto,
                vencimento: vencimento.texto,
                chave: lancar.chave
            } : null
        }
    }

    function restaurarRetrato(est) {
        if (!est || typeof est !== "object")
            return
        origemTrabalhoId = typeof est.origemTrabalhoId === "string" ? est.origemTrabalhoId : ""
        todas = !!est.todas
        carregarPainel()
        if (typeof est.clienteId === "string" && est.clienteId !== "") {
            abrirCliente(est.clienteId, true)
        }
        const escolhidas = Array.isArray(est.marcadas) ? est.marcadas : []
        if (Array.isArray(est.marcadas))
            marcadas = est.marcadas
        const pagamento = est.pagarAberto && est.pagar ? Object.assign({}, est.pagar, {marcadas: escolhidas}) : null
        if (trabalhoDesativadoId !== "") {
            pagarDoRascunho = pagamento
            lancarDoRascunho = est.lancarAberto && est.lancar || null
        }
        if (pagamento && !conta) {
            // Sem a conta, a guarda da pilha substituiria o pagamento pela lista de parcelas.
            rascunhoId = ""
            origemTrabalhoId = ""
            marcadas = []
            ServicosDaTela.avisar("O pagamento continua nos Rascunhos. Tente abrir de novo.", "erro")
            return
        }
        if (pagamento) {
            Qt.callLater(() => {
                pagar.abrirCom()
                if (trabalhoDesativadoId === "")
                    preencherPagamento(pagamento)
            })
            return
        }
        const sairam = parcelasQueSairam(escolhidas)
        if (sairam !== "")
            ServicosDaTela.avisar(sairam, "info")
        if (est.lancarAberto && est.lancar) {
            Qt.callLater(() => {
                lancar.abrirCom(conta)
                if (trabalhoDesativadoId === "")
                    preencherDivida(est.lancar)
            })
        }
    }

    // As parcelas marcadas no rascunho que já foram pagas ou canceladas.
    function parcelasQueSairam(ids) {
        const n = !conta ? 0 : ids.filter(id => !conta.parcelas.some(p => p.id === id && p.situacao !== "paga"
                                                                          && p.situacao !== "cancelada")).length
        return n === 0 ? "" : n === 1 ? "1 parcela do rascunho já não está em aberto."
                                      : n + " parcelas do rascunho já não estão em aberto."
    }

    // O desconto e o valor do rascunho valiam para as parcelas e a dívida de então. Se mudaram, o que veio pode dar
    // troco indevido ou um desconto que não vale mais: a janelinha pede para conferir.
    function avisoDoPagamento(p) {
        const conferir = " Confira o desconto e o valor, que vieram do rascunho."
        const sairam = parcelasQueSairam(p.marcadas)
        if (sairam !== "")
            return sairam + conferir
        if (JSON.stringify(marcadas.slice().sort()) !== JSON.stringify(p.marcadas.slice().sort()))
            return "As parcelas marcadas mudaram." + conferir
        if (pagar.calc && pagar.saldoConferido !== pagar.calc.saldo)
            return "A dívida mudou depois que o rascunho foi guardado." + conferir
        return ""
    }

    function preencherPagamento(p) {
        if (p.forma)
            pagar.forma = p.forma
        if (p.juros !== undefined)
            juros.texto = p.juros
        if (p.desconto !== undefined)
            desconto.texto = p.desconto
        pagar.baseDesconto = p.baseDesconto || ""
        pagar.conferirPorcentagem = !!p.conferirPorcentagem || (p.baseDesconto === undefined && desconto.texto.includes("%"))
        if (p.valor !== undefined)
            valor.texto = p.valor
        if (p.chave)
            pagar.chave = p.chave
        if (p.cheques)
            chequesReceber.restaurar(p.cheques)
        if (p.saldo)
            pagar.saldoConferido = p.saldo
        pagar.atualizar()
        pagar.descontoDoRascunho = pagar.calc ? pagar.calc.desconto : ""
        pagar.avisoRascunho = avisoDoPagamento(p)
    }

    function preencherDivida(d) {
        lancar.cliente = d.cliente || ""
        lancar.clienteNome = d.clienteNome || ""
        campoCliente.texto = d.campoCliente ?? d.clienteNome ?? ""
        descricao.texto = d.descricao || ""
        valorDivida.texto = d.valor || ""
        parcelas.texto = d.parcelas ?? "1"
        vencimento.texto = d.vencimento || ""
        if (d.chave)
            lancar.chave = d.chave
        lancar.atualizar()
    }

    RascunhoDaTela.ComparacaoDaFicha { id: inicioPagamento }
    RascunhoDaTela.ComparacaoDaFicha { id: inicioDivida }

    function dadosPagamento() {
        return {valor: valor.texto, juros: juros.texto, desconto: desconto.texto, baseDesconto: pagar.baseDesconto, forma: pagar.forma,
                cheques: chequesReceber.dados()}
    }

    function dadosDivida() {
        return {cliente: lancar.cliente, campoCliente: campoCliente.texto, descricao: descricao.texto,
                valor: valorDivida.texto, parcelas: parcelas.texto, vencimento: vencimento.texto}
    }

    function temRascunhoSignificativo() {
        return (pagar.emUso && clienteId !== "" && pagar.alterado)
               || (lancar.emUso && lancar.alterado)
               || (clienteId !== "" && marcadas.length > 0)
    }

    // Conferência do gerente (rascunho de usuário desativado): nada se guarda; `inicioGerente` é o retrato da tela
    // quando abriu. A janelinha aberta se compara com o que ela tinha ao abrir (`alterado`), e fechada não conta.
    function retratoDaConferencia() {
        const r = coletarRetrato()
        return JSON.stringify(Object.assign(r, {marcadas: r.marcadas.slice().sort(), pagarAberto: false, pagar: null,
                                                lancarAberto: false, lancar: null}))
    }
    function mudouNaConferencia() {
        return inicioGerente !== "" && ((pagar.emUso && pagar.alterado) || (lancar.emUso && lancar.alterado)
                                        || retratoDaConferencia() !== inicioGerente)
    }

    // T081 F2: `anotar` vem do "Anotar" da janelinha de descartar; devolve true quando o núcleo guardou.
    AvisoDaEdicao { id: avisoDaEdicao; trabalho: registro }
    RascunhoDaTela.Registro {
        id: registro
        retrato: () => tela.coletarRetrato()
        tipo: "receber"
        alvoId: tela.clienteId || lancar.cliente || ""
    }

    function guardarRascunhoAgora(anotar) {
        const pausaPendente = timerRascunhoReceber.running
        timerRascunhoReceber.stop()
        if (trabalhoDesativadoId !== "") {
            rascunhoFalhou = mudouNaConferencia()
            return false
        }
        // 019 (volta 3 da junção): a pessoa desfez tudo e, antes da pausa de 600 ms, veio o F11, a troca de usuário
        // ou o fechamento do programa. Quem retira é o desfazer da pessoa (a mesma regra da pausa), nunca o guardar.
        if (pausaPendente && anotar !== true && desfezTudo())
            return encerrarRascunhoVazio() !== false
        // Revisão 11, 2.3.B: desmarcar todas as parcelas do cliente por um momento ainda é a mesma operação. Com o
        // cliente aberto e nenhuma janelinha em uso, o retrato vazio também se guarda (o ID e a chave continuam).
        // 019 (volta 2 da junção): guardar nunca retira o rascunho. Ele só sai pelo Descartar ou quando a própria
        // pessoa desfaz tudo (aoEditarRascunho e voltarDoPainel); o Anotar, o "Ver o registro", a guia, o F11 e a
        // troca de usuário só guardam ou deixam o rascunho como está.
        if (!temRascunhoSignificativo()) {
            const listaComCliente = rascunhoId !== "" && clienteId !== "" && !pagar.emUso && !lancar.emUso
            if (!listaComCliente)
                return false
        }
        const nomeCli = (lancar.emUso ? campoCliente.texto.trim() : conta?.nome) || "Cliente"
        const tituloRec = lancar.emUso
                        ? ("Lançar dívida · " + nomeCli + (valorDivida.texto.trim() !== "" ? " · R$ " + valorDivida.texto.trim() : ""))
                        : ("Recebimento · " + nomeCli + (marcadas.length > 0 ? " (" + marcadas.length + (marcadas.length === 1 ? " parcela)" : " parcelas)") : ""))
        const chaveOp = lancar.emUso ? lancar.chave : (pagar.emUso ? pagar.chave : "")
        const r = registro.guardar({
            titulo: tituloRec,
            baseAtualizadoEm: conta && conta.revisaoBase ? conta.revisaoBase : "",
            chaveOperacao: chaveOp,
            anotar: anotar === true
        }, temRascunhoSignificativo())
        return r.ok && !!r.dados
    }
    function encerrarRascunhoVazio() {
        timerRascunhoReceber.stop()
        if (trabalhoDesativadoId !== "" || rascunhoId === "" || temRascunhoSignificativo())
            return
        const retirada = Api.chamar("trabalho_concluir", {
            id: rascunhoId,
            tipo: "receber",
            alvoId: clienteId || lancar.cliente || ""
        })
        if (!retirada.ok) {
            rascunhoStatus = "Não foi possível retirar o rascunho anterior"
            rascunhoFalhou = true
            ServicosDaTela.avisar(rascunhoStatus + ". Confira os Rascunhos antes de continuar.", "erro")
            return false
        }
        rascunhoId = ""
        origemTrabalhoId = ""
        // 019 (item 3 do parecer): com a janelinha ainda em uso, a chave da operação continua (a pessoa segue nela).
        if (!pagar.emUso)
            pagar.chave = ""
        if (!lancar.emUso)
            lancar.chave = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
    }

    // 019 (volta 2 da junção): a pausa depois de uma edição. Se a pessoa desfez tudo o que mexeu na janelinha aberta,
    // o rascunho sai (é ela quem desfez); senão, guarda.
    function desfezTudo() {
        const aberta = pagar.emUso ? pagar : (lancar.emUso ? lancar : null)
        return aberta !== null && aberta.mexeu && !temRascunhoSignificativo()
    }
    function aoEditarRascunho() {
        if (desfezTudo()) {
            encerrarRascunhoVazio()
            return
        }
        guardarRascunhoAgora()
    }

    // Conferência do gerente: o rascunho é de uma operação só, a dívida que veio aberta ou o recebimento. Só ela leva
    // o ID dele ao núcleo e o conclui; a outra, feita no meio da conferência, é uma operação à parte.
    function trabalhoDa(operacao) {
        if (trabalhoDesativadoId === "")
            return rascunhoId
        return operacao === (lancarDoRascunho ? "divida" : "recebimento") ? trabalhoDesativadoId : ""
    }

    function encerrarChaves() {
        origemTrabalhoId = ""
        pagar.chave = ""
        lancar.chave = ""
    }

    function concluirRascunho(operacao) {
        timerRascunhoReceber.stop()
        if (trabalhoDesativadoId !== "" && trabalhoDa(operacao) === "") {
            // Só a operação feita terminou: a próxima dela começa com outra chave. O rascunho continua em conferência.
            if (operacao === "divida")
                lancar.chave = ""
            else
                pagar.chave = ""
            return
        }
        registro.concluir("Recebimento ou lançamento concluído pelo gerente", temRascunhoSignificativo())
        encerrarChaves()
    }

    function descartarRascunho(depois) {
        timerRascunhoReceber.stop()
        const desc = conta && conta.nome ? ("Recebimento · " + conta.nome) : "Recebimento em andamento"
        registro.descartar("Descartado na tela Receber", desc, temRascunhoSignificativo(), () => {
            encerrarChaves()
            if (depois)
                depois()
        })
    }

    RascunhoDaTela.Relogio {
        id: timerRascunhoReceber
        onVez: tela.aoEditarRascunho()
    }

    function carregarPainel() {
        const r = Api.chamar("receber_painel", { texto: busca.texto })
        if (r.ok) {
            painel = r.dados
            const i = painel.clientes.findIndex(c => c.clienteId === clienteId)
            lista.currentIndex = i
        } else {
            painel = null
            lista.currentIndex = -1
            ServicosDaTela.avisar(r.erro, "erro")
        }
        buscou = true
    }

    function abrirCliente(id, restaurando) {
        // Revisão 12, 2.3.B: restaurar o retrato nunca encerra o trabalho que está sendo aberto.
        if (restaurando !== true && trabalhoDesativadoId !== "") {
            if (id !== clienteId)
                ServicosDaTela.avisar("Volte aos Rascunhos antes de trocar de cliente.", "erro")
            return
        }
        // A troca voluntária guarda o escolhido ou retira o rascunho vazio antes de liberar a identidade.
        if (restaurando !== true && clienteId !== "" && id !== clienteId
                && trabalhoDesativadoId === "") {
            if (temRascunhoSignificativo()) {
                if (!guardarRascunhoAgora(true)) {
                    ServicosDaTela.avisar("Não foi possível guardar o recebimento anterior. Confira a tela antes de trocar de cliente.", "erro")
                    return
                }
            } else if (encerrarRascunhoVazio() === false) {
                return
            }
            timerRascunhoReceber.stop()
            rascunhoId = ""
            origemTrabalhoId = ""
            pagar.chave = ""
            lancar.chave = ""
            rascunhoStatus = ""
            rascunhoFalhou = false
        }
        if (clienteId !== id)
            marcadas = []
        clienteId = id
        carregarConta()
        const i = painel ? painel.clientes.findIndex(c => c.clienteId === id) : -1
        lista.currentIndex = i
    }

    function carregarConta() {
        if (!clienteId) {
            conta = null
            return
        }
        const r = Api.chamar("receber_cliente", { id: clienteId, todas: todas })
        if (r.ok) {
            // A lista continua onde a pessoa estava; a conta de outro cliente começa do alto.
            if (conta && conta.clienteId === r.dados.clienteId)
                listaParcelas.refazer(() => recebidos.lugar.refazer(() => conta = r.dados))
            else {
                conta = r.dados
                listaParcelas.lugar.irAoComeco()
                recebidos.lugar.irAoComeco()
            }
            // Tira da escolha o que não está mais em aberto.
            const emAberto = new Set(abertas.map(p => p.id))
            marcadas = marcadas.filter(id => emAberto.has(id))
        } else {
            if (conta && conta.clienteId !== clienteId)
                conta = null
            ServicosDaTela.avisar(r.erro, "erro")
        }
    }

    function carregarCaixa() {
        const r = Api.chamar("caixa_estado")
        caixaEstado = r.ok ? r.dados : null
    }

    // 016 T088 (regra "conduz, não reclama" e o pedido da T086): com o caixa fechado neste computador, "Receber"
    // leva ao Caixa pela navegação guiada; aberto o caixa, volta aqui e o pagamento abre com as parcelas escolhidas.
    // Fora da gaveta (o caixa da loja abre no outro computador), só o aviso calmo. Sem ler a situação do caixa, abre
    // como antes (o núcleo continua recusando com calma se faltar o caixa).
    function abrirPagamento() {
        if (ServicosDaTela.temJanelinhaAberta)
            return
        pagamentoEsperando = false
        carregarCaixa()
        if (caixaEstado && !caixaAberto) {
            if (vendeNaGaveta) {
                const gaveta = caixaEstado.gaveta ? caixaEstado.gaveta.nome : "computador da gaveta"
                ServicosDaTela.avisar("O caixa da loja ainda não foi aberto no " + gaveta
                              + ". Assim que ele abrir lá e chegar aqui, este computador pode receber.", "info")
                return
            }
            ServicosDaTela.guiar("requisito:caixa.aberto", "Conte o troco da gaveta para receber este pagamento.", satisfeito => {
                // A situação do caixa é lida de novo aqui, sem depender da ordem da volta da tela.
                tela.carregarCaixa()
                tela.pagamentoEsperando = satisfeito && tela.caixaAberto
            }, "Caixa aberto. Confira o recebimento e conclua.")
            return
        }
        pagar.abrirCom()
    }

    // A guia voltou do Caixa: o pagamento prometido abre. Se uma janelinha estiver aberta (uma pergunta, a senha do gerente),
    // abre assim que ela fechar. Trocar de cliente ou sair desta tela desiste dele.
    property bool pagamentoEsperando: false
    onClienteIdChanged: { pagamentoEsperando = false; pagamentos = false; vista.mudou() }
    StackView.onDeactivating: pagamentoEsperando = false
    Timer {
        interval: 150
        repeat: true
        triggeredOnStart: true
        running: tela.pagamentoEsperando
        onTriggered: {
            if (tela.abertas.length > 0)
                tela.abrirPagamento()
            else
                tela.pagamentoEsperando = false
        }
    }

    function atualizarTudo() {
        carregarPainel()
        carregarConta()
    }

    // Depois da outra operação (trabalhoDa), a conferência continua com a conta de agora. As parcelas que saíram da
    // escolha por causa dela não são mudança do gerente; o que ele já tinha mudado antes de lançar a dívida é.
    function seguirConferencia(operacao) {
        const mudou = operacao === "divida" && retratoDaConferencia() !== inicioGerente
        atualizarTudo()
        if (!mudou)
            inicioGerente = retratoDaConferencia()
        rascunhoFalhou = mudou
    }

    function marcar(id, sim) {
        const m = marcadas.filter(x => x !== id)
        if (sim)
            m.push(id)
        marcadas = m
        timerRascunhoReceber.restart()
    }

    property bool pagamentos: false
    onPagamentosChanged: vista.mudou()
    onTodasChanged: vista.mudou()
    LembrancaDaTela {
        id: vista
        nomeDaTela: "TelaReceber"
        retrato: () => ({ cliente: tela.clienteId, todas: tela.todas, pagamentos: tela.pagamentos })
        aplicar: e => {
            tela.todas = e.todas === true
            if (e.cliente && tela.painel?.clientes.some(c => c.clienteId === e.cliente)) {
                tela.abrirCliente(e.cliente, true)
                tela.pagamentos = !!tela.conta && e.pagamentos === true
            }
        }
    }

    function verPagamentos(sim) {
        pagamentos = sim
        rolagemDaTela.contentY = 0
        if (sim)
            recebidos.forceActiveFocus()
        else
            linkPagamentos.forceActiveFocus()
    }

    readonly property var abertas: conta ? conta.parcelas.filter(p => p.situacao !== "paga" && p.situacao !== "cancelada") : []
    readonly property bool todasMarcadas: {
        const escolhidas = new Set(marcadas)
        return abertas.length > 0 && abertas.every(p => escolhidas.has(p.id))
    }

    // As perguntas sobre uma linha da conta nascem aqui, e não na linha: ela pode deixar de existir (a janela mudou de tamanho,
    // a lista rolou) antes da resposta, e a resposta tem de valer do mesmo jeito.
    function tirarDivida(p, rec) {
        motivo.perguntar("Tirar esta dívida?", Tema.sigiloTexto(p.descricao + " · R$ " + p.valor), "Tirar",
                         null, "Motivo", "perigoSuave", {comando: "conta_cancelar", nome: "Tirar dívida",
                         campos: {id: p.id, clienteId: clienteId}}, rec)
    }
    function estornarPagamento(r, rec) {
        motivo.perguntar("Estornar o pagamento?", Tema.sigiloTexto("R$ " + r.valor + " de " + r.quando + ". As parcelas voltam a ficar em aberto."), "Estornar",
                         null, "Motivo", "perigoSuave", {comando: "recebimento_estornar", nome: "Estornar recebimento",
                         campos: {id: r.id, clienteId: clienteId}}, rec)
    }
    function retomarMotivo(rec) {
        if (!conta || conta.clienteId !== rec.estado.clienteId) {
            ServicosDaTela.avisar("Não encontrei essa conta. A anotação continua nos Rascunhos.", "info")
            return
        }
        if (rec.resumo.alvoId === "conta_cancelar") {
            const p = abertas.find(x => x.id === rec.estado.id)
            if (p?.manual && p.pago === "0,00")
                tirarDivida(p, rec)
            else
                ServicosDaTela.avisar("Essa dívida mudou ou já foi retirada. Confira a conta do cliente.", "info")
        } else {
            const r = conta.recebimentos.find(x => x.id === rec.estado.id)
            if (r?.estornavel && !r.estornado) {
                verPagamentos(true)
                estornarPagamento(r, rec)
            } else {
                ServicosDaTela.avisar(r?.estornado ? "Este recebimento já foi estornado." : "Não encontrei esse recebimento para estornar. Confira os pagamentos.", "info")
            }
        }
    }

    function imprimir(tipo, id) {
        Api.imprimir(tipo, id, r => ServicosDaTela.avisarImpressao(r))
    }

    // O Esc e a seta fazem o mesmo (D-V3, decidida pelo dono em 07/11/2026:
    // com a busca preenchida, os dois voltam direto). limparBuscaAntes só
    // limparia a busca antes se a regra mudasse em Main.
    function voltarDoPainel(painel) {
        // Descartar a janelinha (escolha da pessoa): o que sobrar significativo (parcelas marcadas) se guarda; sem
        // nada, o rascunho sai (a regra 2.3.B do retrato vazio vale só para desmarcar as parcelas).
        const fechar = () => {
            painel.close()
            if (trabalhoDesativadoId !== "" || temRascunhoSignificativo())
                guardarRascunhoAgora()
            else
                retirarSemGuardar()
        }
        if (!painel.alterado) {
            // Fechar sem mudança: se a pessoa mexeu e desfez tudo, o rascunho sai; abrir e fechar sem mexer não
            // apaga nada (nem o retrato vazio da 2.3.B).
            // 019 (volta 3): a gravação pendente nunca se perde ao fechar; o que ficou (sem o que a pessoa tirou) se
            // guarda na hora.
            const desfez = painel.mexeu
            painel.close()
            if (trabalhoDesativadoId === "" && desfez && !temRascunhoSignificativo())
                encerrarRascunhoVazio()
            else
                guardarRascunhoAgora()
            return true
        }
        if (trabalhoDesativadoId !== "") {
            ServicosDaTela.confirmarComManter("Descartar alterações do preenchimento?",
                "O rascunho original será mantido.", "Descartar", fechar, "perigo", "Continuar editando")
        } else {
            ServicosDaTela.confirmarDescarteOuAnotar("Descartar alterações do preenchimento?",
                "Anotar guarda o preenchimento nos Rascunhos para terminar depois.",
                fechar, () => {
                    if (!tela.guardarRascunhoAgora(true))
                        return false
                    painel.close()
                    return true
                })
        }
        return true
    }

    // Descartar da janelinha: retira o rascunho mesmo que o retrato da lista esteja vazio.
    function retirarSemGuardar() {
        timerRascunhoReceber.stop()
        if (trabalhoDesativadoId !== "")
            return
        encerrarRascunhoVazio()
    }

    function aoEsc(daSeta) {
        if (tela.pagamentos) {
            tela.verPagamentos(false)
            return
        }
        // No celular, a ficha do cliente ocupa a tela: a seta e o Esc voltam
        // à lista (o botão "Voltar à lista" saiu na correção definitiva do
        // botão de retorno, 07/11/2026).
        if (Tema.estreito && conta && trabalhoDesativadoId === "") {
            abrirCliente("")
            return
        }
        if (busca.texto !== "" && ServicosDaTela.limparBuscaAntes(daSeta)) {
            busca.texto = ""
            carregarPainel()
        } else if (trabalhoDesativadoId !== "") {
            const desc = conta && conta.nome ? ("Recebimento · " + conta.nome) : "Recebimento em andamento"
            guardarRascunhoAgora()
            ServicosDaTela.confirmarSaidaTrabalhoDesativado(desc, () => ServicosDaTela.voltar(), rascunhoFalhou)
        } else if (temRascunhoSignificativo()) {
            ServicosDaTela.confirmarDescarteOuAnotar("Descartar recebimento em andamento?",
                                             "As parcelas marcadas ou dados ainda não confirmados serão descartados. Anotar guarda nos Rascunhos para terminar depois.",
                                             () => tela.descartarRascunho(() => ServicosDaTela.voltar()),
                                             () => tela.guardarRascunhoAgora(true))
        } else {
            // N1: voltar sem nada escolhido encerra o rascunho vazio (a seleção vazia só se guarda com a tela aberta).
            if (encerrarRascunhoVazio() !== false)
                ServicosDaTela.voltar()
        }
    }

    Timer { id: espera; interval: 200; onTriggered: tela.carregarPainel() }

    Keys.onDownPressed: if (!pagamentos && painel && lista.currentIndex < painel.clientes.length - 1) abrirCliente(painel.clientes[lista.currentIndex + 1].clienteId)
    Keys.onUpPressed: if (!pagamentos && painel && lista.currentIndex > 0) abrirCliente(painel.clientes[lista.currentIndex - 1].clienteId)

    // T040 (BUG-20261117-ULCJ, padrão H06): quando falta altura (celular deitado), a tela inteira rola: a lista de
    // parcelas tem altura mínima e o Receber tudo fica alcançável. Com altura de sobra, nada muda (a coluna enche a
    // tela e a rolagem não rola). Antes, no celular deitado, o Receber tudo ficava cortado e nenhuma parcela à vista.
    Flickable {
        ArrastoLista {}
        id: rolagemDaTela
        // A geometria da rolagem da tela para os roteiros (GEO:rolagemDaTelaReceber).
        objectName: "rolagemDaTelaReceber"
        anchors.fill: parent
        clip: true
        contentWidth: width
        // O pé de sempre (Tema.margem). A janela do app fica entre as barras do sistema no Android (alvo SDK 34, sem
        // desenho por baixo delas): a faixa do gesto fica fora da janela (T041, classificado em 18/11).
        // 016 T011 (D20): no estreito sem conta aberta, a coluna termina na lista de clientes, que já traz a própria
        // folga do fim (fimDeListaDeClientes); o pé da página ali dobrava a margem (28 px no 340×480).
        readonly property real pe: Tema.estreito && !tela.conta ? 0 : Tema.margem
        // 016 T011 (D20, caso D): sem margem embaixo quando cabe; quando rola, a folga vem depois do conteúdo.
        contentHeight: corpoDaTela.implicitHeight > height - corpoDaTela.y ? corpoDaTela.y + corpoDaTela.implicitHeight + pe
                                                                          : height
        interactive: contentHeight > height + 1
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}

        FolgaDoFim { objectName: "fimDeRolagemDaTelaReceber"; y: corpoDaTela.y + corpoDaTela.height }

        ColumnLayout {
            id: corpoDaTela
            readonly property bool curta: Tema.altura < Tema.medida.linhaDupla * 9
            x: Tema.medida.margem
            y: Tema.medida.topo
            width: rolagemDaTela.width - 2 * x
            height: Math.max(rolagemDaTela.height - y, implicitHeight)
            spacing: curta ? Tema.e2 : Tema.medio ? Tema.e3 : Tema.medida.entreCartoes

            Cabecalho {
                sensivel: true
                titulo: "Vender / Receber"
                subtitulo: "Crediário e convênio · " + (tela.pagamentos ? "Pagamentos" : "Parcelas em aberto")
                Layout.fillWidth: true
                Rotulo {
                    readonly property bool estadoDoTopo: true
                    readonly property bool ehAviso: true
                    ProtecaoAviso { visible: tela.rascunhoFalhou }
                    visible: tela.rascunhoStatus !== "" && tela.rascunhoStatus !== avisoDaEdicao.dito
                    text: tela.rascunhoStatus
                    color: tela.rascunhoFalhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                    Layout.alignment: Qt.AlignVCenter
                    Layout.rightMargin: Tema.e2
                }
                Botao {
                    text: "Lançar dívida"
                    icone: "mais"
                    tipo: "secundario"
                    onClicked: lancar.abrirCom()
                }
            }

            GridLayout {
                z: 1
                columns: width < Tema.medida.janelinhaMaxima + Tema.medida.linhaDupla * 2 ? 1 : 2
                columnSpacing: Tema.e6
                rowSpacing: Tema.e2
                Layout.fillWidth: true
                // Pílula unida "Vender / Receber" (0.9.15).
                Pilulas {
                    nome: "Vender ou Receber"
                    modelo: [{ id: "vender", nome: "Vender" }, { id: "receber", nome: "Receber" }]
                    atual: "receber"
                    onEscolhido: id => {
                        if (id !== "vender")
                            return
                        if (tela.trabalhoDesativadoId !== "")
                            tela.descartarRascunho(() => ServicosDaTela.substituir("TelaVender", buscas.passar()))
                        else if (tela.temRascunhoSignificativo())
                            ServicosDaTela.confirmarComOutro("Ir para Vender?", "Quer anotar o recebimento para terminar depois?",
                                "Anotar", () => {
                                    if (tela.guardarRascunhoAgora(true))
                                        ServicosDaTela.substituir("TelaVender", buscas.passar())
                                    else
                                        ServicosDaTela.avisar("Não foi possível anotar. O que você preencheu continua aqui.", "erro")
                                }, "Descartar", () => tela.descartarRascunho(() => ServicosDaTela.substituir("TelaVender", buscas.passar())))
                        else {
                            if (tela.rascunhoId !== "")
                                tela.guardarRascunhoAgora()
                            ServicosDaTela.substituir("TelaVender", buscas.passar())
                        }
                    }
                }

                GridLayout {
                    visible: !tela.pagamentos && (!Tema.estreito || !tela.conta)
                    columns: Tema.estreito ? 2 : 4
                    rowSpacing: Tema.e1
                    columnSpacing: Tema.e3
                    Layout.fillWidth: true
                    Repeater {
                        model: [
                            ["Total a receber", tela.painel?.total],
                            ["Vencido", tela.painel?.vencido],
                            ["Vence hoje", tela.painel?.venceHoje],
                            ["Próximos 7 dias", tela.painel?.vence7Dias]
                        ]
                        TextoEmPedacos {
                            required property var modelData
                            required property int index
                            pedacos: [modelData[0], modelData[1] ? Tema.sigiloTexto("R$ " + modelData[1]) : ""]
                            separador: "  "
                            color: index === 1 && modelData[1] !== "0,00" ? Tema.erro : Tema.tintaSuave
                            font: Tema.letra.rotulo
                            Layout.fillWidth: true
                        }
                    }
                }
            }
            PagamentosRecebidos {
                id: recebidos
                visible: tela.pagamentos
                conta: tela.conta
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.bottomMargin: Tema.e5
                onVoltar: tela.verPagamentos(false)
                onImprimir: id => tela.imprimir("recibo", id)
                onEstornar: pagamento => tela.estornarPagamento(pagamento)
            }
            RowLayout {
                visible: !tela.pagamentos
                spacing: Tema.medida.entreCartoes
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.bottomMargin: Tema.e4

                // Quem deve (no celular, some quando um cliente é aberto)
                ColumnLayout {
                    visible: !Tema.estreito || !tela.conta
                    spacing: Tema.e3
                    // Na janela média, cede lugar à conta aberta ao lado.
                    Layout.preferredWidth: Tema.estreito ? -1 : Math.min(Tema.medida.linhaDupla * 6, corpoDaTela.width * 0.36)
                    Layout.fillWidth: Tema.estreito
                    Layout.fillHeight: true
                    Campo {
                        id: busca
                        icone: "busca"
                        altura: Tema.medida.busca
                        tamanhoFonte: Tema.letra.lista.pixelSize
                        dica: "Cliente, CPF ou placa"
                        Layout.fillWidth: true
                        onEditado: { buscas.textoReposto = false; espera.restart() }
                        onConfirmado: {
                            if (buscas.textoReposto && lista.currentIndex < 0) {
                                tela.carregarPainel()
                                return
                            }
                            // T068 (AUD-L-2, o mesmo defeito do bug 22): o Enter dado dentro da espera (o leitor
                            // ou a digitação rápida) agia sobre a lista de antes. Agora a busca do texto atual sai
                            // na hora, nada é escolhido e a pessoa escolhe na lista; o texto fica selecionado.
                            if (espera.running) {
                                espera.stop()
                                tela.carregarPainel()
                                busca.focar()
                                return
                            }
                            if (tela.painel && tela.painel.clientes.length > 0)
                                tela.abrirCliente(tela.painel.clientes[Math.max(0, lista.currentIndex)].clienteId)
                        }
                    }
                    SuperficieCartao {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.minimumHeight: Math.max(Tema.medida.linhaDupla * 2, vazioClientes.implicitHeight + Tema.medida.linhaDupla)
                        CabecalhoLista {
                            id: cabClientes
                            width: parent.width
                            colunasDaLista: [{titulo:"Cliente"}, {titulo:"Deve", direita:true, largura:Tema.medida.linhaDupla * 2}]
                        }
                        ListaBase {
                            id: lista
                            objectName: "listaDeClientes"
                            anchors.fill: parent
                            anchors.topMargin: cabClientes.visible ? cabClientes.height : Tema.e3
                            anchors.bottomMargin: Tema.e3
                            model: tela.painel ? tela.painel.clientes : []
                            Keys.onDownPressed: andarCliente(1)
                            Keys.onUpPressed: andarCliente(-1)
                            function andarCliente(passo) {
                                andarNaLista(passo)
                                if (currentItem) tela.abrirCliente(currentItem.item.clienteId)
                            }
                            delegate: LinhaDevedor {
                                required property var modelData
                                required property int index
                                width: lista.width
                                item: modelData
                                indice: index
                                atual: modelData.clienteId === tela.clienteId
                                onAbrir: tela.abrirCliente(modelData.clienteId)
                            }
                            EstadoVazio {
                                id: vazioClientes
                                anchors.centerIn: parent
                                width: parent.width - 2 * Tema.e4
                                visible: tela.buscou && lista.count === 0
                                titulo: busca.texto === "" ? "Ninguém devendo" : "Nada encontrado"
                                texto: busca.texto === "" ? "Venda no crediário (na tela Vender, forma “Crediário”) ou use “Lançar dívida” para quem já devia antes."
                                                         : "Só aparecem clientes com parcela em aberto."
                            }
                        }
                    }
                }

                // A conta do cliente
                SuperficieCartao {
                    visible: !Tema.estreito || !!tela.conta
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    // T040: a altura mínima da conta (o cabeçalho, as parcelas mínimas e o Receber tudo), para a tela rolar
                    // em vez de cortar quando falta altura.
                    Layout.minimumHeight: tela.conta ? colunaDaConta.implicitHeight + 2 * colunaDaConta.anchors.margins : 0
                    EstadoVazio {
                        anchors.centerIn: parent
                        width: parent.width - 2 * Tema.e5
                        visible: !tela.conta
                        titulo: "Escolha um cliente"
                        texto: "Clique num nome à esquerda para ver as parcelas e receber."
                    }
                    ColumnLayout {
                        id: colunaDaConta
                        visible: !!tela.conta
                        anchors.fill: parent
                        anchors.margins: Tema.estreito || corpoDaTela.curta ? Tema.e3 : Tema.e5
                        spacing: corpoDaTela.curta ? Tema.e1 : Tema.e2
                        Titulo {
                            text: Tema.sigiloTexto(tela.conta?.nome)
                            font: Tema.letra.tituloCartao
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                        // Quebra entre os dados, e nunca entre o "R$" e o valor.
                        TextoEmPedacos {
                            pedacos: !tela.conta ? [] : [Tema.sigilo(tela.conta.telefone), Tema.sigilo(tela.conta.documento),
                                  tela.conta.situacao.limite ? Tema.sigiloTexto("limite R$ " + tela.conta.situacao.limite + " (livre R$ " + tela.conta.situacao.disponivel + ")") : "sem limite de crédito",
                                  tela.conta.situacao.diaVencimento ? "convênio: vence dia " + tela.conta.situacao.diaVencimento : ""]
                            color: Tema.tintaSuaveNo(palette.window)
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                        }
                        GridLayout {
                            columns: valorDevido.implicitWidth + botoesConta.implicitWidth + Tema.e3 > colunaDaConta.width ? 1 : 2
                            Layout.fillWidth: true
                            rowSpacing: Tema.e1
                            columnSpacing: Tema.e3
                            ColumnLayout {
                                id: valorDevido
                                Layout.fillWidth: true
                                spacing: 0
                                Rotulo { text: "Deve" }
                                Titulo {
                                    text: tela.conta ? Tema.sigiloTexto("R$ " + tela.conta.situacao.emAberto) : ""
                                    color: tela.conta && tela.conta.situacao.vencido !== "0,00" ? Tema.erro : Tema.acao
                                    font: Tema.letra.numero
                                }
                            }
                            RowLayout {
                                id: botoesConta
                                Layout.alignment: Qt.AlignRight
                                spacing: Tema.e2
                                Botao {
                                    id: extratoDaConta
                                    tipo: "secundario"
                                    text: "Extrato"
                                    pequeno: true
                                    icone: "impressora"
                                    onClicked: tela.imprimir("extrato", tela.clienteId)
                                }
                                Botao {
                                    id: lancarDivida
                                    tipo: "secundario"
                                    text: "Lançar dívida"
                                    pequeno: true
                                    icone: "mais"
                                    onClicked: lancar.abrirCom(tela.conta)
                                }
                            }
                        }
                        GridLayout {
                            id: opcoesDaConta
                            columns: todasEmAberto.implicitWidth + mostrarPagas.implicitWidth + Tema.e2 > colunaDaConta.width ? 1 : 2
                            Layout.fillWidth: true
                            columnSpacing: Tema.e2
                            rowSpacing: 0
                            Marcar {
                                id: todasEmAberto
                                text: "Todas em aberto"
                                visible: tela.abertas.length > 0
                                checked: tela.todasMarcadas
                                onToggled: {
                                    tela.marcadas = checked ? tela.abertas.map(p => p.id) : []
                                    timerRascunhoReceber.restart()
                                }
                            }
                            Marcar {
                                id: mostrarPagas
                                Layout.fillWidth: false
                                Layout.alignment: Qt.AlignRight
                                text: "Mostrar pagas"
                                checked: tela.todas
                                onToggled: {
                                    tela.todas = checked
                                    tela.carregarConta()
                                }
                            }
                        }

                        CabecalhoLista {
                            visible: listaParcelas.width >= Tema.medida.linhaDupla * 6 + Tema.medida.linha * 3
                            colunasDaLista: [{titulo:"Parcela"}, {titulo:"Vencimento", largura:Tema.medida.linha * 3},
                                {titulo:"Valor", largura:Tema.medida.linhaDupla * 2, direita:true}]
                            Layout.fillWidth: true
                            Layout.bottomMargin: -colunaDaConta.spacing
                        }
                        ListaDaConta {
                            id: listaParcelas
                            // A geometria da lista para os roteiros (GEO:listaDeParcelas): a parcela "à vista" é a que
                            // está dentro do recorte dela (R2 da revisão da T040).
                            objectName: "listaDeParcelas"
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Layout.minimumHeight: tela.conta?.parcelas.length ? Tema.medida.linhaDupla * 2 : Tema.medida.alvo
                            model: tela.conta?.parcelas || []
                            onModelChanged: currentIndex = -1
                            function refazer(trocar) {
                                // Ao esconder as pagas, a primeira aberta continua onde estava, mesmo
                                // quando uma paga curtinha coube inteira no espaço acima dela.
                                let i = lugar._primeira()
                                const paga = i >= 0 && !tela.todas && model[i]?.situacao === "paga"
                                if (paga)
                                    while (model[i]?.situacao === "paga") ++i
                                const linha = paga ? itemAtIndex(i) : null
                                const y = linha ? linha.y - contentY : -1
                                const chave = model[i]?.id
                                lugar.refazer(trocar)
                                if (y > 0 && y < height && lugar._linha?.item.id === chave) {
                                    lugar._altura = y
                                    lugar._segurar()
                                }
                            }
                            delegate: LinhaParcela {
                                required property var modelData
                                required property int index
                                item: modelData
                                indice: index
                                marcada: tela.marcadas.includes(item.id)
                                onMarcar: sim => tela.marcar(item.id, sim)
                                onAbrirVenda: ServicosDaTela.abrir("TelaVenda", { vendaId: item.vendaId })
                                onCancelar: tela.tirarDivida(item)
                            }
                            Nota {
                                anchors.centerIn: parent
                                visible: listaParcelas.count === 0
                                text: "Nada em aberto."
                                font: Tema.letra.corpo
                            }
                        }
                        RowLayout {
                            objectName: "pagamentosDaConta"
                            Layout.fillWidth: true
                            Titulo {
                                text: "Pagamentos"
                                font: Tema.letra.tituloCartao
                                Layout.fillWidth: true
                            }
                            LinkAcao {
                                id: linkPagamentos
                                text: "Ver pagamentos"
                                onClicked: tela.verPagamentos(true)
                            }
                        }
                        RowLayout {
                            spacing: Tema.e2
                            Layout.fillWidth: true
                            Nota {
                                text: tela.marcadas.length === 0 ? "Marque as parcelas que o cliente vai pagar (ou receba tudo)."
                                      : tela.marcadas.length + (tela.marcadas.length === 1 ? " parcela escolhida" : " parcelas escolhidas")
                                font: Tema.letra.apoio
                                Layout.fillWidth: true
                            }
                            Botao {
                                text: tela.marcadas.length > 0 ? "Receber escolhidas" : "Receber tudo"
                                icone: "check"
                                enabled: tela.abertas.length > 0
                                onClicked: tela.abrirPagamento()
                            }
                        }
                    }
                }
            }
        }
    }

    // ---------- Receber ----------
    Painel {
        id: pagar
        readonly property string tituloDeSaida: "Receber"
        voltarUmPasso: () => tela.voltarDoPainel(pagar)
        // Quem fecha pela guia liga (Main.oferecerReferencia); reabrir desliga.
        property bool pausadaPelaGuia: false
        readonly property bool emUso: opened || pausadaPelaGuia
        // A pessoa mudou algo desde que abriu (para saber se o "voltou ao que era" foi um desfazer dela).
        property bool mexeu: false
        onAboutToShow: {
            if (!pausadaPelaGuia) {
                inicioPagamento.fixar(tela.dadosPagamento())
                mexeu = false
            }
        }
        readonly property bool alterado: inicioPagamento.mudou(tela.dadosPagamento())
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: pagar.calc ? "Receber de " + (tela.conta ? tela.conta.nome : "") : ""
        property var calc: null
        property string forma: "dinheiro"
        property string erro: ""
        // O que mudou depois que o rascunho foi guardado (avisoDoPagamento). Fica à parte do erro: escolher a forma de
        // pagamento limpa o erro, e este só sai quando a pessoa acerta os valores (editou).
        property string avisoRascunho: ""
        readonly property string avisoPercentual: conferirPorcentagem
            ? "Agora o sinal % indica porcentagem. Apague o desconto e digite de novo para conferir." : ""
        // O desconto que veio no rascunho, como o núcleo o lê.
        property string descontoDoRascunho: ""
        property string baseDesconto: ""
        property bool conferirPorcentagem: false
        onErroChanged: levarAte(erro)
        onAvisoRascunhoChanged: levarAte(avisoRascunho)
        // FALHA-04: chave deste recebimento (nova a cada operação; a mesma operação guardada a conserva).
        property string chave: ""
        // A dívida (sem os juros) para a qual o valor foi preenchido; vai no rascunho. Se ela baixou depois e o valor
        // antigo dá troco, continua a de antes (e a janelinha avisa) até o valor caber na dívida de agora.
        property string saldoConferido: ""
        width: Math.min(Tema.medida.janelinhaLista, Tema.largura - 2 * Tema.e3)

        function entrada() {
            return { clienteId: tela.clienteId, contas: tela.marcadas, valor: valor.texto, juros: juros.texto,
                     desconto: desconto.texto, baseDesconto: baseDesconto, forma: forma, observacoes: "",
                     totalConferido: calc && !calc.erro ? calc.total : null,
                     descontoConferido: calc && !calc.erro ? calc.desconto : null,
                     jurosConferidos: calc && !calc.erro ? calc.acertadas : null,
                     abatesConferidos: calc && !calc.erro && calc.abates
                        ? calc.abates.map(a => ({ contaId: a.contaId, valor: a.valor, resta: a.resta })) : null,
                     cheques: chequesReceber.dados(),
                     trabalhoId: tela.trabalhoDa("recebimento") }
        }
        function abrirCom() {
            // Revisão 11, 2.3.B: reabrir o pagamento da mesma operação guardada mantém a chave; ela se renova quando
            // a operação termina, é descartada ou a pessoa troca de cliente.
            if (chave === "" || (tela.rascunhoId === "" && tela.origemTrabalhoId === ""))
                chave = Api.novaChave()
            erro = ""
            avisoRascunho = ""
            if (opened)
                ServicosDaTela.rolarSuave(rolagemPagar, 0)
            else
                rolagemPagar.contentY = 0
            forma = "dinheiro"
            chequesReceber.limpar()
            valor.texto = ""
            juros.texto = ""
            desconto.texto = ""
            baseDesconto = ""
            conferirPorcentagem = false
            atualizar()
            if (calc) {
                juros.texto = calc.juros === "0,00" ? "" : calc.juros
                valor.texto = calc.total
            }
            const veio = tela.trabalhoDesativadoId !== "" ? tela.pagarDoRascunho : null
            if (veio)
                tela.preencherPagamento(veio)
            else
                atualizar()
            open()
            valor.focar()
            valor.entrada.selectAll()
        }
        function atualizar() {
            // A pessoa mexeu num campo ou na forma: o miolo não é mais levado sozinho até a mensagem.
            rolagemPagar.irAoFim = false
            const r = Api.chamar("receber_calcular", entrada())
            if (r.ok) {
                if (!calc)
                    erro = ""
                calc = r.dados
                if (!calc.escolherBase)
                    baseDesconto = ""
                if (calc.troco === "0,00" && avisoRascunho === "")
                    saldoConferido = calc.saldo
            } else {
                calc = null
                erro = r.erro
            }
            timerRascunhoReceber.restart()
            return r.ok
        }
        // Apagar o valor não confere nada enquanto o desconto do rascunho continua no campo: em branco vale o total, que
        // já desconta o que veio.
        function faltaConferirDesconto() {
            return valor.texto.replace(/R\$|%|\s/g, "") === "" && calc.desconto !== "0,00" && calc.desconto === descontoDoRascunho
        }
        // A pessoa mudou os juros, o desconto ou o valor. Quando eles fecham com a dívida de agora, o rascunho está
        // conferido e o aviso sai.
        function editou() {
            erro = ""
            if (atualizar() && !conferirPorcentagem && avisoRascunho !== "" && !calc.erro && calc.troco === "0,00" && calc.continuaDevendo === "0,00"
                    && !faltaConferirDesconto()) {
                avisoRascunho = ""
                saldoConferido = calc.saldo
            }
        }
        // A mensagem que chega leva o miolo até ela; a que sai, não.
        function levarAte(mensagem) {
            rolagemPagar.irAoFim = mensagem !== ""
            if (mensagem !== "")
                Qt.callLater(rolagemPagar.mostrarFim)
        }
        // Como na venda: com o aviso do rascunho na janelinha, o troco pode ser só a diferença para a dívida de antes, e
        // pergunta antes de o dinheiro sair. A resposta vale só para esta tentativa: se o recebimento não passar, o aviso
        // continua, e a próxima pergunta de novo.
        function concluir(comTroco) {
            if (!calc) {
                atualizar()
                return
            }
            if (conferirPorcentagem || (calc && calc.campo === "baseDesconto")) {
                desconto.focar()
                return
            }
            if (comTroco !== true && avisoRascunho !== "" && calc && !calc.erro && calc.troco !== "0,00") {
                ServicosDaTela.confirmarComManter(Tema.sigiloTexto("Dar R$ " + calc.troco + " de troco?"), avisoRascunho,
                                                  "Receber", () => concluir(true), "perigo", "Conferir o pagamento")
                return
            }
            ServicosDaTela.chamarGerente("receber_baixar", entrada(), r => pagar.aposReceber(r), chave)
        }
        function aposReceber(r) {
            if (!r.ok) {
                if (r.campo === "totalConferido")
                    atualizar()
                erro = r.erro
                // R8 da revisão da T040: a mesma recusa de novo (o texto não muda) também leva o miolo até a mensagem.
                rolagemPagar.irAoFim = true
                Qt.callLater(rolagemPagar.mostrarFim)
                // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                ServicosDaTela.oferecerReferencia(r, pagar)
                return
            }
            tela.concluirRascunho("recebimento")
            close()
            feito.recibo = r.dados
            feito.open()
            if (tela.trabalhoDesativadoId !== "")
                tela.seguirConferencia("recebimento")
            else
                tela.atualizarTudo()
        }

        contentItem: ColumnLayout {
            spacing: Tema.e3
            // H06 (o mesmo do Receber da venda): o miolo rola quando a janelinha não cabe na janela (celular, celular
            // deitado, muitas parcelas, a mensagem longa de registro inconsistente); o resultado da conta e o botão
            // Receber ficam sempre à vista, embaixo. Achado na validação da integ8 (16/11/2026; lacuna 14, caso 7 no
            // celular: o Receber cortado no pé da tela, sem como rolar).
            Flickable {
                ArrastoLista {}
                id: rolagemPagar
                // A área que rola corta o que passa dela: vai até onde chegam o anel dos campos e a sombra das pílulas.
                readonly property real folga: Tema.sombraLeve.desfoque
                Layout.leftMargin: -folga
                Layout.rightMargin: -folga
                clip: true
                contentWidth: width
                contentHeight: mioloPagar.implicitHeight
                implicitWidth: mioloPagar.implicitWidth + 2 * folga
                implicitHeight: mioloPagar.implicitHeight
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumHeight: Math.min(mioloPagar.implicitHeight, 120)
                // A geometria do miolo para os roteiros (GEO:rolagemDoReceber).
                objectName: "rolagemDoReceber"
                // A mensagem do recebimento recusado fica no fim do miolo. Quando ela aparece, o miolo rola até ela, e
                // de novo quando a altura assenta (a mensagem só ganha o tamanho dela no quadro seguinte). Deixa de
                // valer quando a pessoa mexe: rola o miolo ou edita um campo.
                property bool irAoFim: false
                function mostrarFim() {
                    const dest = Math.max(0, contentHeight - height)
                    if (ServicosDaTela.temRolagemSuave)
                        ServicosDaTela.rolarSuave(rolagemPagar, dest)
                    else
                        contentY = dest
                }
                onContentHeightChanged: if (irAoFim) mostrarFim()
                onHeightChanged: if (irAoFim) mostrarFim()
                onMovementStarted: irAoFim = false

                ColumnLayout {
                    id: mioloPagar
                    x: rolagemPagar.folga
                    width: rolagemPagar.width - 2 * rolagemPagar.folga
                    spacing: Tema.e3
                    Titulo {
                        visible: !!pagar.calc && !!pagar.calc.abates
                        text: !visible ? "" : pagar.calc.abates.length + (pagar.calc.abates.length === 1 ? " parcela" : " parcelas")
                        font: Tema.letra.tituloCartao
                        Layout.fillWidth: true
                    }
                    Nota {
                        text: pagar.calc ? Tema.sigiloTexto("Deve R$ " + pagar.calc.saldo + (pagar.calc.jurosSugerido !== "0,00" ? " · juros e multa até hoje R$ " + pagar.calc.jurosSugerido : "")) : ""
                        font.pixelSize: Tema.letra.corpo.pixelSize
                        Layout.fillWidth: true
                    }
                    Linha {
                        spacing: Tema.e3
                        Layout.fillWidth: true
                        Campo {
                            id: juros
                            rotulo: "Juros e multa"
                            prefixo: "R$"
                            numerico: true
                            maximo: 12
                            Layout.fillWidth: true
                            onEditado: pagar.editou()
                        }
                        Campo {
                            id: desconto
                            rotulo: "Desconto"
                            dica: "R$ ou %"
                            prefixo: texto.trim() && !texto.includes("%") && !texto.includes("R$") ? "R$" : ""
                            numerico: true
                            maximo: 12
                            Layout.fillWidth: true
                            onEditado: {
                                if (texto.trim() === "")
                                    pagar.conferirPorcentagem = false
                                pagar.editou()
                            }
                        }
                    }
                    Linha {
                        visible: !!pagar.calc && !!pagar.calc.escolherBase
                        Layout.fillWidth: true
                        spacing: Tema.e2
                        Botao {
                            objectName: "baseParte"
                            text: "Sobre a parte quitada"
                            tipo: pagar.baseDesconto === "parte" ? "principal" : "secundario"
                            onClicked: { pagar.baseDesconto = "parte"; pagar.editou() }
                        }
                        Botao {
                            objectName: "baseSaldo"
                            text: "Sobre o saldo"
                            tipo: pagar.baseDesconto === "saldo" ? "principal" : "secundario"
                            onClicked: { pagar.baseDesconto = "saldo"; pagar.editou() }
                        }
                    }
                    Nota {
                        objectName: "descontoReceberEmReais"
                        visible: desconto.texto.trim().endsWith("%") && !!pagar.calc && !pagar.calc.erro
                        text: visible ? Tema.sigiloTexto("Desconto de R$ " + pagar.calc.desconto + ", sem incluir os juros.") : ""
                        Layout.fillWidth: true
                    }
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        objectName: "avisoLimiteDesconto"
                        visible: !!pagar.calc && !!pagar.calc.exigeGerente
                        text: "Para dar este desconto, peça a senha de um gerente."
                        Layout.fillWidth: true
                    }
                    Flow {
                        spacing: Tema.e2
                        Layout.fillWidth: true
                        Repeater {
                            model: tela.formas.filter(f => f.forma !== "crediario" && f.disponivel)
                            delegate: Botao {
                                required property var modelData
                                text: modelData.nome
                                tipo: pagar.forma === modelData.forma ? "principal" : "secundario"
                                pequeno: true
                                onClicked: {
                                    pagar.forma = modelData.forma
                                    pagar.erro = ""
                                    pagar.atualizar()
                                }
                            }
                        }
                    }
                    Campo {
                        id: valor
                        rotulo: "Valor pago" + (pagar.calc && !pagar.calc.erro ? Tema.sigiloTexto(" (total R$ " + pagar.calc.total + ")") : "")
                        prefixo: "R$"
                        numerico: true
                        maximo: 14
                        altura: Tema.medida.campo
                        tamanhoFonte: Tema.letra.tituloCartao.pixelSize
                        Layout.fillWidth: true
                        onEditado: pagar.editou()
                        onConfirmado: pagar.concluir()
                    }
                    PainelCheques {
                        id: chequesReceber
                        calc: pagar.calc && pagar.forma === "cheque" ? pagar.calc.cheques : null
                        Layout.fillWidth: true
                        onMudou: pagar.atualizar()
                    }
                    // Para onde vai o dinheiro
                    LinhasDaPagina {
                        modelo: pagar.calc ? pagar.calc.abates : []
                        spacing: Tema.e3
                        Layout.fillWidth: true
                        delegate: Text {
                            required property var modelData
                            text: Tema.sigiloTexto(modelData.descricao + " · " + modelData.parcela + " (vence " + modelData.vencimento + "): R$ " + modelData.valor
                                  + (modelData.resta === "0,00" ? "  → quitada" : "  → ainda falta R$ " + modelData.resta))
                            textFormat: Text.PlainText
                            color: Tema.tintaSuaveNo(palette.window)
                            font.family: Tema.texto
                            font.pixelSize: Tema.letra.selo.pixelSize
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }
                    Text {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: text !== ""
                        text: Tema.sigiloTexto([pagar.avisoPercentual, pagar.avisoRascunho, pagar.erro].filter(t => t !== "").join("\n"))
                        textFormat: Text.PlainText
                        color: Tema.vermelhoNo(palette.window)
                        font.family: Tema.texto
                        font.weight: Font.DemiBold
                        font.pixelSize: Tema.letra.corpo.pixelSize
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }
            }
            Text {
                readonly property bool ehAviso: true
                ProtecaoAviso { visible: !!pagar.calc && (!!pagar.calc.erro || parent.resta) }
                readonly property bool sobra: !!pagar.calc && pagar.calc.troco !== "0,00"
                readonly property bool resta: !!pagar.calc && pagar.calc.continuaDevendo !== "0,00"
                text: !pagar.calc ? "" : pagar.calc.erro ? Tema.sigiloTexto(pagar.calc.erro)
                      : sobra ? Tema.sigiloTexto("Troco R$ " + pagar.calc.troco)
                      : resta ? Tema.sigiloTexto("Continua devendo R$ " + pagar.calc.continuaDevendo)
                      : tela.marcadas.length > 0 ? "Quita as parcelas escolhidas" : "Quita tudo"
                textFormat: Text.PlainText
                color: !pagar.calc || pagar.calc.erro ? Tema.vermelhoNo(palette.window) : resta ? Tema.douradoNo(palette.window) : Tema.verdeEscuroNo(palette.window)
                font.family: Tema.texto
                font.weight: Font.Bold
                font.pixelSize: pagar.calc && pagar.calc.erro ? Tema.letra.corpo.pixelSize : Tema.letra.numero.pixelSize
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: Tema.e2
                Botao { text: "Receber"; icone: "check"; atalho: "Enter"; onClicked: pagar.concluir() }
            }
        }
        // 019 (volta 2 da junção): fechar não apaga nada; quem retira o rascunho é o Descartar ou o desfazer da pessoa.
        // Fechada pela guia ("Ver o registro"), continua em uso até reabrir: o retrato e a chave seguem os mesmos.
        onClosed: busca.focar()
        onOpened: pausadaPelaGuia = false
        onAlteradoChanged: if (alterado) mexeu = true
    }

    // ---------- Recebido ----------
    Painel {
        id: feito
        soInforma: true
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: feito.recibo ? Tema.sigiloTexto("Recebido R$ " + feito.recibo.valor) : ""
        tamanhoTitulo: Tema.letra.tituloJanelinha.pixelSize
        property var recibo: null
        width: Math.min(Tema.medida.janelinha, Tema.largura - 2 * Tema.e3)
        padding: Tema.medida.folgaJanelinha
        cor: Tema.cartao
        contentItem: ColumnLayout {
            spacing: Tema.e3
            Titulo {
                readonly property var partes: feito.recibo?.partes || []
                text: !feito.recibo ? "" : partes.length && partes.every(p => p.resta === "0,00")
                      ? (partes.length === 1 ? "A parcela foi paga." : "As " + partes.length + " parcelas foram pagas.")
                      : "Pagamento registrado."
                font: Tema.letra.tituloCartao
                color: Tema.verdeEscuroNo(palette.window)
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            Text {
                visible: !!feito.recibo && feito.recibo.troco !== "0,00"
                text: feito.recibo ? Tema.sigiloTexto("Troco R$ " + feito.recibo.troco) : ""
                textFormat: Text.PlainText
                color: Tema.verdeEscuroNo(palette.window)
                font.family: Tema.texto
                font.weight: Font.Bold
                font.pixelSize: Tema.letra.numero.pixelSize
            }
            Nota {
                text: feito.recibo ? feito.recibo.cliente + (feito.recibo.emAberto === "0,00" ? " não deve mais nada." : Tema.sigiloTexto(" ainda deve R$ " + feito.recibo.emAberto + ".")) : ""
                font.pixelSize: Tema.letra.corpo.pixelSize
                Layout.fillWidth: true
            }
            Linha {
                Layout.alignment: Qt.AlignRight
                Layout.topMargin: Tema.e2
                spacing: Tema.e2
                Botao {
                    text: "Imprimir recibo"
                    tipo: "secundario"
                    onClicked: tela.imprimir("recibo", feito.recibo.id)
                }
                Botao {
                    id: botaoOk
                    text: "Pronto"
                    atalho: "Enter"
                    onClicked: feito.close()
                }
            }
        }
        onOpened: botaoOk.forceActiveFocus()
        onClosed: busca.focar()
    }

    // ---------- Lançar dívida ----------
    Painel {
        id: lancar
        voltarUmPasso: () => tela.voltarDoPainel(lancar)
        // Quem fecha pela guia liga (Main.oferecerReferencia); reabrir desliga.
        property bool pausadaPelaGuia: false
        readonly property bool emUso: opened || pausadaPelaGuia
        property bool mexeu: false
        readonly property bool alterado: inicioDivida.mudou(tela.dadosDivida())
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Lançar dívida"
        tamanhoTitulo: Tema.letra.tituloJanelinha.pixelSize
        // FALHA-04: chave deste lançamento (nova a cada vez que a janela abre).
        property string chave: ""
        property string cliente: ""
        property string clienteNome: ""
        property var achados: []
        property var previa: []
        property string erro: ""
        width: Math.min(Tema.medida.janelinhaLista, Tema.largura - 2 * Tema.e3)

        function abrirCom(conta) {
            esperaCliente.stop()
            chave = Api.novaChave()
            erro = ""
            cliente = conta ? conta.clienteId : ""
            clienteNome = conta ? conta.nome : ""
            campoCliente.texto = clienteNome
            achados = []
            descricao.texto = ""
            valorDivida.texto = ""
            parcelas.texto = "1"
            vencimento.texto = ""
            previa = []
            if (tela.trabalhoDesativadoId !== "" && tela.lancarDoRascunho)
                tela.preencherDivida(tela.lancarDoRascunho)
            inicioDivida.fixar(tela.dadosDivida())
            mexeu = false
            if (opened)
                ServicosDaTela.rolarSuave(rolagemLancar, 0)
            else
                rolagemLancar.contentY = 0
            open()
            if (cliente)
                descricao.focar()
            else
                campoCliente.focar()
        }
        function entrada() {
            return { clienteId: cliente, descricao: descricao.texto, valor: valorDivida.texto,
                     parcelas: parseInt(parcelas.texto) || 1, primeiroVencimento: vencimento.texto,
                     trabalhoId: tela.trabalhoDa("divida") }
        }
        function atualizar() {
            const r = Api.chamar("receber_previa", entrada())
            previa = r.ok ? r.dados : []
            erro = r.ok ? "" : r.erro
            timerRascunhoReceber.restart()
        }
        function editarCliente() {
            const t = campoCliente.texto.trim()
            const inicial = inicioDivida.base
            cliente = inicial && inicial.cliente && t === inicial.campoCliente.trim() ? inicial.cliente : ""
            clienteNome = cliente ? inicial.campoCliente : ""
            achados = []
            esperaCliente.restart()
            atualizar()
        }
        function escolherCliente(c) {
            esperaCliente.stop()
            cliente = c.id
            clienteNome = c.nome
            campoCliente.texto = c.nome
            achados = []
            atualizar()
            descricao.focar()
        }
        function buscarCliente() {
            const t = campoCliente.texto.trim()
            if (t.length < 2) {
                achados = []
                return
            }
            const r = Api.chamar("pessoas_buscar", { texto: t, papel: "cliente", inativos: false, limite: 6 })
            achados = r.ok ? r.dados.itens : []
        }
        function salvar() {
            if (!cliente) {
                erro = "Escolha o cliente na lista."
                campoCliente.focar()
                return
            }
            if (!/^\d+$/.test(parcelas.texto) || Number(parcelas.texto) < 1) {
                erro = "Informe o número de parcelas."
                parcelas.focarSempre()
                return
            }
            const dados = entrada()
            dados.vencimentosConferidos = previa.map(p => p.vencimento)
            const r = Api.gravar("receber_lancar", dados, chave)
            if (!r.ok) {
                if (r.campo === "vencimentosConferidos")
                    atualizar()
                erro = r.erro
                return
            }
            tela.concluirRascunho("divida")
            close()
            ServicosDaTela.avisar("Dívida lançada.", "ok")
            if (tela.trabalhoDesativadoId !== "") {
                tela.seguirConferencia("divida")
                return
            }
            tela.carregarPainel()
            tela.abrirCliente(cliente)
        }

        Timer { id: esperaCliente; interval: 200; onTriggered: lancar.buscarCliente() }

        contentItem: ColumnLayout {
            spacing: Tema.e3
            // T040 (BUG-20261117-M45K, padrão H06, o mesmo da janelinha de receber): o miolo rola quando a janelinha
            // não cabe na janela (celular, celular deitado, 12 parcelas na prévia); a mensagem e o botão Lançar ficam
            // sempre à vista, embaixo. Antes, o Lançar ficava abaixo da borda, sem rolagem que o trouxesse.
            Flickable {
                ArrastoLista {}
                id: rolagemLancar
                // A área que rola corta o que passa dela: vai até onde chegam o anel dos campos e a sombra das pílulas.
                readonly property real folga: Tema.sombraLeve.desfoque
                Layout.leftMargin: -folga
                Layout.rightMargin: -folga
                // A geometria do miolo para os roteiros (GEO:rolagemDoLancar).
                objectName: "rolagemDoLancar"
                clip: true
                contentWidth: width
                contentHeight: mioloLancar.implicitHeight
                implicitWidth: mioloLancar.implicitWidth + 2 * folga
                implicitHeight: mioloLancar.implicitHeight
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumHeight: Math.min(mioloLancar.implicitHeight, 120)

                ColumnLayout {
                    id: mioloLancar
                    x: rolagemLancar.folga
                    width: rolagemLancar.width - 2 * rolagemLancar.folga
                    spacing: Tema.e3
                    Nota {
                        text: "Para quem já devia antes do Rustinho (caderninho, sistema antigo). Venda nova no crediário se faz na tela Vender."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    Campo {
                        id: campoCliente
                        pesquisa: true
                        rotulo: "Cliente"
                        dica: "Nome, CPF ou placa"
                        Layout.fillWidth: true
                        onEditado: lancar.editarCliente()
                        onConfirmado: {
                            // T068 (AUD-L-2, o mesmo defeito do bug 22): o Enter dado dentro da espera (o leitor
                            // ou a digitação rápida) agia sobre a lista de antes. Agora a busca do texto atual sai
                            // na hora, nada é escolhido e a pessoa escolhe na lista; o texto fica selecionado.
                            if (esperaCliente.running) {
                                esperaCliente.stop()
                                lancar.buscarCliente()
                                campoCliente.focar()
                                return
                            }
                            if (lancar.achados.length > 0)
                                linhasCliente.itemAt(0).escolher()
                        }
                    }
                    Repeater {
                        id: linhasCliente
                        model: lancar.achados
                        delegate: Rectangle {
                            required property var modelData
                            function escolher() {
                                lancar.escolherCliente(modelData)
                            }
                            Layout.fillWidth: true
                            radius: Tema.medida.raioCampo
                            color: sobreCliente.hovered || activeFocus ? Tema.cartaoEscolhaSobre : Tema.cartaoEscolha
                            implicitHeight: Math.max(Tema.medida.alvo, sugestao.implicitHeight + Tema.e3)
                            activeFocusOnTab: true
                            Keys.onReturnPressed: escolher()
                            Keys.onEnterPressed: escolher()
                            Accessible.name: sugestao.text
                            Accessible.role: Accessible.ListItem
                            Accessible.onPressAction: escolher()
                            Text {
                                id: sugestao
                                anchors.verticalCenter: parent.verticalCenter
                                x: Tema.e3
                                width: parent.width - 2 * x
                                wrapMode: Text.Wrap
                                text: modelData.nome + (modelData.documento ? "  ·  " + Tema.sigilo(modelData.documento) : "")
                                textFormat: Text.PlainText
                                color: Tema.tinta
                                font.family: Tema.texto
                                font.pixelSize: Tema.letra.corpo.pixelSize
                            }
                            HoverHandler { id: sobreCliente; cursorShape: Qt.PointingHandCursor }
                            PressaoLinha { id: pressaoLinha1 }
                            TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) parent.escolher() } }
                        }
                    }
                    Campo {
                        id: descricao
                        corretor: "receber_lancar"
                        valorEnviado: d => d.descricao
                        rotulo: "Do que é"
                        dica: "Ex.: caderno de setembro"
                        maximo: 80
                        Layout.fillWidth: true
                        onEditado: timerRascunhoReceber.restart()
                        onConfirmado: valorDivida.focar()
                    }
                    Linha {
                        spacing: Tema.e3
                        Layout.fillWidth: true
                        Campo {
                            id: valorDivida
                            rotulo: "Valor"
                            prefixo: "R$"
                            numerico: true
                            maximo: 14
                            Layout.fillWidth: true
                            onEditado: lancar.atualizar()
                        }
                        Campo {
                            id: parcelas
                            rotulo: "Parcelas"
                            sufixo: "×"
                            numerico: true
                            maximo: 2
                            Layout.preferredWidth: 2 * Tema.medida.linha
                            onEditado: lancar.atualizar()
                        }
                        Campo {
                            id: vencimento
                            rotulo: "1º vencimento"
                            dica: "dd/mm/aaaa"
                            maximo: 10
                            Layout.preferredWidth: 4 * Tema.medida.alvo
                            onEditado: lancar.atualizar()
                            onConfirmado: lancar.salvar()
                        }
                    }
                    Flow {
                        spacing: Tema.medida.entreNumeros
                        Layout.fillWidth: true
                        Repeater {
                            model: lancar.previa
                            delegate: Text {
                                required property var modelData
                                text: Tema.sigiloTexto(modelData.numero + "ª  " + modelData.vencimento + "  R$ " + modelData.valor)
                                textFormat: Text.PlainText
                                color: Tema.tintaSuaveNo(palette.window)
                                font.family: Tema.texto
                                font.pixelSize: Tema.letra.apoio.pixelSize
                            }
                        }
                    }
                }
            }
            Text {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                visible: lancar.erro !== ""
                text: Tema.sigiloTexto(lancar.erro)
                textFormat: Text.PlainText
                color: Tema.vermelhoNo(palette.window)
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: Tema.letra.corpo.pixelSize
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: Tema.e2
                Botao { text: "Lançar"; icone: "check"; enabled: lancar.cliente !== ""; onClicked: lancar.salvar() }
            }
        }
        // 019 (volta 2 da junção): fechar não apaga nada; quem retira o rascunho é o Descartar ou o desfazer da pessoa.
        // Fechada pela guia ("Ver o registro"), continua em uso até reabrir: o retrato e a chave seguem os mesmos.
        onClosed: busca.focar()
        onOpened: pausadaPelaGuia = false
        onAlteradoChanged: if (alterado) mexeu = true
    }

    // ---------- Pergunta com motivo (estornar, tirar dívida) ----------
    // H11 (dev.3.3, 2.1): a pergunta comum. Ela espera a resposta, mesmo a que
    // chega depois da senha do gerente (`pronto`), antes de fechar e atualizar;
    // a cópia que ficava aqui usava o retorno de acao(...) e dava TypeError.
    PerguntaMotivo {
        id: motivo
        width: Math.min(Tema.medida.janelinha, Tema.largura - 2 * Tema.e3)
        onFeito: tela.atualizarTudo()
        onClosed: busca.focar()
    }

    StackView.onActivated: tela.aoAtivar()

    function aoAtivar() {
        if (ServicosDaTela.retornandoDeF11)
            return
        const f = Api.chamar("formas_pagamento")
        if (f.ok)
            formas = f.dados
        carregarPainel()
        if (!clienteInicial && !rascunhoRecuperado && !trabalhoDesativadoId && !comDestino && !vista.lida)
            vista.ler()
        // Revisão 12, 2.3.B: há trabalhos antigos cujo alvo ficou em X e cujo retrato já é de Y.
        // Nesse caso, só a restauração abre o cliente, uma única vez.
        const clienteDoRetrato = rascunhoRecuperado && rascunhoRecuperado.estado
                ? rascunhoRecuperado.estado.clienteId : ""
        if (typeof clienteDoRetrato === "string" && clienteDoRetrato !== "") {
            clienteInicial = ""
        } else if (clienteInicial !== "") {
            abrirCliente(clienteInicial, true)
            clienteInicial = ""
        } else {
            carregarConta()
        }
        if (rascunhoRecuperado && rascunhoRecuperado.estado) {
            const rec = rascunhoRecuperado
            rascunhoRecuperado = null
            rascunhoId = rec.resumo ? (rec.resumo.id || "") : ""
            restaurarRetrato(rec.estado)
            if (trabalhoDesativadoId !== "")
                inicioGerente = retratoDaConferencia()
            if (rascunhoId)
                rascunhoStatus = rec.resumo && rec.resumo.atualizadoTexto ? ("Rascunho retomado (" + rec.resumo.atualizadoTexto + ")") : "Rascunho retomado"
            rascunhoFalhou = false
        }
        if (tela.pagamentos) recebidos.forceActiveFocus()
        else busca.focar()
        if (anotacao) {
            retomarMotivo(anotacao)
            anotacao = null
        }
    }
}
