import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Peças: busca única (código, nome, marca, carro...) e lista de resultados.
FocusScope {
    id: tela
    objectName: "telaPecas"
    readonly property var janela: ApplicationWindow.window
    // Nome desta tela no "voltar" de uma tela aberta pela navegação guiada.
    readonly property string nomeNaNavegacao: "Peças"
    // Unidades de medida (0.9.18): T da janela de 24 horas das vendas = a
    // abertura desta pílula (cada abertura empilha uma tela nova; enquanto
    // ela fica aberta, T não muda).
    readonly property string abertaEm: new Date().toISOString()
    property string buscaInicial: ""
    property bool abrirPendenciasXml: false
    // 024 T118: o "Continuar" dos Rascunhos volta à importação aberta aqui. O preenchimento mora na janelinha.
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""
    readonly property bool rascunhoFalhou: !!importador.item && importador.item.rascunhoFalhou
    function guardarRascunhoAgora() { return !importador.item || importador.item.guardarAgora() }
    function temRascunhoSignificativo() { return !!importador.item && importador.item.temTrabalho }
    // A janelinha só é montada quando alguém a chama: a tela abre leve.
    function importacao() {
        importador.active = true
        return importador.item
    }
    // N04 (dev.3.3, passo 7.5): a lista é contínua, sem páginas. As peças vêm do
    // núcleo em partes, na ordem da lista inteira, e a próxima parte vem sozinha
    // quando a rolagem (ou o teclado) chega perto do fim. Nenhum botão de página
    // nem de "carregar mais". Uma peça que já está na lista não entra de novo.
    ListModel { id: pecas }
    property int total: 0
    property bool temMais: false
    readonly property int tamanhoParte: 100
    // Onde a próxima parte começa (as `lidas` e a chave da última linha,
    // `continuar`, que o núcleo devolve com cada parte: R-2, a parte seguinte
    // vem depois da última linha vista, e não pelo deslocamento) e os ids que
    // já estão na lista.
    property int lidas: 0
    property string continuar: ""
    property var vistas: ({})
    property int diferentes: 0
    property bool carregando: false
    property int pendenciasXml: 0
    property bool buscou: false
    // Para os testes das telas (--textos-da-tela): o texto da busca cujo
    // resultado está na lista.
    property string textoDaLista: ""
    // H09 (7.6): a busca digitada roda fora da linha da janela, pelo canal
    // desta tela (a última vence: a resposta de uma busca velha não chega).
    readonly property string canal: "pecas-" + Api.novaChave()
    // Uma busca pedida e ainda sem resposta.
    property bool buscando: false

    // T038 (achado 10 da revisão 22, R1.33, D24): o número da faixa é o mesmo do aviso `xml_pendencias` e do menu,
    // sem as disputas (que esperam o gerente em Diferenças entre caixas).
    function atualizarPendenciasXml() {
        const m = Api.chamar("menu")
        if (!m.ok || !m.dados || !Array.isArray(m.dados.todos))
            return
        const f = m.dados.todos.find(x => x.id === "pecas")
        pendenciasXml = f ? (f.pendencias || 0) : 0
    }

    // D22 (porta única): as pendências se resolvem só no assistente.
    function abrirAssistente() {
        janela.abrir("TelaPendenciasXml", {})
    }

    // A busca digitada (e "Mostrar inativas"): fora da linha da janela.
    function novaBusca() {
        const texto = busca.texto
        const comeco = Date.now()
        buscando = true
        Api.consultar(canal, "produtos_buscar", {
            texto: texto,
            inativas: inativas.checked,
            limite: tamanhoParte,
            deslocamento: 0
        }, r => {
            buscando = false
            mostrar(r, texto, "", tamanhoParte)
            anotarBusca(comeco, texto)
        })
    }

    // T067 (bug 22, BUG-20261121-QL7R; texto N do proprietário, 21/11/2026): o
    // Enter só abre a peça marcada quando a lista na tela é a da busca do texto
    // que está no campo. O leitor de código de barras "digita" o código em
    // poucos milissegundos e manda o Enter na hora, antes de a espera de 160 ms
    // (espera) soltar a busca: a lista ainda era a de antes, e o Enter abria a
    // ficha da peça consultada antes. Agora, nesse caso, a busca do texto atual
    // sai na hora e a pessoa escolhe na lista (como no EscolherPeca); o texto
    // fica selecionado, para a próxima leitura trocar o código em vez de se
    // juntar a ele. Com a lista já certa, o Enter abre a peça marcada, como
    // sempre. (Sai o RC2-4, que abria sozinho a 1ª peça quando a busca a
    // caminho chegasse: a pessoa via a ficha sem ter visto a lista.)
    function confirmar() {
        if (espera.running || buscando || textoDaLista !== busca.texto) {
            if (espera.running || !buscando) {
                espera.stop()
                novaBusca()
            }
            busca.focar()
            return
        }
        abrirPeca(lista.currentIndex)
    }

    // A lista do começo. Com manterSelecao (ao voltar de uma peça), lê de novo
    // até onde a pessoa já tinha rolado e fica na mesma peça, se ela ainda
    // estiver na lista.
    function buscar(manterSelecao) {
        // Pelo caminho de sempre (ao voltar de uma peça, depois de importar):
        // esta leitura é a mais nova, e a busca que estava a caminho não vale.
        Api.esquecer(canal)
        buscando = false
        const anterior = manterSelecao && lista.currentIndex >= 0 && lista.currentIndex < pecas.count
                         ? pecas.get(lista.currentIndex).id : ""
        const ate = manterSelecao ? Math.max(pecas.count, tamanhoParte) : tamanhoParte
        const texto = busca.texto
        const comeco = Date.now()
        mostrar(parte(0, Math.min(ate, 1000), ""), texto, anterior, ate)
        anotarBusca(comeco, texto)
    }

    // A lista do começo com a primeira parte (r) da busca de `texto`: lê mais
    // até `ate` e fica na peça `anterior`, se ela ainda estiver na lista.
    function mostrar(r, texto, anterior, ate) {
        if (r.ok) {
            textoDaLista = texto
            pecas.clear()
            lidas = 0
            continuar = ""
            vistas = {}
            diferentes = 0
            total = r.dados.total || 0
            acrescentar(r.dados)
            while (temMais && pecas.count < ate) {
                if (!maisUmaParte(Math.min(ate - pecas.count, 1000)))
                    break
            }
            let indice = pecas.count > 0 ? 0 : -1
            if (anterior !== "") {
                for (let i = 0; i < pecas.count; i++) {
                    if (pecas.get(i).id === anterior) {
                        indice = i
                        break
                    }
                }
            }
            lista.currentIndex = indice
            if (indice <= 0)
                janela.rolarSuave(lista, lista.originY)
        } else {
            janela.avisar(r.erro, "erro")
        }
        buscou = true
    }

    // Para os testes das telas (--textos-da-tela): quando a lista de uma busca
    // ficou pronta e quanto levou desde o pedido (TESTE_BUSCA_PRONTA:<quando,
    // em ms desde 1970>:<ms>:<texto>).
    function anotarBusca(comeco, texto) {
        if (!!janela && janela.textosDaTela === true)
            console.info("TESTE_BUSCA_PRONTA:" + Date.now() + ":" + (Date.now() - comeco) + ":" + texto)
    }

    // Uma parte da lista, depois das que já vieram (na ordem da lista inteira).
    function parte(desde, quantas, depois) {
        return Api.chamar("produtos_buscar", {
            texto: busca.texto,
            inativas: inativas.checked,
            limite: quantas,
            deslocamento: desde,
            continuar: depois
        })
    }

    function acrescentar(dados) {
        const chegaram = dados.itens || []
        const novas = []
        for (const p of chegaram) {
            if (!vistas[p.id]) {
                vistas[p.id] = true
                novas.push(p)
            }
        }
        lidas = dados.lidas || 0
        continuar = dados.continuar || ""
        diferentes += novas.length
        if (novas.length > 0)
            pecas.append(novas)
        temMais = !!dados.temMais && chegaram.length > 0
    }

    // A próxima parte, no fim da lista. Devolve se veio.
    function maisUmaParte(quantas) {
        // Com uma busca nova a caminho, a lista na tela já é velha.
        if (!temMais || carregando || buscando)
            return false
        carregando = true
        const r = parte(lidas, quantas || tamanhoParte, continuar)
        if (r.ok)
            acrescentar(r.dados)
        else {
            temMais = false
            janela.avisar(r.erro, "erro")
        }
        carregando = false
        return r.ok
    }

    // Perto do fim (a última linha à vista a 30 do fim, ou a linha atual nas
    // 12 últimas, pelo teclado): a próxima parte vem sozinha. Antes de a lista
    // se arrumar na tela não há linha à vista (-1), e nada vem antes da hora.
    function talvezMais() {
        if (!temMais || carregando || lista.count === 0)
            return
        const ultimaAVista = lista.indexAt(lista.width / 2, lista.contentY + lista.height - 1)
        if (ultimaAVista >= lista.count - 30 || lista.currentIndex >= lista.count - 12)
            Qt.callLater(maisUmaParte)
    }

    function abrirPeca(indice) {
        // T058 (pedido do proprietário, 20/11/2026): com uma janelinha aberta
        // por cima (ex.: Pendências de identificação), o toque que passa por
        // ela não abre a peça da linha de trás. O Qt entrega o toque também às
        // linhas de baixo da janelinha (TapHandler); a tela de trás fica como
        // estava.
        if ((janela.janelinhasAbertas || []).some(j => janela.janelinhaViva(j)))
            return
        if (indice >= 0 && indice < pecas.count)
            janela.abrir("TelaPeca", { produtoId: pecas.get(indice).id })
    }

    function novaPeca() {
        janela.abrir("TelaPeca", { produtoId: "" })
    }

    function focarBusca() {
        busca.focar()
    }

    // O Esc e a seta fazem o mesmo (D-V3, decidida pelo dono em 07/11/2026:
    // com a busca preenchida, os dois voltam direto). limparBuscaAntes só
    // limparia a busca antes se a regra mudasse em Main.
    function aoEsc(daSeta) {
        if (busca.texto !== "" && janela.limparBuscaAntes(daSeta)) {
            busca.texto = ""
            novaBusca()
        } else {
            janela.voltar()
        }
    }

    Timer {
        id: espera
        interval: 160
        onTriggered: tela.novaBusca()
    }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active
        onActivated: tela.novaPeca()
    }

    // Setas e Page Up/Down mexem na lista enquanto se digita na busca, pela
    // lista inteira (N04): na última linha, a próxima parte vem antes de andar.
    Keys.onDownPressed: {
        if (lista.currentIndex >= lista.count - 1)
            tela.maisUmaParte()
        lista.currentIndex = Math.min(lista.currentIndex + 1, lista.count - 1)
    }
    Keys.onUpPressed: lista.currentIndex = Math.max(lista.currentIndex - 1, 0)
    Keys.onPressed: (evento) => {
        if (evento.key === Qt.Key_PageDown) {
            evento.accepted = true
            if (lista.currentIndex + 8 > lista.count - 1)
                tela.maisUmaParte()
            lista.currentIndex = Math.min(lista.currentIndex + 8, lista.count - 1)
        } else if (evento.key === Qt.Key_PageUp) {
            evento.accepted = true
            lista.currentIndex = Math.max(lista.currentIndex - 8, 0)
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.margem
        // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
        anchors.bottomMargin: 0
        anchors.topMargin: Tema.margem - 12
        spacing: 14

        Cabecalho {
            titulo: "Peças"
            subtitulo: tela.total === 0 ? "Nenhuma peça cadastrada" : tela.total === 1 ? "1 peça cadastrada" : tela.total + " peças cadastradas"
            Layout.fillWidth: true
            Botao {
                text: "Etiquetas"
                icone: "impressora"
                tipo: "discreto"
                onClicked: tela.janela.abrir("TelaEtiquetas", {})
            }
            Botao {
                text: "Importar XML"
                tipo: "secundario"
                onClicked: tela.importacao().abrirCom()
            }
            Botao {
                text: "Nova peça"
                icone: "mais"
                atalho: "F2"
                onClicked: tela.novaPeca()
            }
        }

        Linha {
            spacing: 18
            Layout.fillWidth: true
            Campo {
                id: busca
                icone: "busca"
                atalho: "F11"
                camera: true
                altura: 54
                tamanhoFonte: 18
                dica: Tema.estreito ? "Código, nome ou carro" : "Qualquer código, nome, modelo, marca ou carro (ex.: 8PK1515, pastilha gol 2015)"
                Layout.fillWidth: true
                onEditado: espera.restart()
                onConfirmado: tela.confirmar()
            }
            Marcar {
                id: inativas
                text: "Mostrar inativas"
                onToggled: tela.novaBusca()
            }
        }

        // Aviso contextual persistente de pendências de identificação XML (Fase 4.D):
        // não pode ser dispensado enquanto houver pendências.
        // 016 T052 (R4.6, R4.7): no cartão rosa das notificações.
        CartaoNotificacao {
            objectName: "faixaPendenciasXml"
            visible: tela.pendenciasXml > 0
            Layout.fillWidth: true
            titulo: "Pendências de identificação XML"
            // Contrato §8: o mesmo texto do aviso `xml_pendencias`.
            texto: tela.pendenciasXml === 1
                   ? "1 item de XML espera virar peça."
                   : tela.pendenciasXml + " itens de XML esperam virar peça."
            BotaoCartao {
                objectName: "botaoPendenciasXml"
                text: "Resolver com o assistente"
                principal: true
                onClicked: tela.abrirAssistente()
            }
        }

        RowLayout {
            visible: pecas.count > 0 && !Tema.estreito
            spacing: 18
            Layout.fillWidth: true
            Layout.leftMargin: 18
            Layout.rightMargin: 20
            Layout.topMargin: 4
            // H07: a coluna é a do código do fornecedor (como no celular, "Cód. forn.: …").
            Rotulo { text: "Cód. forn."; Layout.preferredWidth: 84 }
            Rotulo { text: busca.texto.trim() === "" ? "Peça · alteradas por último" : "Peça"; Layout.fillWidth: true }
            Rotulo { text: "Local"; Layout.preferredWidth: 90 }
            Rotulo { text: "Estoque"; horizontalAlignment: Text.AlignRight; Layout.preferredWidth: 104 }
            Rotulo { text: "Revenda"; horizontalAlignment: Text.AlignRight; Layout.preferredWidth: 128 }
        }

        ListView {
            ArrastoLista {}
            id: lista
            objectName: "listaDePecas"
            // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
            footer: FolgaDoFim { objectName: "fimDeListaDePecas" }
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6
            model: pecas
            currentIndex: -1
            highlightMoveDuration: 0
            highlightFollowsCurrentItem: true
            keyNavigationEnabled: false
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            onCurrentIndexChanged: {
                if (currentIndex >= 0)
                    janela.rolarAteIndice(lista, currentIndex, ListView.Contain)
                tela.talvezMais()
            }
            onContentYChanged: tela.talvezMais()
            onCountChanged: tela.talvezMais()
            onHeightChanged: tela.talvezMais()
            delegate: LinhaPeca {
                required property int index
                width: lista.width
                // Ao recomeçar a lista, a linha que está saindo não tem mais peça.
                item: pecas.get(index) || ({})
                indice: index
                atual: lista.currentIndex === index
                onAbrir: tela.abrirPeca(index)
            }

            ColumnLayout {
                anchors.centerIn: parent
                width: Math.min(560, parent.width - 40)
                visible: tela.buscou && pecas.count === 0
                spacing: 14
                Titulo {
                    text: tela.total === 0 ? "Nenhuma peça cadastrada ainda" : "Nada encontrado"
                    font.pixelSize: 32
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
                Nota {
                    text: tela.total === 0
                          ? "Cadastre as peças com os carros em que servem: assim o balcão acha tudo por um campo só."
                          : "Nenhuma peça combina com “" + busca.texto + "”. Tente só uma parte do código ou do nome."
                    font.pixelSize: 16
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
                Botao {
                    visible: tela.total === 0
                    text: "Cadastrar a primeira peça"
                    icone: "mais"
                    Layout.alignment: Qt.AlignHCenter
                    onClicked: tela.novaPeca()
                }
            }
        }
    }

    // Para os testes das telas (--textos-da-tela): quantas linhas a lista tem,
    // quantas peças diferentes, se ainda há mais (1/0) e a linha atual. Sem
    // tamanho: não aparece e não se toca.
    Item {
        readonly property string nomeAcessivel: "TESTE_LISTA:" + pecas.count + ":" + tela.diferentes + ":"
                                                + (tela.temMais ? 1 : 0) + ":" + lista.currentIndex
    }
    // O texto cuja busca está na lista (roteiro telas_busca_rapida.py, 7.6).
    Item {
        readonly property string nomeAcessivel: "TESTE_BUSCA:" + tela.textoDaLista
    }
    // H09 (7.6), só com --textos-da-tela: um relógio de 16 ms anota no registro
    // cada pausa da linha da janela maior que 50 ms (TESTE_PAUSA:<quando, em ms
    // desde 1970>:<pausa em ms>). O roteiro da digitação rápida lê essas linhas.
    Timer {
        property real ultimo: 0
        interval: 16
        repeat: true
        running: !!tela.janela && tela.janela.textosDaTela === true
        onTriggered: {
            const agora = Date.now()
            if (ultimo > 0 && agora - ultimo > 50)
                console.info("TESTE_PAUSA:" + agora + ":" + (agora - ultimo))
            ultimo = agora
        }
    }

    StackView.onActivated: {
        buscar(true)
        atualizarPendenciasXml()
        if (abrirPendenciasXml) {
            abrirPendenciasXml = false
            Qt.callLater(() => tela.abrirAssistente())
        } else if (rascunhoRecuperado) {
            const guardado = rascunhoRecuperado
            rascunhoRecuperado = null
            importacao().continuar(guardado, trabalhoDesativadoId)
        } else {
            // T067: de volta de uma ficha, o texto da busca fica selecionado:
            // uma leitura nova (ou o que se digitar) troca o texto de antes, em
            // vez de se juntar a ele.
            busca.focar()
        }
    }
    Component.onCompleted: {
        busca.texto = buscaInicial
    }
    Component.onDestruction: Api.esquecer(canal)

    Loader {
        id: importador
        active: false
        sourceComponent: ImportarCadastros {
            onImportou: {
                tela.atualizarPendenciasXml()
                tela.buscar()
            }
            onClosed: {
                tela.atualizarPendenciasXml()
                // T083 (OPUS-E-12): como ao voltar da ficha (T067), o texto fica selecionado e a leitura seguinte o troca.
                if (tela.StackView.status === StackView.Active)
                    busca.focar()
            }
        }
    }
}
