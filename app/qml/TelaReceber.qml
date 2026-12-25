import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Templates as T
import QtQuick.Layouts
import rustinho

// Receber: quem deve no crediário, as parcelas de cada um e o pagamento.
FocusScope {
    id: tela
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Receber"
    readonly property var janela: ApplicationWindow.window
    // Cliente a abrir direto (vindo de outra tela).
    property string clienteInicial: ""

    property var painel: null
    property var conta: null          // conta do cliente escolhido
    property string clienteId: ""
    property var marcadas: []         // ids das parcelas escolhidas
    property bool todas: false        // mostrar pagas e canceladas
    property var formas: []
    property bool buscou: false
    // R2 (REC-1 / REC-2): retrato único do recebimento / lançamento de dívida em andamento.
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""
    property string inicioGerente: ""
    // Conferência do gerente: o preenchimento que veio na janelinha aberta do rascunho. Abrir ou reabrir a janelinha
    // traz sempre ele, nunca o valor cheio no lugar; a mudança do gerente se mede a partir dele.
    property var pagarDoRascunho: null
    property var lancarDoRascunho: null
    property string rascunhoId: ""
    // Revisão 11, 2.3.A: a cópia de um trabalho guarda o ID da origem; o recebimento dela é o mesmo do original.
    property string origemTrabalhoId: ""
    property string rascunhoStatus: ""
    property bool rascunhoFalhou: false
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
            busca: busca.texto,
            pagarAberto: pagar.emUso,
            pagar: pagar.emUso ? {
                valor: valor.texto,
                juros: juros.texto,
                desconto: desconto.texto,
                forma: pagar.forma,
                chave: pagar.chave,
                cheques: chequesReceber.retrato(),
                saldo: pagar.saldoConferido
            } : null,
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
        if (typeof est.busca === "string")
            busca.texto = est.busca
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
        if (pagamento && conta) {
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
        return {valor: valor.texto, juros: juros.texto, desconto: desconto.texto, forma: pagar.forma,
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
        const nomeCli = conta && conta.nome ? conta.nome : (campoCliente.texto.trim() || "Cliente")
        const tituloRec = lancar.emUso
                        ? ("Lançar dívida · " + nomeCli + (valorDivida.texto.trim() !== "" ? " · R$ " + valorDivida.texto.trim() : ""))
                        : ("Recebimento · " + nomeCli + (marcadas.length > 0 ? " (" + marcadas.length + (marcadas.length === 1 ? " parcela)" : " parcelas)") : ""))
        const chaveOp = lancar.emUso ? lancar.chave : (pagar.emUso ? pagar.chave : "")
        const r = Api.chamar("trabalho_guardar", {
            id: rascunhoId,
            tipo: "receber",
            alvoId: clienteId || lancar.cliente || "",
            titulo: tituloRec,
            estado: coletarRetrato(),
            baseAtualizadoEm: conta && conta.revisaoBase ? conta.revisaoBase : "",
            chaveOperacao: chaveOp,
            anotar: anotar === true
        })
        if (r.ok && r.dados) {
            rascunhoId = r.dados.id || rascunhoId
            rascunhoStatus = temRascunhoSignificativo() ? "Guardado às " + (r.dados.guardadoHora || "") : ""
            rascunhoFalhou = false
            return true
        }
        rascunhoStatus = "Não foi possível guardar"
        rascunhoFalhou = true
        return false
    }

    // N1: a pessoa saiu da operação sem nada escolhido (fechou a janelinha vazia, voltou ou trocou de cliente): o
    // rascunho obsoleto sai do Início, e a próxima operação começa com outro ID e outra chave.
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
            janela.avisar(rascunhoStatus + ". Confira os Rascunhos antes de continuar.", "erro")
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
        if (trabalhoDesativadoId !== "") {
            janela.chamarGerente("trabalho_gerente_concluir", {
                id: trabalhoDesativadoId,
                motivo: "Recebimento ou lançamento concluído pelo gerente"
            }, () => {})
            trabalhoDesativadoId = ""
        } else if (rascunhoId !== "" || temRascunhoSignificativo()) {
            Api.chamar("trabalho_concluir", {
                id: rascunhoId,
                tipo: "receber",
                alvoId: clienteId || lancar.cliente || ""
            })
        }
        // A operação terminou: a próxima começa com outro ID e outras chaves.
        rascunhoId = ""
        origemTrabalhoId = ""
        pagar.chave = ""
        lancar.chave = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
    }

    function descartarRascunho(depois) {
        timerRascunhoReceber.stop()
        if (trabalhoDesativadoId !== "") {
            const desc = conta && conta.nome ? ("Recebimento · " + conta.nome) : "Recebimento em andamento"
            janela.descartarTrabalhoDesativado(trabalhoDesativadoId, desc, () => {
                trabalhoDesativadoId = ""
                rascunhoId = ""
                origemTrabalhoId = ""
                pagar.chave = ""
                lancar.chave = ""
                rascunhoStatus = ""
                rascunhoFalhou = false
                if (depois)
                    depois()
            })
            return
        }
        if (rascunhoId !== "") {
            Api.chamar("trabalho_descartar", { id: rascunhoId, motivo: "Descartado na tela Receber" })
        } else if (temRascunhoSignificativo()) {
            Api.chamar("trabalho_concluir", {
                id: "",
                tipo: "receber",
                alvoId: clienteId || lancar.cliente || ""
            })
        }
        rascunhoId = ""
        origemTrabalhoId = ""
        pagar.chave = ""
        lancar.chave = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
        if (depois)
            depois()
    }

    Timer {
        id: timerRascunhoReceber
        interval: 600
        onTriggered: tela.aoEditarRascunho()
    }

    function carregarPainel() {
        const r = Api.chamar("receber_painel", { texto: busca.texto })
        if (r.ok) {
            painel = r.dados
            const i = painel.clientes.findIndex(c => c.clienteId === clienteId)
            lista.currentIndex = i
        } else {
            janela.avisar(r.erro, "erro")
        }
        buscou = true
    }

    function abrirCliente(id, restaurando) {
        // Revisão 12, 2.3.B: restaurar o retrato nunca encerra o trabalho que está sendo aberto.
        if (restaurando !== true && trabalhoDesativadoId !== "") {
            if (id !== clienteId)
                janela.avisar("Volte aos Rascunhos antes de trocar de cliente.", "info")
            return
        }
        // A troca voluntária guarda o escolhido ou retira o rascunho vazio antes de liberar a identidade.
        if (restaurando !== true && clienteId !== "" && id !== clienteId
                && trabalhoDesativadoId === "") {
            if (temRascunhoSignificativo()) {
                if (!guardarRascunhoAgora(true)) {
                    janela.avisar("Não foi possível guardar o recebimento anterior. Confira a tela antes de trocar de cliente.", "erro")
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
        clienteId = id
        marcadas = []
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
                lugarNaConta.refazer(() => conta = r.dados)
            else {
                conta = r.dados
                lugarNaConta.irAoComeco()
            }
            // Tira da escolha o que não está mais em aberto.
            const emAberto = new Set(abertas.map(p => p.id))
            marcadas = marcadas.filter(id => emAberto.has(id))
        } else {
            janela.avisar(r.erro, "erro")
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
        if (janela.temJanelinhaAberta)
            return
        pagamentoEsperando = false
        carregarCaixa()
        if (caixaEstado && !caixaAberto) {
            if (vendeNaGaveta) {
                const gaveta = caixaEstado.gaveta ? caixaEstado.gaveta.nome : "computador da gaveta"
                janela.avisar("O caixa da loja ainda não foi aberto no " + gaveta
                              + ". Assim que ele abrir lá e chegar aqui, este computador pode receber.", "info")
                return
            }
            janela.guiar("requisito:caixa.aberto", "", satisfeito => {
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
    onClienteIdChanged: pagamentoEsperando = false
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

    // As linhas da conta aberta: as parcelas, o título dos pagamentos e eles.
    readonly property var linhasDaConta: !conta ? [] : conta.recebimentos.length === 0 ? conta.parcelas
        : (conta.parcelas.length > 0 ? conta.parcelas : [{ recado: true }]).concat([{ recado: true, titulo: true }], conta.recebimentos)
    readonly property var abertas: conta ? conta.parcelas.filter(p => p.situacao !== "paga" && p.situacao !== "cancelada") : []
    readonly property bool todasMarcadas: {
        const escolhidas = new Set(marcadas)
        return abertas.length > 0 && abertas.every(p => escolhidas.has(p.id))
    }

    // As perguntas sobre uma linha da conta nascem aqui, e não na linha: ela pode deixar de existir (a janela mudou de tamanho,
    // a lista rolou) antes da resposta, e a resposta tem de valer do mesmo jeito.
    function tirarDivida(p) {
        motivo.perguntar("Tirar esta dívida?", Tema.sigiloTexto(p.descricao + " · R$ " + p.valor), "Tirar",
                         (m, pronto) => janela.chamarGerente("conta_cancelar", { id: p.id, motivo: m }, pronto))
    }
    function estornarPagamento(r) {
        motivo.perguntar("Estornar o pagamento?", Tema.sigiloTexto("R$ " + r.valor + " de " + r.quando + ". As parcelas voltam a ficar em aberto."), "Estornar",
                         (m, pronto) => janela.chamarGerente("recebimento_estornar", { id: r.id, motivo: m }, pronto))
    }

    function imprimir(tipo, id) {
        const r = JSON.parse(Sistema.imprimir(tipo, id))
        if (!r.ok)
            janela.avisar(r.erro, "erro")
        else if (r.dados.impresso)
            janela.avisar("Enviado para a impressora.", "ok")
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
        // No celular, a ficha do cliente ocupa a tela: a seta e o Esc voltam
        // à lista (o botão "Voltar à lista" saiu na correção definitiva do
        // botão de retorno, 07/11/2026).
        if (Tema.estreito && conta && trabalhoDesativadoId === "") {
            abrirCliente("")
            return
        }
        if (busca.texto !== "" && janela.limparBuscaAntes(daSeta)) {
            busca.texto = ""
            carregarPainel()
        } else if (trabalhoDesativadoId !== "") {
            const desc = conta && conta.nome ? ("Recebimento · " + conta.nome) : "Recebimento em andamento"
            guardarRascunhoAgora()
            janela.confirmarSaidaTrabalhoDesativado(desc, () => janela.voltar(), rascunhoFalhou)
        } else if (temRascunhoSignificativo()) {
            janela.confirmarDescarteOuAnotar("Descartar recebimento em andamento?",
                                             "As parcelas marcadas ou dados ainda não confirmados serão descartados. Anotar guarda nos Rascunhos para terminar depois.",
                                             () => tela.descartarRascunho(() => janela.voltar()),
                                             () => tela.guardarRascunhoAgora(true))
        } else {
            // N1: voltar sem nada escolhido encerra o rascunho vazio (a seleção vazia só se guarda com a tela aberta).
            if (encerrarRascunhoVazio() !== false)
                janela.voltar()
        }
    }

    Timer { id: espera; interval: 200; onTriggered: tela.carregarPainel() }

    Keys.onDownPressed: if (painel && lista.currentIndex < painel.clientes.length - 1) abrirCliente(painel.clientes[lista.currentIndex + 1].clienteId)
    Keys.onUpPressed: if (painel && lista.currentIndex > 0) abrirCliente(painel.clientes[lista.currentIndex - 1].clienteId)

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
            x: Tema.margem
            y: Tema.margem - 12
            width: rolagemDaTela.width - 2 * Tema.margem
            height: Math.max(rolagemDaTela.height - y, implicitHeight)
            spacing: 14

            Cabecalho {
                sensivel: true
                titulo: "Vender / Receber"
                subtitulo: "Crediário e convênio: quem deve, quanto e quando vence"
                Layout.fillWidth: true
                Rotulo {
                    readonly property bool estadoDoTopo: true
                    readonly property bool ehAviso: true
                    ProtecaoAviso { visible: tela.rascunhoFalhou }
                    visible: tela.rascunhoStatus !== ""
                    text: tela.rascunhoStatus
                    color: tela.rascunhoFalhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                    Layout.alignment: Qt.AlignVCenter
                    Layout.rightMargin: 6
                }
                Botao {
                    text: "Lançar dívida"
                    icone: "mais"
                    tipo: "secundario"
                    onClicked: lancar.abrirCom()
                }
            }

            // Pílula unida "Vender / Receber" (0.9.15).
            Pilulas {
                nome: "Vender ou Receber"
                modelo: [{ id: "vender", nome: "Vender" }, { id: "receber", nome: "Receber" }]
                atual: "receber"
                onEscolhido: id => {
                    if (id !== "vender")
                        return
                    if (tela.trabalhoDesativadoId !== "")
                        tela.descartarRascunho(() => tela.janela.substituir("TelaVender", {}))
                    else if (tela.temRascunhoSignificativo())
                        tela.janela.confirmar("Ir para Vender?", "O preenchimento em andamento nesta tela será descartado.",
                                              "Ir para Vender", () => tela.descartarRascunho(() => tela.janela.substituir("TelaVender", {})), "perigo")
                    else {
                        if (tela.rascunhoId !== "")
                            tela.guardarRascunhoAgora()
                        tela.janela.substituir("TelaVender", {})
                    }
                }
            }

            // Números do crediário
            Linha {
                // T042: por cima da linha da barra de pesquisa logo abaixo: o halo da barra passa atrás, não por cima.
                z: 1
                visible: !Tema.estreito || !tela.conta
                colunasEstreito: 2
                spacing: 12
                Layout.fillWidth: true
                Repeater {
                    model: [
                        ["Total a receber", tela.painel ? tela.painel.total : "", Tema.cartao, Tema.tinta],
                        ["Vencido", tela.painel ? tela.painel.vencido : "", Tema.cartaoDestaque,
                         tela.painel && tela.painel.vencido !== "0,00" ? Tema.vermelho : Tema.tinta],
                        ["Vence hoje", tela.painel ? tela.painel.venceHoje : "", Tema.cartao, Tema.tinta],
                        ["Próximos 7 dias", tela.painel ? tela.painel.vence7Dias : "", Tema.cartao, Tema.verdeEscuro]
                    ]
                    delegate: SuperficieCartao {
                        required property var modelData
                        radius: Tema.raio
                        color: modelData[2]
                        implicitHeight: 72
                        Layout.fillWidth: true
                        ColumnLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 18
                            anchors.rightMargin: 12
                            anchors.topMargin: 10
                            anchors.bottomMargin: 10
                            spacing: 0
                            Rotulo { text: modelData[0] }
                            Text {
                                text: Tema.sigiloTexto("R$ " + modelData[1])
                                textFormat: Text.PlainText
                                color: modelData[3]
                                font.family: Tema.titulo
                                font.weight: Font.Bold
                                font.pixelSize: 28
                                fontSizeMode: Text.HorizontalFit
                                minimumPixelSize: 14
                                verticalAlignment: Text.AlignVCenter
                                Layout.fillWidth: true
                                Layout.minimumWidth: 0
                            }
                        }
                    }
                }
            }

            RowLayout {
                spacing: 18
                Layout.fillWidth: true
                Layout.fillHeight: true

                // Quem deve (no celular, some quando um cliente é aberto)
                ColumnLayout {
                    visible: !Tema.estreito || !tela.conta
                    spacing: 10
                    // Na janela média, cede lugar à conta aberta ao lado.
                    Layout.preferredWidth: Tema.estreito ? -1 : Math.min(400, corpoDaTela.width * 0.42)
                    Layout.maximumWidth: Tema.estreito ? Number.POSITIVE_INFINITY : 460
                    Layout.fillWidth: Tema.estreito
                    Layout.fillHeight: true
                    Campo {
                        id: busca
                        icone: "busca"
                        altura: 48
                        tamanhoFonte: 17
                        dica: "Procurar cliente"
                        Layout.fillWidth: true
                        onEditado: espera.restart()
                        onConfirmado: {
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
                    ListView {
                        ArrastoLista {}
                        id: lista
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        // T040 (R1 da revisão): pelo menos um cliente inteiro (64) e o começo do seguinte, para a tela
                        // rolar em vez de espremer a lista a 0 px no celular deitado sem cliente aberto.
                        Layout.minimumHeight: 90
                        // A geometria da lista para os roteiros (GEO:listaDeClientes).
                        objectName: "listaDeClientes"
                        // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
                        footer: FolgaDoFim { objectName: "fimDeListaDeClientes" }
                        clip: true
                        spacing: 6
                        model: tela.painel ? tela.painel.clientes : []
                        currentIndex: -1
                        highlightMoveDuration: 0
                        keyNavigationEnabled: false
                        boundsBehavior: Flickable.StopAtBounds
                        ScrollBar.vertical: ScrollBar {}
                        delegate: LinhaDevedor {
                            required property var modelData
                            required property int index
                            width: lista.width
                            item: modelData
                            indice: index
                            atual: modelData.clienteId === tela.clienteId
                            onAbrir: tela.abrirCliente(modelData.clienteId)
                        }
                        ColumnLayout {
                            anchors.centerIn: parent
                            width: parent.width - 40
                            visible: tela.buscou && lista.count === 0
                            spacing: 8
                            Titulo {
                                text: busca.texto === "" ? "Ninguém devendo" : "Nada encontrado"
                                font.pixelSize: 28
                                horizontalAlignment: Text.AlignHCenter
                                Layout.fillWidth: true
                            }
                            Nota {
                                text: busca.texto === "" ? "Venda no crediário (na tela Vender, forma “Crediário”) ou use “Lançar dívida” para quem já devia antes."
                                                         : "Só aparecem clientes com parcela em aberto."
                                horizontalAlignment: Text.AlignHCenter
                                Layout.fillWidth: true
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
                    radius: Tema.raio

                    ColumnLayout {
                        anchors.centerIn: parent
                        width: parent.width - 80
                        visible: !tela.conta
                        spacing: 8
                        Titulo {
                            text: "Escolha um cliente"
                            font.pixelSize: 30
                            horizontalAlignment: Text.AlignHCenter
                            Layout.fillWidth: true
                        }
                        Nota {
                            text: "Clique num nome à esquerda para ver as parcelas e receber."
                            horizontalAlignment: Text.AlignHCenter
                            Layout.fillWidth: true
                        }
                    }

                    ColumnLayout {
                        id: colunaDaConta
                        visible: !!tela.conta
                        anchors.fill: parent
                        anchors.margins: Tema.estreito ? 12 : 20
                        spacing: 12

                        Linha {
                            spacing: 12
                            Layout.fillWidth: true
                            ColumnLayout {
                                spacing: 0
                                Layout.fillWidth: true
                                Titulo {
                                    text: tela.conta ? tela.conta.nome : ""
                                    font.pixelSize: 32
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                // Quebra entre os dados, e nunca entre o "R$" e o valor.
                                TextoEmPedacos {
                                    pedacos: !tela.conta ? [] : [tela.conta.telefone, Tema.sigilo(tela.conta.documento),
                                          tela.conta.situacao.limite ? Tema.sigiloTexto("limite R$ " + tela.conta.situacao.limite + " (livre R$ " + tela.conta.situacao.disponivel + ")") : "sem limite de crédito",
                                          tela.conta.situacao.diaVencimento ? "convênio: vence dia " + tela.conta.situacao.diaVencimento : ""]
                                    color: Tema.tintaSuaveNo(palette.window)
                                    font.family: Tema.serifa
                                    font.italic: true
                                    font.pixelSize: 14
                                    lineHeight: 1.12
                                    Layout.fillWidth: true
                                }
                            }
                            ColumnLayout {
                                spacing: 0
                                // O valor tem a largura dele, e quem cede é o nome. A Linha devolvia, ao alargar a janela, a
                                // largura de quando a conta ainda não tinha carregado, e o valor saía da borda.
                                readonly property bool manterLargura: true
                                Layout.fillWidth: Tema.fino
                                Layout.maximumWidth: Tema.fino ? Number.POSITIVE_INFINITY : -1
                                Rotulo { text: "Deve"; Layout.alignment: Qt.AlignRight }
                                Text {
                                    text: tela.conta ? Tema.sigiloTexto("R$ " + tela.conta.situacao.emAberto) : ""
                                    textFormat: Text.PlainText
                                    color: tela.conta && tela.conta.situacao.vencido !== "0,00" ? Tema.vermelho : Tema.tinta
                                    font.family: Tema.titulo
                                    font.weight: Font.Bold
                                    font.pixelSize: 30
                                    Layout.alignment: Qt.AlignRight
                                }
                            }
                        }

                        Linha {
                            id: opcoesDaConta
                            colunasEstreito: 2
                            spacing: 10
                            // Na janela média, as opções não cabem lado a lado e alargavam a conta para além da borda: vão
                            // duas a duas, como na estreita.
                            readonly property bool apertada: [todasEmAberto, mostrarPagas, extratoDaConta, lancarDivida]
                                .reduce((t, c) => t + c.implicitWidth + spacing, 0) > colunaDaConta.width
                            columns: dobrar || apertada ? 2 : 999
                            Layout.fillWidth: true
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
                            Item {
                                readonly property bool manterLargura: true
                                visible: opcoesDaConta.columns > 2
                                Layout.fillWidth: true
                            }
                            Marcar {
                                id: mostrarPagas
                                text: "Mostrar pagas"
                                checked: tela.todas
                                onToggled: {
                                    tela.todas = checked
                                    tela.carregarConta()
                                }
                            }
                            Botao {
                                id: extratoDaConta
                                text: "Extrato"
                                tipo: "discreto"
                                onClicked: tela.imprimir("extrato", tela.clienteId)
                            }
                            Botao {
                                id: lancarDivida
                                text: "Lançar dívida"
                                tipo: "discreto"
                                onClicked: lancar.abrirCom(tela.conta)
                            }
                        }

                        ListView {
                            ArrastoLista {}
                            id: listaParcelas
                            // A geometria da lista para os roteiros (GEO:listaDeParcelas): a parcela "à vista" é a que
                            // está dentro do recorte dela (R2 da revisão da T040).
                            objectName: "listaDeParcelas"
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            // T040: pelo menos uma parcela inteira à vista (58 px) e o começo da seguinte. Com pagamentos, o
                            // último deles inteiro no fim da lista (73 px, na linha estreita) e a folga embaixo.
                            Layout.minimumHeight: !tela.conta ? 0 : tela.conta.recebimentos.length > 0 ? 110 : tela.conta.parcelas.length > 0 ? 90 : 40
                            clip: true
                            spacing: 5
                            // As parcelas e, embaixo delas, os pagamentos: numa lista só, que cria as linhas à vista e mais
                            // um pouco, com 30 parcelas ou com 1.500.
                            model: tela.linhasDaConta
                            // Nenhuma linha é a "atual". A cada conta nova, o Qt escolhe a primeira: ela existiria sempre, e a
                            // lista que recebesse o cursor voltaria a ela.
                            currentIndex: -1
                            onModelChanged: currentIndex = -1
                            highlightFollowsCurrentItem: false
                            boundsBehavior: Flickable.StopAtBounds
                            ScrollBar.vertical: ScrollBar {}
                            LugarDaLista { id: lugarNaConta; lista: listaParcelas }
                            Keys.onPressed: e => lugarNaConta.tecla(e)
                            delegate: Loader {
                                id: linhaDaConta
                                required property var modelData
                                required property int index
                                width: listaParcelas.width
                                sourceComponent: modelData.recado ? textoDaConta : modelData.quando !== undefined ? umPagamento : umaParcela
                                Component {
                                    id: umaParcela
                                    LinhaParcela {
                                        item: linhaDaConta.modelData
                                        indice: linhaDaConta.index
                                        marcada: tela.marcadas.includes(item.id)
                                        onMarcar: sim => tela.marcar(item.id, sim)
                                        onAbrirVenda: tela.janela.abrir("TelaVenda", { vendaId: item.vendaId })
                                        onCancelar: tela.tirarDivida(item)
                                    }
                                }
                                Component {
                                    id: umPagamento
                                    LinhaPagamento {
                                        item: linhaDaConta.modelData
                                        indice: linhaDaConta.index - tela.linhasDaConta.length + (tela.conta ? tela.conta.recebimentos.length : 0)
                                        onRecibo: tela.imprimir("recibo", item.id)
                                        onEstornar: tela.estornarPagamento(item)
                                    }
                                }
                                Component {
                                    id: textoDaConta
                                    Item {
                                        implicitHeight: linhaDaConta.modelData.titulo ? 11 + tituloDosPagamentos.implicitHeight : nadaEmAberto.implicitHeight + 16
                                        Rotulo {
                                            id: tituloDosPagamentos
                                            y: 11
                                            visible: !!linhaDaConta.modelData.titulo
                                            text: "Pagamentos"
                                        }
                                        Nota {
                                            id: nadaEmAberto
                                            anchors.centerIn: parent
                                            visible: !linhaDaConta.modelData.titulo
                                            text: "Nada em aberto."
                                            font.pixelSize: 16
                                        }
                                    }
                                }
                            }
                            Nota {
                                anchors.centerIn: parent
                                visible: listaParcelas.count === 0
                                text: "Nada em aberto."
                                font.pixelSize: 16
                            }

                            // 016 T011 (D20, caso B): a folga do fim, depois dos pagamentos.
                            footer: FolgaDoFim {
                                objectName: "fimDeListaDeParcelas"
                                height: tela.conta && tela.conta.recebimentos.length > 0 ? Tema.margem : 0
                            }
                        }

                        RowLayout {
                            spacing: 12
                            Layout.fillWidth: true
                            Nota {
                                text: tela.marcadas.length === 0 ? "Marque as parcelas que o cliente vai pagar (ou receba tudo)."
                                      : tela.marcadas.length + (tela.marcadas.length === 1 ? " parcela escolhida" : " parcelas escolhidas")
                                font.pixelSize: 14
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
        // O desconto que veio no rascunho, como o núcleo o lê.
        property string descontoDoRascunho: ""
        onErroChanged: levarAte(erro)
        onAvisoRascunhoChanged: levarAte(avisoRascunho)
        // FALHA-04: chave deste recebimento (nova a cada operação; a mesma operação guardada a conserva).
        property string chave: ""
        // A dívida (sem os juros) para a qual o valor foi preenchido; vai no rascunho. Se ela baixou depois e o valor
        // antigo dá troco, continua a de antes (e a janelinha avisa) até o valor caber na dívida de agora.
        property string saldoConferido: ""
        width: Math.min(660, Tema.largura - 24)

        function entrada() {
            return { clienteId: tela.clienteId, contas: tela.marcadas, valor: valor.texto, juros: juros.texto,
                     desconto: desconto.texto, forma: forma, observacoes: "", cheques: chequesReceber.dados(),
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
                janela.rolarSuave(rolagemPagar, 0)
            else
                rolagemPagar.contentY = 0
            forma = "dinheiro"
            chequesReceber.limpar()
            valor.texto = ""
            juros.texto = ""
            desconto.texto = ""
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
                calc = r.dados
                if (calc.troco === "0,00" && avisoRascunho === "")
                    saldoConferido = calc.saldo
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
            if (atualizar() && avisoRascunho !== "" && !calc.erro && calc.troco === "0,00" && calc.continuaDevendo === "0,00"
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
            if (comTroco !== true && avisoRascunho !== "" && calc && !calc.erro && calc.troco !== "0,00") {
                ServicosDaTela.confirmarComManter(Tema.sigiloTexto("Dar R$ " + calc.troco + " de troco?"), avisoRascunho,
                                                  "Receber", () => concluir(true), "perigo", "Conferir o pagamento")
                return
            }
            const r = Api.gravar("receber_baixar", entrada(), chave)
            if (!r.ok) {
                erro = r.erro
                // R8 da revisão da T040: a mesma recusa de novo (o texto não muda) também leva o miolo até a mensagem.
                rolagemPagar.irAoFim = true
                Qt.callLater(rolagemPagar.mostrarFim)
                // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do gerente); na volta, nada é refeito.
                tela.janela.oferecerReferencia(r, pagar)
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
            spacing: 12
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
                    if (tela.janela && typeof tela.janela.rolarSuave === "function")
                        tela.janela.rolarSuave(rolagemPagar, dest)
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
                    spacing: 12
                    Nota {
                        text: pagar.calc ? Tema.sigiloTexto("Deve R$ " + pagar.calc.saldo + (pagar.calc.jurosSugerido !== "0,00" ? " · juros e multa até hoje R$ " + pagar.calc.jurosSugerido : "")) : ""
                        font.pixelSize: 15
                        Layout.fillWidth: true
                    }
                    Linha {
                        spacing: 12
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
                            prefixo: "R$"
                            numerico: true
                            maximo: 12
                            Layout.fillWidth: true
                            onEditado: pagar.editou()
                        }
                    }
                    Campo {
                        id: valor
                        rotulo: "Valor pago" + (pagar.calc ? Tema.sigiloTexto(" (total R$ " + pagar.calc.total + ")") : "")
                        prefixo: "R$"
                        numerico: true
                        maximo: 14
                        altura: 52
                        tamanhoFonte: 22
                        Layout.fillWidth: true
                        onEditado: pagar.editou()
                        onConfirmado: pagar.concluir()
                    }
                    Flow {
                        spacing: 8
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
                    PainelCheques {
                        id: chequesReceber
                        calc: pagar.calc && pagar.forma === "cheque" ? pagar.calc.cheques : null
                        Layout.fillWidth: true
                        onMudou: pagar.atualizar()
                    }
                    // Para onde vai o dinheiro
                    LinhasDaPagina {
                        modelo: pagar.calc ? pagar.calc.abates : []
                        spacing: 12
                        Layout.fillWidth: true
                        delegate: Text {
                            required property var modelData
                            text: Tema.sigiloTexto(modelData.descricao + " · " + modelData.parcela + " (vence " + modelData.vencimento + "): R$ " + modelData.valor
                                  + (modelData.resta === "0,00" ? "  → quitada" : "  → ainda falta R$ " + modelData.resta))
                            textFormat: Text.PlainText
                            color: Tema.tintaSuave
                            font.family: Tema.texto
                            font.pixelSize: 13
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }
                    Text {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: text !== ""
                        text: [pagar.avisoRascunho, pagar.erro].filter(t => t !== "").join("\n")
                        textFormat: Text.PlainText
                        color: Tema.vermelho
                        font.family: Tema.texto
                        font.weight: Font.DemiBold
                        font.pixelSize: 15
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
                text: !pagar.calc ? "" : pagar.calc.erro ? pagar.calc.erro
                      : sobra ? Tema.sigiloTexto("Troco R$ " + pagar.calc.troco)
                      : resta ? Tema.sigiloTexto("Continua devendo R$ " + pagar.calc.continuaDevendo)
                      : tela.marcadas.length > 0 ? "Quita as parcelas escolhidas" : "Quita tudo"
                textFormat: Text.PlainText
                color: !pagar.calc || pagar.calc.erro ? Tema.vermelho : resta ? Tema.dourado : Tema.verdeEscuro
                font.family: Tema.texto
                font.weight: Font.Bold
                font.pixelSize: pagar.calc && pagar.calc.erro ? 16 : 26
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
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
        tamanhoTitulo: 34
        property var recibo: null
        width: Math.min(520, Tema.largura - 24)
        padding: 32
        cor: Tema.cartao
        contentItem: ColumnLayout {
            spacing: 12
            Text {
                visible: !!feito.recibo && feito.recibo.troco !== "0,00"
                text: feito.recibo ? Tema.sigiloTexto("Troco R$ " + feito.recibo.troco) : ""
                textFormat: Text.PlainText
                color: Tema.verdeEscuro
                font.family: Tema.texto
                font.weight: Font.Bold
                font.pixelSize: 40
            }
            Nota {
                text: feito.recibo ? feito.recibo.cliente + (feito.recibo.emAberto === "0,00" ? " não deve mais nada." : Tema.sigiloTexto(" ainda deve R$ " + feito.recibo.emAberto + ".")) : ""
                font.pixelSize: 16
                Layout.fillWidth: true
            }
            Linha {
                Layout.alignment: Qt.AlignRight
                Layout.topMargin: 8
                spacing: 10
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
        tamanhoTitulo: 32
        // FALHA-04: chave deste lançamento (nova a cada vez que a janela abre).
        property string chave: ""
        property string cliente: ""
        property string clienteNome: ""
        property var achados: []
        property var previa: []
        property string erro: ""
        width: Math.min(580, Tema.largura - 24)

        function abrirCom(conta) {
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
                janela.rolarSuave(rolagemLancar, 0)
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
        function buscarCliente() {
            const t = campoCliente.texto.trim()
            const inicial = inicioDivida.base
            if (inicial && inicial.cliente && t === inicial.campoCliente.trim()) {
                cliente = inicial.cliente
                clienteNome = inicial.campoCliente
                achados = []
            } else {
                cliente = ""
            }
            if (t.length < 2) {
                achados = []
                return
            }
            const r = Api.chamar("pessoas_buscar", { texto: t, papel: "cliente", inativos: false, limite: 6 })
            achados = r.ok ? r.dados.itens : []
        }
        function salvar() {
            const r = Api.gravar("receber_lancar", entrada(), chave)
            if (!r.ok) {
                erro = r.erro
                return
            }
            tela.concluirRascunho("divida")
            close()
            janela.avisar("Dívida lançada.", "ok")
            if (tela.trabalhoDesativadoId !== "") {
                tela.seguirConferencia("divida")
                return
            }
            tela.carregarPainel()
            tela.abrirCliente(cliente)
        }

        Timer { id: esperaCliente; interval: 200; onTriggered: lancar.buscarCliente() }

        contentItem: ColumnLayout {
            spacing: 12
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
                    spacing: 12
                    Nota {
                        text: "Para quem já devia antes do Rustinho (caderninho, sistema antigo). Venda nova no crediário se faz na tela Vender."
                        font.pixelSize: 14
                        Layout.fillWidth: true
                    }
                    Campo {
                        id: campoCliente
                        rotulo: "Cliente"
                        dica: "Nome, CPF ou placa"
                        Layout.fillWidth: true
                        onEditado: {
                            esperaCliente.restart()
                            timerRascunhoReceber.restart()
                        }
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
                                lancar.cliente = modelData.id
                                lancar.clienteNome = modelData.nome
                                campoCliente.texto = modelData.nome
                                lancar.achados = []
                                timerRascunhoReceber.restart()
                                descricao.focar()
                            }
                            Layout.fillWidth: true
                            radius: Tema.raioCampo
                            color: sobreCliente.hovered ? Tema.azul : Tema.vela(0.5)
                            implicitHeight: 36
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                x: 12
                                text: modelData.nome + (modelData.documento ? "  ·  " + Tema.sigilo(modelData.documento) : "")
                                textFormat: Text.PlainText
                                color: Tema.tinta
                                font.family: Tema.texto
                                font.pixelSize: 15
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
                        spacing: 12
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
                            Layout.preferredWidth: 110
                            onEditado: lancar.atualizar()
                        }
                        Campo {
                            id: vencimento
                            rotulo: "1º vencimento"
                            dica: "dd/mm/aaaa"
                            maximo: 10
                            Layout.preferredWidth: 160
                            onEditado: lancar.atualizar()
                            onConfirmado: lancar.salvar()
                        }
                    }
                    Flow {
                        spacing: 14
                        Layout.fillWidth: true
                        Repeater {
                            model: lancar.previa
                            delegate: Text {
                                required property var modelData
                                text: Tema.sigiloTexto(modelData.numero + "ª  " + modelData.vencimento + "  R$ " + modelData.valor)
                                textFormat: Text.PlainText
                                color: Tema.tintaSuave
                                font.family: Tema.texto
                                font.pixelSize: 14
                            }
                        }
                    }
                }
            }
            Text {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                visible: lancar.erro !== ""
                text: lancar.erro
                textFormat: Text.PlainText
                color: Tema.vermelho
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: 15
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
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
        onFeito: tela.atualizarTudo()
        onClosed: busca.focar()
    }

    StackView.onActivated: tela.aoAtivar()

    function aoAtivar() {
        if (janela && janela.retornandoDeF11)
            return
        const f = Api.chamar("formas_pagamento")
        if (f.ok)
            formas = f.dados
        carregarPainel()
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
            rascunhoStatus = rec.resumo && rec.resumo.atualizadoTexto ? ("Rascunho retomado (" + rec.resumo.atualizadoTexto + ")") : "Rascunho retomado"
            rascunhoFalhou = false
        }
        busca.focar()
    }
}
