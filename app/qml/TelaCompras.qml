import QtCore
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import rustinho

// Compras: lista das notas de entrada e importação do XML.
FocusScope {
    id: tela
    readonly property var janela: ApplicationWindow.window
    readonly property string nomeNaNavegacao: "Compras"
    property var itens: []
    property bool buscou: false
    property string filtro: ""
    property int aguardandoAutorizacao: 0
    property int negadasAutorizacao: 0
    // 0.9.17: arquivos que esperam a importação (faltava o CNPJ da loja). Ficam
    // aqui enquanto a pessoa resolve o requisito; nada é importado sozinho.
    property var pendentes: []
    property string avisoPendentes: ""
    // Notas de outro CNPJ: não entraram (nada foi gravado). Ficam à vista até
    // a pessoa descartar ou sair de Compras.
    property var naoImportadas: []
    // Revisão 35, achado 1: os arquivos da última importação que não entraram ("nome: motivo"), no cartão da tela.
    property var errosImportacao: []
    // E o resumo do que entrou nessa importação (as notas, as peças novas…), no mesmo cartão.
    property string resumoImportacao: ""

    function atualizarContagem() {
        const c = Api.chamar("compras_contagem", {})
        if (c.ok) {
            aguardandoAutorizacao = c.dados.aguardandoAutorizacao || 0
            negadasAutorizacao = c.dados.negadas || 0
        }
    }

    function buscar() {
        const r = Api.chamar("compras_listar", { texto: busca.texto, filtro: tela.filtro, limite: 5000 })
        if (r.ok) {
            itens = r.dados
            lista.currentIndex = itens.length > 0 ? 0 : -1
        } else {
            janela.avisar(r.erro, "erro")
        }
        atualizarContagem()
        buscou = true
    }

    function abrirCompra(indice) {
        if (indice >= 0 && indice < itens.length)
            janela.abrir("TelaCompra", { compraId: itens[indice].id })
    }

    function conferirCompra(indice) {
        if (indice >= 0 && indice < itens.length)
            janela.abrir("TelaCompra", { compraId: itens[indice].id, abrirConferenciaAoAbrir: true })
    }

    // Cada arquivo pode ser um XML, um .zip/.rar com várias notas ou uma pasta.
    // T111 (Achado 2): manda o lote inteiro numa chamada só para o núcleo
    // analisar ambiguidades entre todas as notas e tratar seleção múltipla como pacote.
    function importar(arquivos) {
        // Caminhos (os arquivos que esperavam o requisito já vêm assim).
        const lista = Array.from(arquivos).map(a => /^(file|content):/.test(a.toString()) ? Api.caminho(a.toString()) : a.toString())
        if (lista.length === 0)
            return
        const novas = []
        const erros = []
        const conflitos = []
        // T108 / T111: notas já em Compras, peças novas cadastradas e itens duvidosos para conferência.
        let jaEmCompras = 0
        let pecasCadastradas = 0
        let pendenciasIdentificacao = 0
        pendentes = []
        avisoPendentes = ""
        errosImportacao = []
        resumoImportacao = ""
        function terminar() {
            buscar()
            tela.guardarNaoImportadas(conflitos)
            // N1 da 2ª conferência da T108: UMA mensagem só (o aviso mostra uma de cada vez e a de depois troca a de
            // antes). Com erro, ela é de erro e leva também as notas importadas e as que já estavam em Compras.
            const partes = []
            if (novas.length > 1)
                partes.push(erros.length > 0
                            ? novas.length + " notas importadas."
                            : novas.length + " notas importadas. Abra cada uma para conferir e lançar.")
            if (pecasCadastradas > 0)
                partes.push(pecasCadastradas === 1 ? "1 peça nova cadastrada automaticamente."
                                                   : pecasCadastradas + " peças novas cadastradas automaticamente.")
            if (pendenciasIdentificacao > 0)
                partes.push(pendenciasIdentificacao === 1
                            ? "1 item com identificação duvidosa enviado para conferência em Peças."
                            : pendenciasIdentificacao + " itens com identificação duvidosa enviados para conferência em Peças.")
            if (jaEmCompras > 0)
                partes.push(jaEmCompras === 1 ? "1 nota já estava em Compras e não entrou de novo."
                                              : jaEmCompras + " notas já estavam em Compras e não entraram de novo.")
            // Revisão 35, achado 1: o aviso tem até 4 linhas, e os arquivos que não entraram eram justamente o que
            // sumia. Agora eles ficam no cartão "não entraram", na tela, com o motivo de cada um e o resumo do que
            // entrou; o aviso só diz quantos (cabe sempre).
            if (erros.length > 0) {
                tela.resumoImportacao = partes.join(" ")
                tela.errosImportacao = erros.slice()
                janela.avisar(erros.length === 1 ? "1 arquivo não entrou. O motivo está na tela."
                                                 : erros.length + " arquivos não entraram. Os motivos estão na tela.",
                              "erro")
            } else if (partes.length > 1) {
                // Revisão 35, achado 1b: duas partes ou mais não cabiam no aviso na menor janela (as 4 davam 8 linhas
                // a 340 px, e o aviso mostra 4) e sumiam em 4 s. O resumo fica no cartão "Importação concluída", uma
                // parte por linha, até o "Fechar"; o aviso só diz onde ele está (cabe sempre). Com uma nota, a Compra
                // abre por cima, e esta tela fica viva embaixo (a pilha empilha), com o cartão à espera.
                tela.resumoImportacao = partes.join("\n")
                janela.avisar("Importação concluída. O resumo está na tela de Compras.", "ok")
            } else if (partes.length > 0)
                janela.avisar(partes.join(" "), "ok")
            if (novas.length === 1)
                janela.abrir("TelaCompra", { compraId: novas[0].id })
        }
        // FALHA-04: uma chave para a importação deste lote.
        const chaveLote = Api.novaChave()
        Api.gravarDemorado("compra_importar", { caminhos: lista },
                           lista.length > 1 ? "Importando " + lista.length + " arquivos…" : "Importando o XML…", r => {
            if (r.ok) {
                // Nota de outro CNPJ não entra: vem em "conflitos" (caso 2b).
                for (const c of r.dados.compras)
                    novas.push(c)
                for (const e of r.dados.erros)
                    erros.push(e)
                for (const c of r.dados.conflitos)
                    conflitos.push(c)
                jaEmCompras += r.dados.jaEmCompras || 0
                pecasCadastradas += r.dados.pecasCadastradas || 0
                pendenciasIdentificacao += r.dados.pendenciasIdentificacao || 0
                terminar()
            } else if (tela.janela.guiar(r.campo, r.erro, ok => tela.voltouDaGuia(ok))) {
                // Falta o CNPJ da loja: a navegação guiada leva a
                // Configurações › Loja; os arquivos ficam esperando aqui.
                tela.pendentes = lista
            } else {
                erros.push(lista.length === 1 ? nomeArquivo(lista[0]) + ": " + r.erro : r.erro)
                terminar()
            }
        }, chaveLote)
    }

    // Volta da navegação guiada: os arquivos continuam esperando. Com o
    // requisito satisfeito, confere se eles continuam no lugar; a pessoa
    // manda importar (nada é importado sozinho).
    function voltouDaGuia(satisfeito) {
        if (!satisfeito || pendentes.length === 0)
            return
        const c = Api.chamar("arquivos_conferir", { arquivos: pendentes })
        if (c.ok && c.dados.faltam.length > 0) {
            pendentes = c.dados.existem
            avisoPendentes = "Não estão mais no lugar e ficaram de fora: "
                    + c.dados.faltam.map(a => nomeArquivo(a)).join(", ") + "."
        }
    }

    // D-IMG-1 (21/11/2026): a mesma nota em dois arquivos diferentes conta e aparece
    // uma única vez, agrupando os nomes dos arquivos em `arquivos`.
    function chaveDaNota(c) {
        if (c.chave && String(c.chave).trim() !== "")
            return "chave|" + String(c.chave).trim()
        return (c.numero || "") + "|" + (c.serie || "") + "|" + (c.emitenteDocumento || "") + "|" + (c.destinatarioDocumento || "")
    }
    function arquivosDaNota(c) {
        if (c.arquivos && c.arquivos.length > 0)
            return c.arquivos
        return c.arquivo ? [c.arquivo] : []
    }
    function textoArquivosDaNota(c) {
        const lista = arquivosDaNota(c)
        if (lista.length <= 1)
            return lista[0] || ""
        return lista[0] + "  (+" + (lista.length - 1) + (lista.length === 2 ? " arquivo)" : " arquivos)")
    }
    function guardarNaoImportadas(conflitos) {
        const mapa = {}
        const atual = naoImportadas.map(x => {
            const copia = Object.assign({}, x, { arquivos: arquivosDaNota(x).slice() })
            mapa[chaveDaNota(copia)] = copia
            return copia
        })
        let primeiraNova = null
        for (const c of conflitos) {
            const k = chaveDaNota(c)
            if (mapa[k]) {
                for (const a of arquivosDaNota(c)) {
                    if (mapa[k].arquivos.indexOf(a) < 0)
                        mapa[k].arquivos.push(a)
                }
                mapa[k].arquivo = mapa[k].arquivos.join(", ")
            } else {
                const nova = Object.assign({}, c, { arquivos: arquivosDaNota(c).slice() })
                mapa[k] = nova
                atual.push(nova)
                if (!primeiraNova)
                    primeiraNova = nova
            }
        }
        naoImportadas = atual
        if (primeiraNova)
            conflitoCnpj.mostrar(primeiraNova)
    }
    // T054-C2-R7: protege contra clique duplo rápido em "Descartar" (evita descartar a nota que subiu).
    Timer {
        id: travaDescartar
        interval: 400
    }
    function descartarNaoImportada(c, daJanelinha) {
        if (!c || travaDescartar.running)
            return
        travaDescartar.restart()
        // T054: a lista não volta para o começo depois de descartar uma nota.
        const onde = listaNaoImportadas.contentY
        naoImportadas = naoImportadas.filter(x => chaveDaNota(x) !== chaveDaNota(c))
        Qt.callLater(() => {
            // T054-R3 da revisão: refaz a lista antes de ler a altura dela (preservação silenciosa de posição).
            listaNaoImportadas.forceLayout()
            listaNaoImportadas.contentY = Math.max(0, Math.min(onde, Math.max(0, listaNaoImportadas.contentHeight - listaNaoImportadas.height)))
        })
    }

    function nomeArquivo(url) {
        const t = decodeURIComponent(url.toString())
        return t.substring(Math.max(t.lastIndexOf("/"), t.lastIndexOf("\\")) + 1)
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
            buscar()
        } else {
            janela.voltar()
        }
    }

    Timer {
        id: espera
        interval: 200
        onTriggered: tela.buscar()
    }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active
        onActivated: escolherImportacao.open()
    }

    Keys.onDownPressed: lista.currentIndex = Math.min(lista.currentIndex + 1, lista.count - 1)
    Keys.onUpPressed: lista.currentIndex = Math.max(lista.currentIndex - 1, 0)

    FileDialog {
        id: seletor
        // D-IMG-6: informa explicitamente que dá para selecionar vários arquivos.
        title: "Escolha os XMLs das notas de compra (ou arquivos .zip / .rar)"
        fileMode: FileDialog.OpenFiles
        // Começa na pasta Downloads, onde costumam ficar os XML baixados do e-mail.
        currentFolder: StandardPaths.standardLocations(StandardPaths.DownloadLocation)[0]
        nameFilters: ["XML, ZIP ou RAR (*.xml *.XML *.zip *.ZIP *.rar *.RAR)", "Todos os arquivos (*)"]
        onAccepted: tela.importar(selectedFiles)
    }

    // T107 (texto Q do proprietário, 21/11/2026): uma pasta inteira, com as subpastas, como em Peças › Trazer
    // cadastros pelo XML. A pasta vai à mesma importação dos arquivos (o núcleo lê os XMLs, .zip e .rar de dentro).
    FolderDialog {
        id: seletorPasta
        title: "Escolha a pasta com os XMLs das notas de compra"
        currentFolder: StandardPaths.standardLocations(StandardPaths.DownloadLocation)[0]
        onAccepted: tela.importar([selectedFolder])
    }

    // 016 (pedido do proprietário, 09/12/2026: "O comportamento da tela de Compras deve ser igual à tela Peças"):
    // a janelinha do Importar XML, no estilo de Peças › Trazer cadastros pelo XML. Cada botão fecha a janelinha e
    // abre a janela do sistema; a importação segue a mesma de antes (tela.importar). Também dá para arrastar.
    Painel {
        id: escolherImportacao
        titulo: "Trazer notas de compra pelo XML"
        tamanhoTitulo: 32
        width: Math.min(680, Tema.largura - 24)

        contentItem: Item {
            implicitWidth: colunaImportacao.implicitWidth
            implicitHeight: colunaImportacao.implicitHeight

            DropArea {
                anchors.fill: parent
                keys: ["text/uri-list"]
                onDropped: (evento) => {
                    if (evento.hasUrls) {
                        const urls = evento.urls
                        escolherImportacao.close()
                        tela.importar(urls)
                    }
                }
            }

            ColumnLayout {
                id: colunaImportacao
                anchors.fill: parent
                spacing: 14

                Nota {
                    text: "Use os XMLs das notas dos fornecedores. Cada nota entra em Compras, em rascunho: "
                          + "o estoque e o financeiro só mudam quando ela for lançada."
                    font.pixelSize: 14
                    Layout.fillWidth: true
                }
                Linha {
                    spacing: 10
                    Layout.fillWidth: true
                    Botao {
                        text: "Escolher arquivos"
                        icone: "mais"
                        tipo: "principal"
                        onClicked: { escolherImportacao.close(); seletor.open() }
                    }
                    Botao {
                        text: "Escolher uma pasta"
                        visible: !Tema.celular
                        tipo: "secundario"
                        onClicked: { escolherImportacao.close(); seletorPasta.open() }
                    }
                    Item { Layout.fillWidth: true }
                }
                Nota {
                    text: Tema.celular
                          ? "Dá para escolher vários .xml ou um .zip ou .rar com os XMLs dentro."
                          : "Dá para escolher vários .xml, um .zip ou .rar com os XMLs dentro ou uma pasta inteira (com subpastas). Também dá para arrastar para cá."
                    font.pixelSize: 13
                    Layout.fillWidth: true
                }
            }
        }
    }

    ConflitoCnpj {
        id: conflitoCnpj
        onDescartar: (c) => tela.descartarNaoImportada(c, true)
        // T054 (pedido do proprietário, 20/11/2026): com a janelinha aberta, o
        // "Mostrar valores" do canto da tela continua à vista e clicável, no
        // mesmo lugar (é o mesmo controle, que passa para cima do véu).
        onOpened: cabecalhoDeCompras.levarOlho(conflitoCnpj)
        onClosed: cabecalhoDeCompras.devolverOlho()
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.margem
        // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
        anchors.bottomMargin: 0
        anchors.topMargin: Tema.margem - 12
        spacing: 14

        Cabecalho {
            id: cabecalhoDeCompras
            sensivel: true
            titulo: "Compras"
            // D-IMG-6: informa que é possível escolher vários arquivos ou arrastá-los para a tela.
            // Em janela muito estreita (< 440 px), versão compacta preserva a busca visível em 340 × 480.
            subtitulo: Tema.largura < 440
                       ? "Importe ou arraste XMLs de notas"
                       : "Importe os XMLs das notas dos fornecedores (escolha vários arquivos ou arraste para cá)"
            Layout.fillWidth: true
            // 016 (pedido do proprietário, 09/12/2026): como em Peças, o topo só tem o "Importar XML"; ele abre a
            // janelinha com a escolha de arquivos ou de pasta (escolherImportacao).
            Botao {
                text: "Importar XML"
                icone: "mais"
                atalho: "F2"
                onClicked: escolherImportacao.open()
            }
        }

        // Arquivos esperando o CNPJ da loja (navegação guiada).
        // 016 T052 (R4.6, R4.7): as faixas de Compras no cartão rosa das notificações, com as cores fixas dentro.
        CartaoNotificacao {
            id: faixaEsperandoImportar
            objectName: "faixaEsperandoImportar"
            // T042: por cima da linha da barra de pesquisa logo abaixo: o halo da barra passa atrás, não por cima.
            z: 1
            visible: tela.pendentes.length > 0
            titulo: "Esperando para importar"
            texto: tela.pendentes.map(a => tela.nomeArquivo(a)).join(" · ")
            Layout.fillWidth: true
            Text {
                visible: tela.avisoPendentes !== ""
                text: tela.avisoPendentes
                textFormat: Text.PlainText
                color: faixaEsperandoImportar.fixaErro
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: 14
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Flow {
                spacing: 12
                Layout.fillWidth: true
                BotaoCartao {
                    objectName: "botaoImportarAgora"
                    text: "Importar agora"
                    onClicked: tela.importar(tela.pendentes)
                }
                BotaoCartao {
                    text: "Desistir"
                    principal: false
                    onClicked: {
                        tela.pendentes = []
                        tela.avisoPendentes = ""
                    }
                }
            }
        }

        // Revisão 35, achado 1: os arquivos da última importação que não entraram, cada um com o motivo, inteiros
        // (sem corte). Muitos? A lista rola, numa altura limitada, como a de outro CNPJ. "Fechar" só tira da tela.
        CartaoNotificacao {
            id: cartaoNaoEntraram
            objectName: "cartaoArquivosNaoEntraram"
            z: 1
            visible: tela.errosImportacao.length > 0
            titulo: tela.errosImportacao.length === 1 ? "1 arquivo não entrou"
                                                       : tela.errosImportacao.length + " arquivos não entraram"
            texto: (tela.resumoImportacao !== "" ? tela.resumoImportacao + "\n" : "")
                   + (tela.errosImportacao.length === 1 ? "Confira o arquivo e importe de novo."
                                                        : "Confira os arquivos e importe de novo.")
            Layout.fillWidth: true
            ListView {
                ArrastoLista {}
                id: listaNaoEntraram
                objectName: "listaArquivosNaoEntraram"
                Layout.fillWidth: true
                Layout.preferredHeight: Math.min(contentHeight, Math.max(Tema.baixo ? 110 : 150, tela.height * 0.4 - 90))
                clip: true
                spacing: 4
                boundsBehavior: Flickable.StopAtBounds
                model: tela.errosImportacao
                ScrollBar.vertical: ScrollBar { id: barraNaoEntraram }
                delegate: Text {
                    required property var modelData
                    width: listaNaoEntraram.width
                           - (listaNaoEntraram.contentHeight > listaNaoEntraram.height ? barraNaoEntraram.width + 4 : 0)
                    text: modelData
                    textFormat: Text.PlainText
                    color: cartaoNaoEntraram.fixaErro
                    font.family: Tema.texto
                    font.pixelSize: 14
                    wrapMode: Text.Wrap
                }
            }
            Flow {
                spacing: 12
                Layout.fillWidth: true
                BotaoCartao {
                    objectName: "botaoFecharNaoEntraram"
                    text: "Fechar"
                    principal: false
                    onClicked: {
                        tela.errosImportacao = []
                        tela.resumoImportacao = ""
                    }
                }
            }
        }

        // Revisão 35, achado 1b: o resumo de uma importação sem erro que não cabe no aviso (duas partes ou mais), uma
        // parte por linha, inteiro. Fica até o "Fechar" ou até a importação seguinte. Com erro, o resumo vai no cartão
        // de cima ("não entraram"), e este não aparece.
        CartaoNotificacao {
            objectName: "cartaoResumoImportacao"
            z: 1
            visible: tela.errosImportacao.length === 0 && tela.resumoImportacao !== ""
            icone: "check"
            titulo: "Importação concluída"
            texto: tela.resumoImportacao
            Layout.fillWidth: true
            Flow {
                spacing: 12
                Layout.fillWidth: true
                BotaoCartao {
                    objectName: "botaoFecharResumoImportacao"
                    text: "Fechar"
                    principal: false
                    onClicked: tela.resumoImportacao = ""
                }
            }
        }

        // Notas de outro CNPJ: não entraram; dá para ver de novo ou descartar.
        CartaoNotificacao {
            id: notasDeOutroCnpj
            objectName: "faixaNotasDeOutroCnpj"
            // T042: por cima da linha da barra de pesquisa logo abaixo: o halo da barra passa atrás, não por cima.
            z: 1
            visible: tela.naoImportadas.length > 0
            titulo: tela.naoImportadas.length === 1 ? "Não importada: nota de outro CNPJ"
                                                     : "Não importadas: " + tela.naoImportadas.length + " notas de outro CNPJ"
            // D-IMG-5: orientação curta sob o título de "Não importadas".
            texto: "Nada foi importado. Veja cada nota; descartar só tira da lista."
            Layout.fillWidth: true
            // T054 (pedido do proprietário, 20/11/2026): com centenas de notas, a
            // lista rola por conta própria numa altura limitada, e a busca e as
            // compras continuam à vista. Antes, um Repeater desenhava todas as
            // notas e empurrava o resto da tela para fora. Sem paginação nem
            // "carregar mais" (simplicidade funcional): a lista inteira rola.
            ListView {
                ArrastoLista {}
                id: listaNaoImportadas
                // Os testes leem onde a lista fica (T054-R6 da revisão).
                objectName: "listaNaoImportadas"
                // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
                footer: FolgaDoFim { objectName: "fimDeListaNaoImportadas" }
                Layout.fillWidth: true
                // Até 40% da tela (em janela baixa como 340 × 480, mínimo 110 px para a busca continuar à vista).
                Layout.preferredHeight: Math.min(contentHeight, Math.max(Tema.baixo ? 110 : 150, tela.height * 0.4 - 90))
                clip: true
                spacing: notasDeOutroCnpj.espacamento
                boundsBehavior: Flickable.StopAtBounds
                model: tela.naoImportadas
                ScrollBar.vertical: ScrollBar { id: barraNaoImportadas }
                delegate: Rectangle {
                    id: faixaDaLista
                    required property var modelData
                    // A barra de rolagem fica ao lado, sem cobrir o Descartar.
                    width: listaNaoImportadas.width
                           - (listaNaoImportadas.contentHeight > listaNaoImportadas.height ? barraNaoImportadas.width + 4 : 0)
                    required property int index
                    // Faixas alternadas (V-6). 016 T052: no cartão rosa, com as cores fixas dele (iguais nos três temas).
                    readonly property bool par: (index + 1) % 2 === 0
                    color: faixaDaLista.par ? notasDeOutroCnpj.fixaQuadroFundo : "transparent"
                    palette.window: notasDeOutroCnpj.fixaFundoMeio
                    radius: Tema.raioCampo
                    implicitHeight: conteudoDaFaixa.implicitHeight + 10
                    implicitWidth: conteudoDaFaixa.implicitWidth + 16
                    RowLayout {
                        id: conteudoDaFaixa
                        x: 8
                        y: 5
                        width: faixaDaLista.width - 16
                        spacing: 12
                        // D-IMG-4: fornecedor e nota em destaque (como na lista de compras) e arquivo embaixo.
                        ColumnLayout {
                            spacing: 1
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            Text {
                                text: (modelData.emitenteNome || "Fornecedor") + " — nota " + (modelData.numero || "—")
                                textFormat: Text.PlainText
                                color: notasDeOutroCnpj.fixaTitulo
                                font.family: Tema.texto
                                font.weight: Font.DemiBold
                                font.pixelSize: 15
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Text {
                                text: tela.textoArquivosDaNota(modelData)
                                textFormat: Text.PlainText
                                color: notasDeOutroCnpj.fixaRotulo
                                font.family: Tema.texto
                                font.pixelSize: 12
                                elide: Text.ElideMiddle
                                wrapMode: Text.NoWrap
                                Layout.fillWidth: true
                            }
                        }
                        BotaoCartao {
                            text: "Ver"
                            principal: false
                            onClicked: conflitoCnpj.mostrar(modelData)
                        }
                        BotaoCartao {
                            text: "Descartar"
                            principal: false
                            onClicked: tela.descartarNaoImportada(modelData, false)
                        }
                    }
                }
            }
        }

        Pilulas {
            visible: tela.naoImportadas.length === 0
                     && (tela.aguardandoAutorizacao > 0 || tela.negadasAutorizacao > 0 || tela.filtro !== "")
            modelo: {
                const m = [
                    { id: "", nome: "Todas" },
                    { id: "aguardando_autorizacao", nome: "Aguardando conferência" + (tela.aguardandoAutorizacao > 0 ? " · " + tela.aguardandoAutorizacao : "") }
                ]
                if (tela.negadasAutorizacao > 0 || tela.filtro === "negada")
                    m.push({ id: "negada", nome: "Bloqueadas" + (tela.negadasAutorizacao > 0 ? " · " + tela.negadasAutorizacao : "") })
                // 016 T038 (contrato §5): o "Abrir Compras →" do assistente abre com "Prontas para lançar".
                if (tela.filtro === "prontas")
                    m.push({ id: "prontas", nome: "Prontas para lançar" })
                m.push({ id: "rascunho", nome: "Rascunhos" })
                m.push({ id: "lancada", nome: "Lançadas" })
                return m
            }
            atual: tela.filtro
            onEscolhido: id => {
                if (tela.filtro !== id) {
                    tela.filtro = id
                    tela.buscar()
                }
            }
        }

        CartaoNotificacao {
            id: faixaConferencia
            objectName: "faixaConferencia"
            z: 1
            visible: tela.naoImportadas.length === 0 && tela.filtro === "aguardando_autorizacao"
            icone: tela.aguardandoAutorizacao > 0 ? "alerta" : "check"
            titulo: tela.aguardandoAutorizacao === 0
                    ? "Conferência da autorização"
                    : tela.aguardandoAutorizacao === 1
                      ? "1 nota aguardando conferência da autorização"
                      : tela.aguardandoAutorizacao + " notas aguardando conferência da autorização"
            texto: tela.aguardandoAutorizacao > 0
                   ? "Clique em Conferir na nota para copiar a chave, consultar no portal da NF-e e registrar o protocolo antes de lançar."
                   : "Todas as notas de compra já tiveram a autorização conferida."
            Layout.fillWidth: true
            BotaoCartao {
                objectName: "botaoMostrarTodasConferencia"
                text: "Mostrar todas"
                principal: false
                onClicked: {
                    tela.filtro = ""
                    tela.buscar()
                }
            }
        }

        Campo {
            id: busca
            icone: "busca"
            altura: 54
            tamanhoFonte: 18
            dica: "Fornecedor, número da nota ou peça"
            Layout.fillWidth: true
            onEditado: espera.restart()
            onConfirmado: {
                // T068 (AUD-L-2, o mesmo defeito do bug 22): o Enter dado dentro da espera (o leitor
                // de código de barras manda o código e o Enter em poucos ms) agia sobre a lista de
                // antes. Agora a busca do texto atual sai na hora, nada abre e a pessoa escolhe na
                // lista; o texto fica selecionado para a próxima leitura trocar, e não juntar.
                if (espera.running) {
                    espera.stop()
                    tela.buscar()
                    busca.focar()
                    return
                }
                tela.abrirCompra(lista.currentIndex)
            }
        }

        RowLayout {
            visible: tela.itens.length > 0 && !Tema.estreito
            spacing: 18
            Layout.fillWidth: true
            Layout.leftMargin: 18
            Layout.rightMargin: 20
            Layout.topMargin: 4
            Rotulo { text: "Emissão"; Layout.preferredWidth: 96 }
            Rotulo { text: "Fornecedor"; Layout.fillWidth: true }
            Rotulo { text: "Situação"; horizontalAlignment: Text.AlignRight; Layout.preferredWidth: 190 }
            Rotulo { text: "Total da nota"; horizontalAlignment: Text.AlignRight; Layout.preferredWidth: 130 }
            Item { visible: tela.aguardandoAutorizacao > 0; Layout.preferredWidth: 108 }
        }

        ListView {
            ArrastoLista {}
            id: lista
            objectName: "listaDeCompras"
            // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
            footer: FolgaDoFim { objectName: "fimDeListaDeCompras" }
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6
            model: tela.itens
            currentIndex: -1
            highlightMoveDuration: 0
            keyNavigationEnabled: false
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            onCurrentIndexChanged: if (currentIndex >= 0) janela.rolarAteIndice(lista, currentIndex, ListView.Contain)
            delegate: LinhaCompra {
                required property var modelData
                required property int index
                width: lista.width
                item: modelData
                indice: index
                atual: lista.currentIndex === index
                temAcaoConferir: tela.aguardandoAutorizacao > 0
                onAbrir: tela.abrirCompra(index)
                onConferir: tela.conferirCompra(index)
            }

            // Sem compras: o meio fica limpo (a orientação está embaixo do
            // título e o único botão de importar fica em cima). Numa busca ou
            // filtro sem resultado, só o aviso curto (em aguardando_autorizacao
            // sem busca, a faixa acima já informa que não resta nenhuma nota).
            Nota {
                anchors.centerIn: parent
                width: Math.min(600, parent.width - 40)
                visible: tela.buscou && tela.itens.length === 0
                         && (busca.texto !== "" || (tela.filtro !== "" && tela.filtro !== "aguardando_autorizacao"))
                text: busca.texto !== ""
                      ? "Nenhuma compra combina com “" + busca.texto + "”."
                      : tela.filtro === "negada"
                        ? "Nenhuma nota bloqueada."
                        : tela.filtro === "rascunho"
                          ? "Nenhuma compra em rascunho."
                          : "Nenhuma compra lançada."
                font.pixelSize: 16
                horizontalAlignment: Text.AlignHCenter
            }
        }
    }

    // Arrastar arquivos XML para a janela também importa. Se a janelinha do Importar XML estiver aberta, ela
    // fecha antes (o mesmo que soltar dentro dela).
    DropArea {
        anchors.fill: parent
        keys: ["text/uri-list"]
        onDropped: (evento) => {
            if (evento.hasUrls) {
                const urls = evento.urls
                escolherImportacao.close()
                tela.importar(urls)
            }
        }
    }

    StackView.onActivated: {
        if (janela && janela.retornandoDeF11)
            return
        buscar()
        busca.focarCursor()
    }
}
