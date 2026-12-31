import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Conferência do assistente de XML. O Histórico mantém a própria permissão.
FocusScope {
    id: tela
    objectName: "duplicatasXml"
    readonly property string nomeNaNavegacao: "Duplicatas"
    property int geracaoAoAbrir: -1
    property var guia: null
    property string alvo: ""
    property var conflitos: []
    property var codigos: null
    property bool confirmarCaixaNovo: false
    property bool voltando: false
    property var destinoDaJuncao: null

    // A lembrança guarda só as chaves do percurso. As fichas, os valores
    // e as permissões são consultados de novo a cada entrada.
    property bool orientar: !!guia
    // Na lista inteira, só entram no lote as diferenças autorizadas pelo núcleo.
    readonly property var lote: conflitos.filter(c => !c.resolvido && c.podeManterEmLote)
    readonly property var loteCadastros: lote.map(c => c.id)
    property string emFoco: ""
    property var caminho: []
    property var adiante: []
    readonly property var conjuntos: ["repetidos","pessoasRepetidas","juntadas","esperando","pessoasEsperando"]
    readonly property var pendencias: {
        const lista = conflitos.filter(c => !c.resolvido).map(c => ({chave:"c/" + c.id, grupo:"conflito", dado:c}))
        if (guia) return lista.filter(p => p.dado.disputaFornecedor)
        if (!codigos) return lista
        if (codigos.bloqueio) lista.push({chave:"computador",grupo:"bloqueio"})
        for (const grupo of conjuntos) {
            for (const dado of (codigos[grupo] || [])) {
                const ids = (dado.pecas || dado.pessoas || [dado]).map(x => x.id).sort()
                const chave = grupo + "/" + (dado.tipo || "") + "/" + ids.join("/")
                lista.push({chave:chave, grupo:grupo, dado:dado})
            }
        }
        if (codigos.pendentes || codigos.pessoasPendentes) lista.push({chave:"semCodigo",grupo:"semCodigo"})
        return lista
    }
    readonly property var passo: orientar && pendencias.length
                                 ? pendencias.find(p => p.chave === emFoco) || pendencias[0] : null
    readonly property var vista: {
        if (!codigos || !passo) return codigos
        const parte = {bloqueio:passo.grupo === "bloqueio" ? codigos.bloqueio : null,
                       pendentes:0, pendentesDeste:0, pessoasPendentes:0}
        if (passo.grupo === "semCodigo") {
            parte.pendentes = codigos.pendentes
            parte.pendentesDeste = codigos.pendentesDeste
            parte.pessoasPendentes = codigos.pessoasPendentes
        }
        for (const nome of conjuntos)
            parte[nome] = nome === passo.grupo ? [passo.dado] : []
        return parte
    }
    LembrancaDaTela {
        id: progresso
        nomeDaTela: tela.guia ? "TelaDuplicatasFornecedor" : "TelaDuplicatas"
        trouxe: tela.alvo !== ""
        retrato: () => ({orientar:tela.orientar, emFoco:tela.emFoco, caminho:tela.caminho.slice(-100)})
        aplicar: e => {
            tela.orientar = !!tela.guia || !!e.orientar
            tela.emFoco = String(e.emFoco || "")
            tela.caminho = Array.isArray(e.caminho) ? e.caminho : []
        }
    }

    function irA(chave) {
        destinoDaJuncao = null
        confirmarCaixaNovo = false
        emFoco = chave
        orientar = !!chave
        progresso.agora()
        if (guia) { mostrarCampoDaGuia(); return }
        if (orientar) Qt.callLater(realcar)
    }
    function realcar() {
        if (!visible || !passo || !ServicosDaTela.disponivel || alvo || guia) return
        esperaDoAlvo.tentativas = 0
        esperaDoAlvo.alturaAntes = -1
        esperaDoAlvo.restart()
    }
    function linhaDoPasso() {
        if (!passo) return null
        const linha = passo.grupo === "conflito" ? listaConflitos.itemAt(0)
                    : passo.grupo === "repetidos" ? listaRepetidos.itemAt(0)
                    : passo.grupo === "pessoasRepetidas" ? listaPessoas.itemAt(0)
                    : passo.grupo === "juntadas" ? listaJuntadas.primeiraLinha
                    : passo.grupo === "esperando" ? itensEsperando.itemAt(0)
                    : passo.grupo === "pessoasEsperando" ? pessoasEsperando.itemAt(0)
                    : passo.grupo === "semCodigo" && atribuirCodigos.visible ? atribuirCodigos : faixaCodigos
        return linha && (linha.botoesDaDiferenca || linha)
    }
    function pilhaOcupada() { return StackView.view && StackView.view.busy }
    function avancar() {
        if (!passo || pendencias.length < 2) return
        const pos = pendencias.findIndex(p => p.chave === passo.chave)
        caminho = caminho.concat([passo.chave]).slice(-100)
        irA(pendencias[(pos + 1) % pendencias.length].chave)
    }
    function anterior() {
        const volta = caminho.filter(k => pendencias.some(p => p.chave === k))
        caminho = volta.slice(0,-1)
        if (volta.length) irA(volta[volta.length-1])
    }
    function alinhar() {
        if (!orientar) return
        const ordem = pendencias.map(p => p.chave)
        if (!ordem.length) { caminho = []; adiante = []; emFoco = ""; return }
        caminho = caminho.filter(k => ordem.includes(k))
        const chave = ordem.includes(emFoco) ? emFoco : adiante.find(k => ordem.includes(k)) || ordem[0]
        const i = ordem.indexOf(chave)
        adiante = ordem.slice(i+1).concat(ordem.slice(0,i))
        irA(chave)
    }
    onPendenciasChanged: if (progresso.lida && orientar) Qt.callLater(alinhar)
    onEmFocoChanged: {
        const ordem = pendencias.map(p => p.chave)
        const i = ordem.indexOf(emFoco)
        adiante = ordem.slice(i+1).concat(ordem.slice(0,i))
    }

    function rotulo(p) { return p.nome + (p.variacao ? " · " + p.variacao : "") }

    function verHistoricoDe(c) {
        alvo = "conflito:" + c.id
        ServicosDaTela.abrir("TelaConfiguracoes", {secao: "historico",
            registroAoAbrir: {registroId:c.registroId, tabela:c.tabela, oQue:c.oQue}})
    }

    function aoEsc() {
        if (destinoDaJuncao) destinoDaJuncao = null
        else if (confirmarCaixaNovo) confirmarCaixaNovo = false
        else {
            esperaDoAlvo.stop()
            esperaDaGuia.stop()
            if (guia) ServicosDaTela.concluirGuia(false)
            else ServicosDaTela.voltar()
        }
    }

    function disputaDaGuia() {
        if (passo) return listaConflitos.itemAt(0)
        const i = conflitos.findIndex(c => !c.resolvido && c.disputaFornecedor)
        return (i >= 0 ? listaConflitos.itemAt(i) : null) || faixaDiferencas
    }

    function mostrarCampoDaGuia() {
        if (!guia) return
        esperaDaGuia.tentativas = 0
        esperaDaGuia.alturaAntes = -1
        esperaDaGuia.restart()
    }

    Timer {
        id: esperaDaGuia
        interval: 35
        repeat: true
        property int tentativas: 0
        property real alturaAntes: -1
        onTriggered: {
            if (!tela.guia || !tela.visible || !ServicosDaTela.disponivel) { stop(); return }
            const linha = tela.disputaDaGuia()
            const assentou = rolagem.contentHeight > 0 && rolagem.contentHeight === alturaAntes
            alturaAntes = rolagem.contentHeight
            if ((linha && linha.height > 0 && assentou) || ++tentativas >= 25) {
                stop()
                if (linha)
                    ServicosDaTela.guiaDestacar(linha, rolagem, null, [linha.botoesDaDiferenca || linha])
            }
        }
    }

    function seguirGuiaDaDisputa() {
        if (!guia || guia.id !== "pecas.disputa") return
        const r = Api.chamar("requisito_conferir", {id:guia.id})
        if (r.ok && r.dados.satisfeito)
            Qt.callLater(() => { if (guia) ServicosDaTela.concluirGuia(true) })
        else
            mostrarCampoDaGuia()
    }

    function linhaDoAlvo() {
        const sep = alvo.indexOf(":")
        if (sep < 0)
            return null
        const tipo = alvo.slice(0, sep), valor = alvo.slice(sep + 1)
        const procurarCodigo = codigos => {
            for (let i = 0; i < listaRepetidos.count; i++) {
                const l = listaRepetidos.itemAt(i)
                if (l && codigos.some(c => c !== "" && (c === l.modelData.codigo || l.modelData.pecas.some(p => p.codigo === c))))
                    return l
            }
            return null
        }
        const procurar = (rep, chave) => {
            for (let i = 0; rep && i < rep.count; i++) {
                const l = rep.itemAt(i)
                if (l && chave(l.modelData) === valor)
                    return l
            }
            return null
        }
        const busca = ({
            grupo: () => {
                if (valor === "diferencas") return faixaDiferencas
                if (valor === "identificar") return bloqueioCaixa.visible ? bloqueioCaixa : faixaCodigos
                if (valor === "juntadas") return listaJuntadas.primeiraLinha || faixaCodigos
                if (valor === "pendentes")
                    return (atribuirCodigos.visible && atribuirCodigos) || itensEsperando.itemAt(0)
                           || pessoasEsperando.itemAt(0) || faixaCodigos
                return listaRepetidos.itemAt(0) || listaPessoas.itemAt(0) || faixaCodigos
            },
            conflito: () => procurar(listaConflitos, m => String(m.id)),
            // "tipo|código" (a notificação) ou "|código|barras" (a etiqueta bloqueada, B-1): o primeiro que bater.
            codigo: () => valor.startsWith("|")
                          ? procurarCodigo(valor.slice(1).split("|"))
                          : procurar(listaRepetidos, m => m.tipo + "|" + m.codigo),
        })[tipo]
        return busca ? busca() : null
    }
    // M-2 da revisão (C8): a parte acabou de trocar e ainda está montando; destacar na hora deixava a linha fora
    // da área visível (a rolagem media posições velhas). Espera a linha existir com tamanho e a altura da rolagem
    // parar de mudar; aí rola até ela e destaca.
    function mostrarAlvo() {
        if (!alvo || guia)
            return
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
            if (!tela.visible || tela.guia || (!tela.alvo && !tela.passo)) { stop(); return }
            if (tela.pilhaOcupada()) return
            const linha = tela.alvo ? tela.linhaDoAlvo() : tela.linhaDoPasso()
            const assentou = rolagem.contentHeight > 0 && rolagem.contentHeight === alturaAntes
            alturaAntes = rolagem.contentHeight
            if ((linha && linha.height > 0 && assentou) || ++tentativas >= 25) {
                stop()
                tela.alvo = ""
                if (linha && ServicosDaTela.disponivel)
                    ServicosDaTela.destacarAlvo(linha, rolagem)
            }
        }
    }

    function carregarDuplicatas() {
        destinoDaJuncao = null
        const k = Api.chamar("conflitos_listar")
        conflitos = k.ok ? k.dados : []
        const c = Api.chamar("codigos_situacao")
        codigos = c.ok ? c.dados : null
        confirmarCaixaNovo = false
    }

    function milhar(n) {
        return Number(n).toLocaleString(Qt.locale("pt_BR"), "f", 0)
    }

    // Códigos das peças e pessoas.
    function comandoCodigos(comando, dados, mensagem) {
        ServicosDaTela.chamarGerente(comando, dados || {}, r => {
            if (!r.ok && comando === "codigos_registrar_caixa_novo" && r.campo === "nome") {
                nomeCaixaNovo.erro = r.erro
                nomeCaixaNovo.focar()
                return
            }
            if (r.ok) {
                codigos = r.dados
                ServicosDaTela.avisar(mensagem, "ok")
            } else {
                ServicosDaTela.avisar(r.erro, "erro")
            }
            confirmarCaixaNovo = false
        })
    }
    readonly property int codigosParaVer: codigos ? codigos.repetidos.length + codigos.juntadas.length + (codigos.bloqueio ? 1 : 0) : 0

    // Uma junção de cada vez. Mesmo código e marca podem indicar variações legítimas.
    function juntarNesta(grupo, k) {
        if (grupo.pecas.length !== 2) return
        const d = grupo.pecas.find(p => p.id !== k.id)
        if (!d) return
        const previa = Api.chamar("produto_juntar_previa", { produtoId:d.id, paraId:k.id })
        if (!previa.ok) {
            carregarDuplicatas()
            ServicosDaTela.avisar(previa.erro, "erro")
            return
        }
        if (previa.dados.paraId !== k.id) {
            carregarDuplicatas()
            ServicosDaTela.avisar("A ficha de destino mudou. Confira novamente antes de juntar.", "erro")
            return
        }
        const diferencas = previa.dados.divergencias
        const dados = {produtoId:d.id, paraId:k.id, confirmaFiscal:diferencas.fiscal, versao:previa.dados.versao}
        ServicosDaTela.confirmar("Juntar em “" + rotulo(k) + "”?",
                         "Fica “" + rotulo(k) + "”, com os dados dela. “" + rotulo(d) + "” sai da busca. "
                         + "A ficha que fica recebe o estoque, os códigos, as aplicações, as encomendas, "
                         + "as compras em rascunho e os orçamentos abertos. Não dá para desfazer.\n\n"
                         + (diferencas.itens.length ? diferencas.itens.join("\n") : "Nenhuma diferença nos campos comparados.")
                         + (diferencas.fiscal ? "\n\nOs dados fiscais são diferentes. Confira os de “" + rotulo(k) + "” antes de juntar." : ""),
                         diferencas.fiscal ? "Conferi os dados fiscais. Juntar" : "Juntar",
                         () => ServicosDaTela.chamarGerente("produto_juntar", dados, r => {
                             carregarDuplicatas()
                             if (!r.ok) {
                                 ServicosDaTela.avisar(r.erro, "erro")
                                 return
                             }
                             seguirGuiaDaDisputa()
                             ServicosDaTela.avisar("Juntadas em “" + rotulo(k) + "”. O que foi feito está no histórico da peça.", "ok")
                         }), "principal")
    }
    // R13: o que chegou depois da junção (de outro caixa, ou deste computador) passa para a peça que ficou.
    function completarJuncao(j) {
        ServicosDaTela.chamarGerente("produto_juntar_completar", { produtoId: j.id }, r => {
            carregarDuplicatas()
            ServicosDaTela.avisar(r.ok ? "Junção concluída. Os dados de “" + j.nome + "” passaram para a peça que ficou." : r.erro, r.ok ? "ok" : "erro")
        })
    }
    // R13: duas peças juntadas uma na outra (caixas sem rede): a escolhida volta e fica com as outras.
    function reativarDoCirculo(j) {
        ServicosDaTela.confirmar("Reativar “" + j.nome + "”?",
                         "Esta é a ficha que vai ficar. Depois, toque em "
                         + "“Completar a junção” na outra ficha para transferir os dados que faltam.", "Reativar",
                         () => ServicosDaTela.chamarGerente("produto_juncao_reativar", { produtoId: j.id }, r => {
                             carregarDuplicatas()
                             ServicosDaTela.avisar(r.ok ? "“" + j.nome + "” está ativa de novo." : r.erro, r.ok ? "ok" : "erro")
                         }), "principal")
    }
    // R13 (definição final 4): a junção em disputa: a pessoa escolhe a peça; o estoque segue a escolha.
    function escolherJuncao(c, o) {
        ServicosDaTela.chamarGerente("produto_juncao_escolher", { produtoId: c.juncao.produtoId, paraId: o.id, versao:c.versao }, r => {
            if (r.ok) {
                conflitos = r.dados
                carregarDuplicatas()
                seguirGuiaDaDisputa()
                ServicosDaTela.avisar("Fica em “" + o.nome + "”. O estoque foi junto.", "ok")
            } else {
                carregarDuplicatas()
                ServicosDaTela.avisar(r.erro, "erro")
            }
        })
    }


    Dialogo {
        id: perguntaDaConsulta
        function encerrar() {
            aoConfirmar = null
            titulo = ""
            mensagem = ""
            close()
        }
    }

    PedirGerente { id: senhaDaEscolha }

    function confirmarEscolha(pedeSenha, comando, dados, depois) {
        if (!pedeSenha) {
            ServicosDaTela.chamarGerente(comando, dados, depois)
            return
        }
        const pedido = Api.comResumo(comando, Api.comChave(dados))
        const mensagem = dados.ids ? "Confirme a escolha para todo o lote." : "Confirme a escolha nesta diferença."
        senhaDaEscolha.paraChamada(comando, pedido, mensagem, () => depois(Api.chamar(comando, pedido)), null)
    }

    function resolverConflito(c, usar, desfazer) {
        const pedido = {id:c.id, usar:usar, versao:c.versao || "", confirmado:usar,
                        desfazer:desfazer ? c.desfazer : ""}
        const gravar = () => confirmarEscolha(c.pedeSenha, "conflito_resolver", pedido, r => {
            if (r.ok) {
                conflitos = r.dados
                ServicosDaTela.avisar(desfazer ? "Mudança desfeita." : usar ? "Cadastro atualizado." : "Ficou como está.", "ok")
                seguirGuiaDaDisputa()
            } else {
                if (r.campo === "versao") {
                    carregarDuplicatas()
                    alvo = "conflito:" + c.id
                    mostrarAlvo()
                }
                ServicosDaTela.avisar(r.erro, "erro")
            }
        })
        if (!usar) {
            if (c.podeManterEmLote === false && !c.disputaFornecedor) {
                perguntaDaConsulta.perguntar("Você conferiu este aviso?",
                    c.oQue + "\n\n" + c.texto + "\n\nO aviso será encerrado nos caixas da loja. Os lançamentos continuam como estão.",
                    "Já conferi", () => { pedido.confirmado = true; gravar() })
            } else gravar()
            return
        }
        const linhas = c.campos.map(x => x.nome + "\nAtual  " + (desfazer ? x.perdeu : x.ficou)
                                        + "\nProposto  " + (desfazer ? x.ficou : x.perdeu))
        perguntaDaConsulta.perguntar(desfazer ? "Desfazer a mudança?" : "Conferir a mudança",
                         c.oQue + "\n\n" + linhas.join("\n\n") + "\n\nA escolha vai para os outros caixas.",
                         desfazer ? "Desfazer mudança" : "Confirmar mudança", gravar)
    }

    function devolverDiferenca(c, forma) {
        const a = c.acertoOrdem
        const efeito = forma.id === "dinheiro" ? " O dinheiro sai da gaveta aberta."
                     : forma.id === "vale" ? " Será criado um vale-troca."
                     : " Faça a devolução pelo Pix ou na maquininha."
        ServicosDaTela.confirmar("Devolver a diferença da ordem nº " + a.numero + "?",
            "R$ " + a.valor + " · " + forma.nome + "." + efeito
            + " O acerto fica na ordem. As vendas e as comissões continuam iguais.",
            "Confirmar devolução", () => ServicosDaTela.chamarGerente("conflito_compensar", {
                id: c.id, operacao: forma.id, versao: a.versao, confirmado: true
            }, r => {
                if (r.ok) {
                    conflitos = r.dados
                    ServicosDaTela.avisar("Devolução registrada na ordem nº " + a.numero + ".", "ok")
                } else {
                    carregarDuplicatas()
                    ServicosDaTela.avisar(r.erro, "erro")
                }
            }))
    }

    function manterEntrada(c, entrada) {
        const acao = c.entradasEstorno.length === 2 ? "Estornar a outra entrada" : "Estornar as outras entradas"
        perguntaDaConsulta.perguntar("O dinheiro entrou em " + entrada.destino + "?",
            "Vamos manter essa entrada e estornar " + entrada.estornar + ". O pagamento continua desfeito.",
            acao, () => ServicosDaTela.chamarGerente("conflito_compensar", {
                id: c.id, operacao: entrada.id, versao: entrada.versao, confirmado: true
            }, r => {
                if (r.ok) {
                    conflitos = r.dados
                    ServicosDaTela.avisar("Entrada conferida. O acerto ficou no histórico.", "ok")
                } else {
                    carregarDuplicatas()
                    ServicosDaTela.avisar(r.erro, "erro")
                }
            }))
    }

    // R15 (R-03, decisão do proprietário de 25/11/2026): a compensação pronta de uma conta paga a mais. A pergunta
    // mostra o que vai ser feito; só o gerente confirma (o núcleo confere).
    function compensarConflito(c) {
        // B1 e B2 da revisão R3: num computador só (o outro mostra "Corrigido" depois da troca), e o núcleo confere
        // que a operação é a mesma que o gerente viu.
        // M2 da revisão R6: no vale não há estorno (a dívida vai para o Receber, ou fica o registro de que a loja assumiu).
        const vale = c.tipo === "vale_a_mais"
        perguntaDaConsulta.perguntar("Fazer a compensação?", c.compensacao + (vale ? ". Fica no histórico." : ". O estorno fica no histórico.")
                         + " Faça num computador só: depois da troca de dados, os outros mostram esta diferença como corrigida.", "Fazer a compensação",
                         () => ServicosDaTela.chamarGerente("conflito_compensar", { id: c.id, operacao: c.compensacaoOperacao, versao:c.versao }, r => {
                             if (r.ok) {
                                 conflitos = r.dados
                                 ServicosDaTela.avisar(vale ? "Compensação feita. Está no histórico (e a dívida, se houver, no Receber do cliente)."
                                                    : "Compensação feita. O estorno está no histórico.", "ok")
                             } else {
                                 carregarDuplicatas()
                                 ServicosDaTela.avisar(r.erro, "erro")
                             }
                         }))
    }


    Component.onCompleted: {
        geracaoAoAbrir = ServicosDaTela.geracao
        carregarDuplicatas()
        if (!alvo) { progresso.ler(); alinhar() }
        if (guia) mostrarCampoDaGuia()
        else mostrarAlvo()
    }
    StackView.onDeactivated: voltando = true
    StackView.onActivated: {
        if (passo) Qt.callLater(realcar)
        if (!voltando) return
        voltando = false
        carregarDuplicatas()
        if (guia) mostrarCampoDaGuia()
        else mostrarAlvo()
    }
    Component.onDestruction: {
        esperaDaGuia.stop()
        esperaDoAlvo.stop()
        if (guia && geracaoAoAbrir === ServicosDaTela.geracao) ServicosDaTela.abandonarGuia(guia)
    }

    property Item atual
    component Cadastro: LinhaBase {
        id: cadastro
        required property var modelData
        required property int index
        objectName: "cadastroDuplicado_" + modelData.id
        nomeDaLinha: modelData.nome
        ordemDaLinha: (parent?.primeira || 0) + index
        Layout.fillWidth: true
        entraNoTab: true
        fundoDaLinha: tela.atual === cadastro ? Tema.selecao : ordemDaLinha % 2 === 1 ? Tema.zebra : Tema.cartao
        onActiveFocusChanged: if (activeFocus) tela.atual = cadastro
        HoverHandler {
            onPointChanged: if (hovered && !rolagem.moving) tela.atual = cadastro
        }
    }
    Rectangle {
        parent: tela.atual
        visible: !!tela.atual
        height: parent ? parent.height : 0
        width: Tema.medida.trave
        color: Tema.acao
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.topMargin: Tema.medida.topo
        anchors.leftMargin: Tema.medida.margem
        anchors.rightMargin: Tema.medida.margem
        spacing: Tema.e3
        Cabecalho {
            Layout.fillWidth: true
            sensivel: true
            sobretitulo: "Assistente de XML"
            titulo: "Duplicatas"
        }
        Linha {
            visible: tela.pendencias.length > 0
            Layout.fillWidth: true
            spacing: Tema.e3
            Botao {
                text: tela.passo ? "Ver lista" : "Conferir uma por vez"
                tipo: tela.passo ? "discreto" : "principal"
                onClicked: {
                    if (tela.passo) tela.irA("")
                    else if (tela.pendencias.length) tela.irA(tela.pendencias[0].chave)
                }
            }
            Botao {
                visible: !!tela.passo && tela.caminho.length > 0
                text: "Anterior"
                tipo: "secundario"
                onClicked: tela.anterior()
            }
            Botao {
                visible: !!tela.passo && tela.pendencias.length > 1
                text: "Pular"
                tipo: "secundario"
                onClicked: tela.avancar()
            }
            Nota {
                text: tela.pendencias.length === 1 ? "1 para conferir" : tela.pendencias.length + " para conferir"
                font.pixelSize: Tema.letra.corpo.pixelSize
            }
        }
        Flickable {
            ArrastoLista {}
            id: rolagem
            objectName: "rolagemDasDuplicatas"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Layout.leftMargin: -Tema.buscaAlcance
            Layout.rightMargin: -Tema.buscaAlcance
            contentHeight: corpo.y + corpo.implicitHeight + Tema.medida.margem
            SeguirFoco { rolagem: rolagem }
            ScrollBar.vertical: ScrollBar {}
            ColumnLayout {
                id: corpo
                width: Math.min(rolagem.width - Tema.buscaAlcance * 2, Tema.medida.ficha)
                x: (rolagem.width - width) / 2
                y: Tema.e2
                spacing: Tema.medida.entreCartoes
                Faixa {
                    id: faixaDiferencas
                    visible: !tela.passo || tela.passo.grupo === "conflito"
                    readonly property bool ehAviso: true
                    ProtecaoAviso { parent: faixaDiferencas.notaDoSubtitulo; visible: tela.conflitos.some(c => !c.resolvido) }
                    titulo: "Diferenças entre caixas"
                    subtitulo: tela.conflitos.filter(c => !c.resolvido).length > 0
                               ? tela.conflitos.filter(c => !c.resolvido).length + " para ver"
                               : "nenhuma para ver"
                    objectName: "diferencasEntreCaixas"
                    Layout.fillWidth: true
                    botaoDoTitulo: ConsultaComissoes {
                        objectName: "consultaComissaoDasDiferencas"
                        acao: "historico_comissoes"
                        proteger: [perguntaDaConsulta, faixaDiferencas]
                        onAtualizar: {
                            perguntaDaConsulta.encerrar()
                            tela.conflitos = []
                            if (tela.visible) tela.carregarDuplicatas()
                        }
                    }
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso { visible: tela.conflitos.some(c => !c.resolvido) }
                        text: "Quando dois caixas mexem no mesmo cadastro antes de trocar os dados, confira as diferenças aqui. "
                              + "Sua escolha vale para os outros caixas também."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    Botao {
                        visible: !tela.passo && tela.loteCadastros.length >= 2 && tela.conflitos.filter(c => !c.resolvido).length >= 3
                        text: "Manter cadastros e resumos (" + tela.loteCadastros.length + ")"
                        tipo: "secundario"
                        onClicked: tela.confirmarEscolha(tela.lote.some(c => c.pedeSenha),
                                "conflitos_manter_todos", {ids:tela.loteCadastros}, r => {
                            if (r.ok) {
                                tela.conflitos = r.dados
                                tela.seguirGuiaDaDisputa()
                                const ficaram = tela.conflitos.filter(c => !c.resolvido).length
                                ServicosDaTela.avisar(ficaram > 0
                                              ? (ficaram === 1 ? "Falta conferir uma diferença." : "Ainda há " + ficaram + " diferenças para conferir.")
                                                + " Abra cada aviso para decidir."
                                              : "Os dados atuais foram mantidos. As outras versões continuam na lista.", "ok")
                            } else {
                                ServicosDaTela.avisar(r.erro, "erro")
                            }
                        })
                    }
                    Repeater {
                        id: listaConflitos
                        model: tela.passo ? (tela.passo.grupo === "conflito" ? [tela.passo.dado] : []) : tela.conflitos
                        delegate: Rectangle {
                            id: faixaDaLista5
                            readonly property Item botoesDaDiferenca: linhaDosBotoes
                            required property int index
                            required property var modelData
                            readonly property int ordemDoCadastro: index
                            color: ordemDoCadastro % 2 === 1 ? Tema.zebra : Tema.cartao
                            palette.window: color
                            radius: Tema.medida.raioCampo
                            Layout.fillWidth: true
                            implicitHeight: colunaConflito.implicitHeight + 2 * Tema.e3
                            ColumnLayout {
                                id: colunaConflito
                                x: Tema.e3
                                y: Tema.e3
                                width: parent.width - 2 * Tema.e3
                                spacing: Tema.e2
                                Linha {
                                    Layout.fillWidth: true
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: Tema.e1
                                        Text {
                                            text: modelData.oQue + " · " + modelData.quando + (modelData.caixa ? " · " + modelData.caixa : "")
                                            textFormat: Text.PlainText
                                            color: Tema.tintaNo(faixaDaLista5.color)
                                            font.family: Tema.texto
                                            font.weight: Font.DemiBold
                                            font.pixelSize: Tema.letra.corpo.pixelSize
                                            wrapMode: Text.WordWrap
                                            Layout.fillWidth: true
                                        }
                                        Text {
                                            text: modelData.texto
                                            textFormat: Text.PlainText
                                            color: Tema.tintaNo(faixaDaLista5.color)
                                            font.family: Tema.texto
                                            font.pixelSize: Tema.letra.apoio.pixelSize
                                            wrapMode: Text.WordWrap
                                            Layout.fillWidth: true
                                        }
                                    }
                                    // 9b (C8): o que aconteceu com este registro (só consulta).
                                    Botao {
                                        text: "Ver no histórico"
                                        tipo: "discreto"
                                        altura: Tema.medida.alvo
                                        onClicked: tela.verHistoricoDe(modelData)
                                    }
                                }
                                ColumnLayout {
                                    visible: !!faixaDaLista5.modelData.campos?.length
                                    Layout.fillWidth: true
                                    spacing: 0
                                    CabecalhoLista {
                                        Layout.fillWidth: true
                                        colunasDaLista: [{titulo: "Campo"},
                                            {titulo: faixaDaLista5.modelData.resolvido ? "Antes" : "Atual"},
                                            {titulo: faixaDaLista5.modelData.resolvido ? "Depois" : "Proposto"}]
                                    }
                                    Repeater {
                                        model: faixaDaLista5.modelData.campos
                                        delegate: LinhaBase {
                                            id: diferenca
                                            required property var modelData
                                            required property int index
                                            objectName: "diferenca_" + index
                                            recebeTrave: false
                                            ordemDaLinha: index
                                            nomeDaLinha: [modelData.nome,modelData.ficou,modelData.perdeu].join(", ")
                                            Layout.fillWidth: true
                                            GridLayout {
                                                columns: Tema.estreito ? 1 : 3
                                                Layout.fillWidth: true
                                                rowSpacing: Tema.e1
                                                columnSpacing: Tema.medida.vaoLinha
                                                Repeater {
                                                    model: [diferenca.modelData.nome,diferenca.modelData.ficou,diferenca.modelData.perdeu]
                                                    delegate: Text {
                                                        required property int index
                                                        required property var modelData
                                                        Layout.fillWidth: true
                                                        Layout.preferredWidth: 1
                                                        textFormat: Text.PlainText
                                                        font: index ? Tema.letra.lista : Tema.letra.rotulo
                                                        wrapMode: Text.Wrap
                                                        color: diferenca.corDoTexto
                                                        text: (Tema.estreito && index ? (faixaDaLista5.modelData.resolvido
                                                              ? ["", "Antes: ", "Depois: "] : ["", "Atual: ", "Proposto: "])[index] : "")
                                                              + modelData
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                Text {
                                    visible: !!modelData.resolvido
                                    text: "Resolvido: " + modelData.resolvido
                                    textFormat: Text.PlainText
                                    color: Tema.verdeEscuro
                                    font.family: Tema.texto
                                    font.pixelSize: Tema.letra.apoio.pixelSize
                                    Layout.fillWidth: true
                                }
                                Botao {
                                    visible: !!modelData.desfazer
                                    text: "Desfazer mudança"
                                    tipo: "secundario"
                                    onClicked: tela.resolverConflito(modelData, true, true)
                                }
                                Text {
                                    // R15: a compensação pronta, à vista antes do clique.
                                    visible: !modelData.resolvido && !!modelData.compensacao
                                    text: "Compensação pronta: " + modelData.compensacao + "."
                                    textFormat: Text.PlainText
                                    color: Tema.tintaNo(faixaDaLista5.color)
                                    font.family: Tema.texto
                                    font.pixelSize: Tema.letra.apoio.pixelSize
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                                Nota {
                                    visible: !modelData.resolvido && !!modelData.acertoOrdem
                                    Layout.fillWidth: true
                                    text: "Como devolver a diferença ao cliente?"
                                }
                                Flow {
                                    id: linhaDosBotoes
                                    visible: !modelData.resolvido
                                    spacing: Tema.e3
                                    Layout.fillWidth: true
                                    Botao {
                                        visible: modelData.podeUsar || modelData.tabela === "produto_preco"
                                        enabled: modelData.podeUsar
                                        motivoDesabilitado: enabled ? "" : modelData.texto
                                        text: "Usar a do outro caixa"
                                        tipo: "secundario"
                                        onClicked: tela.resolverConflito(modelData, true)
                                    }
                                    // R15: a compensação pronta (a conta paga a mais), quando há uma exata.
                                    Botao {
                                        visible: !!modelData.compensacao
                                        text: "Fazer a compensação"
                                        tipo: "principal"
                                        onClicked: tela.compensarConflito(modelData)
                                    }
                                    Repeater {
                                        model: faixaDaLista5.modelData.acertoOrdem
                                               ? [{id:"dinheiro", nome:"Dinheiro"}, {id:"pix", nome:"Pix ou cartão"},
                                                  {id:"vale", nome:"Vale-troca"}] : []
                                        delegate: Botao {
                                            required property var modelData
                                            text: modelData.nome
                                            tipo: "secundario"
                                            onClicked: tela.devolverDiferenca(faixaDaLista5.modelData, modelData)
                                        }
                                    }
                                    Repeater {
                                        model: faixaDaLista5.modelData.entradasEstorno || []
                                        delegate: Botao {
                                            required property var modelData
                                            text: "Entrou em " + modelData.destino
                                            tipo: "secundario"
                                            onClicked: tela.manterEntrada(faixaDaLista5.modelData, modelData)
                                        }
                                    }
                                    // R13: a junção em disputa: um botão para cada peça.
                                    Repeater {
                                        model: faixaDaLista5.modelData.juncao ? faixaDaLista5.modelData.juncao.opcoes : []
                                        delegate: Botao {
                                            required property var modelData
                                            text: "Fica em " + modelData.nome
                                            tipo: "secundario"
                                            onClicked: tela.escolherJuncao(faixaDaLista5.modelData, modelData)
                                        }
                                    }
                                    // R12: o código do fornecedor ligado a duas peças: se é a mesma peça, juntar.
                                    Botao {
                                        objectName: "botaoMesmaPeca"
                                        visible: !!modelData.mesmaPeca && modelData.mesmaPeca.length === 2
                                        text: "São a mesma peça: juntar"
                                        tipo: "secundario"
                                        onClicked: tela.juntarNesta({ pecas: modelData.mesmaPeca }, modelData.mesmaPeca[0])
                                    }
                                    Botao {
                                        visible: !!modelData.conferirDevolucoesOrdem
                                        text: "Conferir devoluções na ordem"
                                        tipo: "principal"
                                        onClicked: ServicosDaTela.abrir("TelaOrdem", {osId:modelData.conferirDevolucoesOrdem})
                                    }
                                    Botao {
                                        visible: !modelData.juncao && !modelData.entradasEstorno?.length && !modelData.acertoOrdem
                                                 && !modelData.conferirDevolucoesOrdem
                                        text: modelData.podeUsar || modelData.tabela === "produto_preco" ? "Deixar como está" : "Entendi"
                                        tipo: "secundario"
                                        onClicked: tela.resolverConflito(modelData, false)
                                    }
                                }
                            }
                        }
                    }
                }

                Faixa {
                    visible: !!tela.vista && (!tela.passo || tela.passo.grupo !== "conflito")
                    id: faixaCodigos
                    readonly property bool ehAviso: true
                    ProtecaoAviso { parent: faixaCodigos.notaDoSubtitulo; visible: tela.codigosParaVer > 0 }
                    titulo: "Códigos das peças"
                    subtitulo: tela.codigosParaVer > 0 ? tela.codigosParaVer + " para ver" : "nenhum repetido"
                    color: tela.codigosParaVer > 0 ? Tema.cartaoDestaque : Tema.cartao
                    Layout.fillWidth: true
                    Nota {
                        text: "Cada caixa cria códigos com o próprio prefixo, mesmo sem conexão. Você pode buscar com ou sem o hífen. Os códigos antigos continuam valendo."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    // Banco copiado de outro computador (ou computador não confirmado).
                    Text {
                        id: bloqueioCaixa
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: !!tela.vista && !!tela.vista.bloqueio
                        text: tela.vista && tela.vista.bloqueio ? tela.vista.bloqueio.texto : ""
                        textFormat: Text.PlainText
                        color: Tema.vermelho
                        font.family: Tema.texto
                        font.weight: Font.DemiBold
                        font.pixelSize: Tema.letra.corpo.pixelSize
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    Botao {
                        visible: !!tela.vista && !!tela.vista.bloqueio && tela.vista.bloqueio.podeConfirmar
                        text: "Este é o computador de sempre deste caixa"
                        onClicked: tela.comandoCodigos("codigos_confirmar_computador", {},
                                                       "Computador confirmado. Este caixa volta a dar códigos.")
                    }
                    Botao {
                        visible: !!tela.vista && !!tela.vista.bloqueio && tela.vista.bloqueio.podeRegistrar && !tela.confirmarCaixaNovo
                        text: "Registrar como caixa novo"
                        tipo: "secundario"
                        onClicked: tela.confirmarCaixaNovo = true
                    }
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: tela.confirmarCaixaNovo
                        text: "Este computador vai receber um prefixo novo. Os códigos dos cadastros que vieram na cópia continuam como estão."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    Campo {
                        id: nomeCaixaNovo
                        visible: tela.confirmarCaixaNovo
                        onEditado: erro = ""
                        rotulo: "Nome deste caixa (diferente do caixa de onde veio a cópia)"
                        maximo: 30
                        Layout.preferredWidth: Tema.medida.alvo * 8
                    }
                    Linha {
                        visible: tela.confirmarCaixaNovo
                        spacing: Tema.e3
                        Botao {
                            text: "Registrar"
                            onClicked: {
                                const limpar = txt => String(txt || "").trim().replace(/\s+/g, " ")
                                const nome = limpar(nomeCaixaNovo.texto)
                                const daLoja = ServicosDaTela.estado
                                const anterior = limpar(daLoja.caixa)
                                if (!nome || nome.toLowerCase() === anterior.toLowerCase()) {
                                    nomeCaixaNovo.erro = "Dê a este caixa um nome diferente do caixa de origem."
                                    nomeCaixaNovo.focar()
                                    return
                                }
                                tela.comandoCodigos("codigos_registrar_caixa_novo", { nome: nome },
                                                    "Este computador foi registrado como caixa novo.")
                            }
                        }
                    }
                    Text {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: !!tela.vista && !!tela.vista.proximoCodigo
                        text: visible ? "Próximo código deste caixa   " + tela.vista.proximoCodigo : ""
                        textFormat: Text.PlainText
                        color: Tema.tinta
                        font.family: Tema.texto
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    Text {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: !!tela.vista && tela.vista.pendentes > 0
                        text: tela.vista ? tela.vista.pendentes + (tela.vista.pendentes === 1 ? " peça está" : " peças estão")
                                             + " com código a definir (" + tela.vista.pendentesDeste + " deste caixa). Cada caixa completa os cadastros dele." : ""
                        textFormat: Text.PlainText
                        color: Tema.tintaSuave
                        font.family: Tema.texto
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    Botao {
                        visible: !!tela.vista && (tela.vista.pendentes > tela.vista.pendentesDeste || tela.vista.pessoasPendentes > 0) && !tela.vista.bloqueio
                        id: atribuirCodigos
                        text: "Dar código deste caixa a todos os cadastros a definir"
                        tipo: "secundario"
                        onClicked: tela.comandoCodigos("codigos_definir_pendentes", {}, "Os cadastros a definir receberam código deste caixa.")
                    }
                    // Códigos anteriores ainda pendentes.
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: !!tela.vista && tela.vista.esperando.length > 0
                        text: "Confira estes códigos antes de imprimir etiquetas. Se duas peças tiverem o mesmo código, escolha qual recebe um novo."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    Repeater {
                        id: itensEsperando
                        model: tela.vista ? tela.vista.esperando : []
                        delegate: Cadastro {
                            id: faixaDaLista6
                            onAbriuLinha: ServicosDaTela.abrir("TelaPeca", { produtoId: modelData.id })
                            Linha {
                                Layout.fillWidth: true
                                spacing: Tema.e3
                                Text {
                                    readonly property bool ehAviso: true
                                    ProtecaoAviso { visible: !!modelData.conflito }
                                    text: modelData.nome + " · código " + modelData.codigo + " (" + modelData.caixa + ")"
                                          + (modelData.conflito ? " · já é da peça “" + modelData.outraPeca + "”" : " · esperando a confirmação")
                                    textFormat: Text.PlainText
                                    color: modelData.conflito ? Tema.vermelho : faixaDaLista6.corDoTexto
                                    font.family: Tema.texto
                                    font.pixelSize: Tema.letra.apoio.pixelSize
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                                Botao {
                                    visible: modelData.conflito
                                    text: "Dar código novo"
                                    tipo: "secundario"
                                    onClicked: tela.comandoCodigos("codigos_dar_novo", { id: modelData.id },
                                                                   "“" + modelData.nome + "” ganhou um código novo. Imprima a etiqueta nova.")
                                }
                            }
                        }
                    }
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: !!tela.vista && tela.vista.repetidos.length > 0
                        text: "Códigos que levam a mais de uma peça. O leitor e a busca perguntam qual é, e a etiqueta dessas peças não sai. "
                              + "Se forem peças diferentes, toque na peça errada e tire o código de barras da ficha. "
                              + "Para o código interno, use Dar código novo. O antigo fica guardado. Troque a etiqueta na prateleira."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    Repeater {
                        id: listaRepetidos
                        model: tela.vista ? tela.vista.repetidos : []
                        delegate: Rectangle {
                            required property int index
                            id: grupo
                            required property var modelData
                            readonly property var destino: tela.destinoDaJuncao && tela.destinoDaJuncao.grupo === grupo
                                                            ? tela.destinoDaJuncao.peca : null
                            // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                            readonly property bool par: (index + 1) % 2 === 0
                            color: Tema.faixa(grupo.par, Tema.papel, Tema.vela(0.6))
                            palette.window: Tema.superficie(color)
                            radius: Tema.raioCampo
                            Layout.fillWidth: true
                            implicitHeight: colunaGrupo.implicitHeight + Tema.e5
                            ColumnLayout {
                                id: colunaGrupo
                                x: Tema.medida.entreNumeros; y: Tema.e5 / 2
                                width: parent.width - 2 * x
                                spacing: Tema.e1
                                Text {
                                    text: grupo.destino ? "Fica “" + tela.rotulo(grupo.destino) + "”. Escolha uma ficha para juntar a ela."
                                          : grupo.modelData.tipo === "original"
                                          ? grupo.modelData.codigo + " · Confira o tamanho e a cor antes de juntar."
                                          : (grupo.modelData.tipo === "barras" ? "Código de barras " : "Código ") + grupo.modelData.codigo
                                    textFormat: Text.PlainText
                                    color: Tema.tintaNo(palette.window)
                                    font.family: Tema.texto
                                    font.weight: Font.DemiBold
                                    font.pixelSize: Tema.letra.corpo.pixelSize
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                                Repeater {
                                    model: grupo.modelData.pecas
                                    delegate: Cadastro {
                                        onAbriuLinha: ServicosDaTela.abrir("TelaPeca", { produtoId: modelData.id })
                                        Linha {
                                            spacing: Tema.e3
                                            Layout.fillWidth: true
                                            Text {
                                                text: modelData.nome + (modelData.variacao ? " · " + modelData.variacao : "") + (modelData.antigo ? " (era o código dela; agora é " + modelData.codigo + ")" : "")
                                                textFormat: Text.PlainText
                                                color: Tema.tintaNo(palette.window)
                                                font.family: Tema.texto
                                                font.pixelSize: Tema.letra.apoio.pixelSize
                                                wrapMode: Text.WordWrap
                                                Layout.fillWidth: true
                                            }
                                            Botao {
                                                visible: grupo.modelData.tipo === "interno" && !modelData.antigo
                                                text: "Dar código novo"
                                                tipo: "secundario"
                                                onClicked: tela.comandoCodigos("codigos_dar_novo", { id: modelData.id },
                                                                               "“" + modelData.nome + "” ganhou um código novo. Imprima a etiqueta nova.")
                                            }
                                            Botao {
                                                objectName: "botaoJuntarNesta"
                                                visible: !modelData.antigo || !!grupo.destino
                                                text: !grupo.destino ? "Juntar nesta peça"
                                                      : grupo.destino.id === modelData.id ? "Cancelar escolha" : "Juntar esta"
                                                tipo: "secundario"
                                                onClicked: {
                                                    if (grupo.modelData.pecas.length === 2) {
                                                        tela.juntarNesta(grupo.modelData, modelData)
                                                    } else if (!grupo.destino) {
                                                        tela.destinoDaJuncao = {grupo:grupo, peca:modelData}
                                                    } else {
                                                        const fica = grupo.destino
                                                        tela.destinoDaJuncao = null
                                                        if (fica.id !== modelData.id)
                                                            tela.juntarNesta({pecas:[fica, modelData]}, fica)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    // R13: peças juntadas que ainda precisam de conferência.
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: !!tela.vista && tela.vista.juntadas.length > 0
                        text: "Peças juntadas que ainda precisam de conferência: alguma coisa delas chegou de outro caixa depois da junção, "
                              + "ou dois caixas juntaram sem rede. Enquanto isso, a venda, a compra e o estoque já vão para a peça que ficou "
                              + "(mesmo se a juntada aparecer na busca)."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    LinhasDaPagina {
                        id: listaJuntadas
                        property Item primeiraLinha: null
                        modelo: tela.vista ? tela.vista.juntadas : []
                        spacing: parent.spacing
                        Layout.fillWidth: true
                        delegate: Cadastro {
                            id: juntada
                            onAbriuLinha: ServicosDaTela.abrir("TelaPeca", { produtoId: juntada.modelData.id })
                            Binding {
                                target: listaJuntadas
                                property: "primeiraLinha"
                                value: juntada
                                when: juntada.index === 0 && juntada.parent?.primeira === 0
                            }
                            ColumnLayout {
                                id: colunaJuntada
                                Layout.fillWidth: true
                                spacing: Tema.e2
                                Text {
                                    text: "“" + juntada.modelData.nome + "” juntada em “" + juntada.modelData.paraNome + "”"
                                    textFormat: Text.PlainText
                                    color: juntada.corDoTexto
                                    font.family: Tema.texto
                                    font.weight: Font.DemiBold
                                    font.pixelSize: Tema.letra.corpo.pixelSize
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                                Text {
                                    readonly property bool ehAviso: true
                                    ProtecaoAviso {}
                                    text: juntada.modelData.disputa
                                          ? "Junção em disputa: dois caixas juntaram esta peça em peças diferentes. Escolha qual vale em “Diferenças entre caixas”, acima."
                                          : juntada.modelData.circulo
                                            ? "Círculo: duas peças foram juntadas uma na outra em caixas sem rede. Reative a que deve ficar."
                                            : "Ainda nela: " + juntada.modelData.sobras.join(", ") + "."
                                    textFormat: Text.PlainText
                                    color: juntada.corDoTexto
                                    font.family: Tema.texto
                                    font.pixelSize: Tema.letra.apoio.pixelSize
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                                Linha {
                                    spacing: Tema.e3
                                    Layout.fillWidth: true
                                    Botao {
                                        objectName: "botaoCompletarJuncao"
                                        visible: !juntada.modelData.disputa && !juntada.modelData.circulo
                                        text: "Completar a junção"
                                        tipo: "principal"
                                        onClicked: tela.completarJuncao(juntada.modelData)
                                    }
                                    Botao {
                                        visible: juntada.modelData.circulo && !juntada.modelData.disputa
                                        text: "Reativar esta peça"
                                        tipo: "secundario"
                                        onClicked: tela.reativarDoCirculo(juntada.modelData)
                                    }
                                }
                            }
                        }
                    }
                    // Clientes e fornecedores: o código tem o prefixo do caixa, como o das peças.
                    Text {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: !!tela.vista && tela.vista.pessoasPendentes > 0
                        text: tela.vista ? tela.vista.pessoasPendentes + (tela.vista.pessoasPendentes === 1 ? " cliente ou fornecedor está" : " clientes ou fornecedores estão")
                                             + " com código a definir. Cada caixa completa os cadastros dele." : ""
                        textFormat: Text.PlainText
                        color: Tema.tintaSuave
                        font.family: Tema.texto
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    // Clientes e fornecedores com código com letras: o mesmo princípio das peças.
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: !!tela.vista && tela.vista.pessoasEsperando.length > 0
                        text: "Confira os clientes e fornecedores com o mesmo código. Você pode procurar pelo nome enquanto decide."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    Repeater {
                        id: pessoasEsperando
                        model: tela.vista ? tela.vista.pessoasEsperando : []
                        delegate: Cadastro {
                            id: faixaDaLista7
                            onAbriuLinha: ServicosDaTela.abrir("TelaPessoa", { pessoaId: modelData.id, papel: "cliente" })
                            Linha {
                                Layout.fillWidth: true
                                spacing: Tema.e3
                                Text {
                                    readonly property bool ehAviso: true
                                    ProtecaoAviso { visible: !!modelData.conflito }
                                    text: modelData.nome + " · código " + modelData.codigo + " (" + modelData.caixa + ")"
                                          + (modelData.conflito ? " · já é de “" + modelData.outraPessoa + "”" : " · esperando a confirmação")
                                    textFormat: Text.PlainText
                                    color: modelData.conflito ? Tema.vermelho : faixaDaLista7.corDoTexto
                                    font.family: Tema.texto
                                    font.pixelSize: Tema.letra.apoio.pixelSize
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                                Botao {
                                    visible: modelData.conflito
                                    text: "Dar código novo"
                                    tipo: "secundario"
                                    onClicked: tela.comandoCodigos("codigos_pessoa_dar_novo", { id: modelData.id },
                                                                   "“" + modelData.nome + "” ganhou um código novo.")
                                }
                            }
                        }
                    }
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: !!tela.vista && tela.vista.pessoasRepetidas.length > 0
                        text: tela.vista?.pessoasRepetidas?.some(p => p.tipo === "documento")
                              ? "Abra as fichas para conferir os dados repetidos. As vendas, os débitos e as notas continuam em cada cadastro."
                              : "Códigos de clientes ou fornecedores que levam a mais de uma pessoa. Nada foi trocado: as vendas, os débitos e as notas "
                              + "usam o cadastro, não o código. Para resolver, dê um código novo a uma delas."
                        font.pixelSize: Tema.letra.apoio.pixelSize
                        Layout.fillWidth: true
                    }
                    Repeater {
                        id: listaPessoas
                        model: tela.vista ? tela.vista.pessoasRepetidas : []
                        delegate: Rectangle {
                            required property int index
                            id: grupoPessoas
                            required property var modelData
                            // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                            readonly property bool par: (index + 1) % 2 === 0
                            color: Tema.faixa(grupoPessoas.par, Tema.papel, Tema.vela(0.6))
                            palette.window: Tema.superficie(color)
                            radius: Tema.raioCampo
                            Layout.fillWidth: true
                            implicitHeight: colunaPessoas.implicitHeight + Tema.e5
                            ColumnLayout {
                                id: colunaPessoas
                                x: Tema.medida.entreNumeros; y: Tema.e5 / 2
                                width: parent.width - 2 * x
                                spacing: Tema.e1
                                Text {
                                    text: grupoPessoas.modelData.tipo === "documento"
                                          ? "Mesmo documento em mais de um cadastro" : "Código " + grupoPessoas.modelData.codigo
                                    wrapMode: Text.WordWrap
                                    textFormat: Text.PlainText
                                    color: Tema.tintaNo(palette.window)
                                    font.family: Tema.texto
                                    font.weight: Font.DemiBold
                                    font.pixelSize: Tema.letra.corpo.pixelSize
                                    Layout.fillWidth: true
                                }
                                Repeater {
                                    model: grupoPessoas.modelData.pessoas
                                    delegate: Cadastro {
                                        onAbriuLinha: ServicosDaTela.abrir("TelaPessoa", { pessoaId: modelData.id, papel: modelData.papel === "fornecedor" ? "fornecedor" : "cliente" })
                                        Linha {
                                            spacing: Tema.e3
                                            Layout.fillWidth: true
                                            Text {
                                                text: modelData.nome + " · " + modelData.papel + " (" + modelData.caixa + ")"
                                                textFormat: Text.PlainText
                                                color: Tema.tintaNo(palette.window)
                                                font.family: Tema.texto
                                                font.pixelSize: Tema.letra.apoio.pixelSize
                                                wrapMode: Text.WordWrap
                                                Layout.fillWidth: true
                                            }
                                            Botao {
                                                text: "Dar código novo"
                                                visible: grupoPessoas.modelData.tipo !== "documento"
                                                tipo: "secundario"
                                                onClicked: tela.comandoCodigos("codigos_pessoa_dar_novo", { id: modelData.id },
                                                                               "“" + modelData.nome + "” ganhou um código novo.")
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Text {
                        visible: !!tela.vista && !!tela.vista.inventario && tela.vista.inventario.pecas > 0
                        text: {
                            const i = tela.vista ? tela.vista.inventario : null
                            if (!i)
                                return ""
                            return "Na primeira conferência havia " + tela.milhar(i.pecas) + " peças. O maior código numérico era " + tela.milhar(i.maior)
                                   + ". Havia " + i.acimaDoLimite + " códigos acima de 99.999, " + i.comLetras + " com letras, "
                                   + i.foraDoPadrao + " com zero no início ou muito longos e " + i.repetidos + " códigos repetidos ("
                                   + i.pecasRepetidas + " peças). Nada foi renumerado."
                        }
                        textFormat: Text.PlainText
                        color: Tema.tintaSuave
                        font.family: Tema.texto
                        font.pixelSize: Tema.letra.selo.pixelSize
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }
            }
        }
    }
}
