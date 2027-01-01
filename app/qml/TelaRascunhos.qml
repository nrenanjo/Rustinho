import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// 016 T081 (pedido do dono, 09/12/2026): os Rascunhos numa tela própria, aberta pela pílula
// "Rascunhos" do Início. Aqui ficam as fichas que a pessoa deixou para depois (Anotar), o
// preenchimento em andamento deixado por um atalho e, para o gerente, os de quem foi desativado.
// Cada usuário vê só os seus. Vazia, a tela explica para que serve. Ao terminar uma ficha aberta
// daqui, o voltar traz de novo para esta tela (ela está embaixo na pilha e recarrega).
FocusScope {
    id: tela
    objectName: "telaRascunhos"
    readonly property var daLoja: ServicosDaTela.estado
    readonly property string nomeNaNavegacao: "Rascunhos"
    property string buscaInicial: ""
    property string rascunhoInicial: ""
    readonly property bool buscando: buscaRascunhos.texto.trim() !== ""
    BuscasDaTela { id: buscas; nomeDaTela: "busca/TelaRascunhos" }
    StackView.onRemoved: buscas.sair()
    ConsultaDoDestino {
        id: consulta
        lista: "rascunhos"
        busca: buscaRascunhos.texto
        ativa: tela.visible && tela.buscando && tela.carregou && !tela.falha
    }
    // O núcleo determina as correspondências e a ordem. Só associar os cartões
    // que a tela também pode abrir, mantendo a origem e as ações de cada grupo.
    readonly property var resultados: {
        if (!buscando || !consulta.recebeu || !trabalhos)
            return []
        const permitidos = new Map()
        for (const grupo of ["meus", "deOutroCaixa", "deUsuariosDesativados"])
            for (const item of trabalhos[grupo] || [])
                permitidos.set(item.id, {grupo, item})
        const linhas = []
        for (const achado of consulta.itens) {
            const r = permitidos.get(achado.id)
            if (r)
                linhas.push(Object.assign({}, r.item, {origemNaBusca: r.grupo, titulo: achado.titulo,
                                                       detalheNaBusca: achado.detalhe}))
        }
        return linhas
    }
    function textoVisivel(texto) {
        if (!Tema.oculto || !texto)
            return texto || ""
        return Tema.sigiloTexto(texto, "").replace(/\b[\d.]+,\d\d\b/g, "•••")
            .replace(/\b(?:\d[.() \/-]*){7,}\d\b/g, "•••")
    }
    property bool carregou: false
    property var trabalhos: ({
        meus: [],
        deOutroCaixa: [],
        deUsuariosDesativados: [],
        outrosAtivos: { usuariosComTrabalho: 0, totalTrabalhos: 0 },
        relogioRecuado: false
    })
    readonly property bool vazia: {
        const t = trabalhos || {}
        return !((t.meus && t.meus.length > 0)
                 || (t.deOutroCaixa && t.deOutroCaixa.length > 0)
                 || (t.deUsuariosDesativados && t.deUsuariosDesativados.length > 0)
                 || (t.outrosAtivos && t.outrosAtivos.totalTrabalhos > 0))
    }

    property bool falha: false
    property Item atual
    function carregar() {
        const t = Api.chamar("trabalho_listar")
        falha = !t.ok
        if (t.ok && t.dados) {
            trabalhos = t.dados
            ServicosDaTela.avisarVersoesConcorrentes(t.dados.meus)
            if (buscando)
                consulta.atualizar()
        } else if (!t.ok) {
            trabalhos = null
            ServicosDaTela.avisar(t.erro, "erro")
        }
        carregou = true
    }

    function aoEsc(daSeta) {
        ServicosDaTela.voltar()
    }

    function descartarMeuTrabalho(item) {
        descarte.perguntar(item, false)
    }

    function abrirTrabalhoDeDesativado(item) {
        motivoTrabalhoGerente.perguntar(
            "Abrir trabalho de " + item.usuarioNome + "?",
            Qt.binding(() => "Este usuário está desativado. Como exceção de recuperação, o gerente pode abrir o rascunho “"
                + tela.textoVisivel(item.titulo) + "” para conferir e concluir. O acesso fica registrado no histórico com o seu nome, o autor original e o motivo."),
            "Abrir rascunho",
            (m, pronto) => {
                ServicosDaTela.retomarTrabalhoDesativado(item, m, r => pronto(r))
            },
            "Motivo da abertura pelo gerente",
            "principal"
        )
    }

    function descartarTrabalhoDeDesativado(item) {
        descarte.perguntar(item, true)
    }

    // 024 T001: o desenho de cada tipo de trabalho, o mesmo da função no menu, para achar o rascunho num olhar. Quem
    // dá o nome (tipoNome) é o núcleo; um tipo que esta tela não conhece ainda usa o desenho dos Rascunhos.
    readonly property var icones: ({
        "peca": "chave",
        "pessoa": "clientes",
        "venda": "carrinho",
        "receber": "barras",
        "os": "prancheta",
        "compra": "cesta",
        "guia": "nota",
        "devolucao": "trocas",
        "etiquetas": "impressora",
        "caixa": "registradora",
        "pendencias_xml": "tabela",
        "importacao": "documento",
        "janelinha": "lapis",
        "encomenda": "caixa",
        "financeiro": "pizza",
        "usuario": "pessoa",
        "configuracoes": "engrenagem"
    })

    function iconeDoTipo(tipo) {
        return icones[tipo] || "rascunho"
    }

    function situacaoTexto(m) {
        return (m.origemNaBusca === "deOutroCaixa" ? "Do computador anterior · " : "")
               + (m.detalheNaBusca || "Guardado em " + m.atualizadoTexto)
               + (m.situacao === "abandonado" ? " · Guardado há mais de 30 dias (abandonado)" : "")
               + (m.situacao === "sem_conserto" ? " · Não foi possível ler o rascunho" : "")
               + (m.formatoIncompativel ? " · Esta versão não abre o rascunho" : "")
               + (m.usouVersaoAnterior ? " · Recuperado da última cópia que abriu" : "")
               + (m.conflitoBase ? " · " + m.motivoConflito : "")
               + (m.jaConcluida ? " · Operação já concluída" + (m.resumoConcluida ? " (" + m.resumoConcluida + ")" : "") : "")
    }

    function emVermelho(m) {
        return !!(m.conflitoBase || m.situacao === "sem_conserto" || m.formatoIncompativel)
    }

    StackView.onActivated: {
        carregar()
        Qt.callLater(focarPrimeira)
    }
    function focarPrimeira() {
        const primeira = buscando ? achados.primeira : minhas.primeira || anteriores.primeira || desativados.primeira
        if (visible && primeira && !ServicosDaTela.temJanelinhaAberta)
            primeira.forceActiveFocus()
    }
    function focarBusca() { buscaRascunhos.focar() }
    Component.onCompleted: {
        buscas.iniciar()
        buscas.mostrar(buscaRascunhos, "rascunhos", "", !!buscaInicial, "", buscaInicial)
        carregar()
    }

    // As três listas rolam juntas. O Tab atravessa também os blocos que ainda
    // não nasceram em LinhasDaPagina, sem criar as fichas todas de uma vez.
    component Grupo: LinhasDaPagina {
        property Item primeira
        Layout.fillWidth: true
    }
    component Trabalho: LinhaBase {
        id: linha
        required property var modelData
        required property int index
        required property Grupo grupo
        readonly property bool gerente: grupo === desativados || modelData.origemNaBusca === "deUsuariosDesativados"
        readonly property bool anterior: grupo === anteriores || modelData.origemNaBusca === "deOutroCaixa"
        readonly property bool abre: !anterior && modelData.situacao !== "sem_conserto" && !modelData.formatoIncompativel
        // T081: o preenchimento em andamento (deixado por um atalho) não se descarta daqui.
        readonly property bool descarta: gerente || (anterior ? !!tela.daLoja.usuario && modelData.usuarioId === tela.daLoja.usuario.id
                                                               : !modelData.emAndamento)
        objectName: "rascunho_" + modelData.id
        ordemDaLinha: (parent?.primeira || 0) + index
        duasLinhas: true
        Layout.fillWidth: true
        nomeDaLinha: nome.text + ", " + situacao.text
        recebeTrave: abre || descarta
        fundoDaLinha: tela.atual === linha ? Tema.selecao : ordemDaLinha % 2 === 1 ? Tema.zebra : Tema.cartao
        onAbriuLinha: if (abre) continuar.clicked()
        onActiveFocusChanged: if (activeFocus) tela.atual = linha
        Component.onCompleted: {
            if (!ordemDaLinha) grupo.primeira = linha
            if (grupo === achados && tela.rascunhoInicial === modelData.id) {
                tela.rascunhoInicial = ""
                tela.atual = linha
                Qt.callLater(() => { if (linha && linha.visible && linha.recebeTrave) linha.forceActiveFocus() })
            }
        }
        Keys.onDeletePressed: e => { if (descarta && !e.isAutoRepeat) descartar.clicked() }
        Keys.onDownPressed: andar(true)
        Keys.onUpPressed: andar(false)

        function andar(adiante) {
            let alvo = linha
            do {
                alvo = alvo.nextItemInFocusChain(adiante)
                const dono = grupo.subir(alvo, i => i.grupo || i.noLugarDe)
                if (dono !== linha) {
                    if (dono?.noLugarDe)
                        alvo.forceActiveFocus(adiante ? Qt.TabFocusReason : Qt.BacktabFocusReason)
                    else if (dono?.grupo)
                        dono.forceActiveFocus()
                    return
                }
            } while (alvo !== linha)
        }

        GridLayout {
            id: dados
            Layout.fillWidth: true
            columns: Tema.estreito ? 1 : 2
            columnSpacing: Tema.e3
            rowSpacing: Tema.e2
            HoverHandler {
                onPointChanged: if (hovered && linha.recebeTrave && !rolagem.moving) tela.atual = linha
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: Tema.e3
                Rectangle {
                    Layout.preferredWidth: Tema.medida.campo
                    Layout.preferredHeight: Tema.medida.campo
                    radius: width / 2
                    color: Tema.circulo
                    Icone {
                        objectName: "iconeDoRascunho"
                        anchors.centerIn: parent
                        nome: tela.iconeDoTipo(linha.modelData.tipo)
                        tamanho: Tema.raioCartao
                        cor: Tema.acao
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Tema.e1
                    Text {
                        id: nome
                        text: (linha.gerente ? linha.modelData.usuarioNome + " (desativado) · " : "")
                              + linha.modelData.tipoNome + " · " + tela.textoVisivel(linha.modelData.titulo)
                        textFormat: Text.PlainText
                        color: linha.corDoTexto
                        font.family: Tema.texto
                        font.weight: Font.DemiBold
                        font.pixelSize: Tema.letra.lista.pixelSize
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                    Text {
                        id: situacao
                        text: (linha.modelData.emAndamento ? "Em andamento · " : "")
                              + tela.textoVisivel(tela.situacaoTexto(linha.modelData))
                        textFormat: Text.PlainText
                        color: tela.emVermelho(linha.modelData) ? Tema.erro : linha.corDoApoio
                        font: Tema.letra.apoio
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                }
            }
            GridLayout {
                Layout.alignment: Qt.AlignRight
                columns: Tema.estreito && linha.gerente ? 1 : 2
                columnSpacing: Tema.e2
                rowSpacing: Tema.e1
                Botao {
                    id: descartar
                    visible: linha.descarta
                    text: linha.gerente ? "Descartar como gerente" : "Descartar"
                    tipo: "perigoSuave"
                    pequeno: true
                    onClicked: linha.gerente ? tela.descartarTrabalhoDeDesativado(linha.modelData) : tela.descartarMeuTrabalho(linha.modelData)
                }
                Botao {
                    id: continuar
                    visible: !linha.anterior
                    text: linha.modelData.jaConcluida ? "Ver conclusão" : linha.gerente ? "Abrir como gerente" : "Continuar"
                    tipo: "secundario"
                    pequeno: true
                    enabled: linha.abre
                    onClicked: linha.gerente ? tela.abrirTrabalhoDeDesativado(linha.modelData) : ServicosDaTela.retomarTrabalho(linha.modelData)
                }
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: Tema.medida.margem
        anchors.rightMargin: Tema.medida.margem
        anchors.topMargin: Tema.fino ? Tema.e3 : Tema.medida.topo
        spacing: Tema.e2
        Cabecalho {
            titulo: "Rascunhos"
            sensivel: true
            subtitulo: "Fichas guardadas para terminar depois · nada definitivo é concluído sozinho"
            Layout.fillWidth: true
        }
        BuscaDaLista {
            id: buscaRascunhos
            icone: "busca"
            altura: Tema.medida.busca
            tamanhoFonte: Tema.letra.lista.pixelSize
            dica: "Buscar por título, tipo, data ou conteúdo"
            Layout.fillWidth: true
            onAbrirResultado: tela.focarPrimeira()
            Keys.onDownPressed: tela.focarPrimeira()
            onEditado: tela.rascunhoInicial = ""
        }
        Flickable {
            id: rolagem
            objectName: "rolagemDosRascunhos"
            ArrastoLista {}
            SeguirFoco { rolagem: rolagem }
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: width
            contentHeight: coluna.y + coluna.implicitHeight + Tema.e6
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}

            ColumnLayout {
                id: coluna
                width: Math.min(rolagem.width - Tema.e4, Tema.medida.janelinhaMaxima + 2 * Tema.medida.linha)
                x: (rolagem.width - width) / 2
                y: Tema.e3
                spacing: Tema.medida.entreCartoes
                EstadoVazio {
                    objectName: "rascunhosVazio"
                    visible: tela.carregou && !tela.falha && (tela.buscando ? consulta.recebeu && !tela.resultados.length : tela.vazia)
                    icone: "rascunho"
                    titulo: tela.buscando ? "Nenhum rascunho encontrado" : "Nenhum rascunho guardado"
                    texto: tela.buscando ? "" : "Aqui ficam as fichas que você deixou para terminar depois. Ao sair de uma ficha sem terminar (peça, cliente, recebimento…), escolha “Anotar”: ela fica guardada aqui, do jeito que estava. Quando voltar, toque em “Continuar” e complete o que falta."
                    Layout.fillWidth: true
                }
                Botao {
                    visible: tela.falha
                    text: "Tentar de novo"
                    onClicked: tela.carregar()
                }
                Nota {
                    visible: !!tela.trabalhos?.relogioRecuado
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    text: "Confira a data e a hora deste computador. O relógio parece atrasado. Nenhum rascunho foi marcado como abandonado."
                    color: Tema.atencao
                    font: Tema.letra.apoio
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
                Faixa {
                    titulo: "Rascunhos encontrados"
                    visible: achados.modelo.length > 0
                    Layout.fillWidth: true
                    Grupo {
                        id: achados
                        modelo: tela.resultados
                        delegate: Trabalho { grupo: achados }
                    }
                }
                Faixa {
                    titulo: "Meus rascunhos"
                    visible: minhas.modelo.length > 0
                    Layout.fillWidth: true
                    Grupo {
                        id: minhas
                        modelo: !tela.buscando && tela.trabalhos?.meus ? tela.trabalhos.meus : []
                        delegate: Trabalho { grupo: minhas }
                    }
                }
                // DR-6 / REC-4: rascunhos vindos num backup restaurado de outro caixa.
                Faixa {
                    titulo: "Vieram do computador anterior"
                    visible: anteriores.modelo.length > 0
                    Layout.fillWidth: true
                    Nota {
                        text: "Vieram no backup restaurado. Só quem começou pode descartar."
                        font: Tema.letra.apoio
                        Layout.fillWidth: true
                    }
                    Grupo {
                        id: anteriores
                        modelo: !tela.buscando && tela.trabalhos?.deOutroCaixa ? tela.trabalhos.deOutroCaixa : []
                        delegate: Trabalho { grupo: anteriores }
                    }
                }
                // 7b / REC-2: rascunhos de usuários desativados (exceção do gerente, registrada no histórico).
                Faixa {
                    titulo: "De usuários desativados"
                    visible: desativados.modelo.length > 0
                    Layout.fillWidth: true
                    Nota {
                        text: "O acesso do gerente fica registrado no histórico."
                        font: Tema.letra.apoio
                        Layout.fillWidth: true
                    }
                    Grupo {
                        id: desativados
                        modelo: !tela.buscando && tela.trabalhos?.deUsuariosDesativados ? tela.trabalhos.deUsuariosDesativados : []
                        delegate: Trabalho { grupo: desativados }
                    }
                }
                // DR-3: para o gerente, só a existência de rascunhos de outros usuários ativos.
                Nota {
                    visible: !tela.buscando && !!(tela.trabalhos && tela.trabalhos.outrosAtivos && tela.trabalhos.outrosAtivos.totalTrabalhos > 0)
                    text: {
                        const o = tela.trabalhos && tela.trabalhos.outrosAtivos ? tela.trabalhos.outrosAtivos : { totalTrabalhos: 0, usuariosComTrabalho: 0 }
                        return "Há " + o.totalTrabalhos + (o.totalTrabalhos === 1 ? " rascunho guardado de " : " rascunhos guardados de ")
                               + o.usuariosComTrabalho + (o.usuariosComTrabalho === 1 ? " outro usuário ativo" : " outros usuários ativos")
                               + " neste caixa (cada usuário abre só os seus)."
                    }
                    font: Tema.letra.apoio
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                    Layout.topMargin: Tema.e1
                }

            }
        }
    }

    Rectangle {
        parent: tela.atual
        visible: !!tela.atual
        width: Tema.medida.trave
        height: parent ? parent.height : 0
        color: Tema.acao
    }

    PerguntaMotivo { id: motivoTrabalhoGerente }

    Painel {
        id: descarte
        property var item
        property bool gerente
        property string antes
        property bool enviando: false
        width: Math.min(Tema.medida.janelinha, Tema.largura - 2 * Tema.medida.margem)
        titulo: gerente ? "Descartar trabalho de " + (item?.usuarioNome || "") + "?" : "Descartar este rascunho?"

        function perguntar(trabalho, doGerente) {
            item = trabalho
            gerente = doGerente
            antes = trabalho.motivoDescarte || ""
            motivo.texto = antes
            motivo.erro = ""
            open()
        }
        function guardar(texto) {
            const r = Api.chamar("trabalho_motivo_guardar", {id:item.id, motivo:texto})
            if (!r.ok || r.dados?.retirados?.length) {
                motivo.erro = r.erro || "Por segurança, um código ficou fora do motivo guardado."
                return false
            }
            item.motivoDescarte = texto
            return true
        }
        voltarUmPasso: () => {
            if (enviando) return true
            if (antes === motivo.texto) return false
            ServicosDaTela.confirmarDescarteOuAnotarNaJanelinha("Anotar o motivo?",
                "Só o motivo está em edição. O rascunho continua guardado.", descarte,
                () => guardar(antes), () => guardar(motivo.texto))
            return true
        }
        function confirmar() {
            if (enviando) return
            const m = motivo.texto.trim()
            if (gerente && !m) {
                motivo.erro = "Conte por que vai descartar este rascunho."
                motivo.focarSempre()
                return
            }
            const pedido = {id: item.id, resumoEsperado: item.resumoSha256,
                            motivo: m || "Descartado pelo usuário nos Rascunhos"}
            enviando = true
            if (gerente)
                ServicosDaTela.chamarGerente("trabalho_gerente_descartar", pedido, terminar)
            else
                terminar(Api.chamar("trabalho_descartar", pedido))
        }
        function terminar(r) {
            enviando = false
            if (r.ok) {
                close()
                ServicosDaTela.avisar(gerente ? "Rascunho do usuário desativado descartado." : "Rascunho descartado.", "ok")
                tela.carregar()
            } else {
                motivo.erro = r.erro
                ServicosDaTela.oferecerReferencia(r, descarte)
            }
        }
        onOpened: motivo.focarSempre()
        contentItem: ColumnLayout {
            spacing: Tema.e3
            MioloDaJanelinha {
                campoAVista: true
                Nota {
                    text: descarte.item ? "O rascunho “" + tela.textoVisivel(descarte.item.titulo) + "” (" + descarte.item.tipoNome
                          + ") será descartado e ficará anotado no histórico." : ""
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
                Campo {
                    id: motivo
                    rotulo: descarte.gerente ? "Motivo do descarte pelo gerente" : "Motivo"
                    dica: descarte.gerente ? "Informe o motivo" : "Opcional"
                    maximo: 200
                    corretor: "*"
                    valorEnviado: d => d.motivo
                    Layout.fillWidth: true
                    onEditado: descarte.guardar(texto)
                    onConfirmado: confirmarDescarte.forceActiveFocus()
                }
            }
            Botao {
                id: confirmarDescarte
                text: "Descartar rascunho"
                tipo: "perigoSuave"
                enabled: !descarte.enviando
                Layout.alignment: Qt.AlignRight
                onClicked: descarte.confirmar()
            }
        }
    }
}
