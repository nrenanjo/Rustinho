import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Configurações, uma parte de cada vez nas pílulas: a loja, vendas,
// crediário, impressão, Simultaneidade, Fiscal, Gerente e "sobre".
// Simultaneidade (0.9.15) junta o que é dos caixas trabalhando juntos:
// Histórico, Caixas e Backup; uma senha do gerente ao entrar abre
// a consulta de todas (gravar pede a senha de novo). FIS-CAT (0.9.19, etapa
// 3): o Fiscal é uma categoria própria, com um destino só (saiu da
// Simultaneidade, sem cópia); a consulta pede a senha do gerente das
// configurações da loja, como antes.
FocusScope {
    id: tela
    readonly property var estadoLoja: ServicosDaTela.estado
    property var config: null
    property bool alterado: false
    RascunhoDaTela.ComparacaoDaFicha { id: baseLoja }
    RascunhoDaTela.ComparacaoDaFicha { id: baseGerente }
    RascunhoDaTela.ComparacaoDaFicha { id: baseSync }
    AvisoDaEdicao { id: avisoDaEdicao; temSalvar: true; alterado: tela.alterado }

    function dadosSync() {
        return {ligado: syncLigado.checked, enderecos: syncEnderecos.texto, interfaces: syncInterfaces.texto}
    }

    function preencherSync() {
        syncLigado.checked = sync.ligado
        syncEnderecos.texto = sync.enderecos
        syncInterfaces.texto = sync.interfaces
        baseSync.fixar(dadosSync())
        conferirAlteracao()
    }

    function conferirAlteracao() {
        alterado = baseLoja.mudou(dadosLoja()) || baseGerente.mudou(gerente) || baseSync.mudou(dadosSync()) || backupMudou || comissaoMudou
    }

    // O que ainda não foi salvo, pela pílula onde a pessoa mudou, na ordem em que se grava.
    readonly property var camposDaLoja: ({
        loja: ["loja", "caixa", "cnpj", "uf", "endereco", "telefone"],
        vendas: ["tabelas", "descontoPeca", "descontoServico", "orcamentoValidade"],
        receber: ["crediarioMulta", "crediarioJuros", "crediarioCarencia"],
        impressao: ["imprimirDireto", "imprimirLocal", "rodapeVenda", "rodapeOrcamento", "rodapeOs"]
    })
    function secoesMudadas() {
        const lista = [], agora = dadosLoja()
        if (baseLoja.mudou(agora))
            lista.push(...Object.keys(camposDaLoja).filter(s => camposDaLoja[s].some(k => !baseLoja.iguais(baseLoja.base[k], agora[k], k))))
        if (baseGerente.mudou(gerente))
            lista.push("gerente")
        if (baseSync.mudou(dadosSync()))
            lista.push("caixas")
        if (backupMudou)
            lista.push("backup")
        if (comissaoMudou)
            lista.push("comissao")
        return lista
    }
    // Loja, Vendas, Crediário e Impressão se gravam de uma vez só. "" = a seção não tem o que salvar.
    function parteQueGrava(s) {
        return camposDaLoja[s] ? "loja" : ["gerente", "caixas", "backup", "comissao"].includes(s) ? s : ""
    }
    // `erro`: por que parou, quando não foi num campo. Vai no mesmo aviso: em dois, o segundo ficaria na fila, atrás do erro.
    function dizerOQueFalta(secoes, erro) {
        const nomes = secoes.map(s => ({ loja: completo ? "Loja" : "Este computador", vendas: "Vendas", receber: "Crediário",
                                         impressao: "Impressão", gerente: "Gerente", caixas: "Caixas", backup: "Backup", comissao: "Comissão" })[s])
        const ultimo = nomes.pop()
        ServicosDaTela.avisar("Falta salvar: " + (nomes.length > 0 ? nomes.join(", ") + " e " : "") + ultimo
                              + ". Confira e toque em Salvar (F2)." + (erro ? "\n" + erro : ""), erro ? "erro" : "acao",
                              erro ? undefined : { assunto: "falta_salvar" })
    }
    // Salvo ou descartado o resto, ou fechada a tela, "Falta salvar" não vale mais.
    function nadaFaltaSalvar() {
        const fila = ServicosDaTela.avisosDoAbismo
        if (fila)
            fila.retirar("falta_salvar")
    }
    onAlteradoChanged: {
        if (!alterado)
            nadaFaltaSalvar()
    }

    // O Backup só fica montado enquanto está à vista ou depois de a pessoa mudar algum ajuste nele: trocar de pílula não
    // perde o digitado.
    readonly property bool backupMudou: !!parteBackup.item && parteBackup.item.mudou
    property bool manterBackup: false
    onBackupMudouChanged: {
        if (backupMudou)
            manterBackup = true
        conferirAlteracao()
    }
    // A taxa digitada e ainda não salva também não se perde ao trocar de pílula.
    readonly property bool comissaoMudou: !!parteComissao.item && parteComissao.item.mudou
    property bool manterComissao: false
    onComissaoMudouChanged: {
        if (comissaoMudou)
            manterComissao = true
        conferirAlteracao()
    }
    property string secao: "loja"
    // Dono, 29/12/2026: estas abas não pedem o gerente. Quem não é gerente abre a tela só com elas (`semGerente`), e o botão
    // "Senha do gerente" abre o resto.
    readonly property var abasLivres: ["impressao", "aparencia", "corretor", "laya", "sobre"]
    property bool semGerente: false
    BuscasDaTela { id: buscasHistorico; nomeDaTela: "busca/TelaConfiguracoes" }
    StackView.onRemoved: {
        retiradaDaPilha = true
        esperaDaGuia.stop()
        esperaDaLista.stop()
        buscasHistorico.sair()
        nadaFaltaSalvar()
    }
    // Dono: quem abre o Fiscal fica sabendo que ele ainda não emite; uma vez em cada visita às Configurações.
    readonly property bool fiscalAVista: completo && secao === "fiscal"
    property bool avisouDoFiscal: false
    onFiscalAVistaChanged: {
        if (!fiscalAVista || avisouDoFiscal)
            return
        avisouDoFiscal = true
        ServicosDaTela.avisar("A emissão pelo Rustinho ainda não está disponível.", "info")
    }
    readonly property var partesSimultaneidade: ["historico", "caixas", "backup"]
    readonly property string grupo: partesSimultaneidade.includes(secao) ? "simultaneidade" : secao
    property string ultimaSimultaneidade: "historico"
    component Celula: Text {
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        textFormat: Text.PlainText
        font: Tema.letra.lista
        color: Tema.tinta
        wrapMode: Text.Wrap
    }
    readonly property bool listaBackup: secao === "backup" && !!parteBackup.item?.todas
    onListaBackupChanged: if (rolagem && listaBackup) rolagem.contentY = 0
    property string vista: ""
    property Item voltaDaVista
    function abrirVista(nome, origem) {
        if (!conferirAcesso() || !verSimultaneidade)
            return
        voltaDaVista = origem
        vista = nome
        rolagem.contentY = 0
        if (nome === "Aprovar caixa novo")
            Qt.callLater(() => { if (codigoNovo.visible) codigoNovo.focar() })
        else if (nome === "Quem fez o quê")
            Qt.callLater(() => { if (filtroAuditoria.visible) filtroAuditoria.focar() })
        else
            rolagem.forceActiveFocus()
    }
    onSecaoChanged: {
        vista = ""
        voltaDaVista = null
        if (secao !== "comissao" && verComissao) {
            verComissao = false
            Api.chamar("gerente_encerrar", { acoes: ["comissao", "comissao_outros"], soConsultas: true })
        }
        if (secao !== "comissao" && !comissaoMudou)
            manterComissao = false
        if (partesSimultaneidade.includes(secao))
            ultimaSimultaneidade = secao
        if (secao === "historico" && completo && verSimultaneidade && !buscasHistorico.lida) {
            buscasHistorico.iniciar()
            buscasHistorico.mostrar(filtroAuditoria, "configuracoes", "historico")
        }
        // 9b: o filtro do registro vale só para a ida ao Histórico que o pediu.
        if (secao !== "historico") {
            filtroRegistro = null
            avisoHistorico = ""
        }
        if (secao !== "backup" && parteBackup) {
            if (guia?.id === "modo.seguro" && esperaDaGuia.ativa) {
                ServicosDaTela.abandonarGuia(guia)
                guia = null
                secaoAntesDaGuia = ""
            }
            // A senha digitada para restaurar não fica guardada fora de vista.
            if (parteBackup.item)
                parteBackup.item.aoEsc()
            if (!backupMudou)
                manterBackup = false
        }
        Qt.callLater(soltarTeclado)
        // NCG-1: encerra eventual validação progressiva da aba que saiu de vista.
        if (secao !== "fiscal" && fiscal.item)
            ServicosDaTela.encerrarValidacaoProgressiva(fiscal.item, true)
        if (secao !== "loja")
            ServicosDaTela.encerrarValidacaoProgressiva(tela, true)
    }
    // O campo que saiu de vista larga o teclado: o que a pessoa tecla depois não entra num campo que ela não vê.
    function soltarTeclado() {
        const item = ServicosDaTela.activeFocusItem
        if (tela.activeFocus && item && !item.visible)
            rolagem.forceActiveFocus()
    }
    // 9b (C8, dev3.3): "Ver no histórico" de um conflito em Duplicatas.
    // Auto só quando a ligação é inequívoca (o registro tem um id só e há
    // eventos dele); senão, todo o histórico, dizendo por quê. Só consulta.
    property var filtroRegistro: null
    property string avisoHistorico: ""
    function verHistoricoDe(c) {
        const temEventos = !!c.registroId && auditoria.some(r => r.entidade === c.tabela && r.entidadeId === c.registroId)
        secao = "historico"
        vista = "Quem fez o quê"
        if (temEventos) {
            filtroRegistro = { entidade: c.tabela, id: c.registroId, nome: c.oQue }
        } else {
            filtroRegistro = null
            // N-9 da re-revisão: o filtro de texto digitado antes continua valendo (M-5); o aviso diz isso, em vez
            // de "todo o histórico" com uma lista filtrada. S-2 da 2ª re-revisão: aqui fica só o começo; o fim
            // ("com o filtro …" ou "todo o histórico") acompanha o campo do filtro, na Nota do Histórico.
            avisoHistorico = "Não há evento só deste registro (" + c.oQue + ") entre os " + auditoria.length
                             + " mais recentes: mostrando "
        }
    }
    property var registroAoAbrir: null
    // Simultaneidade › Histórico (0.9.15).
    property var historicoTroca: null
    property var auditoria: []
    property var gruposFiltrados: []
    readonly property var gruposHistorico: secao === "historico" && vista === "Quem fez o quê" ? gruposFiltrados : []
    function conferirGruposHistorico() {
        // O filtro pode mudar ao recobrir a tela. Usar o modelo já filtrado
        // e só atualizar o contexto se os grupos de fato mudarem.
        const grupos = []
        for (const registro of linhasDaAuditoria.modelo) {
            for (const texto of registro.detalhes || []) {
                const g = Tema.grupoDoDetalhe(registro, texto)
                if (g && g !== "publico" && !grupos.includes(g))
                    grupos.push(g)
            }
        }
        if (grupos.join() !== gruposFiltrados.join())
            gruposFiltrados = grupos
    }
    readonly property bool temSalvar: !!config && ["loja", "vendas", "receber", "impressao", "gerente"].includes(secao)
    // Só montar a área da loja depois de conferir a permissão geral.
    property bool completo: false
    property bool verComissao: false
    property bool verBackup: false
    property bool verGerente: false
    // FALHA-05: consulta da Simultaneidade (Histórico, Caixas),
    // separada da pílula Gerente.
    property bool verSimultaneidade: false
    property var gerente: null       // pílula Gerente: { acoes, usuarios }
    // Caixas da loja (0.9.15): a versão de cada um e as pendências da troca.
    property var caixasConhecidos: []
    // 010 (T009, P3): os gerentes que aprovaram computadores (só o gerente consulta; para os outros, fica vazia).
    property var gerentesQueAprovaram: []
    property int prazoCompatibilidade: 7
    property var pendencias: []
    // Navegação guiada (0.9.16): aberta por janela.guiar para resolver um
    // requisito de outra tela. Sem guia, tudo funciona como sempre.
    property var guia: null
    // 9a e 9c (C8, dev3.3): aberta por uma notificação sobre UM registro: ele
    // fica destacado ("conflito:<id>", "codigo:<tipo>|<código>",
    // "caixa:<dispositivo>", "referencia:<tabela>|<chave>", "pendencia:<id>").
    // Só mostra: a decisão continua do gerente, na própria linha.
    property string alvo: ""
    // Fiscal → Loja reutiliza esta instância; guarda a seção para restaurá-la
    // quando o requisito for salvo ou a pessoa desistir.
    property string secaoAntesDaGuia: ""
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: secao === "fiscal" ? "Fiscal" : "Configurações"
    // Se um gerente liberou esta tela para um caixa, acaba ao sair dela. A
    // guia que não terminou aqui também acaba (a tela saiu da pilha por outro
    // caminho, como o encerramento da sessão). Uma janela posterior não herda essa guia.
    property int geracaoAoAbrir: -1
    property bool retiradaDaPilha: false
    readonly property bool emAtendimento: !retiradaDaPilha && geracaoAoAbrir === ServicosDaTela.geracao && ServicosDaTela.disponivel
    Component.onDestruction: {
        retiradaDaPilha = true
        esperaDaLista.stop()
        // OS-2 da 2ª re-revisão (C8): o relógio da guia não toca mais depois que a tela saiu.
        esperaDaGuia.stop()
        // A-2 da revisão (C8): encerra só as consultas que esta tela pede (e as gravações liberadas). Aberta por
        // cima do Financeiro (caso 7, caso 8), não derruba a consulta do gerente da tela de baixo.
        Api.chamar("gerente_encerrar", { acoes: ["configuracoes", "comissao", "comissao_outros", "backup", "gerente", "simultaneidade"] })
        if (guia && geracaoAoAbrir === ServicosDaTela.geracao)
            ServicosDaTela.abandonarGuia(guia)
    }

    // Os campos da loja e a parte onde ficam (usado ao mostrar o erro de um
    // campo depois de salvar e na navegação guiada).
    function campoChamado(nome) {
        return ({ loja: [loja, "loja"], caixa: [caixa, "loja"], cnpj: [cnpjLoja, "loja"], uf: [ufLoja, "loja"],
                  uf_cnpj: [linhaDocumentos, "loja"],
                  descontoPeca: [descontoPeca, "vendas"], descontoServico: [descontoServico, "vendas"],
                  crediarioMulta: [multa, "receber"], crediarioJuros: [jurosMes, "receber"], crediarioCarencia: [carencia, "receber"],
                  orcamentoValidade: [validadeOrc, "vendas"], rodapeVenda: [rodapeVenda, "impressao"],
                  rodapeOrcamento: [rodapeOrcamento, "impressao"], rodapeOs: [rodapeOs, "impressao"] })[nome] || null
    }
    // O que a guia destaca: um campo, ou (caso 6, 0.9.18) a linha do primeiro
    // caixa que bloqueia o rascunho de OS, em Simultaneidade › Caixas, ou
    // (caso 7, dev3.3) a linha do registro inconsistente que a operação pediu.
    function alvoDaGuia(nome) {
        if (nome === "restaurar")
            return [parteBackup.item?.alvoRestaurar() || null, "backup"]
        if (nome === "referencia") {
            const alvo = guia ? guia.alvo : null
            for (let i = 0; alvo && i < listaReferencias.count; i++) {
                const linha = listaReferencias.itemAt(i)
                if (linha && linha.modelData.tabela === alvo.tabela && linha.modelData.chave === alvo.chave)
                    return [linha, "caixas"]
            }
            return null
        }
        if (nome === "caixa_bloqueando") {
            for (let i = 0; i < versaoDosCaixas.count; i++) {
                const linha = versaoDosCaixas.itemAt(i)
                if (linha && linha.modelData.bloqueia)
                    return [linha, "caixas"]
            }
            return null
        }
        return campoChamado(nome)
    }
    function linhaDoAlvo() {
        const sep = alvo.indexOf(":")
        if (sep < 0)
            return null
        const tipo = alvo.slice(0, sep), valor = alvo.slice(sep + 1)
        const procurar = (rep, chave) => {
            for (let i = 0; rep && i < rep.count; i++) {
                const l = rep.itemAt(i)
                if (l && chave(l.modelData) === valor)
                    return l
            }
            return null
        }
        const busca = ({
            caixa: () => procurar(versaoDosCaixas, m => m.dispositivo),
            referencia: () => procurar(listaReferencias, m => m.tabela + "|" + m.chave),
            pendencia: () => procurar(listaPendencias, m => m.alteracaoId)
        })[tipo]
        return busca ? busca() : null
    }
    // M-2 da revisão (C8): a parte acabou de trocar e ainda está montando; destacar na hora deixava a linha fora
    // da área visível (a rolagem media posições velhas). Espera a linha existir com tamanho e a altura da rolagem
    // parar de mudar; aí rola até ela e destaca.
    function mostrarAlvo() {
        if (!alvo || guia)
            return
        if (secao === "caixas") {
            if (alvo.startsWith("pendencia:"))
                vista = "Pendências da troca de dados"
            else if (alvo.startsWith("caixa:"))
                vista = "Versão dos caixas"
        }
        esperaDoAlvo.tentativas = 0
        esperaDoAlvo.alturaAntes = -1
        esperaDoAlvo.restart()
    }
    Timer {
        id: esperaDoAlvo
        interval: 35
        repeat: true
        property int tentativas: 0
        property real alturaAntes: -1
        onTriggered: {
            const linha = tela.linhaDoAlvo()
            const assentou = rolagem.contentHeight > 0 && rolagem.contentHeight === alturaAntes
            alturaAntes = rolagem.contentHeight
            if ((linha && linha.height > 0 && assentou) || ++tentativas >= 25) {
                stop()
                tela.alvo = ""
                if (linha && tela.emAtendimento)
                    ServicosDaTela.destacarAlvo(linha, rolagem)
            }
        }
    }
    // Guia: abre a parte do requisito e destaca o primeiro campo que falta.
    // Os campos da loja só aparecem com a senha do gerente: sem ela, pede a
    // senha primeiro (a guia continua apontando para o botão da senha). As
    // partes da Simultaneidade pedem a senha delas ao abrir (onCompleted).
    function comecarGuia() {
        if (partesSimultaneidade.includes(guia.requisito.propriedades.secao)) {
            Qt.callLater(mostrarCampoDaGuia)
            return
        }
        if (!completo) {
            ServicosDaTela.guiaDestacar(botaoSenhaGerente, null)
            ServicosDaTela.guiaOrientar("Esta parte das configurações pede a senha do gerente.")
            ServicosDaTela.comGerente("configuracoes", () => {
                tela.abrirCompleto()
                ServicosDaTela.guiaOrientar("")
                Qt.callLater(tela.mostrarCampoDaGuia)
            })
            return
        }
        Qt.callLater(mostrarCampoDaGuia)
    }
    function mostrarCampoDaGuia() {
        if (!guia)
            return
        const c = alvoDaGuia(guia.requisito.campos[0])
        if (!c)
            return
        secao = c[1]
        if (guia.requisito.campos[0] === "caixa_bloqueando")
            vista = "Versão dos caixas"
        receberDoPedido()
        // N-2 da re-revisão (C8): a mesma espera do M-2. A parte acabou de trocar e ainda está montando; destacar
        // no próximo quadro deixava o registro do caso 7 fora da área visível (y = 813 numa janela de 760).
        esperaDaGuia.tentativas = 0
        esperaDaGuia.alturaAntes = -1
        esperaDaGuia.restart()
    }
    // O que a pessoa já tinha escrito no pedido do vão, que trouxe até aqui.
    function receberDoPedido() {
        const escrito = guia.levar
        if (!escrito)
            return
        guia.levar = ""
        if (guia.falta === "uf")
            ufLoja.indice = Math.max(0, ufLoja.modelo.indexOf(escrito))
        else
            cnpjLoja.texto = escrito
        marcarAlterado()
    }
    Timer {
        id: esperaDaGuia
        interval: 35
        repeat: true
        property int tentativas: 0
        property real alturaAntes: -1
        // O F11 pode suspender a orientação antes do primeiro destaque.
        // Só retomar se a janela devolver este mesmo pedido a esta tela.
        property var suspensa: null
        readonly property bool ativa: !!tela.guia && ServicosDaTela.guiaAtiva === tela.guia
        onAtivaChanged: {
            if (ativa && suspensa === tela.guia && tela.emAtendimento) {
                suspensa = null
                alturaAntes = -1
                restart()
            }
        }
        onTriggered: {
            if (!tela.emAtendimento || !tela.guia) {
                stop()
                return
            }
            if (!ativa) {
                suspensa = tela.guia
                stop()
                return
            }
            suspensa = null
            const c = tela.alvoDaGuia(tela.guia.requisito.campos[0])
            const assentou = rolagem.contentHeight > 0 && rolagem.contentHeight === alturaAntes
            alturaAntes = rolagem.contentHeight
            if ((c && c[0] && c[0].height > 0 && assentou) || ++tentativas >= 25) {
                stop()
                if (c && c[0])
                    tela.destacarCampoDaGuia(c[0])
            }
        }
    }
    function retomarDestaqueDaGuia(pedido, anterior, chegando) {
        if (!emAtendimento || guia !== pedido || !esperaDaGuia.ativa)
            return ""
        const nome = pedido.requisito.campos[0]
        if (nome === "restaurar") {
            mostrarCampoDaGuia()
            return "backup"
        }
        if (nome === "referencia" || nome === "caixa_bloqueando") {
            const linha = alvoDaGuia(nome)
            if (!linha || linha[0] !== anterior) {
                // A seleção é pela referência do registro, nunca pela posição antiga.
                _atualizarDestaqueDeLista(true)
                return "lista"
            }
        }
        if (!chegando || !anterior?.visible)
            return ""
        // A rolagem interrompida ainda devia posicionar o cursor.
        destacarCampoDaGuia(anterior)
        return "foco"
    }
    function destacarCampoDaGuia(campo) {
        // A tela pode sair enquanto o serviço ainda atende a janela.
        if (!tela.emAtendimento || !esperaDaGuia.ativa)
            return
        // MG-15: o foco entra somente depois que a rolagem guiada concluir (ou direto em janela simulada de teste).
        const atual = tela.guia
        if (atual.id === "modo.seguro")
            ServicosDaTela.guiaOrientar(parteBackup.item.orientacaoRestaurar())
        const aplicarFoco = () => {
            if (!tela.emAtendimento || !esperaDaGuia.ativa || tela.guia !== atual)
                return
            // Estado e CNPJ juntos: o cursor vai para o que falta primeiro.
            const foco = campo === linhaDocumentos ? (ufLoja.indice > 0 ? cnpjLoja : ufLoja) : campo
            if (typeof foco.focarSempre === "function")
                foco.focarSempre()
            else if (foco.combo)
                foco.combo.forceActiveFocus()
        }
        comecarPassos(campo)
        if (guia.levar !== undefined && passosDaGuia === 0) {
            // Veio escrito do pedido no vão: só falta salvar.
            passosDaGuia = 1
            reacenderGuia()
            aplicarFoco()
            return
        }
        if (ServicosDaTela.guiaDestacar(campo, rolagem, aplicarFoco, acesosDaGuia(campo)) !== true)
            aplicarFoco()
    }
    // T077: na linha do CNPJ e do Estado, ficam acesos os dois que faltam, cada um com a sua luz; o que a pessoa
    // preenche apaga, e o outro continua aceso. Com tudo preenchido, a luz vai ao Salvar.
    property Item campoAcesoDaGuia: null
    property int passosDaGuia: 0
    property bool salvarAceso: false
    function faltamNaLoja() {
        const soCnpj = campoAcesoDaGuia === cnpjLoja
        if (!soCnpj && campoAcesoDaGuia !== linhaDocumentos)
            return []
        const l = soCnpj || ufLoja.indice > 0 ? [] : [ufLoja]
        const cnpj = cnpjLoja.texto.replace(/[^0-9A-Za-z]/g, "").toUpperCase()
        // Quem pede só o CNPJ não aceita CPF.
        if (!(cnpj.length === 14 ? cnpjLoja.cnpjValido(cnpj) : cnpj.length === 11 && !soCnpj && cnpjLoja.cpfValido(cnpj)))
            l.push(cnpjLoja)
        return l
    }
    function comecarPassos(campo) {
        campoAcesoDaGuia = campo
        passosDaGuia = 0
        salvarAceso = false
        if (faltamNaLoja().length > 0)
            dizerOPasso()
    }
    function acesosDaGuia(campo) {
        const faltam = faltamNaLoja()
        return faltam.length > 0 ? faltam : [campo]
    }
    // A frase diz um campo de cada vez. O total de passos é o do começo.
    function dizerOPasso() {
        const faltam = faltamNaLoja(), estado = faltam[0] === ufLoja
        passosDaGuia = Math.max(passosDaGuia, faltam.length)
        if (faltam.length === 0)
            ServicosDaTela.guiaOrientar("Agora toque em Salvar (F2).", "Pronto")
        else if (passosDaGuia === 2)
            ServicosDaTela.guiaOrientar(estado ? "Escolha o estado da loja." : "Digite o CNPJ da loja.", "Passo " + (3 - faltam.length) + " de 2")
        else
            ServicosDaTela.guiaOrientar((estado ? "Escolha o estado" : "Digite o CNPJ") + " e toque em Salvar (F2).",
                                        estado ? "Falta o estado da loja" : "Falta o CNPJ da loja")
    }
    function reacenderGuia() {
        if (!tela.guia || passosDaGuia === 0 || !tela.emAtendimento)
            return
        dizerOPasso()
        const falta = faltamNaLoja().length > 0
        if (falta && !salvarAceso)
            ServicosDaTela.guiaAcender(faltamNaLoja())
        else if (falta)
            ServicosDaTela.guiaDestacar(campoAcesoDaGuia, rolagem, null, faltamNaLoja())
        else if (!salvarAceso)
            ServicosDaTela.guiaDestacar(botaoDeSalvar, null)
        salvarAceso = !falta
    }
    function iniciarGuiaNaMesmaTela(g) {
        secaoAntesDaGuia = secao
        const destino = g.requisito.propriedades.secao
        if (partesSimultaneidade.includes(destino)) {
            entrarSimultaneidade(destino, () => ServicosDaTela.concluirGuia(false), () => {
                tela.guia = g
                tela.comecarGuia()
            })
            return
        }
        guia = g
        secao = destino
        comecarGuia()
    }
    function restaurarGuiaNaMesmaTela(requisitoConfirmado) {
        const retorno = secaoAntesDaGuia
        if (retorno !== "")
            secao = retorno
        if (retorno === "fiscal" && fiscal.item) {
            let situacao = requisitoConfirmado
            if (!situacao) {
                const requisito = Api.chamar("requisito_conferir", { id: "loja.uf_cnpj" })
                situacao = requisito.ok ? requisito.dados : null
                if (!requisito.ok)
                    ServicosDaTela.avisar(requisito.erro, "erro")
            }
            // Na desistência, reflete o estado atual do núcleo sem concluir a guia.
            fiscal.item.dadosDaLoja = situacao
            const conferencia = Api.chamar("fiscal_conferir")
            if (conferencia.ok)
                fiscal.item.dados = conferencia.dados
            else
                ServicosDaTela.avisar(conferencia.erro, "erro")
        }
        secaoAntesDaGuia = ""
        guia = null
    }
    // Sair: com guia, volta à tela de origem sem marcar nada.
    function sair() {
        // OS-2 da 2ª re-revisão (C8): desistir para o relógio da guia; antes, um toque dele durante a saída chamava o
        // destaque com a janela já nula (TypeError no registro; o s2 do telas_c8_rerevisao2 reprovou na integ8).
        esperaDaGuia.stop()
        if (guia)
            ServicosDaTela.concluirGuia(false)
        else
            ServicosDaTela.voltar()
    }
    function descartarAlteracoesESair() {
        if (guia && secaoAntesDaGuia === "fiscal" && !carregar())
            return
        if (parteBackup.item)
            parteBackup.item.descartar()
        if (parteComissao.item)
            parteComissao.item.descartar()
        sair()
    }

    // Exemplo do crediário: parcela de R$ 100,00 com 10 dias de atraso.
    // ARQ-09 (dev.3.3, 2.2): o exemplo é a conta da cobrança, feita pelo
    // núcleo com as taxas como estão digitadas ("2.5" = 2,5%; a tela lia 25%
    // e refazia a conta do jeito dela). Taxa fora do permitido: sem exemplo
    // (o erro aparece no campo ao salvar).
    readonly property var cobranca: {
        const r = Api.chamar("crediario_exemplo", { multa: multa.texto, juros: jurosMes.texto, carencia: carencia.texto,
                                                    valor: "100", dias: 10 })
        return r.ok ? r.dados : null
    }
    readonly property string exemploJuros: {
        const e = cobranca
        if (!e)
            return ""
        if (e.dentroDaTolerancia)
            return "Exemplo: parcela de R$ " + e.valor + " com 10 dias de atraso fica em R$ " + e.total + " (está dentro da tolerância)."
        return "Exemplo: parcela de R$ " + e.valor + " com 10 dias de atraso fica em R$ " + e.total
               + (e.extra !== "0,00" ? " (R$ " + e.extra + " de multa e juros)." : ".")
    }

    function carregar(preservarOutrasSecoes) {
        const r = Api.chamar("config_ler")
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return false
        }
        config = r.dados
        loja.texto = config.loja
        caixa.texto = config.caixa
        cnpjLoja.texto = config.cnpj
        enderecoLoja.texto = config.endereco
        telefoneLoja.texto = config.telefone
        multa.texto = config.crediarioMulta
        jurosMes.texto = config.crediarioJuros
        carencia.texto = config.crediarioCarencia
        validadeOrc.texto = config.orcamentoValidade
        descontoPeca.texto = config.descontoPeca || ""
        descontoServico.texto = config.descontoServico || ""
        mostrarImpressao(config)
        carregarSync(preservarOutrasSecoes)
        ufLoja.modelo = [""].concat(config.ufs)
        ufLoja.indice = Math.max(0, ufLoja.modelo.indexOf(config.uf))
        tabelas.model = config.tabelas
        if (verGerente && !preservarOutrasSecoes)
            carregarGerente()
        baseLoja.fixar(dadosLoja())
        conferirAlteracao()
        return true
    }

    // Sem o gerente: só o que a Impressão e o Sobre mostram.
    function carregarLivres() {
        const r = Api.chamar("ajustes_livres_ler")
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        config = r.dados
        mostrarImpressao(config)
        baseLoja.fixar(dadosLoja())
        conferirAlteracao()
    }
    function mostrarImpressao(d) {
        imprimirDireto.checked = d.imprimirDireto
        imprimirLocal.checked = d.imprimirLocal
        rodapeVenda.texto = d.rodapeVenda
        rodapeOrcamento.texto = d.rodapeOrcamento
        rodapeOs.texto = d.rodapeOs
    }
    function dadosDaImpressao() {
        return { imprimirDireto: imprimirDireto.checked, imprimirLocal: imprimirLocal.checked, rodapeVenda: rodapeVenda.texto,
                 rodapeOrcamento: rodapeOrcamento.texto, rodapeOs: rodapeOs.texto }
    }

    // A senha do gerente abriu mais uma parte, que é lida agora. O que a pessoa já tinha mudado nas outras fica.
    function abrirCompleto() {
        if (completo) {
            carregarSync(true)
            return true
        }
        // Também pelo atalho do Backup: antes da senha só a Impressão estava disponível para editar.
        const antes = semGerente && alterado ? dadosDaImpressao() : null
        if (!lerConfiguracoes())
            return false
        semGerente = false
        if (antes) {
            mostrarImpressao(antes)
            conferirAlteracao()
        }
        return true
    }

    // D-09: a senha do gerente abre as Configurações só para consultar;
    // Backup e a pílula Gerente pedem a senha deles; cada gravação pede a
    // senha para ela (veja janela.chamarGerente).
    function liberar() {
        ServicosDaTela.comGerente("configuracoes", abrirCompleto)
    }
    // Simultaneidade: uma senha do gerente abre a consulta das partes que
    // ficam ali (configurações da loja, backup e a própria Simultaneidade:
    // histórico e caixas). A pílula Gerente pede a senha dela
    // (FALHA-05, D-09).
    // depois (opcional): roda com a parte já aberta (a guia destaca ali).
    function entrarSimultaneidade(destino, desistiu, depois) {
        ServicosDaTela.comGerenteVarias(["configuracoes", "backup", "simultaneidade"], "Simultaneidade", () => {
            // A troca pode ter sido ligada enquanto o usuário estava em outra pílula.
            if (!abrirCompleto())
                return
            tela.verBackup = true
            tela.verSimultaneidade = true
            carregarHistorico()
            tela.secao = destino
            if (destino === "historico" && registroAoAbrir) {
                verHistoricoDe(registroAoAbrir)
                registroAoAbrir = null
            }
            if (depois)
                depois()
        }, desistiu)
    }

    // NOTIF-03 (0.9.18): a tela foi aberta direto numa parte do gerente (por
    // uma notificação, por exemplo) e a pessoa desistiu da senha. Ela não
    // pediu a Loja: volta para onde estava. Só se esta tela ainda é a de cima.
    function sairSemGerente() {
        if (tela.StackView.view && tela.StackView.view.currentItem === tela)
            ServicosDaTela.voltar()
    }

    function carregarHistorico() {
        if (!verSimultaneidade || !completo)
            return
        const h = Api.chamar("troca_historico")
        historicoTroca = h.ok ? h.dados : null
        const a = Api.chamar("auditoria_listar")
        auditoria = a.ok ? a.dados : []
    }

    Binding on opacity { when: tela.completo && !!Api.consultasSuspensas; value: 0 }
    ConferirConsulta {
        running: tela.visible && tela.completo && ServicosDaTela.disponivel
        onConferir: tela.conferirAcesso(true)
    }

    function conferirAcesso(semRenovar) {
        completo = ServicosDaTela.podeGerente("configuracoes", true, semRenovar)
        if (verBackup && (!completo || !ServicosDaTela.podeGerente("backup", true, true))) {
            if (secao === "backup")
                secao = "loja"
            verBackup = false
        }
        if (verSimultaneidade && (!completo || !ServicosDaTela.podeGerente("simultaneidade", true, true))) {
            verSimultaneidade = false
            historicoTroca = null
            auditoria = []
            if (secao === "historico" || secao === "caixas")
                secao = "loja"
        }
        if (verGerente && (!completo || !ServicosDaTela.podeGerente("gerente", true, true))) {
            verGerente = false
            gerente = null
            baseGerente.fixar(null)
            if (secao === "gerente")
                secao = "loja"
            conferirAlteracao()
        }
        if (completo && verComissao && !ServicosDaTela.podeGerente("comissao", true, semRenovar))
            secao = "loja"
        if (completo)
            return true
        verComissao = false
        config = null
        ServicosDaTela.avisar("Só o gerente pode abrir as configurações da loja.", "erro")
        sair()
        return false
    }

    function escolherSecao(id, desistiu) {
        if (semGerente) {
            if ((id === "impressao" || id === "sobre") && !config)
                carregarLivres()
            if (abasLivres.includes(id))
                secao = id
            return
        }
        if (!conferirAcesso())
            return
        if (id === "comissao") {
            ServicosDaTela.comGerente("comissao", () => {
                if (tela.conferirAcesso() && ServicosDaTela.podeGerente("comissao", true)) {
                    tela.verComissao = true
                    tela.secao = "comissao"
                }
            }, desistiu)
            return
        }
        if (id === "simultaneidade" || (id === "historico" || id === "caixas") && !verSimultaneidade) {
            entrarSimultaneidade(id === "simultaneidade" ? ultimaSimultaneidade : id, desistiu)
            return
        }
        if (id === "historico")
            carregarHistorico()
        // FIS-CAT: o Fiscal é das configurações da loja; quem não é gerente
        // consulta com a senha do gerente (a mesma consulta de antes).
        if (id === "fiscal" && !completo) {
            ServicosDaTela.comGerente("configuracoes", () => {
                tela.abrirCompleto()
                tela.secao = id
            }, desistiu)
            return
        }
        if (id === "backup" && !verBackup) {
            ServicosDaTela.comGerente("backup", () => {
                tela.verBackup = true
                tela.secao = id
            }, desistiu)
            return
        }
        if (id === "gerente" && !verGerente) {
            ServicosDaTela.comGerente("gerente", () => {
                tela.verGerente = true
                carregarGerente()
                tela.secao = id
            }, desistiu)
            return
        }
        secao = id
    }

    function carregarGerente() {
        const r = Api.chamar("gerente_ler")
        gerente = r.ok ? r.dados : null
        baseGerente.fixar(gerente)
        conferirAlteracao()
    }

    function guiaResolvida() {
        const q = Api.chamar("requisito_conferir", { id: guia.id })
        return q.ok && q.dados.satisfeito
    }
    // A volta da guia tira esta tela da pilha (menos quando a origem é ela mesma). Antes dela, aparece o que a pessoa mudou
    // aqui e ainda não salvou, e a volta espera o Salvar (depoisDeSalvar).
    function voltaEsperaOSalvar() {
        const falta = secaoAntesDaGuia === "" ? secoesMudadas() : []
        if (falta.length === 0)
            return false
        escolherSecao(falta[0])
        dizerOQueFalta(falta)
        return true
    }
    // Resolvido o que a guia pediu, volta; senão, acende o próximo a resolver.
    function seguirGuia() {
        if (!guiaResolvida())
            Qt.callLater(mostrarCampoDaGuia)
        else if (!voltaEsperaOSalvar())
            Qt.callLater(() => ServicosDaTela.concluirGuia(true))
    }
    // Casos 6 e 7 (o caixa retirado, o registro aceito): igual, e a própria guia diz o que ainda falta.
    function voltarPelaGuia() {
        if (guiaResolvida() && voltaEsperaOSalvar())
            return
        if (!ServicosDaTela.concluirGuia(true))
            Qt.callLater(mostrarCampoDaGuia)
    }

    // As quatro gravações desta tela aceitam `depois(salvou, desistiu, erro)`, chamado uma vez em qualquer desfecho: quem está
    // salvando mais de uma parte segue dali; sem ele, só o erro é dito. `desistiu`: nada foi gravado, e nenhum erro diz por quê
    // (a pessoa fechou a senha ou a prévia dos preços, ou precisa conferir antes).
    function salvarGerente(depois = dizerErro) {
        if (!conferirAcesso(true) || !verGerente || !gerente) {
            depois(false, false, "Peça ao gerente para abrir a aba Gerente de novo.")
            return
        }
        const acoes = {}
        for (const a of gerente.acoes)
            acoes[a.id] = a.soGerente
        const gerentes = {}
        for (const u of gerente.usuarios)
            gerentes[u.id] = u.gerente
        const terminou = r => {
            if (r.ok) {
                gerente = r.dados
                baseGerente.fixar(gerente)
                conferirAlteracao()
                ServicosDaTela.atualizarEstado()
                ServicosDaTela.avisar("Salvo.", "ok")
                conferirAcesso()
            }
            // Recusado, o que a pessoa marcou fica na tela, para ela tentar de novo.
            depois(r.ok, false, r.erro)
        }
        // 010 (T020): numa loja da Beta, mudar o que só o gerente pode fazer pede a senha de um gerente.
        // T023 (parecer 116, M-2): com um operador na tela, a senha é pedida uma vez só, aqui (antes, o pedido do gerente
        // abria primeiro e esta janelinha depois: a senha duas vezes).
        const dados = { acoes: acoes, gerentes: gerentes }
        const r = Api.chamar("gerente_salvar", Api.comChave(dados))
        const operador = !(estadoLoja.usuario && estadoLoja.usuario.gerente)
        if (!r.ok && (r.campo === "senha" || (r.campo === "gerente" && operador))) {
            senhaGerenteDaAcao.solicitar("gerente_salvar", dados, "Salvando…", terminou, () => depois(false, true))
            return
        }
        terminou(r)
    }

    // Só a Impressão mudou (ou é ela que está à vista, sem nada por salvar): grava sem pedir o gerente.
    function soImpressao() {
        const daLoja = secoesMudadas().filter(s => parteQueGrava(s) === "loja")
        return !guia && (semGerente || (daLoja.length > 0 ? daLoja.every(s => s === "impressao") : secao === "impressao"))
    }
    function salvarImpressao(depois) {
        for (const c of [rodapeVenda, rodapeOrcamento, rodapeOs])
            c.erro = ""
        // Com a chave da operação, como nas outras partes: sem ela, o corretor não aprende com o recado que foi salvo.
        const r = Api.chamar("impressao_salvar", Api.comChave(dadosDaImpressao()))
        if (r.ok) {
            if (semGerente)
                carregarLivres()
            else
                carregar(true)
            ServicosDaTela.avisar("Configurações salvas.", "ok")
        }
        const campo = r.ok ? null : campoChamado(r.campo)
        if (campo) {
            secao = campo[1]
            campo[0].erro = r.erro
            ServicosDaTela.rolarAteItem(rolagem, campo[0], 24, () => campo[0].focar())
        }
        depois(r.ok, false, r.ok || campo ? "" : r.erro)
    }

    // Caixa: só o nome deste computador e a impressora.
    function salvarComputador(depois = dizerErro) {
        caixa.erro = ""
        const r = Api.chamar("computador_salvar", { caixa: caixa.texto, imprimirDireto: imprimirDireto.checked })
        if (r.ok) {
            ServicosDaTela.encerrarValidacaoProgressiva(tela)
            ServicosDaTela.atualizarEstado()
            carregar(true)
            ServicosDaTela.avisar("Configurações salvas.", "ok")
        } else if (r.campo === "caixa") {
            secao = "loja"
            caixa.erro = r.erro
            ServicosDaTela.rolarAteItem(rolagem, caixa, 24, () => caixa.focar())
        }
        depois(r.ok, false, r.campo === "caixa" ? "" : r.erro)
    }

    // P6 / MG-D1 (0.9.19-dev.1): preferência local de movimento reduzido deste computador/aparelho.
    function escolherMovimento(modo) {
        if (Tema.modoMovimento === modo)
            return
        const r = Api.chamar("aparencia_salvar", { movimentoReduzido: modo })
        if (r.ok && r.dados) {
            Tema.modoMovimento = r.dados.movimentoReduzido || modo
            ServicosDaTela.avisar(Tema.movimentoReduzido
                          ? "Movimento reduzido ativado neste " + Tema.aparelho + "."
                          : "Movimento normal ativado neste " + Tema.aparelho + ".", "ok")
        } else {
            ServicosDaTela.avisar(r.erro || "Não foi possível salvar a preferência de movimento.", "erro")
        }
    }

    function marcarAlterado() {
        conferirAlteracao()
        if (ServicosDaTela.disponivel)
            ServicosDaTela.reavaliarValidacaoProgressiva(tela)
    }

    // Onde a luz vai quando não falta mais nada: quem salva é a pessoa.
    readonly property Item botaoDeSalvar: salvarNoAlto
    // NCG-1 / NCG-2: validação progressiva local nas Configurações (quando não guiada por outra tela).
    function pendenciasDeValidacao() {
        const lista = []
        if (caixa.texto.trim() === "") {
            lista.push({
                chave: "caixa",
                item: caixa,
                rolagem: rolagem,
                preparar: () => { secao = "loja" },
                titulo: "Falta o nome deste computador",
                texto: "Informe o nome deste computador."
            })
        } else {
            caixa.erro = ""
        }
        if (completo) {
            const cnpjLimpo = cnpjLoja.texto.replace(/[^0-9A-Za-z]/g, "").toUpperCase()
            if (cnpjLimpo !== "") {
                const cnpjOk = cnpjLimpo.length === 14 ? cnpjLoja.cnpjValido(cnpjLimpo)
                             : cnpjLimpo.length === 11 ? cnpjLoja.cpfValido(cnpjLimpo) : false
                if (!cnpjOk) {
                    lista.push({
                        chave: "cnpj",
                        item: cnpjLoja,
                        rolagem: rolagem,
                        preparar: () => { secao = "loja" },
                        titulo: "CNPJ da loja inválido",
                        texto: "CNPJ inválido. Confira os números e as letras."
                    })
                } else {
                    cnpjLoja.erro = ""
                }
            } else {
                cnpjLoja.erro = ""
            }
        }
        return lista
    }

    function dadosLoja() {
        const lista = []
        for (let i = 0; i < tabelas.count; i++) {
            const t = tabelas.itemAt(i)
            lista.push({ numero: t.numero, nome: t.nomeTexto, lucroPadrao: t.lucroTexto, lucroServico: t.lucroServicoTexto })
        }
        return Object.assign(dadosDaImpressao(), {
                loja: loja.texto, caixa: caixa.texto, tabelas: lista,
                descontoPeca: descontoPeca.texto, descontoServico: descontoServico.texto,
                cnpj: cnpjLoja.texto, uf: ufLoja.indice > 0 ? ufLoja.modelo[ufLoja.indice] : "",
                endereco: enderecoLoja.texto, telefone: telefoneLoja.texto,
                crediarioMulta: multa.texto, crediarioJuros: jurosMes.texto,
                crediarioCarencia: carencia.texto, orcamentoValidade: validadeOrc.texto })
    }

    // 0.9.20 (dono, 20/12/2026): o lucro sugerido vale também para o que já está cadastrado. Mudá-lo pede a prévia dos
    // preços e a senha do gerente (ConferirPrecos).
    ConferirPrecos {
        id: conferirPrecos
        lugarDaEscolha: rolagem
        onPreviaDaLojaPronta: tela.conferindoLucros = true
    }
    // Salvar ao sair pode pedir a prévia mesmo com outra aba selecionada.
    property bool conferindoLucros: false
    readonly property var camposDeLucro: ["lucroPadrao", "lucroServico"]
    function mudouLucro() {
        return !!config && !!config.verLucro && dadosLoja().tabelas.some(t => {
            const c = config.tabelas.find(x => x.numero === t.numero)
            return !!c && camposDeLucro.some(k => !baseLoja.iguais(t[k], c[k], k))
        })
    }
    // Outro caixa pode ter mudado as tabelas com esta tela aberta. O campo em que a pessoa não mexeu passa a mostrar o
    // de agora (salvar não desfaz, sem ela ver, a mudança do outro); o que ela digitou fica. `true`: algum campo mudou.
    function trazerLucrosDeAgora() {
        const r = Api.chamar("config_ler")
        if (!r.ok || !r.dados || !r.dados.verLucro)
            return false
        let mudou = false
        for (let i = 0; i < tabelas.count; i++) {
            const linha = tabelas.itemAt(i)
            const antes = config.tabelas.find(x => x.numero === linha.numero)
            const agora = r.dados.tabelas.find(x => x.numero === linha.numero)
            const base = baseLoja.base.tabelas.find(x => x.numero === linha.numero)
            if (!antes || !agora || !base)
                continue
            for (const k of camposDeLucro) {
                if (baseLoja.iguais(antes[k], agora[k], k))
                    continue
                const campo = linha.campoDoLucro(k)
                if (baseLoja.iguais(campo.texto, antes[k], k)) {
                    campo.texto = agora[k]
                    mudou = true
                }
                antes[k] = agora[k]
                base[k] = agora[k]
            }
        }
        conferirAlteracao()
        if (mudou)
            ServicosDaTela.avisar("As tabelas de preço mudaram em outro caixa. Confira e salve de novo.", "erro")
        return mudou
    }

    // O CNPJ e o estado podem ter sido gravados no vão, por outra tela, ou em outro caixa, com esta aberta embaixo. O campo em
    // que a pessoa não mexeu passa a mostrar o de agora; o que ela digitou fica.
    function trazerDocumentosDeAgora() {
        const r = Api.chamar("config_ler")
        if (!r.ok || !config || !baseLoja.base)
            return
        for (const k of ["cnpj", "uf"]) {
            if (r.dados[k] === config[k] || !baseLoja.iguais(baseLoja.base[k], dadosLoja()[k], k))
                continue
            if (k === "cnpj")
                cnpjLoja.texto = r.dados.cnpj
            else
                ufLoja.indice = Math.max(0, ufLoja.modelo.indexOf(r.dados.uf))
            config[k] = r.dados[k]
            baseLoja.base[k] = dadosLoja()[k]
        }
        conferirAlteracao()
    }

    // false: a gravação nem começou, porque falta preencher algo, já à vista e com o erro aceso.
    function gravarParte(parte, depois) {
        if (parte === "loja" && soImpressao()) {
            salvarImpressao(depois)
        } else if (parte === "loja") {
            const completa = !!guia || pendenciasDeValidacao().length === 0
            salvar(true, depois)
            return completa
        } else if (parte === "gerente")
            salvarGerente(depois)
        else if (parte === "caixas")
            salvarSync(depois)
        else if (parte === "comissao" && parteComissao.item)
            parteComissao.item.gravar(depois)
        else if (parteBackup.item)
            parteBackup.item.salvar(depois)
    }

    // Em Caixas e no Backup, o campo recusado pode estar longe do que a pessoa vê: a rolagem vai até ele. (A loja já vai.)
    function mostrarRecusado(parte) {
        if (parte === "caixas")
            vista = ""
        if (parte === "backup" && parteBackup.item)
            parteBackup.item.todas = false
        const campos = parte === "caixas" ? [syncEnderecos, syncInterfaces]
                     : parte === "backup" && parteBackup.item ? Object.values(parteBackup.item.campos)
                     : parte === "comissao" && parteComissao.item ? parteComissao.item.campos : []
        esperaDoRecusado.campo = campos.find(c => c.erro !== "") || null
        esperaDoRecusado.alturaAntes = -1
        esperaDoRecusado.restart()
    }
    // As partes só tomam o lugar delas no próximo quadro, e num computador lento ele demora: aqui elas se arrumam já. Primeiro
    // de fora para dentro (as larguras), depois de dentro para fora (as alturas).
    function arrumarAgora(item) {
        item.ensurePolished()
        for (const parte of item.children)
            if (parte.visible)
                arrumarAgora(parte)
        item.ensurePolished()
    }
    // A parte pode ter acabado de abrir: rola quando a altura dela assenta.
    Timer {
        id: esperaDoRecusado
        interval: 35
        repeat: true
        property Item campo: null
        property real alturaAntes: -1
        onTriggered: {
            if (campo)
                tela.arrumarAgora(corpo)
            if (campo && rolagem.contentHeight !== alturaAntes) {
                alturaAntes = rolagem.contentHeight
                return
            }
            stop()
            if (campo)
                ServicosDaTela.rolarAteItem(rolagem, campo, 24, () => campo.focar())
        }
    }

    // Uma parte não foi salva: ela aparece, no campo recusado, e nada do que falta se perde. Diz o que falta quando há mais
    // de uma parte por salvar, ou quando a pessoa desistiu (aí nenhum erro diz).
    function naoSalvou(parte, desistiu, erro) {
        const falta = secoesMudadas()
        // Desistir da senha de gravação não libera a consulta nem deve pedir outra senha.
        if ((parte !== "caixas" || verSimultaneidade) && (parte !== "backup" || verBackup) && (parte !== "comissao" || verComissao)) {
            if (parteQueGrava(secao) !== parte)
                secao = falta.find(s => parteQueGrava(s) === parte) || secao
            mostrarRecusado(parte)
        }
        if (falta.length > 0 && (desistiu || falta.some(s => parteQueGrava(s) !== parte)))
            dizerOQueFalta(falta, erro)
        else if (erro)
            ServicosDaTela.avisar(erro, "erro")
    }
    // A recusa pede o gerente: quem está na tela não é, e fechou a senha pedida.
    function fechouASenha(r) {
        return r.campo === "gerente" || r.campo === "precos"
    }
    // Grava uma parte e segue: `salva()` se ela foi gravada; senão, naoSalvou.
    function salvarParte(parte, salva) {
        if (gravarParte(parte, (salvou, desistiu, erro) => salvou ? salva() : naoSalvou(parte, desistiu, erro)) === false)
            naoSalvou(parte)
    }

    // O F2 e o "Salvar" do alto gravam a parte à vista, e só ela. O que falta em outra parte é dito. Sem nada por salvar,
    // regravam só onde o botão aparece (em Caixas e no Backup ele só aparece com o que salvar).
    function salvarAVista() {
        const mudadas = secoesMudadas(), parte = parteQueGrava(secao)
        if (mudadas.length === 0 ? temSalvar : mudadas.some(s => parteQueGrava(s) === parte) || (guia && parte === "loja")) {
            salvarParte(parte, depoisDeSalvar)
        } else if (mudadas.length > 0) {
            // Nada daqui para salvar: abre a parte que falta, para a pessoa ver o que vai salvar. O Fiscal e o Corretor
            // perdem o que está sendo escrito ao sair da vista: neles, só o recado.
            if (secao !== "fiscal" && secao !== "corretor")
                escolherSecao(mudadas[0])
            dizerOQueFalta(mudadas)
        }
    }

    // O "Salvar" da pergunta de saída grava todas as partes mudadas, uma de cada vez. Se uma for recusada, para nela, à
    // vista e com o erro; as já gravadas ficam.
    // `aoFim` (opcional): o que continuar depois de tudo gravado.
    function salvarPendencia(aoFim) {
        const partes = secoesMudadas().map(parteQueGrava).filter((p, i, todas) => todas.indexOf(p) === i)
        const fim = typeof aoFim === "function" ? aoFim : depoisDeSalvar
        const gravar = i => i === partes.length ? fim() : salvarParte(partes[i], () => gravar(i + 1))
        gravar(0)
    }

    // Uma parte foi salva: diz o que falta nas outras. A volta da guia tira esta tela da pilha (menos quando a origem é
    // ela mesma): só volta sem nada por salvar.
    function depoisDeSalvar() {
        const falta = secoesMudadas()
        if (falta.length > 0)
            dizerOQueFalta(falta)
        if (!guia || (falta.length > 0 && secaoAntesDaGuia === ""))
            return
        if (parteQueGrava(guia.requisito.propriedades.secao) === "loja")
            ServicosDaTela.concluirGuia(true)
        else if (guiaResolvida())
            seguirGuia()
    }

    function dizerErro(salvou, desistiu, erro) {
        if (erro)
            ServicosDaTela.avisar(erro, "erro")
    }
    // `soLoja`: grava a loja mesmo com a seção do gerente aberta (gravarParte).
    function salvar(soLoja, depois) {
        const sozinha = !depois
        const seguir = depois || dizerErro
        if (secao === "gerente" && soLoja !== true)
            return salvarGerente(seguir)
        if (!tela.guia && ServicosDaTela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao))
            return
        if (!completo)
            return salvarComputador(seguir)
        for (let i = 0; i < tabelas.count; i++)
            tabelas.itemAt(i).limparErros()
        loja.erro = ""
        caixa.erro = ""
        cnpjLoja.erro = ""
        ufLoja.erro = ""
        multa.erro = ""
        jurosMes.erro = ""
        carencia.erro = ""
        validadeOrc.erro = ""
        descontoPeca.erro = ""
        descontoServico.erro = ""
        rodapeVenda.erro = ""
        rodapeOrcamento.erro = ""
        rodapeOs.erro = ""
        // O que esta tela leu do CNPJ e do estado: em branco só apaga o que a pessoa viu, e nunca o que foi gravado depois.
        const dados = Object.assign(dadosLoja(), { cnpjLido: config.cnpj, ufLido: config.uf })
        let conferir = null
        // Devolve o erro que não coube num campo.
        const mostrar = r => {
            if (r.ok) {
                ServicosDaTela.encerrarValidacaoProgressiva(tela)
                ServicosDaTela.atualizarEstado()
                carregar(true)
                ServicosDaTela.avisar("Configurações salvas.", "ok")
                // Guia: volta à origem só se o núcleo confirmar o requisito.
                if (tela.guia && sozinha)
                    ServicosDaTela.concluirGuia(true)
                return ""
            }
            if (tela.guia)
                ServicosDaTela.guiaFalhou(r.erro)
            const campo = campoChamado(r.campo)
            if (campo) {
                const [alvo, onde] = campo
                secao = onde
                alvo.erro = r.erro
                ServicosDaTela.rolarAteItem(rolagem, alvo, 24, () => {
                    if (typeof alvo.focar === "function")
                        alvo.focar()
                })
                return ""
            }
            const m = r.campo ? r.campo.match(/^tabela(\d)(Nome|LucroServico|Lucro)$/) : null
            if (!m)
                return r.erro
            secao = "vendas"
            for (let i = 0; i < tabelas.count; i++) {
                const t = tabelas.itemAt(i)
                if (t.numero === parseInt(m[1]))
                    t.mostrarErro(m[2], r.erro)
            }
            return ""
        }
        const terminou = r => {
            // O lucro sugerido gravado não é mais o que a tela mostrava: nada foi gravado, e a pessoa confere.
            if (r.campo === "previaPrecos") {
                conferir()
                return
            }
            conferindoLucros = false
            seguir(r.ok, fechouASenha(r), mostrar(r))
        }
        const gravar = () => ServicosDaTela.chamarGerente("config_salvar", dados, terminou)
        const desistiu = () => {
            conferindoLucros = false
            seguir(false, true)
        }
        conferir = () => {
            if (trazerLucrosDeAgora())
                desistiu()
            else
                conferirPrecos.mudar(dados, gravar, terminou, desistiu)
        }
        if (mudouLucro())
            conferir()
        else
            gravar()
    }

    property var sync: null

    // esperarAssentar: só na recarga da lista depois de uma ação (recarregarReferencias). Na
    // chegada da guia (carregarSync/carregarCaixas), a tela já espera a parte assentar antes
    // de destacar (esperaDaGuia); esperar de novo aqui congelava o destaque da chegada.
    function _atualizarDestaqueDeLista(esperarAssentar) {
        if (!tela.emAtendimento || !tela.guia)
            return
        const nome = tela.guia.requisito.campos[0]
        if (nome !== "referencia" && nome !== "caixa_bloqueando")
            return
        if (esperarAssentar === true) {
            // A mesma espera da chegada da guia (N-2 da re-revisão C8): a lista recarregada e o
            // resto da seção (a faixa da segurança dos caixas, 0.9.19) ainda estão montando;
            // a conta de "ficou fora da área visível" só vale com a altura do conteúdo assentada.
            esperaDaLista.tentativas = 0
            esperaDaLista.alturaAntes = -1
            esperaDaLista.nome = nome
            esperaDaLista.restart()
        } else {
            Qt.callLater(() => tela._conferirRegistroDaGuia(nome))
        }
    }
    function _conferirRegistroDaGuia(nome) {
        if (!tela.emAtendimento || !esperaDaGuia.ativa || tela.guia.requisito.campos[0] !== nome)
            return
        const c = tela.alvoDaGuia(nome)
        if (c && c[0]) {
            ServicosDaTela.guiaAtualizarRegistro(c[0])
            // N-7 + MG-5: se o registro recarregado ficou fora da área visível, rola até ele.
            if (rolagem && rolagem.contentItem && rolagem.height > 0) {
                const p = c[0].mapToItem(rolagem.contentItem, 0, 0)
                const topoV = rolagem.contentY
                const baseV = topoV + rolagem.height
                if (p.y < topoV + 8 || p.y + c[0].height > baseV - 8)
                    ServicosDaTela.rolarAteItem(rolagem, c[0], 24)
            }
        } else {
            ServicosDaTela.guiaAtualizarRegistro(null)
        }
    }
    Timer {
        id: esperaDaLista
        interval: 35
        repeat: true
        property int tentativas: 0
        property real alturaAntes: -1
        property string nome: ""
        onTriggered: {
            if (!tela.emAtendimento || !tela.guia) {
                stop()
                return
            }
            const assentou = rolagem.contentHeight > 0 && rolagem.contentHeight === alturaAntes
            alturaAntes = rolagem.contentHeight
            if (!assentou && ++tentativas < 25)
                return
            stop()
            tela._conferirRegistroDaGuia(nome)
        }
    }

    // T013 (DT-P4-39): o convite que o gerente acabou de gerar (só nesta tela),
    // a lista dos convites ativos (pedida com a senha do gerente) e o código
    // deste caixa (pedido pelo caminho demorado: abre a identidade).
    property var conviteGerado: null
    property var convitesAtivos: []
    property bool convitesVistos: false
    property string codigoDesteCaixa: ""

    function gerarConvite() {
        codigoNovo.erro = ""
        nomeNovo.erro = ""
        senhaGerenteDaAcao.solicitar("p4_gerar_convite",
                                     { codigoPedido: codigoNovo.texto, nome: nomeNovo.texto },
                                     "Gerando o convite…", r => {
            if (r.ok) {
                tela.conviteGerado = r.dados
                codigoNovo.texto = ""
                nomeNovo.texto = ""
                tela.recarregarReferencias()
            } else if (r.campo === "nome") {
                nomeNovo.erro = r.erro
            } else if (r.campo === "codigoPedido") {
                codigoNovo.erro = r.erro
            } else if (r.erro && r.erro.indexOf("Ligue a troca de dados deste caixa") === 0) {
                ServicosDaTela.avisar(r.erro, "erro")
                // 016 T082 (pedido do dono, 09/12): a luz da navegação guiada mostra onde ligar a troca;
                // com a caixinha já marcada e ainda não salva, mostra o botão de salvar.
                tela.vista = ""
                Qt.callLater(() => ServicosDaTela.destacarAlvo(syncLigado.checked ? botaoSalvarSync : syncLigado, rolagem))
            } else {
                ServicosDaTela.avisar(r.erro, "erro")
            }
        })
    }

    function verConvites() {
        ServicosDaTela.chamarGerente("p4_convites", {}, r => {
            if (r.ok) {
                tela.convitesAtivos = r.dados
                tela.convitesVistos = true
            } else {
                ServicosDaTela.avisar(r.erro, "erro")
            }
        })
    }

    function cancelarConvite(id) {
        ServicosDaTela.chamarGerente("p4_cancelar_convite", { id: id }, r => {
            if (!r.ok) {
                ServicosDaTela.avisar(r.erro, "erro")
                return
            }
            tela.convitesAtivos = r.dados
            if (tela.conviteGerado && tela.conviteGerado.id === id)
                tela.conviteGerado = null
            tela.recarregarReferencias()
            ServicosDaTela.avisar("Convite anulado: ele não serve mais.", "ok")
        })
    }

    // DT-P4-42 (N-04): a identidade deste computador não abre (o segredo dela não veio
    // do cofre de senhas): a tela oferece uma nova, com a senha do gerente.
    property string identidadeIlegivel: ""

    function mostrarCodigoDesteCaixa() {
        Api.chamarDemorado("p4_identidade", {}, "Preparando o código deste caixa…", r => {
            if (r.ok) {
                tela.codigoDesteCaixa = r.dados.codigoPedido
                tela.identidadeIlegivel = ""
            } else if (r.campo === "identidade") {
                tela.identidadeIlegivel = r.erro
            } else {
                ServicosDaTela.avisar(r.erro, "erro")
            }
        })
    }

    function gerarIdentidadeNova(retiradoPorEngano) {
        const p4 = tela.sync && tela.sync.p4 ? tela.sync.p4 : {}
        const retirado = !!p4.retirado || retiradoPorEngano === true
        // C2R2-1: o caixa retirado volta assim; C2R2-2: na raiz, a confirmação reforçada.
        // C2R3-3: quando é o gerente quem diz (o caixa não tem como saber), as duas consequências.
        const texto = p4.retirado
            ? "Este caixa foi retirado da loja por um gerente. Com uma identidade nova, ele pode ser aprovado de novo: "
              + "depois, peça ao gerente um convite com o código novo. A identidade antiga fica guardada nesta pasta."
            : retiradoPorEngano === true
              ? "Use só se este caixa foi retirado da loja (os outros caixas recusam a conexão dele). Com uma identidade nova, "
                + "ele pode ser aprovado de novo com um convite. Atenção: se ele ainda estiver aprovado, a identidade nova faz ele "
                + "parar de trocar dados até a aprovação nova, e a identidade antiga precisa ser retirada num caixa aprovado. "
                + "A identidade antiga fica guardada nesta pasta."
              : "Use só se este computador não consegue mais abrir a identidade dele (por exemplo, depois de "
                + "reinstalar o sistema). Se for só o cofre de senhas fora do ar agora, espere e tente de novo. "
                + "A identidade antiga fica guardada nesta pasta, sem ser apagada. Depois, num caixa aprovado, o gerente "
                + "retira este caixa da loja e o aprova de novo com um convite."
        ServicosDaTela.confirmar("Gerar uma identidade nova para este caixa?", texto, "Gerar identidade nova", () => {
            ServicosDaTela.chamarGerenteDemorado("p4_gerar_identidade_nova", { confirmarRetirado: retirado }, "Gerando a identidade nova…", r => {
                if (r.ok) {
                    tela.codigoDesteCaixa = r.dados.codigoPedido
                    tela.identidadeIlegivel = ""
                    ServicosDaTela.avisar("Identidade nova pronta. Peça ao gerente a aprovação deste caixa com o código novo.", "ok")
                } else {
                    ServicosDaTela.avisar(r.erro, "erro")
                }
            })
        }, "perigo")
    }

    // 010 (T009, P2): "aprovar este mesmo computador", com a senha do gerente (o núcleo recusa, com o texto, quando
    // há outro computador autorizado na loja).
    function aprovarEsteComputador() {
        senhaGerenteDaAcao.solicitar("p4_aprovar_este_computador", {}, "Aprovando este computador…", r => {
            if (r.ok) {
                tela.sync = r.dados
                ServicosDaTela.avisar("Pronto: este computador foi aprovado na loja.", "ok")
            } else {
                // Revisão 34, B-34: o texto do núcleo é longo (o que fazer): fica numa janelinha até a pessoa ler.
                ServicosDaTela.confirmar("Este computador não foi aprovado", r.erro, "Entendi", () => {}, "principal")
            }
        })
    }

    function usarConvite() {
        conviteRecebido.erro = ""
        enderecoDaLoja.erro = ""
        ServicosDaTela.chamarGerenteDemorado("p4_aprovar_este_caixa", { convite: conviteRecebido.texto, enderecos: enderecoDaLoja.texto },
                                     "Pedindo a aprovação deste caixa…", r => {
            if (r.ok) {
                tela.sync = r.dados
                conviteRecebido.texto = ""
                ServicosDaTela.avisar("Pronto: este caixa foi aprovado na loja.", "ok")
            } else if (r.campo === "enderecos") {
                enderecoDaLoja.erro = r.erro
            } else {
                conviteRecebido.erro = r.erro
            }
        })
    }

    function carregarCaixas() {
        const acompanhar = !!tela.emAtendimento && !!tela.guia && tela.guia.requisito.campos[0] === "caixa_bloqueando"
        if (acompanhar)
            ServicosDaTela.guiaIniciarRecargaLista()
        const c = Api.chamar("caixas_conhecidos")
        if (c.ok) {
            caixasConhecidos = c.dados.caixas
            prazoCompatibilidade = c.dados.prazoDias
        }
        // Revisão 31, M1 e B-27: só o gerente na tela consulta, e só aparece quem tem computadores para retirar
        // (este computador nunca sai por aqui).
        const g = estadoLoja.usuario && estadoLoja.usuario.gerente ? Api.chamar("p4_gerentes_que_aprovaram") : null
        gerentesQueAprovaram = g && g.ok ? g.dados.filter(x => x.retiraveis > 0) : []
        if (verSimultaneidade) {
            const p = Api.chamar("pendencias_listar")
            pendencias = p.ok ? p.dados : []
        }
        if (acompanhar)
            _atualizarDestaqueDeLista()
    }

    function retirarCaixa(c) {
        // T006b (D15, P4): a retirada é da identidade do computador (a assinada pela loja); a senha da rede e o
        // "quem cai junto" da cadeia saíram.
        motivoReferencia.perguntar(
            "Retirar " + c.nome + " da loja?",
            "Use só quando este computador deixou de ser da loja. Ele deixa de trocar dados com os caixas da loja e não "
            + "conta mais para a versão dos caixas. Para voltar, só com um convite novo do gerente. "
            + "Fica no histórico com o nome do gerente e o motivo.",
            "Retirar da loja", (m, pronto) => senhaGerenteDaAcao.solicitar("caixa_retirar",
                { dispositivo: c.dispositivo, motivo: m }, "Retirando o caixa…", r => {
                pronto(r)
                if (r.ok) {
                    carregarCaixas()
                    ServicosDaTela.avisar(c.nome + " foi retirado da loja: não troca mais dados com nenhum caixa.", "ok")
                    // Caso 6: a guia volta à OS só se o núcleo confirmar que
                    // nenhum caixa bloqueia mais; senão destaca o próximo.
                    if (tela.guia)
                        tela.voltarPelaGuia()
                }
            }),
            "Motivo (por que sai da loja?)", "perigo")
    }

    // 010 (T009, P3; H6, I12): "retirar tudo o que o gerente aprovou". Este computador fica de fora (o núcleo avisa);
    // com a lista vazia, nada muda.
    function retirarAprovadosPor(g) {
        motivoReferencia.perguntar(
            "Retirar os computadores aprovados por " + g.nome + "?",
            "Use quando a senha deste gerente vazou. Todos os computadores que ele aprovou saem da loja e deixam de "
            + "trocar dados; este computador fica. Para voltar, cada um precisa de um convite novo. "
            + "Fica no histórico com o nome do gerente que retirou e o motivo.",
            "Retirar todos", (m, pronto) => senhaGerenteDaAcao.solicitar("p4_retirar_aprovados_por",
                { conta: g.conta, motivo: m }, "Retirando os computadores…", r => {
                pronto(r)
                if (r.ok) {
                    carregarCaixas()
                    // Revisões 31 (M1) e 34 (B-30): o núcleo monta o aviso (quantos saíram e por que este ficou).
                    ServicosDaTela.avisar(r.dados.aviso, r.dados.retirados > 0 ? "ok" : "info")
                }
            }),
            "Motivo (por que saem da loja?)", "perigo")
    }

    // C2R2-5: o caixa com duas identidades aprovadas (aprovações ao mesmo tempo em
    // caixas diferentes): o gerente retira a que não vale mais; o caixa continua.
    function retirarIdentidade(c, ident) {
        motivoReferencia.perguntar(
            "Retirar a identidade " + ident.codigo + " de " + c.nome + "?",
            "Use para a identidade que não vale mais (a que não aparece no próprio caixa, em Configurações › Simultaneidade › Caixas). "
            + "Ela sai da loja para sempre; o caixa continua com a outra."
            + " Fica no histórico com o nome do gerente e o motivo.",
            "Retirar a identidade", (m, pronto) => senhaGerenteDaAcao.solicitar("caixa_retirar",
                { dispositivo: c.dispositivo, motivo: m, chave: ident.chave }, "Retirando a identidade…", r => {
                pronto(r)
                if (r.ok) {
                    carregarCaixas()
                    ServicosDaTela.avisar("A identidade " + ident.codigo + " saiu da loja.", "ok")
                }
            }),
            "Motivo (por que esta identidade sai?)", "perigo")
    }

    // Estas duas ações da Beta pedem a senha do gerente na própria chamada.
    // A senha fica apenas no campo e no pedido em memória, e o mesmo identificador
    // da operação é preservado se uma senha incorreta precisar ser tentada de novo.
    Painel {
        id: senhaGerenteDaAcao
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Senha do gerente"
        property string comando: ""
        property var dados: null
        property string textoEspera: ""
        property var depois: null
        // Opcional: chamada se a pessoa fechar a janelinha sem confirmar.
        property var desistiu: null
        width: Math.min(460, Tema.largura - 24)

        // T023 (parecer 116, M-3): os gerentes para escolher (só quando o núcleo pede o nome, acima de 8).
        property var gerentes: []

        function solicitar(comando, dados, textoEspera, depois, desistiu) {
            senhaGerenteDaAcao.comando = comando
            senhaGerenteDaAcao.dados = Api.comChave(dados)
            senhaGerenteDaAcao.textoEspera = textoEspera
            senhaGerenteDaAcao.depois = depois
            senhaGerenteDaAcao.desistiu = desistiu || null
            senhaGerenteDaAcao.gerentes = []
            campoSenhaGerente.texto = ""
            campoSenhaGerente.erro = ""
            open()
            campoSenhaGerente.focar()
        }

        function confirmar() {
            if (!campoSenhaGerente.texto) {
                campoSenhaGerente.erro = "Digite a senha do gerente."
                campoSenhaGerente.focar()
                return
            }
            const comandoPedido = comando
            const dadosBase = Object.assign({}, dados)
            const dadosPedido = Api.comGerenteEscolhido(Object.assign({}, dadosBase, { senha: campoSenhaGerente.texto }),
                                                        gerentes, escolhaDoGerenteDaAcao.indice)
            const textoPedido = textoEspera
            const retorno = depois
            const seDesistir = desistiu
            const lista = gerentes
            const indice = escolhaDoGerenteDaAcao.indice
            campoSenhaGerente.texto = ""
            // Confirmada: fechar, agora, não é desistir.
            desistiu = null
            close()
            Api.chamarDemorado(comandoPedido, dadosPedido, textoPedido, r => {
                // A senha errada e o pedido do nome (parecer 116, M-2 e M-3) voltam para esta mesma janelinha, com o
                // erro e a mesma chave da operação: a pessoa tenta de novo sem recomeçar.
                if (!r.ok && (r.campo === "senha" || r.campo === "gerente")) {
                    senhaGerenteDaAcao.comando = comandoPedido
                    senhaGerenteDaAcao.dados = dadosBase
                    senhaGerenteDaAcao.textoEspera = textoPedido
                    senhaGerenteDaAcao.depois = retorno
                    senhaGerenteDaAcao.desistiu = seDesistir
                    senhaGerenteDaAcao.gerentes = r.campo === "gerente" || lista.length > 0 ? Api.gerentesParaEscolher() : []
                    escolhaDoGerenteDaAcao.indice = r.campo === "gerente" ? -1 : indice
                    campoSenhaGerente.erro = r.erro
                    open()
                    campoSenhaGerente.focar()
                    return
                }
                if (retorno)
                    retorno(r)
            })
        }

        onClosed: {
            campoSenhaGerente.texto = ""
            campoSenhaGerente.erro = ""
            comando = ""
            dados = null
            textoEspera = ""
            depois = null
            const f = desistiu
            desistiu = null
            if (f)
                f()
        }

        contentItem: ColumnLayout {
            spacing: 14
            Nota {
                text: "Confirme com a senha do gerente para concluir esta ação. A senha vale só para esta operação."
                font.pixelSize: 15
                Layout.fillWidth: true
            }
            Selecao {
                id: escolhaDoGerenteDaAcao
                objectName: "gerenteEscolhido"
                visible: senhaGerenteDaAcao.gerentes.length > 0
                rotulo: "Seu nome"
                modelo: senhaGerenteDaAcao.gerentes.map(g => g.nome)
                Layout.fillWidth: true
            }
            Campo {
                id: campoSenhaGerente
                rotulo: "Senha do gerente"
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: senhaGerenteDaAcao.confirmar()
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { text: "Confirmar"; icone: "check"; onClicked: senhaGerenteDaAcao.confirmar() }
            }
        }
    }

    function arquivarPendencia(p) {
        motivoReferencia.perguntar(
            "Arquivar esta pendência?",
            p.avisoAoArquivar
                ? p.avisoAoArquivar + " O que chegou fica guardado. O histórico mostra seu nome e o motivo."
                : "Ela não é aplicada nem apagada: a cópia inteira continua guardada e fica no histórico com o seu nome e o motivo.",
            "Arquivar", (m, pronto) => ServicosDaTela.chamarGerente("pendencia_arquivar", { id: p.alteracaoId, motivo: m }, r => {
                pronto(r)
                if (r.ok)
                    pendencias = r.dados
            }),
            "Motivo (por que não tem como aplicar?)", "secundario")
    }

    function reaplicarPendencias() {
        ServicosDaTela.chamarGerente("pendencias_reaplicar", {}, r => {
            if (!r.ok) {
                ServicosDaTela.avisar(r.erro, "erro")
                return
            }
            pendencias = r.dados.pendencias
            ServicosDaTela.avisar(r.dados.aplicadas > 0 ? r.dados.aplicadas + (r.dados.aplicadas === 1 ? " pendência aplicada." : " pendências aplicadas.") : "Nenhuma pendência pôde ser aplicada ainda.",
                          r.dados.aplicadas > 0 ? "ok" : "info")
        })
    }

    function carregarSync(preservar) {
        const acompanhar = !!tela.emAtendimento && !!tela.guia && tela.guia.requisito.campos[0] === "referencia"
        if (acompanhar)
            ServicosDaTela.guiaIniciarRecargaLista()
        carregarCaixas()
        const r = Api.chamar("sync_ler")
        if (r.ok) {
            sync = r.dados
            if (!preservar || !baseSync.mudou(dadosSync()))
                preencherSync()
        }
        if (acompanhar)
            _atualizarDestaqueDeLista()
    }

    function referenciaParaVer(r) {
        return r.estado !== "esperando" || r.atrasada
    }

    // Só a situação e a lista de referências (não mexe no que está sendo digitado).
    // MG-5: preserva o destaque preso ao registro durante recarga da lista.
    function recarregarReferencias() {
        const acompanhar = !!tela.emAtendimento && !!tela.guia && tela.guia.requisito.campos[0] === "referencia"
        if (acompanhar)
            ServicosDaTela.guiaIniciarRecargaLista()
        const r = Api.chamar("sync_ler")
        if (r.ok)
            sync = r.dados
        if (acompanhar)
            _atualizarDestaqueDeLista(true)
    }

    function salvarSync(depois = dizerErro) {
        syncEnderecos.erro = ""
        syncInterfaces.erro = ""
        // O campo das interfaces só existe no modo completo; no simples não se manda nada.
        const dados = { ligado: syncLigado.checked, enderecos: syncEnderecos.texto }
        if (completo)
            dados.interfaces = syncInterfaces.texto
        ServicosDaTela.chamarGerente("sync_salvar", dados, r => {
            if (r.ok) {
                sync = r.dados
                preencherSync()
                if (syncLigado.checked && sync.tarefasComFalha && sync.tarefasComFalha.length > 0)
                    dizerTrocaParada()
                else
                    ServicosDaTela.avisar(syncLigado.checked ? "Sincronização ligada. Os outros caixas aparecem em alguns segundos." : "Sincronização desligada.", "ok")
            } else if (r.campo === "enderecos") {
                syncEnderecos.erro = r.erro
            } else if (r.campo === "interfaces") {
                syncInterfaces.erro = r.erro
            }
            depois(r.ok, fechouASenha(r), ["enderecos", "interfaces"].includes(r.campo) ? "" : r.erro)
        })
    }

    // O motivo é escrito para o registro e o suporte: ele fica no quadro dos Caixas, junto do "Tentar de novo".
    function dizerTrocaParada() {
        ServicosDaTela.avisar("A troca de dados não está funcionando. Veja em Simultaneidade › Caixas e toque em “Tentar de novo”.", "erro")
    }
    function tentarSyncNovamente() {
        const r = Api.chamar("sync_tentar_novamente")
        if (r.ok) {
            sync = r.dados
            if (sync.tarefasComFalha && sync.tarefasComFalha.length > 0)
                dizerTrocaParada()
            else if (sync.ligado)
                ServicosDaTela.avisar("Troca de dados funcionando novamente.", "ok")
        } else {
            ServicosDaTela.avisar(r.erro, "erro")
        }
    }

    Timer {
        interval: 3000
        repeat: true
        running: tela.StackView.status === StackView.Active && !!tela.sync && tela.sync.ligado
        onTriggered: tela.recarregarReferencias()
    }

    function quandoFoi(iso) {
        if (!iso)
            return "ainda não"
        const s = Math.round((new Date() - new Date(iso)) / 1000)
        return s < 60 ? "há " + Math.max(s, 1) + " s" : s < 3600 ? "há " + Math.round(s / 60) + " min" : Qt.formatDateTime(new Date(iso), "dd/MM HH:mm")
    }

    // 010 (revisão 31, M4; T007): quantas mudanças a conta de gerente de quem está na tela ainda pode fazer (-1: não se
    // aplica, fora da Beta ou sem conta).
    property int mudancasRestantes: -1
    Connections {
        target: ServicosDaTela
        function onCodigoRenovado() { tela.carregarMudancas() }
    }
    function carregarMudancas() {
        // Revisão 34, B-33: só o gerente na tela tem conta de gerente; para os outros, nem se calcula.
        if (!(estadoLoja.usuario && estadoLoja.usuario.gerente)) {
            mudancasRestantes = -1
            return
        }
        const r = Api.chamar("p4_mudancas_restantes")
        mudancasRestantes = r.ok && r.dados.restantes !== null && r.dados.restantes !== undefined ? r.dados.restantes : -1
    }

    // 017 (T011; desenho v2 §1.1): a prévia da saída de quem está na tela. Nula para quem não tem conta de gerente: o
    // bloco "Minha conta" não aparece.
    property var minhaSaida: null
    function carregarMinhaSaida() {
        const daLoja = ServicosDaTela.estado
        const usuario = daLoja.usuario
        const r = usuario && usuario.gerente ? Api.chamar("conta_saida_previa") : null
        minhaSaida = r && r.ok && r.dados ? r.dados : null
    }
    // As configurações mudadas não têm rascunho: a pessoa decide sobre elas antes de abrir a saída.
    function pedirSaida(tipo) {
        const abrir = () => ServicosDaTela.pedirSaida(tipo)
        conferirAlteracao()
        if (alterado)
            ServicosDaTela.confirmarComOutro("Salvar antes de continuar?",
                "As configurações mudadas ainda não foram salvas. Se você sair sem salvar, elas se perdem.",
                "Continuar sem salvar", abrir, "Salvar", () => tela.salvarPendencia(abrir))
        else
            abrir()
    }

    function trocarSenha() {
        if (!minhaSenha.visible) return
        atual.erro = ""
        nova.erro = ""
        nova2.erro = ""
        // T023 (parecer 116, M-4): a troca abre e fecha o cadeado da conta (alguns segundos): roda fora da linha da
        // janela, com a espera na tela, e a janela não congela.
        Api.chamarDemorado("senha_trocar", { atual: atual.texto, nova: nova.texto, nova2: nova2.texto }, "Trocando a senha…", r => {
            if (r.ok) {
                atual.texto = ""
                nova.texto = ""
                nova2.texto = ""
                ServicosDaTela.avisar("Senha trocada.", "ok")
                carregarMudancas()
                return
            }
            const campos = { atual: atual, nova: nova, nova2: nova2 }
            const alvo = campos[r.campo]
            if (alvo) {
                alvo.erro = r.erro
                alvo.focar()
            } else {
                ServicosDaTela.avisar(r.erro, "erro")
            }
        })
    }

    function aoEsc() {
        // O histórico pedido por Duplicatas volta ao mesmo cartão no primeiro Esc.
        if (vista !== "" && !guia && (vista !== "Quem fez o quê" || voltaDaVista)) {
            vista = ""
            if (voltaDaVista && voltaDaVista.visible)
                voltaDaVista.forceActiveFocus()
            voltaDaVista = null
            return
        }
        if (secao === "backup" && parteBackup.item && parteBackup.item.aoEsc())
            return
        // Voltar à aba de antes não descarta o que foi escrito nela.
        if (guia?.id === "modo.seguro" && secaoAntesDaGuia !== "")
            return sair()
        // FIS-P5: as regras de ST mudam num painel à parte, uma de cada vez (nada fica pendente na saída).
        conferirAlteracao()
        if (alterado)
            ServicosDaTela.confirmarComOutro("Descartar alterações?", "As configurações mudadas ainda não foram salvas.",
                "Descartar", () => tela.descartarAlteracoesESair(), "Salvar", () => tela.salvarPendencia())
        else
            tela.sair()
    }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta
        onActivated: tela.salvarAVista()
    }

    // I8: no celular, as pílulas rolam junto com o conteúdo (menos na parte Fiscal, que tem a rolagem dela). Na janela estreita
    // e baixa também: com o vão aberto, elas tomavam a tela inteira, e o campo aceso pela guia não tinha onde aparecer.
    readonly property bool topoNaRolagem: (Tema.celular || Tema.estreito && Tema.altura < 800) && tela.secao !== "fiscal"

    ColumnLayout {
        id: colunaDaTela
        anchors.fill: parent
        anchors.margins: Math.max(Tema.medida.margem, (tela.width - Tema.medida.ficha) / 2)
        anchors.topMargin: Tema.medida.topo
        anchors.bottomMargin: 0
        visible: tela.completo || tela.semGerente
        spacing: Tema.e3

        Cabecalho {
            // A ficha para no meio da janela larga; a seta e o título ficam no canto, como em todas as telas (D-V1).
            Layout.leftMargin: Tema.medida.margem - colunaDaTela.anchors.leftMargin
            Layout.rightMargin: Layout.leftMargin
            sensivel: true
            titulo: tela.listaBackup ? "Restaurar uma cópia" : tela.vista || "Configurações"
            subtitulo: tela.listaBackup ? "Simultaneidade › Backup"
                                  : tela.vista ? "Simultaneidade › " + (tela.secao === "historico" ? "Histórico" : "Caixas")
                                  : [tela.estadoLoja.loja, tela.estadoLoja.caixa].filter(Boolean).join(" · ")
            Layout.fillWidth: true
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.alterado && !avisoDaEdicao.noAbismo
                text: "Não salvo"
                color: Tema.vermelhoNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: Tema.e2
            }
            Botao {
                id: botaoSenhaGerente
                visible: !tela.completo
                text: "Senha do gerente"
                tipo: "discreto"
                icone: "pessoa"
                onClicked: tela.liberar()
            }
            Botao {
                id: salvarNoAlto
                visible: tela.alterado
                text: "Salvar"
                icone: "check"
                atalho: "F2"
                onClicked: tela.salvarAVista()
            }
        }

        // I8 (VIS-C8-02, 15/11/2026): no celular, as pílulas (as partes e as subpartes) tomavam a altura e, em
        // modo seguro (com a faixa vermelha em cima), o Backup ficava numa tira de uns 85 px. Lá, elas rolam junto
        // com o conteúdo (ficam no alto da rolagem); a seta e o título continuam fixos. Na parte Fiscal (que tem a
        // rolagem dela) e no computador, ficam fixas aqui, como antes.
        Item {
            id: lugarDoTopo
            visible: !tela.topoNaRolagem && !tela.vista && !tela.listaBackup
            Layout.fillWidth: true
            implicitHeight: topoConfig.implicitHeight
            ColumnLayout {
                id: topoConfig
                visible: !tela.vista && !tela.listaBackup
                parent: tela.topoNaRolagem ? rolagem.contentItem : lugarDoTopo
                // Na rolagem, na mesma coluna do corpo (T042: a rolagem começa
                // Tema.buscaAlcance antes, à esquerda).
                x: tela.topoNaRolagem ? corpo.x : 0
                width: tela.topoNaRolagem ? corpo.width : lugarDoTopo.width
                y: tela.topoNaRolagem ? Tema.e1 : 0
                spacing: Tema.e2

                Pilulas {
                    nome: "Partes das Configurações"
                    modelo: [
                        { id: "loja", nome: "Loja" },
                        { id: "vendas", nome: "Vendas" },
                        { id: "receber", nome: "Crediário" },
                        { id: "comissao", nome: "Comissão" },
                        { id: "impressao", nome: "Impressão" },
                        { id: "simultaneidade", nome: "Simultaneidade" },
                        { id: "fiscal", nome: "Fiscal" },
                        { id: "gerente", nome: "Gerente" },
                        { id: "aparencia", nome: "Aparência" },
                        { id: "corretor", nome: "Corretor" },
                        { id: "laya", nome: "Laya" },
                        { id: "sobre", nome: "Sobre" }
                    ].filter(aba => tela.completo || tela.abasLivres.includes(aba.id))
                    atual: tela.grupo
                    onEscolhido: id => tela.escolherSecao(id)
                }

                Pilulas {
                    visible: tela.grupo === "simultaneidade"
                    nome: "Partes de Simultaneidade"
                    id: subpilulas
                    pequenas: true
                    modelo: [
                        { id: "historico", nome: "Histórico" },
                        { id: "caixas", nome: "Caixas" },
                        { id: "backup", nome: "Backup" }
                    ]
                    atual: tela.secao
                    onEscolhido: id => tela.escolherSecao(id)
                }
            }
        }

        // Fiscal: a conferência fiscal inteira (a mesma da tela Fiscal).
        Loader {
            id: fiscal
            visible: tela.secao === "fiscal"
            // Mantém a tela e as regras editadas em memória durante Fiscal → Loja.
            active: tela.completo && (tela.secao === "fiscal" || tela.secaoAntesDaGuia === "fiscal")
            Layout.fillWidth: true
            Layout.fillHeight: true
            source: "TelaFiscal.qml"
            onLoaded: {
                item.embutida = true
                item.carregar()
            }
        }

        Flickable {
            ArrastoLista { id: arrastoDaPagina }
            id: rolagem
            // Onde o conteúdo começa a aparecer, para os roteiros (GEO:).
            objectName: "rolagemDasConfiguracoes"
            visible: tela.secao !== "fiscal"
            Layout.fillWidth: true
            Layout.fillHeight: true
            // T042: a rolagem recorta o que passa da borda, e o halo da barra de
            // pesquisa (o filtro da auditoria, no Histórico) passava da borda da
            // esquerda. A rolagem começa antes, na margem vazia da tela; o corpo
            // (e o topo, quando rola junto) fica no mesmo lugar de antes.
            Layout.leftMargin: -Tema.buscaAlcance
            clip: true
            Layout.rightMargin: -Tema.buscaAlcance
            contentHeight: corpo.y + corpo.implicitHeight + Tema.medida.margem
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            SeguirFoco { rolagem: rolagem }

            ColumnLayout {
                id: corpo
                x: (rolagem.width - width) / 2
                width: Math.min(rolagem.width - Tema.buscaAlcance * 2, Tema.medida.ficha)
                y: (tela.topoNaRolagem && !tela.vista && !tela.listaBackup ? topoConfig.y + topoConfig.height : 0) + Tema.e2
                spacing: Tema.medida.entreCartoes

                Loader {
                    id: parteComissao
                    active: tela.completo && tela.verComissao && tela.secao === "comissao" || tela.manterComissao
                    visible: active && tela.verComissao && tela.secao === "comissao"
                    Layout.fillWidth: true
                    source: "ComissaoConfiguracoes.qml"
                }

                // ---------------- Loja ----------------
                ColunasConfig {
                    visible: tela.secao === "loja"
                    Faixa {
                        objectName: "dadosDaLoja"
                        Layout.alignment: Qt.AlignTop
                        Layout.preferredWidth: 3
                        visible: tela.secao === "loja"
                        titulo: tela.completo ? "A loja e este computador" : "Este computador"
                        Layout.fillWidth: true
                        Linha {
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: loja
                                corretor: "config_salvar"
                                valorEnviado: d => d.loja
                                visible: tela.completo
                                rotulo: "Nome da loja"
                                maximo: 80
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: caixa
                                corretor: "config_salvar"
                                valorEnviado: d => d.caixa
                                rotulo: "Nome deste computador"
                                maximo: 30
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                        }
                        Linha {
                            id: linhaDocumentos
                            visible: tela.completo
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: cnpjLoja
                                objectName: "campoCnpjLoja"
                                // Verde quando o CNPJ (ou CPF) está completo e certo (0.9.18).
                                conferir: "documento"
                                rotulo: "CNPJ da loja"
                                dica: "00.000.000/0000-00"
                                maximo: 20
                                maiusculas: true
                                sensivel: true
                                // R11. Copiar o documento com o olho fechado sem dar foco ou revelar o número.
                                acao: escondido ? "copiar" : ""
                                onAcionado: {
                                    if (texto === "") {
                                        ServicosDaTela.avisar("Nada para copiar.", "info")
                                        return
                                    }
                                    documentoParaCopiar.selectAll()
                                    documentoParaCopiar.copy()
                                    documentoParaCopiar.deselect()
                                    ServicosDaTela.avisar("Copiado.", "ok")
                                }
                                TextEdit {
                                    id: documentoParaCopiar
                                    visible: false
                                    readOnly: true
                                    textFormat: TextEdit.PlainText
                                    text: cnpjLoja.escondido ? cnpjLoja.texto : ""
                                }
                                Layout.fillWidth: true
                                onEditado: { tela.marcarAlterado(); tela.reacenderGuia() }
                            }
                            Selecao {
                                id: ufLoja
                                rotulo: "Estado"
                                Layout.fillWidth: true
                                onEscolhido: { tela.marcarAlterado(); tela.reacenderGuia() }
                            }
                        }
                        Nota {
                            text: "O estado decide as regras de ST. O CNPJ confere se a nota de compra é mesmo para a loja."
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                            Layout.alignment: Qt.AlignBottom
                        }
                        ColumnLayout {
                            visible: tela.completo
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: enderecoLoja
                                corretor: "config_salvar"
                                valorEnviado: d => d.endereco
                                rotulo: "Endereço (sai no comprovante e no orçamento)"
                                dica: "Rua, número, bairro, cidade"
                                maximo: 150
                                Layout.fillWidth: true
                                onEditado: tela.conferirAlteracao()
                            }
                            Campo {
                                id: telefoneLoja
                                rotulo: "Telefone / WhatsApp"
                                maximo: 40
                                Layout.fillWidth: true
                                onEditado: tela.conferirAlteracao()
                            }
                        }
                    }

                    Faixa {
                        objectName: "cartaoMinhaSenha"
                        Layout.alignment: Qt.AlignTop
                        Layout.preferredWidth: 2
                        id: minhaSenha
                        visible: tela.secao === "loja" && !!tela.estadoLoja.usuario?.gerente
                        onVisibleChanged: if (!visible) {
                            for (const c of [atual, nova, nova2]) {
                                c.texto = ""
                                c.erro = ""
                            }
                        }
                        titulo: "Minha senha"
                        Layout.fillWidth: true
                        // Revisão 31, M4 (T007): cada troca de senha gasta uma das mudanças da conta de gerente.
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso { visible: tela.mudancasRestantes <= 1 }
                            objectName: "mudancasRestantes"
                            visible: tela.mudancasRestantes >= 0
                            // T023 (§3.1) e 017 (T011): diz o que a conta ainda faz; a frase numa linha só.
                            text: tela.mudancasRestantes === 0
                                  ? "Esta conta de gerente já usou todas as mudanças: a senha não pode mais ser trocada nem dá para criar gerentes com ela. A conta continua entrando normalmente, e você ainda pode deixar de ser gerente ou sair da loja."
                                  // 010 (T021, P4; desenho A §5.5, R10i): o aviso antes da última.
                                  : tela.mudancasRestantes === 1
                                  ? "Esta é a última mudança desta conta. Depois dela, não dará mais para trocar a senha nem criar gerentes com ela, mas a conta continua entrando normalmente."
                                  : "Esta conta de gerente ainda pode fazer " + tela.mudancasRestantes
                                    + (tela.mudancasRestantes === 1 ? " mudança" : " mudanças")
                                    + " (trocar a senha ou criar gerentes)."
                            Layout.fillWidth: true
                        }
                        ColumnLayout {
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: atual
                                rotulo: "Senha atual"
                                senha: true
                                maximo: 256
                                Layout.fillWidth: true
                                onConfirmado: nova.focar()
                            }
                            Campo {
                                id: nova
                                rotulo: "Nova senha"
                                // M-28 (T013; parecer 40, M-2): a dica cabe no campo; a recomendação vai na nota abaixo.
                                dica: "Pelo menos 4 caracteres"
                                senha: true
                                maximo: 256
                                Layout.fillWidth: true
                                onConfirmado: nova2.focar()
                            }
                            Campo {
                                id: nova2
                                rotulo: "Repita a nova senha"
                                senha: true
                                maximo: 256
                                Layout.fillWidth: true
                                onConfirmado: tela.trocarSenha()
                            }
                        }
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            objectName: "recomendacaoSenhaGerente"
                            visible: !!tela.estadoLoja.usuario?.gerente
                            text: "Recomendamos uma senha maior, como uma frase curta: ela protege a loja e as cópias de segurança."
                            Layout.fillWidth: true
                        }
                        Botao {
                            Layout.fillWidth: true
                            text: "Trocar minha senha"
                            icone: "cadeado"
                            tipo: "secundario"
                            onClicked: tela.trocarSenha()
                        }
                        Nota {
                            objectName: "paraQueServeOCodigo"
                            Layout.fillWidth: true
                            text: tela.mudancasRestantes === 0
                                  ? "Esta conta não aceita outra senha. O código ainda serve para restaurar uma cópia feita quando ele valia."
                                  : "Com o código de recuperação você pode criar outra senha na entrada se esquecer a sua."
                        }
                        Botao {
                            objectName: "gerarCodigoNovo"
                            Layout.fillWidth: true
                            text: "Gerar código novo"
                            tipo: "secundario"
                            onClicked: ServicosDaTela.pedirNovoCodigo()
                        }
                    }
                }

                // 017 (T011; M-16, M-31): as duas saídas de um gerente. Cada uma abre a janelinha dela.
                Faixa {
                    id: minhaConta
                    objectName: "minhaConta"
                    visible: tela.secao === "loja" && tela.minhaSaida !== null
                    titulo: "Minha conta"
                    Layout.fillWidth: true
                    Nota {
                        objectName: "notaDaMinhaConta"
                        text: tela.minhaSaida && tela.minhaSaida.esperando ? tela.minhaSaida.texto
                              : "Você pode continuar na loja como operador ou sair de vez. Nada muda antes de você confirmar com a sua senha."
                        Layout.fillWidth: true
                    }
                    Flow {
                        spacing: Tema.e3
                        Layout.fillWidth: true
                        Botao {
                            objectName: "deixarDeSerGerente"
                            visible: !!tela.minhaSaida && !tela.minhaSaida.esperando
                            text: "Deixar de ser gerente"
                            tipo: "secundario"
                            onClicked: tela.pedirSaida("deixar_de_ser_gerente")
                        }
                        Botao {
                            objectName: "sairDaLoja"
                            visible: !!tela.minhaSaida && !tela.minhaSaida.esperando
                            text: "Sair da loja"
                            tipo: "secundario"
                            onClicked: tela.pedirSaida("sair_da_loja")
                        }
                        Botao {
                            objectName: "escolherAgora"
                            visible: !!tela.minhaSaida && !!tela.minhaSaida.esperando
                            text: "Escolher agora"
                            onClicked: tela.pedirSaida("")
                        }
                    }
                }

                // ---------------- Vendas ----------------
                ColunasConfig {
                    visible: tela.secao === "vendas"
                    Faixa {
                        objectName: "tabelasDePreco"
                        Layout.alignment: Qt.AlignTop
                        Layout.preferredWidth: 3
                        visible: tela.secao === "vendas"
                        titulo: "Tabelas de preço"
                        subtitulo: "a Revenda é o preço principal"
                        corTitulo: Tema.verdeEscuro
                        Layout.fillWidth: true

                        // OLHO-1. O lucro de peça e serviço sai junto com os campos.
                        CabecalhoLista {
                            Layout.fillWidth: true
                            colunasDaLista: [{titulo: "Nº", largura: Tema.medida.selo}, {titulo: "Nome da tabela"}].concat(
                                Tema.ocultarGrupo("resultados") ? [] : [{titulo: "Lucro peça", largura: Tema.medida.linhaDupla * 2},
                                                   {titulo: "Lucro serviço", largura: Tema.medida.linhaDupla * 2}])
                        }
                        Repeater {
                            id: tabelas
                            delegate: Linha {
                                id: linhaTabela
                                required property var modelData
                                readonly property int numero: modelData.numero
                                readonly property string nomeTexto: nomeTabela.texto
                                readonly property string lucroTexto: lucroTabela.texto
                                readonly property string lucroServicoTexto: lucroServico.texto
                                Layout.leftMargin: Tema.estreito ? 0 : Tema.medida.folgaLinha
                                Layout.rightMargin: Layout.leftMargin
                                colunasEstreito: 2
                                spacing: Tema.medida.vaoLinha
                                Layout.fillWidth: true

                                function limparErros() {
                                    nomeTabela.erro = ""
                                    lucroTabela.erro = ""
                                    lucroServico.erro = ""
                                }
                                function campoDoLucro(qual) {
                                    return qual === "lucroServico" ? lucroServico : lucroTabela
                                }
                                function mostrarErro(qual, mensagem) {
                                    const alvo = qual === "Nome" ? nomeTabela : qual === "LucroServico" ? lucroServico : lucroTabela
                                    alvo.erro = mensagem
                                    ServicosDaTela.rolarAteItem(rolagem, alvo, 24, () => alvo.focar())
                                }

                                Text {
                                    property bool manterLargura: true
                                    text: linhaTabela.numero
                                    textFormat: Text.PlainText
                                    color: Tema.dourado
                                    font: Tema.letra.tituloCartao
                                    Layout.preferredWidth: Tema.medida.selo
                                    Layout.alignment: Qt.AlignTop
                                }
                                Campo {
                                    id: nomeTabela
                                    corretor: "config_salvar"
                                    valorEnviado: d => d.tabelas.find(t => t.numero === linhaTabela.numero).nome
                                    objectName: "campoNomeTabela"
                                    texto: linhaTabela.modelData.nome
                                    maximo: 30
                                    Layout.fillWidth: true
                                    onEditado: tela.conferirAlteracao()
                                }
                                // D-09: só quem vê os custos vê e muda o lucro sugerido. OLHO-1 (25/11/2026): com o
                                // olho fechado, o campo some com o título (o D-10 falava do Qt 6.4; a CI e os pacotes usam
                                // o 6.8.3, onde trocar "visible" dentro da linha não embaralha; B5 da revisão).
                                RowLayout {
                                    visible: !Tema.ocultarGrupo("resultados")
                                    spacing: Tema.medida.vaoLinha
                                    Layout.fillWidth: false
                                    Layout.columnSpan: linhaTabela.dobrar ? 2 : 1
                                    Campo {
                                        id: lucroTabela
                                        grupoPrivado: "resultados"
                                        objectName: "campoLucroTabela"
                                        // Na tela estreita não há o cabeçalho das colunas.
                                        rotulo: Tema.estreito ? "Lucro peça" : ""
                                        texto: linhaTabela.modelData.lucroPadrao
                                        enabled: !!tela.config && tela.config.verLucro
                                        sufixo: "%"
                                        numerico: true
                                        sensivel: true
                                        maximo: 10
                                        dica: !!tela.config && tela.config.verLucro ? "—" : "só o gerente"
                                        Layout.preferredWidth: Tema.medida.linhaDupla * 2
                                        Layout.fillWidth: linhaTabela.dobrar
                                        onEditado: tela.conferirAlteracao()
                                    }
                                    Campo {
                                        id: lucroServico
                                        grupoPrivado: "resultados"
                                        objectName: "campoLucroServico"
                                        rotulo: Tema.estreito ? "Lucro serviço" : ""
                                        texto: linhaTabela.modelData.lucroServico || ""
                                        enabled: lucroTabela.enabled
                                        sufixo: "%"
                                        numerico: true
                                        sensivel: true
                                        maximo: 10
                                        dica: lucroTabela.dica
                                        Layout.preferredWidth: Tema.medida.linhaDupla * 2
                                        Layout.fillWidth: linhaTabela.dobrar
                                        onEditado: tela.conferirAlteracao()
                                    }
                                }
                            }
                        }
                        Nota {
                            // O olho fechado não fala de lucro.
                            text: (Tema.ocultarGrupo("resultados") ? "" : "O lucro sugerido vale para o que é novo e para o que já está cadastrado. Onde alguém mudou o preço à mão, nada muda. ")
                                  + "As tabelas 2 a 5 aparecem em “Outros preços”, na ficha."
                                  + (Tema.ocultarGrupo("resultados") ? "" : " Antes de os preços mudarem, você confere tudo e um gerente digita a senha.")
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                        }
                        Linha {
                            Layout.fillWidth: true
                            spacing: Tema.e3
                            Campo {
                                id: descontoPeca
                                objectName: "descontoPeca"
                                rotulo: "Desconto máximo em peças"
                                sufixo: "%"
                                numerico: true
                                maximo: 10
                                Layout.fillWidth: true
                                onEditado: tela.conferirAlteracao()
                            }
                            Campo {
                                id: descontoServico
                                objectName: "descontoServico"
                                rotulo: "Desconto máximo em serviços"
                                sufixo: "%"
                                numerico: true
                                maximo: 10
                                Layout.fillWidth: true
                                onEditado: tela.conferirAlteracao()
                            }
                        }
                        Nota {
                            text: "Acima do limite da tabela principal, peça autorização ao gerente. Em branco ou com zero, qualquer desconto pede autorização."
                            Layout.fillWidth: true
                        }
                        // Para quem acompanha a tabela e ficou com outro lucro (uma compra que não atualizou os preços).
                        Botao {
                            objectName: "reaplicarTabela"
                            visible: !Tema.ocultarGrupo("resultados") && !!tela.config && !!tela.config.verLucro
                                     && tela.config.tabelas.some(t => t.lucroPadrao || t.lucroServico)
                            text: "Reaplicar uma tabela"
                            tipo: "discreto"
                            Layout.leftMargin: -10
                            onClicked: conferirPrecos.reaplicar(tela.config.tabelas, r =>
                                ServicosDaTela.avisar(r.ok ? "Preços atualizados." : r.erro, r.ok ? "ok" : "erro"))
                        }
                    }

                    Faixa {
                        objectName: "orcamentoConfig"
                        Layout.alignment: Qt.AlignTop
                        Layout.preferredWidth: 2
                        visible: tela.secao === "vendas"
                        titulo: "Orçamento"
                        Layout.fillWidth: true
                        ColumnLayout {
                            spacing: Tema.e4
                            Layout.fillWidth: true
                            Campo {
                                id: validadeOrc
                                rotulo: "Vale por"
                                sufixo: "dias"
                                numerico: true
                                maximo: 3
                                dica: "7"
                                Layout.fillWidth: true
                                onEditado: tela.conferirAlteracao()
                            }
                            Nota {
                                text: "Já vem preenchido ao salvar um orçamento no Vender (dá para mudar na hora)."
                                font: Tema.letra.apoio
                                Layout.fillWidth: true
                                Layout.alignment: Qt.AlignBottom
                                Layout.bottomMargin: Tema.e2
                            }
                            LinkAcao {
                                text: "Ver orçamentos"
                                onClicked: ServicosDaTela.abrir("TelaOrcamentos")
                            }
                        }
                    }
                }

                // ---------------- Crediário ----------------
                Faixa {
                    visible: tela.secao === "receber"
                    titulo: "Atraso no crediário"
                    Layout.fillWidth: true
                    Linha {
                        spacing: Tema.e3
                        Layout.fillWidth: true
                        Campo {
                            id: multa
                            rotulo: "Multa (uma vez)"
                            sufixo: "%"
                            numerico: true
                            maximo: 6
                            dica: "0"
                            Layout.fillWidth: true
                            onEditado: tela.conferirAlteracao()
                        }
                        Campo {
                            id: jurosMes
                            rotulo: "Juros ao mês"
                            sufixo: "%"
                            numerico: true
                            maximo: 6
                            dica: "0"
                            Layout.fillWidth: true
                            onEditado: tela.conferirAlteracao()
                        }
                        Campo {
                            id: carencia
                            rotulo: "Tolerância"
                            sufixo: "dias"
                            numerico: true
                            maximo: 2
                            dica: "0"
                            Layout.fillWidth: true
                            onEditado: tela.conferirAlteracao()
                        }
                    }
                    Nota {
                        text: "Quem recebe pode mudar a sugestão ou dar desconto. Os juros são proporcionais aos dias de atraso. Dentro da tolerância não se cobra nada; passou dela, conta desde o vencimento."
                        font: Tema.letra.apoio
                        Layout.fillWidth: true
                    }
                }
                Faixa {
                    visible: tela.secao === "receber" && !!tela.cobranca
                    Layout.fillWidth: true
                    titulo: "Exemplo com 10 dias de atraso"
                    subtitulo: tela.cobranca?.dentroDaTolerancia ? "Dentro da tolerância" : ""
                    color: Tema.cartaoDestaque
                    Accessible.description: tela.exemploJuros
                    Linha {
                        Layout.fillWidth: true
                        spacing: Tema.medida.entreNumeros
                        Repeater {
                            model: ["Parcela", "Multa e juros", "Total a receber"]
                            delegate: CartaoNumero {
                                required property string modelData
                                required property int index
                                rotulo: modelData
                                valor: tela.cobranca ? tela.cobranca[["valor", "extra", "total"][index]] : ""
                                corValor: index === 0 ? Tema.acao : Tema.tinta
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                            }
                        }
                    }
                }

                // ---------------- Impressão ----------------
                ColunasConfig {
                    visible: tela.secao === "impressao"
                    Faixa {
                        objectName: "impressoraConfig"
                        Layout.alignment: Qt.AlignTop
                        Layout.preferredWidth: 1
                        visible: tela.secao === "impressao" && !!tela.config
                        titulo: "Impressora"
                        Layout.fillWidth: true
                        Marcar {
                            id: imprimirDireto
                            text: "Imprimir direto na impressora padrão (sem abrir o PDF antes)"
                            onToggled: tela.conferirAlteracao()
                        }
                        Marcar {
                            id: imprimirLocal
                            text: "Mostrar o local da peça (prateleira) no comprovante de venda"
                            onToggled: tela.conferirAlteracao()
                        }
                        Nota {
                            text: "Tudo sai em folha A4. Sem “imprimir direto”, o PDF abre no visualizador e se imprime com Ctrl+P."
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                        }
                    }

                    Faixa {
                        objectName: "recadosConfig"
                        Layout.alignment: Qt.AlignTop
                        Layout.preferredWidth: 1
                        visible: tela.secao === "impressao" && !!tela.config
                        titulo: "Recado no pé da folha"
                        subtitulo: "opcional"
                        corTitulo: Tema.verdeEscuro
                        Layout.fillWidth: true
                        AreaTexto {
                            id: rodapeVenda
                            corretor: "config_salvar impressao_salvar"
                            valorEnviado: d => d.rodapeVenda
                            rotulo: "Comprovante de venda"
                            dica: "Ex.: Troca só com este comprovante, em até 7 dias. Peça elétrica não tem troca."
                            Layout.fillWidth: true
                            onEditado: tela.conferirAlteracao()
                        }
                        AreaTexto {
                            id: rodapeOrcamento
                            corretor: "config_salvar impressao_salvar"
                            valorEnviado: d => d.rodapeOrcamento
                            rotulo: "Orçamento"
                            dica: "Ex.: Pagamento à vista no Pix com desconto. Consulte prazo de entrega."
                            Layout.fillWidth: true
                            onEditado: tela.conferirAlteracao()
                        }
                        AreaTexto {
                            id: rodapeOs
                            corretor: "config_salvar impressao_salvar"
                            valorEnviado: d => d.rodapeOs
                            rotulo: "Ordem de serviço"
                            dica: "Ex.: Garantia de 90 dias para a mão de obra. Peças trocadas ficam à disposição por 7 dias."
                            Layout.fillWidth: true
                            onEditado: tela.conferirAlteracao()
                        }
                    }
                }

                // ---------------- Caixas da loja ----------------
                ColunasConfig {
                    visible: tela.secao === "caixas" && (!tela.vista || tela.vista === "Aprovar caixa novo")
                    Faixa {
                        objectName: "sincronizacao"
                        Layout.preferredWidth: 1
                        Layout.alignment: Qt.AlignTop
                        visible: tela.secao === "caixas" && !tela.vista
                        titulo: "Sincronização pela rede da loja"
                        corTitulo: Tema.verdeEscuro
                        Layout.fillWidth: true
                        Marcar {
                            id: syncLigado
                            objectName: "syncLigado"
                            onToggled: tela.conferirAlteracao()
                            text: "Trocar dados com os outros caixas"
                            Layout.fillWidth: true
                        }
                        Linha {
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: syncEnderecos
                                onEditado: tela.conferirAlteracao()
                                rotulo: "Endereço dos outros caixas"
                                dica: "Se não se acharem (ex.: 192.168.0.12)"
                                maximo: 300
                                Layout.fillWidth: true
                            }
                        }
                        // E6-1 (T003 da 009): as VPNs de camada 3 deste computador, só para informar.
                        Nota {
                            objectName: "vpnsDesteComputador"
                            font.pixelSize: Tema.letra.selo.pixelSize
                            visible: !!tela.sync && !!tela.sync.vpns && tela.sync.vpns.length > 0
                            text: !tela.sync || !tela.sync.vpns ? ""
                                  : "VPN neste computador: " + tela.sync.vpns.map(v => v.nome + " (" + v.ip + ")").join(", ")
                                    + (tela.sync.vpns.length > 1 ? ". Os outros caixas podem usar um destes endereços." : ". Os outros caixas podem usar este endereço.")
                            textFormat: Text.PlainText
                            Layout.fillWidth: true
                        }
                        // E6-1 (T002 da 009): o IP que cada nome digitado deu no último ciclo (ou o erro).
                        Nota {
                            objectName: "nomesResolvidos"
                            font.pixelSize: Tema.letra.selo.pixelSize
                            visible: !!tela.sync && !!tela.sync.nomesResolvidos && tela.sync.nomesResolvidos.length > 0
                            text: !tela.sync || !tela.sync.nomesResolvidos ? ""
                                  : tela.sync.nomesResolvidos.map(r => r.nome + ": " + r.resultado).join(" · ")
                            textFormat: Text.PlainText
                            Layout.fillWidth: true
                        }
                        // Só no modo completo: quem usa VPN ou rede virtual entre os caixas
                        // diz quais interfaces também valem; o resto da loja nem vê o campo.
                        Campo {
                            id: syncInterfaces
                            onEditado: tela.conferirAlteracao()
                            visible: tela.completo
                            rotulo: "Interfaces extras (VPN, rede virtual, dados móveis)"
                            dica: tela.sync && tela.sync.interfacesIgnoradas.length > 0
                                  ? "Hoje não anunciam: " + tela.sync.interfacesIgnoradas.join(", ")
                                  : "Somente se for preciso (ex.: tailscale0)"
                            maximo: 300
                            Layout.fillWidth: true
                        }
                        Nota {
                            text: tela.sync ? "Endereço deste caixa: " + (tela.sync.meuEndereco || "sem rede") : ""
                            font.pixelSize: Tema.letra.selo.pixelSize
                            Layout.fillWidth: true
                        }
                        // O-3 / RVI-02 / RD-B: não mostra a troca como funcionando com uma
                        // tarefa parada ou esperando para tentar de novo (com o motivo, loja e caixa do outro Rustinho e botão "Tentar de novo").
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            readonly property var falhas: tela.sync && tela.sync.tarefasComFalha ? tela.sync.tarefasComFalha : []
                            visible: falhas.length > 0
                            text: "A troca de dados não está funcionando neste caixa: "
                                  + falhas.map(f => f.tarefa + " — " + f.motivo
                                                    + (f.situacao === "parada" ? " (parou)" : " (tentando de novo)")).join("; ")
                                  + (falhas.some(f => f.situacao === "parada")
                                     ? ". Quando a porta liberar, toque em “Tentar de novo” (ou feche e abra o Rustinho; se continuar, chame o suporte)." : ".")
                            color: Tema.vermelho
                            font.pixelSize: Tema.letra.selo.pixelSize
                            Layout.fillWidth: true
                        }
                        Linha {
                            Layout.fillWidth: true
                            spacing: Tema.e3
                            Botao {
                                id: botaoSalvarSync
                                objectName: "salvarSync"
                                text: "Salvar sincronização"
                                tipo: "principal"
                                onClicked: tela.salvarParte("caixas", tela.depoisDeSalvar)
                            }
                            Botao {
                                text: "Tentar de novo"
                                tipo: "secundario"
                                visible: (tela.sync && tela.sync.tarefasComFalha ? tela.sync.tarefasComFalha.length : 0) > 0
                                onClicked: tela.tentarSyncNovamente()
                            }
                        }
                        Repeater {
                            model: tela.sync ? tela.sync.pares : []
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
                                implicitHeight: conteudoDaFaixa.implicitHeight + Tema.e5 / 2
                                implicitWidth: conteudoDaFaixa.implicitWidth + Tema.e5
                                RowLayout {
                                    id: conteudoDaFaixa
                                    x: Tema.e5 / 2
                                    y: Tema.e5 / 4
                                    width: faixaDaLista.width - Tema.e5
                                    spacing: Tema.e2
                                    Rectangle {
                                        Layout.preferredWidth: Tema.e5 / 2
                                        Layout.preferredHeight: Tema.e5 / 2
                                        Layout.alignment: Qt.AlignVCenter
                                        radius: width / 2
                                        color: modelData.erro ? Tema.vermelhoDaFaixa(faixaDaLista.par) : modelData.sincronizadoEm ? Tema.verdeEscuroDaFaixa(faixaDaLista.par) : Tema.apagadoDaFaixa(faixaDaLista.par)
                                    }
                                    Text {
                                        readonly property bool ehAviso: true
                                        ProtecaoAviso { visible: !!modelData.erro }
                                        text: (modelData.nome || "Caixa") + " · " + (modelData.erro ? modelData.erro : "sincronizado " + tela.quandoFoi(modelData.sincronizadoEm) + (modelData.sincronizadoEm && modelData.via ? " · via " + modelData.via : ""))
                                        textFormat: Text.PlainText
                                        color: modelData.erro ? Tema.vermelhoDaFaixa(faixaDaLista.par) : Tema.tintaDaFaixa(faixaDaLista.par)
                                        font.family: Tema.texto
                                        font.pixelSize: Tema.letra.apoio.pixelSize
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                }
                            }
                        }
                        // Esperar dados de outro caixa é normal: uma linha discreta (e o atraso só se existir).
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso { visible: !!tela.sync && tela.sync.atrasadas > 0 }
                            visible: !!tela.sync && tela.sync.pendencias > 0
                            text: tela.sync ? tela.sync.pendencias + (tela.sync.pendencias === 1 ? " registro espera" : " registros esperam")
                                              + " dados de outro caixa e isso se resolve sozinho."
                                              + (tela.sync.atrasadas > 0 ? " " + tela.sync.atrasadas + " há mais de 24 horas: confira se os outros caixas estão ligados, na mesma rede e com a mesma versão." : "") : ""
                            font.pixelSize: Tema.letra.selo.pixelSize
                            Layout.fillWidth: true
                        }
                        // Só o que tem problema comprovado aparece em vermelho.
                        Text {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            visible: !!tela.sync && tela.sync.quebradas > 0
                            text: tela.sync ? tela.sync.quebradas + (tela.sync.quebradas === 1 ? " registro com problema." : " registros com problema.")
                                              + " Só o dinheiro desses registros fica bloqueado até o gerente resolver; o resto da loja funciona normalmente." : ""
                            textFormat: Text.PlainText
                            color: Tema.vermelho
                            font.family: Tema.texto
                            font.pixelSize: Tema.letra.selo.pixelSize
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                        // Cada registro incompleto: o que é, o que falta e o que fazer.
                        Repeater {
                            id: listaReferencias
                            // Caso 7: o registro que a guia procura vem primeiro.
                            model: {
                                const todas = tela.sync && tela.sync.referencias ? tela.sync.referencias.filter(tela.referenciaParaVer) : []
                                const alvo = tela.guia ? tela.guia.alvo : null
                                const daGuia = alvo ? todas.filter(r => r.tabela === alvo.tabela && r.chave === alvo.chave) : []
                                // Os já aceitos ficam por último.
                                const outros = todas.filter(r => daGuia.indexOf(r) < 0)
                                return daGuia.concat(outros.filter(r => r.estado !== "aceito"), outros.filter(r => r.estado === "aceito"))
                            }
                            delegate: Rectangle {
                                id: linhaRef
                                required property var modelData
                                Layout.fillWidth: true
                                required property int index
                                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                                readonly property bool par: (index + 1) % 2 === 0
                                color: Tema.faixa(linhaRef.par)
                                palette.window: Tema.superficie(color)
                                radius: Tema.raioCampo
                                implicitHeight: conteudoDaFaixa2.implicitHeight + Tema.e5 / 2
                                implicitWidth: conteudoDaFaixa2.implicitWidth + Tema.e5
                                ColumnLayout {
                                    id: conteudoDaFaixa2
                                    x: Tema.e5 / 2
                                    y: Tema.e5 / 4
                                    width: linhaRef.width - Tema.e5
                                    spacing: Tema.e2
                                    Text {
                                        readonly property bool ehAviso: true
                                        ProtecaoAviso {}
                                        // H10 (7.2): os dados vão escapados (o texto é formatado).
                                        text: "<b>" + Tema.escapar(linhaRef.modelData.oQue) + "</b> (desde " + Tema.escapar(linhaRef.modelData.desde) + ") aponta para "
                                              + Tema.escapar(linhaRef.modelData.oQueFalta.toLowerCase()) + " que "
                                              + (linhaRef.modelData.estado === "esperando" ? (linhaRef.modelData.atrasada ? "ainda não chegou (atrasada)" : "ainda não chegou")
                                                 : linhaRef.modelData.estado === "apagado" ? "foi apagado"
                                                 : linhaRef.modelData.estado === "aceito" ? "não existe (aceito pelo gerente " + Tema.escapar(linhaRef.modelData.aceitaPor)
                                                                                          + " em " + Tema.escapar(linhaRef.modelData.aceitaEm) + ": " + Tema.escapar(linhaRef.modelData.aceiteMotivo) + ")"
                                                 : "não existe (comprovado)")
                                              + ". " + Tema.escapar(linhaRef.modelData.acao)
                                        textFormat: Text.StyledText
                                        color: linhaRef.modelData.estado === "esperando" || linhaRef.modelData.estado === "aceito" ? Tema.tintaSuaveDaFaixa(linhaRef.par) : Tema.vermelhoDaFaixa(linhaRef.par)
                                        font.family: Tema.texto
                                        font.pixelSize: Tema.letra.selo.pixelSize
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                    Botao {
                                        visible: linhaRef.modelData.podeAceitar
                                        text: "Aceitar como está"
                                        tipo: "secundario"
                                        onClicked: motivoReferencia.perguntar(
                                            "Aceitar como está?",
                                            "O que falta não vai aparecer por isso: só libera o dinheiro deste registro. Fica no histórico com o seu nome e o motivo.",
                                            "Aceitar", (m, pronto) => {
                                                // O registro desta linha, guardado antes: a linha é recriada ao recarregar.
                                                const tabelaAceita = linhaRef.modelData.tabela, chaveAceita = linhaRef.modelData.chave
                                                ServicosDaTela.chamarGerente("referencia_aceitar",
                                                                     { tabela: tabelaAceita, chave: chaveAceita, motivo: m }, r => {
                                                // Caso 7: a guia volta à operação só se o núcleo confirmar
                                                // que o registro dela deixou de bloquear; a operação não é refeita.
                                                // Decide ANTES do pronto(r): ele recarrega a lista e esta linha
                                                // (o contexto desta função) é destruída.
                                                const t = tela
                                                // B-2 da revisão: só volta se o aceito foi o registro da guia (outro
                                                // registro aceito não é "continua inconsistente").
                                                const daGuia = !!t.guia && !!t.guia.alvo && t.guia.alvo.tabela === tabelaAceita
                                                               && t.guia.alvo.chave === chaveAceita
                                                const comGuia = r.ok && daGuia
                                                pronto(r)
                                                if (comGuia)
                                                    t.voltarPelaGuia()
                                                // N-7 + MG-5: quando outro registro é aceito com a guia aberta,
                                                // `motivoReferencia.onFeito` -> `recarregarReferencias()` congela e
                                                // desliza suavemente o destaque até a nova posição do registro da guia.
                                            })
                                            },
                                            "Motivo (por que aceitar?)", "secundario")
                                    }
                                }
                            }
                        }
                        // O núcleo pode ter cortado a consulta em 100. Não afirmar que são todos.
                        Nota {
                            objectName: "maisReferencias"
                            readonly property var todas: tela.sync && tela.sync.referencias ? tela.sync.referencias.filter(tela.referenciaParaVer) : []
                            readonly property bool cortada: (tela.sync?.referencias?.length || 0) >= 100
                            visible: cortada || todas.length > 0
                            text: (cortada ? "Pelo menos " : "") + todas.length
                                  + (todas.length === 1 ? " registro" : " registros")
                                  + " · " + todas.filter(r => r.estado !== "aceito").length + " por resolver nesta lista."
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                        }
                    }
                    // ---------------- Caixas da loja: segurança (protocolo 4, 0.9.19) ----------------
                    // T013 (DT-P4-39): a situação deste caixa, a aprovação de caixas novos pelo convite
                    // (com a senha do gerente) e os caixas antigos. O que abre a identidade deste
                    // computador vai pelo caminho demorado (DT-P4-30).
                    Faixa {
                        readonly property bool ehAviso: true
                        ProtecaoAviso { parent: faixaSeguranca.notaDoSubtitulo; visible: !!faixaSeguranca.p4 && !faixaSeguranca.p4.aprovado }
                        id: faixaSeguranca
                        readonly property var p4: tela.sync && tela.sync.p4 ? tela.sync.p4 : null
                        objectName: "segurancaDosCaixas"
                        visible: tela.secao === "caixas"
                        Layout.preferredWidth: 1
                        Layout.alignment: Qt.AlignTop
                        titulo: tela.vista || "Segurança dos caixas"
                        subtitulo: !p4 ? "" : p4.aprovado ? "Aprovado" : "Não aprovado"
                        Layout.fillWidth: true
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso { visible: !!faixaSeguranca.p4 && !faixaSeguranca.p4.aprovado }
                            text: !faixaSeguranca.p4 ? ""
                                  : faixaSeguranca.p4.retirado
                                    ? "Este caixa foi retirado da loja por um gerente: ele não troca dados com os outros caixas. "
                                      + "Para voltar, gere aqui uma identidade nova (com a senha do gerente) e peça ao gerente um "
                                      + "convite com o código novo."
                                  : faixaSeguranca.p4.aprovado
                                    ? "Este caixa é aprovado na loja. Só os caixas aprovados pelo gerente trocam dados."
                                      + " Para um caixa novo entrar, gere aqui um convite com o código que aparece na tela dele."
                                    : "Para trocar dados com os caixas atualizados, este caixa precisa ser aprovado pelo gerente, uma vez só: "
                                      + "num caixa já aprovado, o gerente gera um convite com o código deste caixa; depois, digite o convite aqui."
                            Layout.fillWidth: true
                        }

                        Botao {
                            id: novoCaixa
                            visible: !!faixaSeguranca.p4?.aprovado && !tela.vista
                            text: "Aprovar caixa novo"
                            Layout.fillWidth: true
                            onClicked: tela.abrirVista(text, novoCaixa)
                        }
                        ColumnLayout {
                            visible: !tela.vista
                            spacing: 0
                            Layout.fillWidth: true
                            Repeater {
                                model: [ "Computadores aprovados", "Versão dos caixas", "Pendências da troca de dados" ]
                                delegate: LinkAcao {
                                    PointHandler { onGrabChanged: (t, p) => arrastoDaPagina.observar(t, p) }
                                    id: consultaCaixa
                                    required property string modelData
                                    required property int index
                                    visible: index === 0 ? tela.gerentesQueAprovaram.length > 0 : index !== 1 || tela.caixasConhecidos.length > 0
                                    text: modelData
                                    Layout.fillWidth: true
                                    onClicked: tela.abrirVista(text, consultaCaixa)
                                }
                            }
                        }

                        // Caixa aprovado: aprovar caixa novo.
                        Linha {
                            visible: !!faixaSeguranca.p4?.aprovado && !!tela.vista
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: codigoNovo
                                objectName: "codigoDoCaixaNovo"
                                rotulo: "Código do caixa novo"
                                dica: "Aparece na tela dele. Ex.: 4F2K-9QXA-7MPC"
                                podeColar: true
                                maiusculas: true
                                maximo: 20
                                Layout.fillWidth: true
                                onConfirmado: nomeNovo.focar()
                            }
                            Campo {
                                id: nomeNovo
                                objectName: "nomeDoCaixaNovo"
                                rotulo: "Nome do caixa novo"
                                dica: "Ex.: Caixa 2"
                                maximo: 30
                                Layout.fillWidth: true
                                onConfirmado: tela.gerarConvite()
                            }
                        }
                        Linha {
                            Layout.fillWidth: true
                            visible: !!faixaSeguranca.p4?.aprovado && !!tela.vista
                            spacing: Tema.e3
                            Botao {
                                text: "Gerar convite"
                                onClicked: tela.gerarConvite()
                            }
                            // C2R2-1: o caixa retirado não fica sabendo (os outros recusam a
                            // conexão dele: a troca mostra a recusa); o gerente gera a identidade nova.
                            Botao {
                                // T023 (parecer 109, B-2): na Beta não há caixa "raiz"; a condição dela saiu.
                                visible: !!faixaSeguranca.p4
                                text: "Este caixa foi retirado da loja?"
                                tipo: "discreto"
                                onClicked: tela.gerarIdentidadeNova(true)
                            }
                            Botao {
                                visible: !!faixaSeguranca.p4 && faixaSeguranca.p4.convitesAtivos > 0
                                text: "Convites ativos (" + (faixaSeguranca.p4 ? faixaSeguranca.p4.convitesAtivos : 0) + ")"
                                tipo: "secundario"
                                onClicked: tela.verConvites()
                            }
                        }
                        // O convite que acabou de ser gerado: o texto (com Copiar), o QR e a validade.
                        SuperficieCartao {
                            visible: !!tela.conviteGerado && !!tela.vista
                            Layout.fillWidth: true
                            color: Tema.cartaoDestaque
                            radius: Tema.raioCampo
                            implicitHeight: conteudoConvite.implicitHeight + Tema.e5
                            Linha {
                                id: conteudoConvite
                                x: Tema.e5 / 2
                                y: Tema.e5 / 2
                                width: parent.width - Tema.e5
                                spacing: Tema.e4
                                ColumnLayout {
                                    spacing: Tema.e2
                                    Layout.fillWidth: true
                                    Campo {
                                        objectName: "conviteGerado"
                                        rotulo: "Convite para " + (tela.conviteGerado ? tela.conviteGerado.nome : "")
                                        texto: tela.conviteGerado ? tela.conviteGerado.convite : ""
                                        somenteLeitura: true
                                        tamanhoFonte: 20
                                        altura: 46
                                        Layout.fillWidth: true
                                    }
                                    Nota {
                                        text: tela.conviteGerado
                                              ? "Vale até " + tela.conviteGerado.expiraEmTexto + " (10 minutos) e uma vez só. No caixa novo: "
                                                + "Juntar este caixa › digite o convite (ou leia o QR com o celular)."
                                                + (tela.conviteGerado.endereco ? " Se ele não achar este caixa sozinho, digite lá o endereço "
                                                                                 + tela.conviteGerado.endereco.split(":")[0] + "." : "")
                                              : ""
                                        font.pixelSize: Tema.letra.selo.pixelSize
                                        Layout.fillWidth: true
                                    }
                                    Botao {
                                        text: "Anular este convite"
                                        tipo: "secundario"
                                        onClicked: tela.cancelarConvite(tela.conviteGerado.id)
                                    }
                                }
                                Image {
                                    // C2R2-8: o nome só quando a imagem carregou (o plugin SVG do Qt existe).
                                    objectName: status === Image.Ready ? "qrDoConvite" : "qrDoConviteSemImagem"
                                    source: tela.conviteGerado ? tela.conviteGerado.qr : ""
                                    sourceSize.width: Tema.medida.janelinhaLista / 4
                                    sourceSize.height: Tema.medida.janelinhaLista / 4
                                    Layout.preferredWidth: Tema.medida.janelinhaLista / 4
                                    Layout.preferredHeight: Tema.medida.janelinhaLista / 4
                                    Layout.alignment: Qt.AlignTop
                                    fillMode: Image.PreserveAspectFit
                                    smooth: false
                                }
                            }
                        }
                        // Os convites ativos (vistos com a senha do gerente), com Cancelar.
                        Repeater {
                            model: tela.vista && tela.convitesVistos ? tela.convitesAtivos : []
                            delegate: Rectangle {
                                id: linhaConvite
                                required property var modelData
                                required property int index
                                Layout.fillWidth: true
                                readonly property bool par: (index + 1) % 2 === 0
                                color: Tema.faixa(linhaConvite.par)
                                palette.window: Tema.superficie(color)
                                radius: Tema.raioCampo
                                implicitHeight: conteudoLinhaConvite.implicitHeight + Tema.e5 / 2
                                RowLayout {
                                    id: conteudoLinhaConvite
                                    x: Tema.e5 / 2
                                    y: Tema.e5 / 4
                                    width: linhaConvite.width - Tema.e5
                                    spacing: Tema.e2
                                    Text {
                                        text: linhaConvite.modelData.nome + " · código " + linhaConvite.modelData.codigoPedido
                                              + " · vale até " + linhaConvite.modelData.expiraEmTexto + " · gerado por " + linhaConvite.modelData.gerente
                                        textFormat: Text.PlainText
                                        color: Tema.tintaDaFaixa(linhaConvite.par)
                                        font.family: Tema.texto
                                        font.pixelSize: Tema.letra.apoio.pixelSize
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                    Botao {
                                        text: "Anular"
                                        tipo: "discreto"
                                        onClicked: tela.cancelarConvite(linhaConvite.modelData.id)
                                    }
                                }
                            }
                        }

                        // Caixa ainda não aprovado: o código dele e o convite que o gerente gerou.
                        ColumnLayout {
                            visible: !!faixaSeguranca.p4 && !faixaSeguranca.p4.aprovado
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                objectName: "codigoDesteCaixa"
                                visible: tela.codigoDesteCaixa !== ""
                                rotulo: "Código deste caixa (mostre ao gerente)"
                                texto: tela.codigoDesteCaixa
                                somenteLeitura: true
                                tamanhoFonte: 20
                                altura: 46
                                Layout.fillWidth: true
                            }
                            Botao {
                                visible: tela.codigoDesteCaixa === "" && !(faixaSeguranca.p4 && faixaSeguranca.p4.retirado)
                                text: "Mostrar o código deste caixa"
                                tipo: "secundario"
                                onClicked: tela.mostrarCodigoDesteCaixa()
                            }
                        }
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            visible: tela.identidadeIlegivel !== ""
                            text: "A identidade deste computador não abriu: " + tela.identidadeIlegivel
                                  + " Se o cofre de senhas voltar, tente de novo; se não voltar, gere uma identidade nova."
                            color: Tema.vermelho
                            Layout.fillWidth: true
                        }
                        Botao {
                            visible: tela.identidadeIlegivel !== "" || (!!faixaSeguranca.p4 && faixaSeguranca.p4.retirado)
                            text: "Gerar identidade nova"
                            tipo: "secundario"
                            onClicked: tela.gerarIdentidadeNova()
                        }
                        ColumnLayout {
                            visible: !!faixaSeguranca.p4 && !faixaSeguranca.p4.aprovado
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: conviteRecebido
                                objectName: "conviteRecebido"
                                rotulo: "Convite (aparece na tela do gerente)"
                                dica: "Ex.: ABCDE-FGHJK-LMNPQ-RSTUV-WXYZ2-3"
                                podeColar: true
                                camera: true
                                maximo: 400
                                Layout.fillWidth: true
                                onConfirmado: tela.usarConvite()
                            }
                            Campo {
                                id: enderecoDaLoja
                                rotulo: "Endereço do caixa do gerente (só se não achar sozinho)"
                                dica: "Ex.: 192.168.0.12"
                                maximo: 300
                                Layout.fillWidth: true
                                onConfirmado: tela.usarConvite()
                            }
                        }
                        Botao {
                            visible: !!faixaSeguranca.p4 && !faixaSeguranca.p4.aprovado
                            text: "Usar o convite"
                            onClicked: tela.usarConvite()
                        }
                        // 010 (T009, P2; G1, H1, I3): sem outro computador da loja autorizado para gerar um convite (por
                        // exemplo, depois de restaurar a cópia de segurança num computador novo), o gerente aprova este
                        // mesmo, com a senha dele.
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            visible: botaoAprovarEste.visible
                            text: "Nenhum outro computador da loja funcionando para gerar o convite? O gerente pode aprovar "
                                  + "este mesmo computador com a senha dele. Só dá certo quando nenhum outro computador da "
                                  + "loja está aprovado."
                            Layout.fillWidth: true
                        }
                        Botao {
                            id: botaoAprovarEste
                            objectName: "aprovarEsteComputador"
                            visible: !!faixaSeguranca.p4 && faixaSeguranca.p4.temRaiz && !faixaSeguranca.p4.aprovado
                                     && !faixaSeguranca.p4.retirado
                            text: "Aprovar este mesmo computador"
                            tipo: "secundario"
                            onClicked: tela.aprovarEsteComputador()
                        }

                    }
                }

                // ---- 010 (T009, P3; H6, I12): retirar de uma vez tudo o que um gerente aprovou (a senha dele vazou) ----
                Faixa {
                    objectName: "faixaRetirarDoGerente"
                    visible: tela.secao === "caixas" && tela.vista === "Computadores aprovados"
                    titulo: "Computadores aprovados por gerente"
                    subtitulo: "se a senha de um gerente vazou, retire de uma vez os computadores que ele aprovou"
                    Layout.fillWidth: true
                    Repeater {
                        model: tela.gerentesQueAprovaram
                        delegate: LinhaBase {
                            id: linhaGerente
                            required property var modelData
                            required property int index
                            ordemDaLinha: index
                            nomeDaLinha: resumoGerente.text
                            recebeTrave: false
                            Layout.fillWidth: true
                            Nota {
                                id: resumoGerente
                                text: linhaGerente.modelData.nome + ": " + linhaGerente.modelData.retiraveis
                                      + (linhaGerente.modelData.retiraveis === 1 ? " computador aprovado"
                                                                                : " computadores aprovados")
                                      + " (fora este)"
                                Layout.fillWidth: true
                            }
                            Botao {
                                objectName: "retirarDoGerente"
                                text: "Retirar todos"
                                tipo: "secundario"
                                onClicked: tela.retirarAprovadosPor(linhaGerente.modelData)
                            }
                        }
                    }
                }

                // ---------------- Caixas da loja: versão de cada um (0.9.15) ----------------
                Faixa {
                    visible: tela.secao === "caixas" && tela.vista === "Versão dos caixas"
                    titulo: "Versão dos caixas"
                    subtitulo: "rascunho de OS novo só quando todos confirmam a versão nos últimos " + tela.prazoCompatibilidade + " dias"
                    Layout.fillWidth: true
                    Repeater {
                        id: versaoDosCaixas
                        model: tela.caixasConhecidos
                        delegate: Rectangle {
                            id: linhaCaixa
                            required property var modelData
                            Layout.fillWidth: true
                            required property int index
                            // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                            readonly property bool par: (index + 1) % 2 === 0
                            color: Tema.faixa(linhaCaixa.par)
                            palette.window: Tema.superficie(color)
                            radius: Tema.raioCampo
                            implicitHeight: conteudoDaFaixa3.implicitHeight + Tema.e5 / 2
                            implicitWidth: conteudoDaFaixa3.implicitWidth + Tema.e5
                            RowLayout {
                                id: conteudoDaFaixa3
                                x: Tema.e5 / 2
                                y: Tema.e5 / 4
                                width: linhaCaixa.width - Tema.e5
                                spacing: Tema.e2
                                Rectangle {
                                    Layout.preferredWidth: Tema.e5 / 2
                                    Layout.preferredHeight: Tema.e5 / 2
                                    Layout.alignment: Qt.AlignVCenter
                                    radius: width / 2
                                    color: linhaCaixa.modelData.situacao === "compativel" ? Tema.verdeEscuroDaFaixa(linhaCaixa.par)
                                           : linhaCaixa.modelData.situacao === "retirado" ? Tema.apagadoDaFaixa(linhaCaixa.par) : Tema.vermelhoDaFaixa(linhaCaixa.par)
                                }
                                ColumnLayout {
                                    spacing: 0
                                    Layout.fillWidth: true
                                    Text {
                                        text: linhaCaixa.modelData.nome
                                        textFormat: Text.PlainText
                                        color: Tema.tintaDaFaixa(linhaCaixa.par)
                                        font.family: Tema.texto
                                        font.weight: Font.DemiBold
                                        font.pixelSize: Tema.letra.corpo.pixelSize
                                        Layout.fillWidth: true
                                    }
                                    Text {
                                        readonly property bool ehAviso: true
                                        ProtecaoAviso { visible: !!linhaCaixa.modelData.bloqueia }
                                        text: linhaCaixa.modelData.texto
                                              + (linhaCaixa.modelData.compativelEmTexto ? " Última confirmação: " + linhaCaixa.modelData.compativelEmTexto + "." : "")
                                              + (linhaCaixa.modelData.naoEnviadas > 0 ? " A troca de dados com ele parou: " + linhaCaixa.modelData.naoEnviadas
                                                 + " alteração(ões) esperam a atualização dele." : "")
                                              // T022 (P7, emenda do 87): na Beta a retirada assinada não traz o motivo do
                                              // bloqueio antigo; sem ele, nada de " Motivo: ." vazio.
                                              + (linhaCaixa.modelData.situacao === "retirado" && linhaCaixa.modelData.retiradoMotivo ? " Motivo: " + linhaCaixa.modelData.retiradoMotivo
                                                 + (linhaCaixa.modelData.retiradoPor ? " (" + linhaCaixa.modelData.retiradoPor + ")" : "") + "." : "")
                                              + (linhaCaixa.modelData.retiradoPelaChave ? " Foi retirado por um gerente. Para voltar, só com uma aprovação nova de um gerente." : "")
                                        textFormat: Text.PlainText
                                        color: linhaCaixa.modelData.bloqueia ? Tema.vermelhoDaFaixa(linhaCaixa.par) : Tema.tintaSuaveDaFaixa(linhaCaixa.par)
                                        font.family: Tema.texto
                                        font.pixelSize: Tema.letra.selo.pixelSize
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                    // 017 (T009): neste caixa, quem já saiu da loja ainda entraria.
                                    Text {
                                        readonly property bool ehAviso: true
                                        ProtecaoAviso {}
                                        objectName: "avisoSaidas"
                                        visible: text !== ""
                                        text: linhaCaixa.modelData.avisoSaidas || ""
                                        textFormat: Text.PlainText
                                        color: Tema.vermelhoDaFaixa(linhaCaixa.par)
                                        font.family: Tema.texto
                                        font.pixelSize: Tema.letra.selo.pixelSize
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                    // C2R2-5: duas identidades aprovadas (o registro ambíguo não troca dados).
                                    Text {
                                        readonly property bool ehAviso: true
                                        ProtecaoAviso {}
                                        visible: (linhaCaixa.modelData.identidades || []).length > 1
                                        text: "Este caixa tem duas identidades aprovadas (aprovações feitas ao mesmo tempo em caixas "
                                              + "diferentes) e não troca dados até sobrar uma. Confira no próprio caixa o código dele "
                                              + "(Configurações › Simultaneidade › Caixas) e retire a outra."
                                        textFormat: Text.PlainText
                                        color: Tema.vermelhoDaFaixa(linhaCaixa.par)
                                        font.family: Tema.texto
                                        font.pixelSize: Tema.letra.selo.pixelSize
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                    Flow {
                                        visible: (linhaCaixa.modelData.identidades || []).length > 1
                                        spacing: Tema.e2
                                        Layout.fillWidth: true
                                        Repeater {
                                            model: linhaCaixa.modelData.identidades || []
                                            delegate: Botao {
                                                required property var modelData
                                                text: "Retirar a identidade " + modelData.codigo
                                                tipo: "discreto"
                                                onClicked: tela.retirarIdentidade(linhaCaixa.modelData, modelData)
                                            }
                                        }
                                    }
                                }
                                Botao {
                                    visible: linhaCaixa.modelData.situacao !== "retirado"
                                    text: "Retirar da loja"
                                    tipo: "discreto"
                                    onClicked: tela.retirarCaixa(linhaCaixa.modelData)
                                }
                            }
                        }
                    }
                }

                // ---------------- Caixas da loja: pendências da troca (0.9.15) ----------------
                Faixa {
                    visible: tela.secao === "caixas" && tela.vista === "Pendências da troca de dados"
                    titulo: "Pendências da troca de dados"
                    subtitulo: "alterações guardadas, ainda sem aplicar"
                    corTitulo: Tema.azulEscuro
                    Layout.fillWidth: true
                    Nota {
                        visible: !tela.verSimultaneidade
                        text: "Só o gerente vê as pendências."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    Botao {
                        visible: !tela.verSimultaneidade
                        text: "Ver pendências"
                        tipo: "secundario"
                        onClicked: ServicosDaTela.comGerente("simultaneidade", () => {
                            tela.verSimultaneidade = true
                            tela.carregarCaixas()
                        })
                    }
                    Nota {
                        visible: tela.verSimultaneidade && tela.pendencias.length === 0
                        text: "Nenhuma pendência: tudo o que chegou dos outros caixas foi aplicado."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    Repeater {
                        id: listaPendencias
                        model: tela.verSimultaneidade ? tela.pendencias : []
                        delegate: Rectangle {
                            id: linhaPend
                            required property var modelData
                            Layout.fillWidth: true
                            required property int index
                            // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                            readonly property bool par: (index + 1) % 2 === 0
                            color: Tema.faixa(linhaPend.par)
                            palette.window: Tema.superficie(color)
                            radius: Tema.raioCampo
                            implicitHeight: conteudoDaFaixa4.implicitHeight + Tema.e5 / 2
                            implicitWidth: conteudoDaFaixa4.implicitWidth + Tema.e5
                            RowLayout {
                                id: conteudoDaFaixa4
                                x: Tema.e5 / 2
                                y: Tema.e5 / 4
                                width: linhaPend.width - Tema.e5
                                spacing: Tema.e2
                                Text {
                                    // H10 (7.2): os dados vão escapados (o texto é formatado).
                                    text: "<b>" + Tema.escapar(linhaPend.modelData.textoMotivo) + "</b> · " + Tema.escapar(linhaPend.modelData.oQue) + " · "
                                          + (linhaPend.modelData.lado === "nao_enviada" ? "não vai para " : "veio de ") + Tema.escapar(linhaPend.modelData.caixa)
                                          + (linhaPend.modelData.detalhe ? " · " + Tema.escapar(linhaPend.modelData.detalhe) : "")
                                          + (linhaPend.modelData.ultimoErro ? " · " + Tema.escapar(linhaPend.modelData.ultimoErro) : "")
                                          + (linhaPend.modelData.estado === "arquivada_manual"
                                             ? " · arquivada por " + Tema.escapar(linhaPend.modelData.arquivadaPor) + ": " + Tema.escapar(linhaPend.modelData.arquivadaMotivo) : "")
                                    textFormat: Text.StyledText
                                    color: linhaPend.modelData.estado === "arquivada_manual" ? Tema.tintaSuaveDaFaixa(linhaPend.par) : Tema.tintaDaFaixa(linhaPend.par)
                                    font.family: Tema.texto
                                    font.pixelSize: Tema.letra.selo.pixelSize
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                                Botao {
                                    visible: linhaPend.modelData.podeArquivar
                                    text: "Arquivar"
                                    tipo: "discreto"
                                    onClicked: tela.arquivarPendencia(linhaPend.modelData)
                                }
                            }
                        }
                    }
                    Botao {
                        visible: tela.verSimultaneidade && tela.pendencias.some(p => p.estado === "pendente" && p.lado === "recebida")
                        text: "Tentar aplicar de novo"
                        tipo: "secundario"
                        onClicked: tela.reaplicarPendencias()
                    }
                }

                // ---------------- Gerente ----------------
                ColunasConfig {
                    visible: tela.secao === "gerente"
                    ColumnLayout {
                        Layout.alignment: Qt.AlignTop
                        Layout.fillWidth: true
                        Layout.preferredWidth: 2
                        spacing: Tema.medida.entreCartoes
                        Faixa {
                            objectName: "quemGerencia"
                            visible: tela.secao === "gerente"
                            titulo: "Quem é gerente"
                            subtitulo: "os outros usuários são caixa"
                            Layout.fillWidth: true
                            LinkAcao {
                                text: "Usuários"
                                onClicked: ServicosDaTela.abrir("TelaUsuarios")
                            }
                            Repeater {
                                model: tela.gerente ? tela.gerente.usuarios : []
                                delegate: Marcar {
                                    required property var modelData
                                    required property int index
                                    text: modelData.nome
                                    checked: modelData.gerente
                                    // 010 (T018; B-8): um gerente da Beta (com conta) não sai do cargo por aqui.
                                    enabled: !modelData.travado
                                    onToggled: {
                                        tela.gerente.usuarios[index].gerente = checked
                                        tela.conferirAlteracao()
                                    }
                                }
                            }
                            Nota {
                                readonly property bool ehAviso: true
                                ProtecaoAviso {}
                                objectName: "notaGerentesTravados"
                                visible: !!(tela.gerente && tela.gerente.usuarios.some(u => u.travado))
                                text: "Quem tem conta de gerente não sai do cargo por aqui. Em Usuários, outro gerente pode escolher “Passar para caixa”. Para sair do cargo por conta própria, use “Minha conta” na aba Loja."
                                font.pixelSize: Tema.letra.apoio.pixelSize
                                Layout.fillWidth: true
                            }
                            Nota {
                                text: "A loja precisa de pelo menos um gerente. Quando o caixa precisar de algo do gerente, o gerente digita a senha na hora, sem trocar de usuário."
                                font.pixelSize: Tema.letra.apoio.pixelSize
                                Layout.fillWidth: true
                            }
                        }
                        Faixa {
                            visible: tela.secao === "gerente" && !!tela.estadoLoja.usuario?.gerente
                            titulo: "Senha do gerente"
                            corTitulo: Tema.verdeEscuro
                            Layout.fillWidth: true
                            Nota {
                                text: "Cada gerente troca a própria senha em “Minha senha”. A senha de gerente precisa ter pelo menos 4 caracteres. Recomendamos uma frase curta: ela protege a loja e as cópias de segurança."
                                font.pixelSize: Tema.letra.apoio.pixelSize
                                Layout.fillWidth: true
                            }
                            Botao {
                                text: "Trocar minha senha"
                                tipo: "secundario"
                                onClicked: {
                                    tela.secao = "loja"
                                    atual.focar()
                                }
                            }
                        }
                    }
                    Faixa {
                        objectName: "soGerente"
                        Layout.alignment: Qt.AlignTop
                        Layout.preferredWidth: 3
                        visible: tela.secao === "gerente"
                        titulo: "Só o gerente pode"
                        subtitulo: "desmarque o que o caixa também pode fazer"
                        Layout.fillWidth: true
                        Repeater {
                            model: tela.gerente ? tela.gerente.acoes : []
                            delegate: Marcar {
                                required property var modelData
                                required property int index
                                text: modelData.nome
                                checked: modelData.soGerente
                                onToggled: {
                                    tela.gerente.acoes[index].soGerente = checked
                                    tela.conferirAlteracao()
                                }
                            }
                        }
                    }
                }

                // ---------------- Simultaneidade › Histórico (0.9.15) ----------------
                Faixa {
                    visible: tela.secao === "historico" && !tela.vista
                    objectName: "trocaHistorico"
                    titulo: "Troca de dados"
                    subtitulo: "como foi a última troca com cada caixa"
                    corTitulo: Tema.verdeEscuro
                    Layout.fillWidth: true
                    Nota {
                        visible: !!tela.historicoTroca && tela.historicoTroca.caixas.length === 0
                        text: "Este computador ainda não trocou dados com nenhum outro caixa."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        visible: !!tela.historicoTroca?.caixas.length
                        CabecalhoLista {
                            Layout.fillWidth: true
                            colunasDaLista: [{titulo: "Caixa"}, {titulo: "Última troca"}, {titulo: "Visto na rede"}, {titulo: "Situação"}]
                        }
                        Repeater {
                            model: tela.historicoTroca ? tela.historicoTroca.caixas : []
                            delegate: LinhaBase {
                                id: linhaTroca
                                required property var modelData
                                required property int index
                                Layout.fillWidth: true
                                ordemDaLinha: index
                                recebeTrave: false
                                nomeDaLinha: nomeCaixa.text + ", " + resultadoTroca.text
                                Linha {
                                    Layout.fillWidth: true
                                    spacing: Tema.medida.vaoLinha
                                    Celula {
                                        id: nomeCaixa
                                        text: linhaTroca.modelData.nome + (linhaTroca.modelData.situacao === "retirado" ? " (retirado da loja)" : "")
                                    }
                                    Celula { text: (Tema.fino ? "Última troca: " : "") + (linhaTroca.modelData.sincronizadoEm || "nunca") }
                                    Celula { text: (Tema.fino ? "Visto na rede: " : "") + (linhaTroca.modelData.vistoEm || "nunca") }
                                    Celula {
                                        id: resultadoTroca
                                        readonly property bool ehAviso: true
                                        ProtecaoAviso { visible: !!linhaTroca.modelData.erro }
                                        text: linhaTroca.modelData.erro ? "Último erro: " + linhaTroca.modelData.erro
                                              : linhaTroca.modelData.situacao === "retirado" ? "Retirado"
                                              : linhaTroca.modelData.sincronizadoEm ? "Troca registrada" : "Sem troca"
                                        color: linhaTroca.modelData.erro ? Tema.vermelho : Tema.tinta
                                    }
                                }
                            }
                        }
                    }
                    LinkAcao {
                        id: encerradas
                        text: "Pendências encerradas"
                        onClicked: tela.abrirVista(text, encerradas)
                    }
                }
                Faixa {
                    visible: tela.secao === "historico" && tela.vista === "Pendências encerradas"
                    objectName: "encerradasHistorico"
                    titulo: "Pendências encerradas"
                    Layout.fillWidth: true
                    Nota {
                        visible: !tela.historicoTroca || tela.historicoTroca.encerradas.length === 0
                        text: "Nenhuma pendência da troca de dados foi encerrada ainda. As que estão abertas ficam em Caixas."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    Repeater {
                        model: tela.historicoTroca ? tela.historicoTroca.encerradas : []
                        delegate: Rectangle {
                            id: faixaDaLista9
                            required property var modelData
                            Layout.fillWidth: true
                            required property int index
                            // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                            readonly property bool par: (index + 1) % 2 === 0
                            color: Tema.faixa(faixaDaLista9.par)
                            palette.window: Tema.superficie(color)
                            radius: Tema.raioCampo
                            implicitHeight: conteudoDaFaixa9.implicitHeight + Tema.e5 / 2
                            implicitWidth: conteudoDaFaixa9.implicitWidth + Tema.e5
                            Text {
                                id: conteudoDaFaixa9
                                x: Tema.e5 / 2
                                y: Tema.e5 / 4
                                width: faixaDaLista9.width - Tema.e5
                                // H10 (7.2): os dados vão escapados (o texto é formatado).
                                text: "<b>" + Tema.escapar(modelData.oQue) + "</b> · " + (modelData.lado === "nao_enviada" ? "não ia para " : "veio de ") + Tema.escapar(modelData.caixa)
                                      + " · " + Tema.escapar(modelData.textoMotivo) + " · desde " + Tema.escapar(modelData.criadoEm) + " · "
                                      + (modelData.estado === "arquivada_manual"
                                         ? "arquivada em " + Tema.escapar(modelData.encerradaEm) + " por " + Tema.escapar(modelData.arquivadaPor || "gerente") + ": " + Tema.escapar(modelData.arquivadaMotivo)
                                         : "resolvida em " + Tema.escapar(modelData.encerradaEm))
                                      + (modelData.estado === "resolvida" && modelData.arquivadaMotivo
                                         ? " · arquivada por " + Tema.escapar(modelData.arquivadaPor || "gerente") + ": " + Tema.escapar(modelData.arquivadaMotivo) : "")
                                      + (modelData.tentativas > 0 ? " · " + Tema.escapar(modelData.tentativas) + (modelData.tentativas === 1 ? " tentativa" : " tentativas") : "")
                                textFormat: Text.StyledText
                                color: modelData.estado === "arquivada_manual" ? Tema.tintaSuaveDaFaixa(faixaDaLista9.par) : Tema.tintaDaFaixa(faixaDaLista9.par)
                                font.family: Tema.texto
                                font.pixelSize: Tema.letra.selo.pixelSize
                                wrapMode: Text.WordWrap
                            }
                        }
                    }
                }

                Faixa {
                    visible: tela.secao === "historico" && tela.vista !== "Pendências encerradas"
                    objectName: "auditoriaHistorico"
                    titulo: "Quem fez o quê"
                    subtitulo: "auditoria da loja: os " + tela.auditoria.length + " registros mais recentes"
                    Layout.fillWidth: true
                    botaoDoTitulo: ConsultaComissoes {
                        acao: "historico_comissoes"
                        onAtualizar: {
                            tela.auditoria = []
                            if (tela.secao === "historico") tela.carregarHistorico()
                        }
                    }
                    // O Histórico em dia: o que a loja faz, aqui ou em outro caixa, aparece sem precisar sair e voltar.
                    EmDia {
                        ativo: tela.visible && tela.secao === "historico"
                        comando: "auditoria_listar"
                        acao: "simultaneidade"
                        mostrado: tela.auditoria
                        onMudou: tela.carregarHistorico()
                    }
                    EmDia {
                        ativo: tela.visible && tela.secao === "historico"
                        comando: "troca_historico"
                        acao: "simultaneidade"
                        mostrado: tela.historicoTroca
                        onMudou: tela.carregarHistorico()
                    }
                    // 9b (C8): veio de um conflito em Duplicatas.
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso { visible: !tela.filtroRegistro && tela.avisoHistorico !== '' }
                        // T042: por cima da linha da barra de pesquisa logo abaixo: o halo da barra passa atrás, não por cima.
                        z: 1
                        visible: !!tela.filtroRegistro || tela.avisoHistorico !== ""
                        text: tela.filtroRegistro ? "Só o que aconteceu com este registro (" + tela.filtroRegistro.nome + "), entre os "
                                                    + tela.auditoria.length + " eventos mais recentes."
                                                  : tela.avisoHistorico + (filtroAuditoria.texto.trim() !== ""
                                                        ? "o histórico com o filtro “" + filtroAuditoria.texto.trim() + "”."
                                                        : "todo o histórico.")
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    Botao {
                        visible: !!tela.filtroRegistro
                        text: "Ver tudo"
                        tipo: "discreto"
                        altura: 32
                        onClicked: tela.filtroRegistro = null
                    }
                    Campo {
                        id: filtroAuditoria
                        visible: !tela.filtroRegistro
                        dica: "Filtrar por usuário, caixa ou o que foi feito"
                        icone: "busca"
                        Layout.fillWidth: true
                    }
                    Nota {
                        visible: tela.auditoria.length === 0
                        text: "Nada registrado ainda."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    LinkAcao {
                        id: verAuditoria
                        visible: !tela.vista
                        text: "Ver todo o histórico"
                        onClicked: tela.abrirVista("Quem fez o quê", verAuditoria)
                    }
                    CabecalhoLista {
                        Layout.fillWidth: true
                        visible: !Tema.estreito && tela.auditoria.length > 0
                        colunasDaLista: [{titulo: "Quando", largura: Tema.medida.linhaDupla * 3},
                                         {titulo: "Usuário", largura: Tema.medida.linhaDupla * 2},
                                         {titulo: "Caixa", largura: Tema.medida.linhaDupla * 2},
                                         {titulo: "Ação"}]
                    }
                    LinhasDaPagina {
                        id: linhasDaAuditoria
                        onModeloChanged: Qt.callLater(tela.conferirGruposHistorico)
                        spacing: 0
                        Layout.fillWidth: true
                        modelo: {
                            const g = tela.filtroRegistro
                            if (g)
                                return tela.auditoria.filter(r => r.entidade === g.entidade && r.entidadeId === g.id)
                            const f = filtroAuditoria.texto.trim().toLowerCase()
                            if (!f)
                                return tela.auditoria
                            return tela.auditoria.filter(r => (r.usuario + " " + r.caixa + " " + r.descricao + " " + Tema.detalhesVisiveis(r).join(" ")).toLowerCase().includes(f))
                        }
                        delegate: LinhaBase {
                            id: registro
                            required property var modelData
                            required property int index
                            Layout.fillWidth: true
                            recebeTrave: false
                            ordemDaLinha: (parent?.primeira || 0) + index
                            nomeDaLinha: [dataRegistro.text, autor.text, posto.text, descricao.text, detalhes.text].join(" ")
                            GridLayout {
                                Layout.fillWidth: true
                                rowSpacing: Tema.e1
                                columnSpacing: Tema.medida.vaoLinha
                                columns: Tema.estreito ? 1 : 4
                                // H10. Dados do registro sempre em texto simples.
                                Celula {
                                    id: dataRegistro
                                    text: registro.modelData.quando || ""
                                    Layout.preferredWidth: Tema.medida.linhaDupla * 3
                                    Layout.fillWidth: Tema.estreito
                                }
                                Celula {
                                    id: autor
                                    text: registro.modelData.usuario || "Sistema"
                                    Layout.preferredWidth: Tema.medida.linhaDupla * 2
                                    Layout.fillWidth: Tema.estreito
                                }
                                Celula {
                                    id: posto
                                    text: registro.modelData.caixa || ""
                                    Layout.preferredWidth: Tema.medida.linhaDupla * 2
                                    Layout.fillWidth: Tema.estreito
                                }
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: Tema.e1
                                    Celula { id: descricao; text: registro.modelData.descricao || "" }
                                    Celula {
                                        id: detalhes
                                        visible: text !== ""
                                        text: Tema.detalhesVisiveis(registro.modelData).join(" · ")
                                        color: registro.corDoApoio
                                        font: Tema.letra.apoio
                                    }
                                }
                            }
                        }
                    }
                }

                // ---------------- Backup ----------------
                Loader {
                    id: parteBackup
                    // Só com a consulta do Backup liberada: aberta direto aqui
                    // (pela faixa do modo seguro ou por uma notificação), a
                    // parte não carrega antes da senha (antes, o caixa via um
                    // "Só o gerente pode" por trás do pedido da senha).
                    active: (tela.verBackup && tela.secao === "backup") || tela.manterBackup
                    visible: active && tela.verBackup && tela.secao === "backup"
                    Layout.fillWidth: true
                    sourceComponent: SecaoBackup { width: corpo.width }
                    onLoaded: {
                        item.modoSeguro = Qt.binding(() => !!tela.estadoLoja.modoSeguro)
                        item.comGuia = Qt.binding(() => tela.guia?.id === "modo.seguro" && esperaDaGuia.ativa)
                        item.passoMudou.connect(() => {
                            if (item?.comGuia && tela.secao === "backup")
                                tela.mostrarCampoDaGuia()
                        })
                        item.telaAlterada = Qt.binding(() => tela.alterado)
                    }
                }

                // ---------------- Aparência (P6 / MG-D1) ----------------
                Faixa {
                    visible: tela.secao === "aparencia"
                    objectName: "temaConfig"
                    titulo: "Tema"
                    subtitulo: "Neste " + Tema.aparelho
                    Layout.fillWidth: true
                    Aparencia {
                        arrasto: arrastoDaPagina
                        Layout.fillWidth: true
                        onFalhou: mensagem => ServicosDaTela.avisar(mensagem, "erro")
                    }
                    Nota {
                        text: "A escolha vale só para este " + Tema.aparelho + "."
                        Layout.fillWidth: true
                    }
                }
                Faixa {
                    visible: tela.secao === "aparencia"
                    objectName: "movimentoConfig"
                    titulo: "Movimento reduzido"
                    Layout.fillWidth: true
                    Nota {
                        text: "Controla a rolagem guiada e as transições de tela neste " + Tema.aparelho
                              + ". Em movimento reduzido, a tela vai direto ao campo e usa apenas esmaecimento leve."
                        Layout.fillWidth: true
                    }
                    Pilulas {
                        nome: "Movimento da tela"
                        id: pilulasMovimento
                        objectName: "pilulasMovimentoReduzido"
                        pequenas: true
                        modelo: [
                            { id: "sistema", nome: "Seguir o " + Tema.aparelho },
                            { id: "ligado", nome: "Reduzido" },
                            { id: "desligado", nome: "Normal" }
                        ]
                        atual: Tema.modoMovimento
                        onEscolhido: id => tela.escolherMovimento(id)
                    }
                    Nota {
                        text: Tema.movimentoReduzido
                              ? "Ativo agora: movimento reduzido (sem rolagem animada)."
                              : "Ativo agora: movimento normal (rolagem suave)."
                        Layout.fillWidth: true
                    }
                }

                Loader {
                    Layout.fillWidth: true
                    active: tela.secao === "corretor"
                    visible: active
                    source: "SecaoCorretor.qml"
                }

                Loader {
                    Layout.fillWidth: true
                    active: tela.secao === "laya"
                    visible: active
                    source: "SecaoLaya.qml"
                }

                // ---------------- Sobre ----------------
                ColunasConfig {
                    visible: tela.secao === "sobre"
                    Faixa {
                        objectName: "versaoConfig"
                        Layout.preferredWidth: 2
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignTop
                        Image {
                            source: "qrc:/qt/qml/rustinho/icone/" + (Tema.roxo ? "rustinho-grande.png" : "planeta.png")
                            Layout.alignment: Qt.AlignHCenter
                            Layout.preferredWidth: Tema.medida.linha * 2
                            Layout.preferredHeight: Layout.preferredWidth
                            fillMode: Image.PreserveAspectFit
                            mipmap: true
                        }
                        Text {
                            text: "Rustinho"
                            color: Tema.tinta
                            font: Tema.letra.titulo
                            Layout.alignment: Qt.AlignHCenter
                        }
                        Nota {
                            text: (tela.config?.versao || "") + (tela.estadoLoja.etapa ? " · Etapa " + tela.estadoLoja.etapa : "")
                            color: Tema.acao
                            horizontalAlignment: Text.AlignHCenter
                            Layout.fillWidth: true
                        }
                        Nota {
                            text: (tela.config ? tela.config.pecas : 0) + " peças no banco de dados."
                            horizontalAlignment: Text.AlignHCenter
                            Layout.fillWidth: true
                        }
                    }
                    Faixa {
                        objectName: "computadorConfig"
                        titulo: "Este computador"
                        Layout.preferredWidth: 3
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignTop
                        Campo {
                            rotulo: "Pasta dos dados"
                            maximo: Math.max(1, (tela.config?.dados || "").length)
                            texto: tela.config?.dados || ""
                            somenteLeitura: true
                            Layout.fillWidth: true
                        }
                        Campo {
                            rotulo: "Código deste computador"
                            texto: tela.config?.dispositivo || ""
                            somenteLeitura: true
                            Layout.fillWidth: true
                        }
                        Linha {
                            Layout.fillWidth: true
                            Nota {
                                text: tela.estadoLoja.caixa || ""
                                Layout.fillWidth: true
                            }
                            Botao {
                                text: "Abrir a pasta"
                                tipo: "secundario"
                                visible: !!tela.config && tela.config.dados !== ""
                                onClicked: {
                                    const caminho = tela.config.dados
                                    Qt.openUrlExternally(Api.url(Api.pastaDe(caminho)))
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    PerguntaMotivo { id: motivoReferencia; onFeito: tela.recarregarReferencias() }

    // Também na volta de Usuários, aonde a janelinha da saída pode ter levado.
    StackView.onActivated: {
        if (completo && conferirAcesso()) {
            trazerDocumentosDeAgora()
            if (parteComissao.item)
                parteComissao.item.conferirPessoa()
            carregarMinhaSaida()
        }
    }

    Component.onCompleted: {
        geracaoAoAbrir = ServicosDaTela.geracao
        if (semGerente)
            carregarLivres()
        else
            ServicosDaTela.comGerente("configuracoes", iniciar, sair)
    }
    function lerConfiguracoes() {
        if (!conferirAcesso())
            return false
        carregarMudancas()
        verBackup = ServicosDaTela.podeGerente("backup", true)
        verGerente = ServicosDaTela.podeGerente("gerente", true)
        verSimultaneidade = ServicosDaTela.podeGerente("simultaneidade", true)
        if (!carregar()) {
            completo = false
            verBackup = verSimultaneidade = verGerente = false
            if (!semGerente)
                ServicosDaTela.voltar()
            return false
        }
        return true
    }
    function iniciar() {
        if (!lerConfiguracoes())
            return
        // Aberta por uma notificação numa parte que só aparece com a senha do
        // gerente: pede a senha ali mesmo, sem trocar de usuário.
        // Desistir da senha aqui volta para a tela de antes (NOTIF-03).
        if (partesSimultaneidade.includes(secao)) {
            const destino = secao
            // A guia do modo seguro já abriu as três consultas. Sair de Backup aqui encerraria a guia.
            if (guia?.id !== "modo.seguro" || !verBackup)
                secao = "loja"
            // Com guia (caso 6): desistir da senha acaba a guia e volta à
            // origem sem marcar nada; com a senha, a guia destaca na parte.
            if (guia && !ServicosDaTela.podeGerente("simultaneidade", true))
                ServicosDaTela.guiaOrientar("Esta parte das configurações pede a senha do gerente.")
            entrarSimultaneidade(destino, guia ? () => ServicosDaTela.concluirGuia(false) : sairSemGerente,
                                 guia ? () => {
                                     ServicosDaTela.guiaOrientar("")
                                     tela.comecarGuia()
                                 } : () => Qt.callLater(tela.mostrarAlvo))
            return
        } else if (secao === "gerente" || secao === "comissao") {
            const destino = secao
            secao = "loja"
            escolherSecao(destino, destino === "comissao" ? sair : sairSemGerente)
        }
        if (guia)
            comecarGuia()
    }
}
