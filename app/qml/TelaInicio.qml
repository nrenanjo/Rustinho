import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Início (024, 02a §2): saudação, data e busca (fixas em cima); embaixo, rolando quando não cabe, as notificações e as
// pílulas das funções (as fixadas primeiro) e a dos Rascunhos. A figura do tema é do papel de parede (Main).
FocusScope {
    id: tela
    objectName: "telaInicio"
    readonly property var janela: ApplicationWindow.window
    // Como esta tela aparece no "voltar" da tela que ela abriu.
    readonly property string nomeNaNavegacao: "Início"
    property var menu: ({ todos: [] })
    property var avisos: []
    property var trabalhos: ({
        meus: [],
        deOutroCaixa: [],
        deUsuariosDesativados: [],
        outrosAtivos: { usuariosComTrabalho: 0, totalTrabalhos: 0 },
        houveInterrupcao: false,
        relogioRecuado: false
    })
    // Faixas (as críticas primeiro, depois a expandida) e quadrados (as
    // informativas e de atenção minimizadas), na ordem que vem do núcleo.
    readonly property var faixas: avisos.filter(a => !(a.minimizado && a.categoria !== "critica"))
    readonly property var quadrados: avisos.filter(a => a.minimizado && a.categoria !== "critica")

    // 024 T050 (`02a` §2.2): o menu não abriu e não há funções à vista. A saudação, a busca e os Rascunhos continuam; no
    // lugar das funções ficam o motivo e o "Tentar de novo". Com as funções já à vista, uma releitura que falha não tira
    // nenhuma delas. O aviso já leva o botão, para quando os avisos tiverem botão (`04` §3); até lá, ele fica na tela.
    property bool menuFalhou: false
    function faltouOMenu(r) {
        console.warn("Rustinho: menu: " + (r.erro || ""))
        menuFalhou = (menu.todos || []).length === 0
        if (menuFalhou)
            ServicosDaTela.avisar("Não deu para abrir as funções.", "erro",
                                  { botao: "Tentar de novo", acao: () => tela.carregar(), assunto: "menu" })
    }

    function carregar() {
        agora = new Date()
        const r = Api.chamar("menu")
        if (r.ok) {
            menu = r.dados
            menuFalhou = false
        } else {
            faltouOMenu(r)
        }
        const a = Api.chamar("avisos_do_dia")
        if (a.ok)
            avisos = a.dados.filter(x => funcao(x.funcao))
        const t = Api.chamar("trabalho_listar")
        if (t.ok && t.dados) {
            trabalhos = t.dados
            janela.avisarVersoesConcorrentes(t.dados.meus)
            // T081 (nada se perde): depois de uma queda, o aviso aparece uma vez só. A marca de
            // "visto" vai ao núcleo logo que o aviso é mostrado; a janela guarda os ids (valem para
            // esta entrada, mesmo se a tela inicial for criada de novo) até a pessoa continuar ou
            // dizer "Agora não".
            const q = t.dados.deixadosNaQueda || []
            if (q.length > 0 && !janela.quedaConferida) {
                janela.quedaConferida = true
                janela.rascunhosDaQueda = q
                Api.chamar("trabalho_queda_vista")
            }
        }
    }

    // T081: ids dos rascunhos que estavam em andamento quando o Rustinho fechou sem querer.
    readonly property var avisoQueda: janela && janela.rascunhosDaQueda ? janela.rascunhosDaQueda : []
    function continuarDaQueda() {
        const meus = trabalhos && trabalhos.meus ? trabalhos.meus : []
        const item = meus.find(m => avisoQueda.indexOf(m.id) >= 0)
        janela.rascunhosDaQueda = []
        if (item)
            janela.retomarTrabalho(item)
    }

    // T081: a pílula "Rascunhos" (fica sempre no Início; vazia, a tela dela explica para que serve).
    // O número vai escrito embaixo do nome (o selo numérico na pílula foi reprovado pelo dono, C.1).
    readonly property int rascunhosGuardados: {
        const t = trabalhos || {}
        const meu = daLoja.usuario ? daLoja.usuario.id : ""
        return (t.meus ? t.meus.length : 0)
               + (t.deOutroCaixa ? t.deOutroCaixa.filter(x => x.usuarioId === meu).length : 0)
    }
    readonly property var pilulaRascunhos: ({
        id: "rascunhos", titulo: "Rascunhos", icone: "rascunho", disponivel: true, podeFixar: false, fixo: false,
        descricao: "O que você começou e guardou para continuar",
        detalhe: rascunhosGuardados === 0 ? "" : rascunhosGuardados === 1 ? "1 guardado" : rascunhosGuardados + " guardados"
    })

    function funcao(id) {
        return (menu.todos || []).find(f => f.id === id && f.disponivel)
    }

    function esconderAviso(aviso) {
        // A marca é o acontecimento que a pessoa viu: se já houver outro, só o visto some, e o novo aparece.
        const r = Api.chamar("aviso_esconder", { id: aviso.id, marca: aviso.marca || "" })
        if (!r.ok) {
            janela.avisar(r.erro, "info")
            carregar()
        }
    }

    // QT-1b: "Conferi" (a pessoa conferiu o que foi e o que não foi gravado). Só resolve a notificação: não
    // grava, não refaz e não desfaz nenhuma operação.
    function resolverAviso(aviso) {
        // 016 T038 (T4-2, T-09b, M-46c): o "Ver a lista" da `xml_certezas` abre os itens do lote e, depois de abrir,
        // marca o lote como visto (a notificação some). O alvo diz qual lote (D24).
        if (aviso.id === "xml_certezas")
            janela.abrir("TelaPendenciasXml", { verLote: tela.loteDoAviso(aviso) })
        const r = Api.chamar("aviso_resolver", { id: aviso.id, alvo: aviso.alvo || "" })
        if (!r.ok)
            janela.avisar(r.erro, "info")
        carregar()
    }

    // Minimizar/expandir é só apresentação (fica anotado neste computador).
    // Uma faixa não crítica aberta por vez: abrir uma fecha a outra.
    // O núcleo grava tudo de uma vez: as outras não críticas ficam minimizadas.
    function minimizarAviso(aviso, minimizado) {
        const r = Api.chamar("aviso_minimizar", { id: aviso.id, minimizado: minimizado })
        if (!r.ok) {
            janela.avisar(r.erro, "info")
            carregar()
            return
        }
        avisos = avisos.map(a => a.id === aviso.id ? Object.assign({}, a, { minimizado: minimizado })
                                 : a.categoria !== "critica" && !a.minimizado
                                   ? Object.assign({}, a, { minimizado: true }) : a)
    }

    // 016 T038: o lote que a notificação mostra ("lote:<id>").
    function loteDoAviso(aviso) {
        const a = aviso.alvo || ""
        return a.indexOf("lote:") === 0 ? a.slice(5) : ""
    }

    // 016 T038 (contrato §6): o texto da janelinha "Desfazer este lote?" (o mesmo do assistente, TelaPendenciasXml).
    function textoDesfazerLote(itens, varios) {
        const criadas = itens.filter(i => i.acao === "criar").length
        const ligacoes = itens.filter(i => i.acao === "ligar").length
        const descartes = itens.filter(i => i.acao === "descartar").length
        const partes = []
        if (criadas > 0)
            partes.push((criadas === 1 ? "1 peça criada será " : criadas + " peças criadas serão ")
                        + (varios ? (criadas === 1 ? "desativada (ela já pode estar em outro caixa)"
                                                   : "desativadas (elas já podem estar em outro caixa)")
                                  : (criadas === 1 ? "apagada" : "apagadas")))
        if (ligacoes > 0)
            partes.push(ligacoes === 1 ? "1 ligação volta a ser como era" : ligacoes + " ligações voltam a ser como eram")
        partes.push(itens.length === 1 ? "o item volta para as pendências" : "os " + itens.length + " itens voltam para as pendências")
        let texto = partes.length === 1 ? partes[0]
                  : partes.slice(0, -1).join(", ") + " e " + partes[partes.length - 1]
        texto = texto.charAt(0).toUpperCase() + texto.slice(1) + "."
        if (descartes > 0)
            texto += " Os itens descartados voltam a ser perguntados."
        return texto
    }

    // 016 T038 (contrato §6 e §8, T4-2): o "Desfazer" da `xml_certezas` pergunta por cima do Início. O texto diz o
    // que volta (peças criadas, ligações e itens); "Manter" deixa tudo como estava.
    function desfazerLoteDoAviso(aviso) {
        const lote = loteDoAviso(aviso)
        const it = Api.chamar("xml_lote_itens", { lote: lote })
        if (!it.ok || !Array.isArray(it.dados)) {
            console.warn("Rustinho: xml_lote_itens: " + (it.erro || ""))
            janela.avisar("Não deu para terminar agora. Nada foi gravado. Tente de novo em instantes.", "erro")
            return
        }
        const s = Api.chamar("sync_ler")
        const varios = s.ok && !!s.dados && Array.isArray(s.dados.pares) && s.dados.pares.length > 0
        janela.confirmarComManter("Desfazer este lote?", tela.textoDesfazerLote(it.dados, varios), "Desfazer", () => {
            janela.chamarGerente("xml_lote_desfazer", { lote: lote }, r => {
                if (r.ok)
                    janela.avisar("Lote desfeito. Os itens voltaram para as pendências.", "ok")
                else if (r.campo === "gerente")
                    janela.avisar("Para desfazer um lote com itens descartados, um gerente precisa confirmar.", "info")
                else
                    janela.avisar(r.erro, "info")
                tela.carregar()
            }, Api.novaChave())
        }, "perigo", "Manter")
    }

    // Linkagem: leva direto ao lugar de resolver.
    function abrirAviso(aviso) {
        const f = funcao(aviso.funcao)
        if (!f)
            return
        // 9e (C8, dev3.3): UF ou CNPJ da loja faltando. Auto: a guia leva
        // direto ao campo, e a volta ao Início só acontece quando o núcleo
        // confirma o que foi salvo (a notificação some sozinha).
        if (aviso.id === "fiscal_loja"
                && janela.guiar("requisito:loja.uf_cnpj", "", ok => tela.carregar(), "UF e CNPJ da loja salvos."))
            return
        if (aviso.id.indexOf("senha.") === 0) {
            janela.abrir("TelaConfiguracoes", { secao: "loja" })
        } else if (aviso.id === "xml_pendencias") {
            // 016 T038 (D22, contrato §8): "Resolver com o assistente" leva à triagem.
            Api.chamar("menu_usar", { id: f.id })
            janela.abrir("TelaPendenciasXml", {})
        } else if (aviso.id === "xml_certezas") {
            tela.desfazerLoteDoAviso(aviso)
        } else if (aviso.id === "xml_lote_feito") {
            // "Ver a lista": os itens do lote (§6), onde ficam o Desfazer e o "Abrir Compras".
            janela.abrir("TelaPendenciasXml", { verLote: tela.loteDoAviso(aviso) })
        } else if (aviso.id === "fiscal_notas") {
            Api.chamar("menu_usar", { id: f.id })
            if (aviso.alvo)
                janela.abrir("TelaCompra", { compraId: aviso.alvo, abrirConferenciaAoAbrir: true })
            else
                janela.abrir("TelaCompras", { filtro: "aguardando_autorizacao" })
        } else if (aviso.secao) {
            // 9a/9c (C8): com um registro só, ele vem destacado (alvo).
            janela.abrir("TelaConfiguracoes", { secao: aviso.secao, alvo: aviso.alvo || "" })
        } else if (aviso.id === "receber") {
            Api.chamar("menu_usar", { id: f.id })
            janela.abrir("TelaReceber", {})
        } else if (aviso.id === "cheques") {
            Api.chamar("menu_usar", { id: f.id })
            janela.abrir("TelaFinanceiro", { secao: "cheques" })
        } else if (aviso.id === "oficina_prontas" || aviso.id === "oficina_atrasadas") {
            Api.chamar("menu_usar", { id: f.id })
            janela.abrir("TelaOrdens", { quais: aviso.id === "oficina_prontas" ? "prontas" : "abertas" })
        } else if (aviso.id === "encomendas" || aviso.id === "encomendas_numero_repetido") {
            Api.chamar("menu_usar", { id: f.id })
            // 10a (C8): com uma encomenda só, a linha dela vem destacada.
            janela.abrir("TelaEstoque", { secao: "encomendas", alvo: aviso.alvo || "" })
        } else if (aviso.id === "vale_acertado_a_mais") {
            // 024 T050 (`04` §3.1): "Ver crediário" abre o Receber na pessoa do vale (o alvo). Sem o alvo, a lista dos
            // devedores. Antes caía no caminho comum e abria o Vender.
            Api.chamar("menu_usar", { id: f.id })
            ServicosDaTela.abrir("TelaReceber", { clienteInicial: aviso.alvo || "" })
        } else {
            janela.abrirFuncao(f)
        }
    }

    // A estrelinha e o toque longo. Quem conta as quatro vagas é o núcleo.
    function fixar(item) {
        if (!item)
            return
        const r = Api.chamar("menu_fixar", { id: item.id, fixo: !item.fixo })
        if (r.ok)
            menu = r.dados
        else
            ServicosDaTela.avisar(r.erro, "erro")
    }

    function abrirPilula(id) {
        if (id === pilulaRascunhos.id) {
            ServicosDaTela.abrir("TelaRascunhos", {})
            return
        }
        const f = (menu.todos || []).find(x => x.id === id)
        if (f)
            ServicosDaTela.abrirFuncao(f)
    }

    // A hora e o dia de agora: a saudação e a data mudam com o Início aberto.
    property date agora: new Date()
    readonly property string saudacao: {
        const h = agora.getHours()
        return h < 12 ? "Bom dia" : h < 18 ? "Boa tarde" : "Boa noite"
    }
    // A loja, este computador e quem entrou.
    readonly property var daLoja: ServicosDaTela.estado
    readonly property string nomeDaPessoa: daLoja.usuario ? daLoja.usuario.nome || "" : ""

    function focarBusca() {
        busca.focar()
    }

    function buscar() {
        const texto = busca.texto.trim()
        Api.chamar("menu_usar", { id: "pecas" })
        busca.texto = ""
        ServicosDaTela.abrir("TelaPecas", { buscaInicial: texto })
    }

    // O que estava escrito na busca volta depois de uma queda (02a §1.4), selecionado.
    LembrancaDaTela {
        id: lembranca
        nomeDaTela: "TelaInicio"
        campoDaBusca: busca
        retrato: () => ({ busca: busca.texto })
        aplicar: estado => { busca.texto = String(estado.busca || "") }
    }

    // O alto da tela (02a §2.1). Com menos de 820 de altura, tudo sobe junto (01 §4).
    readonly property int margem: Tema.medida.margem
    readonly property var alto: Tema.baixo ? { topo: 12, nome: 40, data: 2, enfeite: 6, busca: 10, grade: 18 }
                              : Tema.medio ? { topo: 24, nome: 56, data: 4, enfeite: 10, busca: 14, grade: 22 }
                              : { topo: 36, nome: 56, data: 6, enfeite: 14, busca: 22, grade: 26 }

    // A dica com um dado da loja (um nome): texto puro, porque a dica do Qt lê marcas como "<b>".
    component DicaDeNome: ToolTip {
        id: dicaDeNome
        delay: 600
        contentItem: Text {
            text: dicaDeNome.text
            textFormat: Text.PlainText
            font: dicaDeNome.font
            color: dicaDeNome.palette.toolTipText
            wrapMode: Text.Wrap
        }
    }
    component FioDoEnfeite: Rectangle {
        property bool some: false   // vai sumindo para a direita
        width: 108
        height: 1.5
        anchors.verticalCenter: parent.verticalCenter
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: Qt.alpha(Tema.acao, some ? 0.8 : 0) }
            GradientStop { position: 1; color: Qt.alpha(Tema.acao, some ? 0 : 0.8) }
        }
    }
    component DesenhoDoEnfeite: Icone {
        anchors.verticalCenter: parent.verticalCenter
        nome: "estrela"
        tamanho: 11
        cor: Tema.acao
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // ---- Parte de cima, fixa: saudação, data, loja e computador, enfeite e busca ----
        ColumnLayout {
            spacing: 0
            Layout.fillWidth: true
            Layout.leftMargin: tela.margem
            Layout.rightMargin: tela.margem
            Layout.topMargin: tela.alto.topo

            Item {
                id: cabecalho
                objectName: "cabecalhoDoInicio"
                // T042: por cima da barra de pesquisa logo abaixo: o halo dela passa atrás, não por cima.
                z: 1
                Layout.fillWidth: true
                implicitHeight: linhas.implicitHeight
                // Quanto a saudação pede, com o nome no tamanho cheio: é daí que o ramo da Cerejeira parte.
                Binding {
                    target: Tema
                    property: "fimDaSaudacao"
                    value: Math.ceil(tela.margem + ola.implicitWidth + (nome.text !== "" ? 12 + Math.ceil(nomeInteiro.advanceWidth) + 4 + 5 : 0))
                    restoreMode: Binding.RestoreNone
                }
                // Onde a saudação tem de parar: antes do ramo ou, sem ele, antes do nome da loja.
                readonly property real espaco: Tema.fino ? width
                    : (Tema.cabeRamo ? Tema.medida.ramoDe - 16 : tela.width - tela.margem - loja.width - 24) - tela.margem

                ColumnLayout {
                    id: linhas
                    width: cabecalho.espaco
                    spacing: 0

                    // "Boa tarde," e o nome. O nome encolhe até 36 e então corta com reticências; inteiro, na dica.
                    Item {
                        id: saudacao
                        Layout.fillWidth: true
                        implicitHeight: Tema.fino && nome.visible ? nome.y + nome.height : ola.height
                        readonly property int tamanho: Tema.baixo ? 34 : Tema.letra.saudacao.pixelSize
                        Text {
                            id: ola
                            objectName: "saudacaoDoInicio"
                            height: Tema.fino ? implicitHeight : tela.alto.nome
                            width: Math.min(implicitWidth, saudacao.width)
                            verticalAlignment: Text.AlignVCenter
                            text: tela.saudacao + (nome.visible ? "," : "")
                            textFormat: Text.PlainText
                            color: Tema.tinta
                            font.family: Tema.letra.saudacao.family
                            font.weight: Tema.letra.saudacao.weight
                            font.pixelSize: saudacao.tamanho
                            Accessible.role: Accessible.StaticText
                            Accessible.name: tela.saudacao + (nome.visible ? ", " + tela.nomeDaPessoa : "")
                        }
                        TextMetrics {
                            id: nomeInteiro
                            text: tela.nomeDaPessoa
                            font.family: Tema.letra.nome.family
                            font.weight: Tema.letra.nome.weight
                            font.italic: true
                            font.pixelSize: saudacao.tamanho
                        }
                        Text {
                            id: nome
                            objectName: "nomeNoInicio"
                            // A última letra, inclinada, passa um pouco da largura dela.
                            readonly property real espaco: Math.max(0, saudacao.width - x - 5)
                            visible: text !== ""
                            x: Tema.fino ? 0 : ola.width + 12
                            y: Tema.fino ? ola.height - 4 : ola.baselineOffset - baselineOffset
                            width: Math.min(Math.ceil(nomeInteiro.advanceWidth) + 4, espaco)
                            text: tela.nomeDaPessoa
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: Tema.nomeSaudacao
                            font.family: Tema.letra.nome.family
                            font.weight: Tema.letra.nome.weight
                            font.italic: true
                            font.pixelSize: saudacao.tamanho
                            fontSizeMode: Text.HorizontalFit
                            minimumPixelSize: Math.min(36, saudacao.tamanho)
                            Accessible.ignored: true
                            HoverHandler { id: sobreONome }
                            DicaDeNome {
                                objectName: "dicaDoNome"
                                visible: nome.truncated && sobreONome.hovered
                                text: tela.nomeDaPessoa
                            }
                        }
                    }
                    Nota {
                        objectName: "dataDoInicio"
                        text: tela.agora.toLocaleDateString(Qt.locale("pt_BR"), "dddd, d 'de' MMMM")
                        font.pixelSize: 17
                        lineHeight: 1
                        Layout.fillWidth: true
                        Layout.topMargin: tela.alto.data
                    }
                    // 010 (T017, B-5): só para quem entrou, quando a troca de senha que ele fez aqui não valeu.
                    Nota {
                        objectName: "senhaNovaNaoValeu"
                        visible: text !== ""
                        text: tela.daLoja.senhaNovaNaoValeu || ""
                        font.family: Tema.texto
                        font.pixelSize: 17
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                    }
                    Item {
                        visible: Tema.fino
                        Layout.fillWidth: true
                        Layout.topMargin: 2
                        implicitHeight: loja.height
                    }
                    Row {
                        objectName: "enfeiteDoInicio"
                        spacing: 9
                        height: 16
                        Layout.topMargin: tela.alto.enfeite
                        Accessible.ignored: true
                        FioDoEnfeite {}
                        DesenhoDoEnfeite {}
                        DesenhoDoEnfeite { nome: "luaFina"; tamanho: 16; espessura: 1.1 }
                        DesenhoDoEnfeite {}
                        FioDoEnfeite { some: true }
                    }
                }
                // A loja e este computador: à direita ou, na janela muito fina, embaixo da data.
                Text {
                    id: loja
                    objectName: "lojaNoInicio"
                    readonly property real espaco: Tema.fino ? cabecalho.width
                        : Tema.cabeRamo ? tela.width - tela.margem - Tema.medida.ramoAte - 16 : cabecalho.width * 0.4
                    width: Math.min(Math.ceil(implicitWidth), espaco)
                    x: Tema.fino ? 0 : cabecalho.width - width
                    y: Tema.fino ? linhas.implicitHeight - tela.alto.enfeite - 16 - height : 8
                    text: [tela.daLoja.loja, tela.daLoja.caixa].filter(t => !!t).join(" · ")
                    textFormat: Text.PlainText
                    horizontalAlignment: Tema.fino ? Text.AlignLeft : Text.AlignRight
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    color: Tema.tintaSuave
                    font: Tema.letra.apoio
                    HoverHandler { id: sobreALoja }
                    DicaDeNome {
                        objectName: "dicaDaLoja"
                        visible: loja.truncated && sobreALoja.hovered
                        text: loja.text
                    }
                }
            }

            // Colar à esquerda; à direita, o "F11" e copiar, tudo dentro da barra (02a §2.1). Sem lupa.
            Campo {
                id: busca
                dica: Tema.estreito ? "Buscar peça: código, nome ou carro" : "Buscar peça: qualquer código, nome, modelo ou carro (ex.: óleo 5w30, 8PK1515)"
                colarCopiar: true
                botoesNoTab: true
                atalho: "F11"
                tamanhoFonte: 17
                altura: Tema.medida.buscaInicio
                Layout.fillWidth: true
                Layout.topMargin: tela.alto.busca
                onEditado: lembranca.mudou()
                onConfirmado: tela.buscar()
                Keys.onDownPressed: grade.entrar()
            }
        }

        // ---- Abaixo da busca: rola quando não cabe (notificações e pílulas) ----
        Flickable {
            ArrastoLista { id: arrastoDoInicio }
            SeguirFoco { rolagem: rolagem; exceto: grade }
            id: rolagem
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: width
            contentHeight: coluna.y + coluna.implicitHeight + Tema.e6
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: rolagem.contentHeight > rolagem.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }

            ColumnLayout {
                id: coluna
                x: tela.margem
                // A folga da busca fica dentro da área que rola: a sombra do primeiro cartão aparece inteira (024, T068).
                y: tela.alto.grade
                width: rolagem.width - 2 * tela.margem
                spacing: 14

                // T081: a lista dos rascunhos mudou para a tela Rascunhos (pílula do Início). Aqui fica só o
                // aviso calmo depois de uma queda (com Continuar) e a nota do relógio.
                Faixa {
                    id: faixaContinuarTrabalho
                    readonly property bool ehAviso: true
                    ProtecaoAviso { parent: faixaContinuarTrabalho }
                    objectName: "faixaContinuarTrabalho"
                    visible: tela.avisoQueda.length > 0 || !!(tela.trabalhos && tela.trabalhos.relogioRecuado)
                    titulo: "Continuar de onde parou?"
                    subtitulo: "nada se perdeu · nada definitivo é concluído sozinho"
                    Layout.fillWidth: true

                    // T081: o aviso calmo depois de uma queda, com Continuar.
                    RowLayout {
                        objectName: "avisoQuedaRascunhos"
                        visible: tela.avisoQueda.length > 0
                        spacing: 10
                        Layout.fillWidth: true
                        Nota {
                            text: "Você tinha " + tela.avisoQueda.length
                                  + (tela.avisoQueda.length === 1 ? " rascunho em andamento" : " rascunhos em andamento")
                                  + " quando o Rustinho fechou. Está tudo guardado."
                            font.pixelSize: 14
                            Layout.fillWidth: true
                        }
                        Botao {
                            text: "Continuar"
                            tipo: "principal"
                            altura: 38
                            onClicked: tela.continuarDaQueda()
                        }
                        Botao {
                            text: "Agora não"
                            tipo: "secundario"
                            altura: 38
                            onClicked: tela.janela.rascunhosDaQueda = []
                        }
                    }

                    Nota {
                        visible: !!(tela.trabalhos && tela.trabalhos.relogioRecuado)
                        text: "Atenção: o relógio deste computador parece ter voltado para trás em relação às gravações anteriores. Nenhum rascunho foi rebaixado para abandonado."
                        color: Tema.vermelho
                        font.pixelSize: 13
                        Layout.fillWidth: true
                    }

                }

                // Notificações: as faixas (largura toda, uma embaixo da outra) e,
                // depois, os quadrados das minimizadas, em fila que quebra linha.
                ColumnLayout {
                    visible: tela.avisos.length > 0
                    spacing: 8
                    Layout.fillWidth: true
                    Layout.bottomMargin: 6
                    Repeater {
                        model: tela.faixas
                        delegate: Notificacao {
                            required property var modelData
                            aviso: modelData
                            funcao: modelData.funcao
                            icone: tela.funcao(modelData.funcao) ? tela.funcao(modelData.funcao).icone : ""
                            Layout.fillWidth: true
                            onAbrir: tela.abrirAviso(modelData)
                            onMinimizar: (m) => tela.minimizarAviso(modelData, m)
                            onEsconder: tela.esconderAviso(modelData)
                            onResolver: tela.resolverAviso(modelData)
                        }
                    }
                    Flow {
                        visible: tela.quadrados.length > 0
                        spacing: Tema.estreito ? 10 : 16
                        Layout.fillWidth: true
                        Repeater {
                            model: tela.quadrados
                            delegate: Notificacao {
                                required property var modelData
                                aviso: modelData
                                funcao: modelData.funcao
                                icone: tela.funcao(modelData.funcao) ? tela.funcao(modelData.funcao).icone : ""
                                width: lado
                                onAbrir: tela.abrirAviso(modelData)
                                onMinimizar: (m) => tela.minimizarAviso(modelData, m)
                                onEsconder: tela.esconderAviso(modelData)
                                onResolver: tela.resolverAviso(modelData)
                            }
                        }
                    }
                }

                // 024 T050: o menu que não abriu diz o que houve e deixa tentar de novo, sem sair do Início.
                ColumnLayout {
                    objectName: "menuQueNaoAbriu"
                    visible: tela.menuFalhou
                    spacing: 10
                    Layout.fillWidth: true
                    Layout.bottomMargin: 6
                    Nota {
                        text: "Não deu para abrir as funções."
                        font.pixelSize: 17
                        Layout.fillWidth: true
                    }
                    Botao {
                        objectName: "tentarMenuDeNovo"
                        text: "Tentar de novo"
                        tipo: "principal"
                        onClicked: tela.carregar()
                    }
                }

                // Uma grade só: as fixadas primeiro (na ordem em que foram fixadas), depois as outras na ordem fixa e,
                // no fim, a pílula dos Rascunhos (T081), sempre presente.
                GradeInicio019 {
                    id: grade
                    objectName: "gradeDoInicio"
                    modelo: tela.menu.todos || []
                    extras: [tela.pilulaRascunhos]
                    larguraDaTela: tela.width
                    rolagem: rolagem
                    arrasto: arrastoDoInicio
                    // Um aviso no alto empurra a pilha das telas, e não a tela: o lugar da pilha conta também.
                    lugar: tela.x + tela.y + (tela.StackView.view ? tela.StackView.view.y : 0) + coluna.x + coluna.y
                    focoAtual: ServicosDaTela.activeFocusItem
                    descartandoCliqueNaLista: ServicosDaTela.descartandoCliqueNaLista
                    Layout.fillWidth: true
                    onAbrirPedido: id => tela.abrirPilula(id)
                    onFixarPedido: id => tela.fixar((tela.menu.todos || []).find(f => f.id === id))
                    onSaiuPorCima: busca.focar()
                }
            }
        }
    }

    StackView.onActivated: {
        carregar()
        busca.focar()
    }
    Component.onCompleted: {
        lembranca.ler()
        carregar()
    }

    // RVI-02: a situação da troca de dados (e os outros avisos) muda com o
    // Início aberto; ele confere de novo a cada 20 s, para não continuar
    // mostrando "tentando de novo" quando a troca já parou (ou o contrário).
    Timer {
        interval: 20000
        repeat: true
        running: tela.StackView.status === StackView.Active
        onTriggered: {
            tela.agora = new Date()
            const a = Api.chamar("avisos_do_dia")
            if (a.ok)
                tela.avisos = a.dados.filter(x => tela.funcao(x.funcao))
        }
    }
}
