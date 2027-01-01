import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Início (024, 02a §2): saudação, data e busca (fixas em cima); embaixo, rolando quando não cabe, as pílulas das funções
// (as fixadas primeiro) e a dos Rascunhos. A figura do tema é do papel de parede (Main). Os avisos ficam no abismo
// (AvisosDoInicio), e o que foi dispensado e ainda vale, na luzinha ao lado do nome da loja.
FocusScope {
    id: tela
    objectName: "telaInicio"
    // Como esta tela aparece no "voltar" da tela que ela abriu.
    readonly property string nomeNaNavegacao: "Início"
    property var menu: ({ todos: [] })
    property var trabalhos: ({
        meus: [],
        deOutroCaixa: [],
        deUsuariosDesativados: [],
        outrosAtivos: { usuariosComTrabalho: 0, totalTrabalhos: 0 },
        houveInterrupcao: false,
        relogioRecuado: false
    })
    // 024 T050 (`02a` §2.2): o menu não abriu e não há funções à vista. A saudação, a busca e os Rascunhos continuam; no
    // lugar das funções ficam o motivo e o "Tentar de novo". Com as funções já à vista, uma releitura que falha não tira
    // nenhuma delas.
    property bool menuFalhou: false
    function faltouOMenu(r) {
        console.warn("Rustinho: menu: " + (r.erro || ""))
        menuFalhou = (menu.todos || []).length === 0
        if (menuFalhou)
            ServicosDaTela.avisar("Não deu para abrir as funções.", "erro",
                                  { botao: "Tentar de novo", acao: () => tela.carregar(), assunto: "menu" })
    }

    AvisosDoInicio {
        id: avisos
        objectName: "avisosDoInicio"
        ativo: tela.StackView.status === StackView.Active
        trabalhos: tela.trabalhos
        onMudou: tela.carregar()
    }

    function carregar() {
        agora = new Date()
        const r = Api.chamar("menu")
        if (r.ok) {
            menu = r.dados
            if (menuFalhou)
                avisos.fila.retirar("menu")
            menuFalhou = false
        } else {
            faltouOMenu(r)
        }
        avisos.ler()
        const t = Api.chamar("trabalho_listar")
        if (t.ok && t.dados) {
            trabalhos = t.dados
            ServicosDaTela.avisarVersoesConcorrentes(t.dados.meus)
            // T081 (nada se perde): depois de uma queda, o aviso aparece uma vez só. A marca de
            // "visto" vai ao núcleo logo que o aviso é mostrado; a janela guarda os ids (valem para
            // esta entrada, mesmo se a tela inicial for criada de novo) até a pessoa continuar ou
            // dizer "Agora não".
            const q = t.dados.deixadosNaQueda || []
            if (q.length > 0 && !ServicosDaTela.quedaConferida && ServicosDaTela.registrarQueda(q)) {
                Api.chamar("trabalho_queda_vista")
            }
        }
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

    readonly property alias universal: motor
    readonly property var gruposDoOlho: motor.temFinanceiro ? ["financeiro"] : []
    property real posicaoDeVolta: -1
    function buscar() { motor.confirmar() }
    function limparBusca() {
        if (!busca.texto && !motor.filtros.length) return false
        motor.limparFiltros()
        busca.texto = ""
        busca.focar()
        return true
    }
    BuscaUniversal {
        id: motor
        menu: (tela.menu.todos || []).concat([tela.pilulaRascunhos])
        texto: busca.texto.trim()
        onPreferenciasMudaram: escolhas.agora()
        ativa: tela.StackView.status === StackView.Active
        onTextoChanged: {
            tela.posicaoDeVolta = -1
            if (rolagem) rolagem.contentY = 0
        }
        onPendentesChanged: tela.prepararVolta()
        // Só com atalhos, o número de consultas pendentes nunca sai de zero.
        onAtalhosChanged: if (atalhos) tela.prepararVolta()
    }
    function prepararVolta() {
        if (motor.ativa && motor.mostrando && !motor.pendentes && posicaoDeVolta >= 0)
            volta.restart()
    }
    // A altura da área rolável muda depois de posicionar o último bloco.
    // Aguardar um quadro estável, inclusive quando só há atalhos.
    Timer {
        id: volta
        interval: 20
        onTriggered: tela.reporPosicao()
    }
    function reporPosicao() {
        if (!motor.ativa || motor.pendentes || posicaoDeVolta < 0) return
        rolagem.contentY = Math.min(posicaoDeVolta, Math.max(0, rolagem.contentHeight - rolagem.height))
        posicaoDeVolta = -1
    }

    // O que estava escrito na busca volta depois de uma queda (02a §1.4), selecionado.
    StackView.onRemoved: lembranca.sair()
    BuscasDaTela {
        id: lembranca
        nomeDaTela: "busca/TelaInicio"
    }
    LembrancaDaTela {
        id: escolhas
        nomeDaTela: "TelaInicio/listas"
        repetirSeFalhar: true
        retrato: () => ({ordem: motor.ordem, ligadas: motor.ligadas})
        aplicar: estado => motor.repor(estado)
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
        implicitWidth: 108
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
                implicitHeight: Tema.fino ? Math.max(linhas.implicitHeight,
                    loja.y + loja.height + Math.max(olhoInicio.height, assistente.visible ? assistente.height : 0))
                    : linhas.implicitHeight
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
                    Item {
                        visible: Tema.fino
                        Layout.fillWidth: true
                        Layout.topMargin: 2
                        implicitHeight: loja.height
                    }
                    Row {
                        id: enfeite
                        objectName: "enfeiteDoInicio"
                        spacing: 9
                        height: 16
                        Layout.topMargin: tela.alto.enfeite
                        Accessible.ignored: true
                        // Na janela fina a pílula divide esta linha com o enfeite.
                        readonly property real fio: Tema.fino
                            ? Math.max(0, Math.min(esquerdo.implicitWidth, (olhoInicio.x - Tema.e3 - 4 * spacing
                                                                        - 2 * estrela.width - lua.width) / 2))
                            : esquerdo.implicitWidth
                        FioDoEnfeite { id: esquerdo; width: enfeite.fio }
                        DesenhoDoEnfeite { id: estrela }
                        DesenhoDoEnfeite { id: lua; nome: "luaFina"; tamanho: 16; espessura: 1.1 }
                        DesenhoDoEnfeite {}
                        FioDoEnfeite { width: enfeite.fio; some: true }
                    }
                }
                // A loja e este computador: à direita ou, na janela muito fina, embaixo da data.
                Text {
                    id: loja
                    objectName: "lojaNoInicio"
                    readonly property real espaco: Tema.fino ? cabecalho.width - (luz.visible ? luz.width : 0)
                        : Tema.cabeRamo ? tela.width - tela.margem - Tema.medida.ramoAte - 16 : cabecalho.width * 0.4
                    width: Math.min(Math.ceil(implicitWidth), espaco)
                    x: Tema.fino ? 0 : cabecalho.width - width - (luz.visible ? 30 : 0)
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
                LuzDosAvisos {
                    id: luz
                    objectName: "luzDosAvisos"
                    visible: avisos.temGuardados
                    aberta: avisos.vendoGuardados
                    // O ponto fica ao lado do nome da loja; o lugar de clicar é maior que ele.
                    x: loja.x + loja.width - 4
                    y: Math.min(loja.y + Math.round((loja.height - height) / 2),
                                assistente.visible && x + width > assistente.x ? assistente.y - height : loja.y + loja.height)
                    onClicked: avisos.verGuardados(!avisos.vendoGuardados)
                }
                Olho {
                    id: olhoInicio
                    anchors.right: assistente.visible ? assistente.left : parent.right
                    anchors.rightMargin: assistente.visible ? Tema.e2 : 0
                    y: Tema.fino ? loja.y + loja.height : cabecalho.height - height
                }
                Botao {
                    id: assistente
                    objectName: "assistenteXmlInicio"
                    visible: !!tela.funcao("pecas")
                    text: "Assistente de XML"
                    tipo: "secundario"
                    pequeno: true
                    anchors.right: parent.right
                    y: Tema.fino ? loja.y + loja.height : cabecalho.height - height
                    onClicked: avisos.destinos.levar({ funcao: "pecas", secao: "pendencias_xml" })
                }
            }

            // Colar à esquerda; à direita, o "F11" e copiar, tudo dentro da barra (02a §2.1). Sem lupa.
            Campo {
                id: busca
                dica: Tema.estreito ? "Buscar no Rustinho" : "Buscar peça, cliente, placa, compra ou outra informação"
                colarCopiar: true
                botoesNoTab: true
                atalho: "F11"
                tamanhoFonte: 17
                altura: Tema.medida.buscaInicio
                Layout.fillWidth: true
                Layout.topMargin: tela.alto.busca
                onConfirmado: tela.buscar()
                Keys.onDownPressed: {
                    if (!motor.mostrando) grade.entrar()
                    else if (motor.blocos.length) resultados.itemAt(motor.alvos.indexOf(motor.blocos[0].lista)).entrar()
                    else if (irPara.visible) irPara.entrar()
                }
            }
        }

        // ---- Abaixo da busca: rola quando não cabe ----
        Flickable {
            ArrastoLista { id: arrastoDoInicio }
            SeguirFoco { rolagem: rolagem; exceto: grade }
            id: rolagem
            onContentHeightChanged: if (volta.running) volta.restart()
            onMovementStarted: tela.posicaoDeVolta = -1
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

                Flow {
                    objectName: "listasDoInicio"
                    Layout.fillWidth: true
                    spacing: Tema.e2
                    Repeater {
                        model: motor.ordem
                        delegate: Botao {
                            required property string modelData
                            objectName: "lista_" + modelData
                            text: motor.nomes[modelData]
                            pequeno: true
                            readonly property bool ligado: motor.ligadas.includes(modelData) || motor.filtros.includes(modelData)
                            tipo: ligado ? "principal" : "secundario"
                            Accessible.role: Accessible.CheckBox
                            Accessible.checkable: true
                            Accessible.checked: ligado
                            Accessible.description: "Alt e seta para mudar a ordem"
                            Keys.onPressed: evento => moverLista.tecla(evento)
                            MoverPilula {
                                id: moverLista
                                chave: modelData
                                ordem: motor.ordem
                                onMover: (de, para) => motor.mover(de, para)
                            }
                            onClicked: motor.alternar(modelData)
                        }
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: Tema.e2
                    visible: motor.filtros.length >= 2 || foraDeOrdem
                    readonly property bool foraDeOrdem: motor.ordem.join() !== motor.padrao.join()
                    Pilulas {
                        id: modo
                        objectName: "modoFiltrosInicio"
                        visible: motor.filtros.length >= 2
                        pequenas: true
                        nome: "Filtros de peças"
                        modelo: [{id:"combinar", nome:"Combinar"}, {id:"blocos", nome:"Em blocos"}]
                        atual: motor.separar ? "blocos" : "combinar"
                        onEscolhido: id => motor.emBlocos = id === "blocos"
                    }
                    Botao {
                        id: repor
                        objectName: "ordemPadraoInicio"
                        visible: parent.foraDeOrdem
                        text: "Ordem padrão"
                        pequeno: true
                        tipo: "secundario"
                        onClicked: motor.ordemPadrao()
                    }
                }
                Column {
                    Layout.fillWidth: true
                    spacing: 14
                    visible: !motor.trocando && (motor.blocos.length > 0 || !!motor.atalhos)
                    Repeater {
                        id: resultados
                        model: motor.alvos
                        delegate: BlocoDeBusca {
                            width: parent.width
                            motor: tela.universal
                        }
                    }
                    BlocoDeBusca {
                        id: irPara
                        width: parent.width
                        motor: tela.universal
                        modelData: "irpara"
                    }
                }
                Text {
                    objectName: "nenhumResultadoInicio"
                    Layout.fillWidth: true
                    visible: motor.mostrando && motor.pendentes === 0 && motor.blocos.length === 0 && !motor.atalhos
                    text: "Nada encontrado"
                    font: Tema.letra.lista
                    color: Tema.tintaSuave
                    horizontalAlignment: Text.AlignHCenter
                }
                // Só quando o abismo não tem como abrir: os mesmos avisos, aqui.
                ColumnLayout {
                    objectName: "avisosSemAbismo"
                    visible: avisos.naReserva
                    spacing: 10
                    Layout.fillWidth: true
                    Layout.bottomMargin: 6
                    Repeater {
                        model: avisos.reserva.itens
                        delegate: PilulaDoAviso {
                            Layout.fillWidth: true
                            Layout.maximumWidth: 880
                            onDispensada: avisos.reserva.sair(chave, "toque")
                            onAcionada: segundo => avisos.reserva.agir(chave, segundo)
                            onApagou: avisos.reserva.tirar(chave)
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
                    visible: !motor.mostrando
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

    StackView.onDeactivating: if (motor.mostrando) posicaoDeVolta = rolagem.contentY
    StackView.onActivated: {
        carregar()
        busca.focar()
    }
    Component.onCompleted: {
        motor.iniciar()
        escolhas.ler()
        lembranca.iniciar()
        lembranca.mostrar(busca, "inicio", "")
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
            avisos.reler()
        }
    }
}
