import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Início: saudação e busca rápida (fixas em cima); embaixo, rolando quando
// não cabe, as notificações e as pílulas das funções (as fixadas primeiro).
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

    function carregar() {
        const r = Api.chamar("menu")
        if (r.ok)
            menu = r.dados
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
        const meu = tela.janela && tela.janela.estado.usuario ? tela.janela.estado.usuario.id : ""
        return (t.meus ? t.meus.length : 0)
               + (t.deOutroCaixa ? t.deOutroCaixa.filter(x => x.usuarioId === meu).length : 0)
    }
    readonly property var pilulaRascunhos: ({
        id: "rascunhos", titulo: "Rascunhos", icone: "rascunho", disponivel: true, podeFixar: false, fixo: false
    })

    function funcao(id) {
        return (menu.todos || []).find(f => f.id === id && f.disponivel)
    }

    function esconderAviso(aviso) {
        const r = Api.chamar("aviso_esconder", { id: aviso.id })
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
        } else if (aviso.id === "oficina") {
            Api.chamar("menu_usar", { id: f.id })
            janela.abrir("TelaOrdens", { quais: aviso.texto !== "" ? "prontas" : "abertas" })
        } else if (aviso.id === "encomendas" || aviso.id === "encomendas_numero_repetido") {
            Api.chamar("menu_usar", { id: f.id })
            // 10a (C8): com uma encomenda só, a linha dela vem destacada.
            janela.abrir("TelaEstoque", { secao: "encomendas", alvo: aviso.alvo || "" })
        } else {
            janela.abrirFuncao(f)
        }
    }

    function fixar(item) {
        const r = Api.chamar("menu_fixar", { id: item.id, fixo: !item.fixo })
        if (r.ok)
            menu = r.dados
        else
            janela.avisar(r.erro, "erro")
    }

    function saudacao() {
        const h = new Date().getHours()
        return h < 12 ? "Bom dia" : h < 18 ? "Boa tarde" : "Boa noite"
    }

    function focarBusca() {
        busca.focar()
    }

    function buscar() {
        const texto = busca.texto.trim()
        Api.chamar("menu_usar", { id: "pecas" })
        busca.texto = ""
        janela.abrir("TelaPecas", { buscaInicial: texto })
    }

    readonly property int colunas: Tema.fino ? 1 : Tema.estreito ? 2 : width >= 1000 ? 4 : 3

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // ---- Parte de cima, fixa: saudação, loja e caixa, tema, trocar usuário e busca ----
        ColumnLayout {
            spacing: 10
            Layout.fillWidth: true
            Layout.leftMargin: Tema.margem
            Layout.rightMargin: Tema.margem
            Layout.topMargin: Tema.margem - 4

            GridLayout {
                // T042: por cima da barra de pesquisa logo abaixo: o halo dela passa atrás, não por cima.
                z: 1
                columns: Tema.fino ? 1 : 2
                columnSpacing: 16
                rowSpacing: 6
                Layout.fillWidth: true
                ColumnLayout {
                    spacing: 0
                    Layout.fillWidth: true
                    // Ajuste visual de 15/11/2026: a saudação e a data sem serifa (a Source Sans 3 do resto do
                    // Início), só nesta tela; tamanho, peso e estilo de antes. A altura de cada uma é a de antes,
                    // para o cabeçalho não crescer (a Source Sans tem a linha mais alta que a Cormorant e a Source Serif).
                    // As mesmas duas linhas com as fontes de antes, invisíveis (fora do layout): a altura delas é a altura
                    // de antes, medida pelo próprio Qt.
                    Titulo {
                        id: saudacaoAntes
                        visible: false
                        text: saudacao.text
                        font.pixelSize: saudacao.font.pixelSize
                        wrapMode: saudacao.wrapMode
                        width: saudacao.width
                    }
                    Nota {
                        id: dataAntes
                        visible: false
                        text: data.text
                        font.pixelSize: data.font.pixelSize
                        width: data.width
                    }
                    Titulo {
                        id: saudacao
                        font.family: Tema.texto
                        // A altura de antes (a da cópia invisível), com o texto centrado nela.
                        Layout.preferredHeight: saudacaoAntes.implicitHeight
                        verticalAlignment: Text.AlignVCenter
                        text: tela.saudacao() + ", " + (tela.janela && tela.janela.estado.usuario ? tela.janela.estado.usuario.nome : "")
                        font.pixelSize: Tema.fino ? 36 : Tema.baixo ? 38 : 50
                        wrapMode: Tema.fino ? Text.WordWrap : Text.NoWrap
                        Layout.fillWidth: true
                    }
                    Nota {
                        id: data
                        font.family: Tema.texto
                        Layout.preferredHeight: dataAntes.implicitHeight
                        verticalAlignment: Text.AlignVCenter
                        text: new Date().toLocaleDateString(Qt.locale("pt_BR"), "dddd, d 'de' MMMM")
                        font.pixelSize: 17
                        Layout.fillWidth: true
                    }
                    // 010 (T017, B-5): só para quem entrou, quando a troca de senha que ele fez aqui não valeu.
                    Nota {
                        objectName: "senhaNovaNaoValeu"
                        visible: text !== ""
                        text: tela.janela && tela.janela.estado.senhaNovaNaoValeu ? tela.janela.estado.senhaNovaNaoValeu : ""
                        font.family: Tema.texto
                        font.pixelSize: 17
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }
                ColumnLayout {
                    spacing: 2
                    Layout.alignment: Tema.fino ? Qt.AlignLeft : Qt.AlignTop
                    Rotulo {
                        text: tela.janela ? [tela.janela.estado.loja, tela.janela.estado.caixa].filter(x => !!x).join(" · ") : ""
                        Layout.alignment: Tema.fino ? Qt.AlignLeft : Qt.AlignRight
                    }
                    RowLayout {
                        spacing: 10
                        Layout.alignment: Tema.fino ? Qt.AlignLeft : Qt.AlignRight
                        Layout.topMargin: 4
                        // R1 / D-AUD-3 (decisão do proprietário, 25/11/2026): o "Trocar usuário" saiu do
                        // Início; quem sai da conta usa o "Sair" da tela de Usuários.
                        Aparencia { Layout.alignment: Qt.AlignVCenter }
                    }
                }
            }

            // A busca como nas imagens aprovadas (D-V6, 0.9.18): colar à
            // esquerda e copiar à direita, dentro do campo; o atalho F11 fora
            // do campo, à direita.
            RowLayout {
                spacing: 18
                Layout.fillWidth: true
                Layout.topMargin: 2
                Layout.bottomMargin: 12
                Campo {
                    id: busca
                    dica: Tema.estreito ? "Buscar peça: código, nome ou carro" : "Buscar peça: qualquer código, nome, modelo ou carro (ex.: óleo 5w30, 8PK1515)"
                    colarCopiar: true
                    tamanhoFonte: 19
                    altura: 56
                    Layout.fillWidth: true
                    onConfirmado: tela.buscar()
                }
                Text {
                    visible: !Tema.celular && !Tema.estreito
                    text: "F11"
                    color: Tema.tintaSuaveNo(palette.window)
                    font.family: Tema.texto
                    font.weight: Font.Bold
                    font.pixelSize: 17
                    font.letterSpacing: 1
                    Layout.alignment: Qt.AlignVCenter
                    Layout.rightMargin: 4
                }
            }
        }

        // ---- Abaixo da busca: rola quando não cabe (notificações e pílulas) ----
        Flickable {
            id: rolagem
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: width
            contentHeight: coluna.implicitHeight + Tema.margem
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: rolagem.contentHeight > rolagem.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }

            ColumnLayout {
                id: coluna
                x: Tema.margem
                width: rolagem.width - 2 * Tema.margem
                spacing: 14

                // T081: a lista dos rascunhos mudou para a tela Rascunhos (pílula do Início). Aqui fica só o
                // aviso calmo depois de uma queda (com Continuar) e a nota do relógio.
                Faixa {
                    id: faixaContinuarTrabalho
                    objectName: "faixaContinuarTrabalho"
                    visible: tela.avisoQueda.length > 0 || !!(tela.trabalhos && tela.trabalhos.relogioRecuado)
                    titulo: "Continuar de onde parou?"
                    subtitulo: "nada se perdeu · nada definitivo é concluído sozinho"
                    color: Tema.pergaminho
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
                        spacing: Tema.estreito ? 10 : 14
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

                // Uma grade só: as fixadas primeiro (na ordem em que foram
                // fixadas), depois as outras na ordem fixa.
                GridLayout {
                    columns: tela.colunas
                    columnSpacing: Tema.estreito ? 10 : 14
                    rowSpacing: Tema.estreito ? 10 : 14
                    Layout.fillWidth: true
                    Repeater {
                        model: tela.menu.todos
                        delegate: CartaoFuncao {
                            required property var modelData
                            required property int index
                            item: modelData
                            indice: index
                            colunas: tela.colunas
                            Layout.fillWidth: true
                            Layout.preferredWidth: 100
                            onAbrir: tela.janela.abrirFuncao(modelData)
                            onFixar: tela.fixar(modelData)
                        }
                    }
                    // T081: a pílula dos Rascunhos, sempre presente, depois das funções.
                    CartaoFuncao {
                        objectName: "pilulaRascunhos"
                        item: tela.pilulaRascunhos
                        indice: (tela.menu.todos || []).length
                        colunas: tela.colunas
                        detalhe: tela.rascunhosGuardados === 0 ? ""
                                 : tela.rascunhosGuardados === 1 ? "1 guardado"
                                 : tela.rascunhosGuardados + " guardados"
                        Layout.fillWidth: true
                        Layout.preferredWidth: 100
                        onAbrir: tela.janela.abrir("TelaRascunhos", {})
                    }
                }
            }
        }
    }

    StackView.onActivated: {
        carregar()
        busca.focar()
    }
    Component.onCompleted: carregar()

    // RVI-02: a situação da troca de dados (e os outros avisos) muda com o
    // Início aberto; ele confere de novo a cada 20 s, para não continuar
    // mostrando "tentando de novo" quando a troca já parou (ou o contrário).
    Timer {
        interval: 20000
        repeat: true
        running: tela.StackView.status === StackView.Active
        onTriggered: {
            const a = Api.chamar("avisos_do_dia")
            if (a.ok)
                tela.avisos = a.dados.filter(x => tela.funcao(x.funcao))
        }
    }
}
