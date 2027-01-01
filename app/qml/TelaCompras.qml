import QtCore
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import rustinho

// Compras: lista das notas de entrada e importação do XML.
FocusScope {
    id: tela
    readonly property string nomeNaNavegacao: "Compras"
    property var itens: []
    property bool buscou: false
    property string filtro: ""
    property string buscaInicial: ""
    property int aguardandoAutorizacao: 0
    property int negadasAutorizacao: 0
    // 0.9.17: arquivos que esperam a importação (faltava o CNPJ da loja). Ficam
    // aqui enquanto a pessoa resolve o requisito; nada é importado sozinho.
    property var pendentes: []
    property var arquivosDaEspera: []
    property bool importando: false
    // Os nomes dos que não estão mais no lugar.
    property var arquivosSumidos: []
    property bool faltaCnpj: false
    // O resumo permanece na fila. Os itens são relidos quando a pessoa pede para ver.
    property var naoImportadas: []
    // Revisão 35, achado 1: os arquivos da última importação que não entraram ("nome: motivo"), na janelinha dos motivos.
    property var errosImportacao: []
    property var motivosDaEspera: []
    // Sem mais nenhum na lista (tirados dela, ou outra importação começando), o aviso deles perde o sentido.
    readonly property bool temMotivos: errosImportacao.length > 0
    onTemMotivosChanged: if (!temMotivos) ServicosDaTela.retirarAviso("importacao_de_notas")
    // E o que entrou nessa importação (as notas, as peças novas…), embaixo deles.
    property string resumoImportacao: ""
    // 023: de onde a pessoa veio, para já abrir o que ela pediu: "esperando" (os arquivos), "outro_cnpj" (as notas) ou
    // "nao_entraram" (os motivos). O aviso do Início e o do abismo usam estes nomes.
    property string vista: ""

    property string compraAoVoltar: ""
    LembrancaDaTela {
        id: lembranca
        nomeDaTela: "TelaCompras"
        retrato: () => ({ filtro: tela.filtro, compra: tela.selecionada() })
        aplicar: estado => {
            tela.filtro = String(estado.filtro || "")
            tela.compraAoVoltar = String(estado.compra || "")
        }
    }
    BuscasDaTela {
        id: buscas
        nomeDaTela: "busca/TelaCompras"
        onBuscaReposta: tela.buscar()
    }
    StackView.onRemoved: buscas.sair()
    onFiltroChanged: {
        if (lembranca) lembranca.mudou()
        if (buscas?.lida) {
            espera.stop()
            buscas.mostrar(busca, "compras", filtro)
        }
    }

    function selecionada() {
        const item = itens[lista.currentIndex]
        return item ? item.id : compraAoVoltar
    }

    function aplicarEspera(e) {
        arquivosDaEspera = e.arquivos.map(a => a.caminho)
        pendentes = e.arquivos.filter(a => !a.sumiu).map(a => a.caminho)
        arquivosSumidos = e.arquivos.filter(a => a.sumiu).map(a => a.nome)
        conferirCnpj()
        naoImportadas = e.notas
        motivosDaEspera = e.recusados
        errosImportacao = e.recusados
    }

    // A frase diz o que falta: o CNPJ da loja ou só a decisão de importar.
    function conferirCnpj() {
        const r = pendentes.length > 0 ? Api.chamar("requisito_conferir", { id: "loja.cnpj" }) : null
        faltaCnpj = !!r && r.ok && r.dados.satisfeito === false
    }
    function contar(quantos, um, varios) { return quantos === 1 ? um : quantos + varios }
    function fraseDaEspera() {
        const n = pendentes.length, s = arquivosSumidos.length
        if (n === 0)
            return contar(s, "1 arquivo não está mais no lugar.", " arquivos não estão mais no lugar.")
        return (faltaCnpj ? contar(n, "1 arquivo espera o CNPJ da loja.", " arquivos esperam o CNPJ da loja.")
                          : contar(n, "1 arquivo espera para ser importado.", " arquivos esperam para ser importados."))
               + (s > 0 ? " " + contar(s, "1 não está mais no lugar.", " não estão mais no lugar.") : "")
    }
    function fraseDosQueNaoEntraram() {
        return contar(errosImportacao.length, "1 arquivo não entrou.", " arquivos não entraram.")
    }
    function verMotivos() {
        if (errosImportacao.length > 0) {
            // O aviso já fez o que tinha de fazer. A linha de Compras continua a dizer quantos faltam.
            ServicosDaTela.retirarAviso("importacao_de_notas")
            janelaDosMotivos.open()
        } else
            ServicosDaTela.avisar("Estes arquivos já saíram da lista.", "info")
    }
    function abrirVista() {
        const qual = vista
        vista = ""
        if (qual === "esperando" && pendentes.length + arquivosSumidos.length > 0)
            janelaDaEspera.open()
        else if (qual === "outro_cnpj" && naoImportadas.length > 0)
            janelaDasNotas.open()
        else if (qual === "nao_entraram")
            verMotivos()
    }

    function lerEspera() {
        const r = Api.chamar("compras_espera", {})
        if (r.ok)
            aplicarEspera(r.dados)
        else
            ServicosDaTela.avisar(r.erro, "erro")
        return r.ok
    }

    function tirarDaEspera(pedido) {
        if (importando) return false
        const r = Api.chamar("compras_espera_tirar", pedido)
        if (r.ok)
            aplicarEspera(r.dados)
        else {
            if (r.campo === "versao")
                lerEspera()
            ServicosDaTela.avisar(r.erro, "erro")
        }
        return r.ok
    }

    function verNota(c) {
        if (!c.id) {
            conflitoCnpj.mostrar(c)
            return
        }
        const r = Api.chamar("compras_espera_nota", {id:c.id})
        if (!r.ok) {
            lerEspera()
            ServicosDaTela.avisar(r.erro, "erro")
        } else if (r.dados.aviso) {
            ServicosDaTela.avisar(r.dados.aviso, "erro")
        } else {
            conflitoCnpj.mostrar(r.dados)
        }
    }

    function atualizarContagem() {
        const c = Api.chamar("compras_contagem", {})
        if (c.ok) {
            aguardandoAutorizacao = c.dados.aguardandoAutorizacao || 0
            negadasAutorizacao = c.dados.negadas || 0
        }
    }

    function buscar() {
        const r = Api.chamar("compras_listar", { texto: busca.texto, filtro: tela.filtro, completa: true })
        if (r.ok) {
            const id = selecionada()
            itens = r.dados
            const indice = itens.findIndex(c => c.id === id)
            // A busca recuperada não escolhe uma nota. Só a seleção guardada pode voltar.
            lista.currentIndex = buscas.textoReposto
                    ? (compraAoVoltar !== "" ? indice : -1)
                    : indice >= 0 ? indice : itens.length > 0 ? 0 : -1
            compraAoVoltar = ""
        } else {
            itens = []
            lista.currentIndex = -1
            ServicosDaTela.avisar(r.erro, "erro")
        }
        atualizarContagem()
        buscou = r.ok
    }

    function abrirCompra(indice) {
        if (indice >= 0 && indice < itens.length)
            ServicosDaTela.abrir("TelaCompra", { compraId: itens[indice].id })
    }

    function conferirCompra(indice) {
        if (indice >= 0 && indice < itens.length)
            ServicosDaTela.abrir("TelaCompra", { compraId: itens[indice].id, abrirConferenciaAoAbrir: true })
    }

    EscolherFornecedorNota { id: escolhaFornecedor }

    // Cada arquivo pode ser um XML, um .zip/.rar com várias notas ou uma pasta.
    // T111 (Achado 2): manda o lote inteiro numa chamada só para o núcleo
    // analisar ambiguidades entre todas as notas e tratar seleção múltipla como pacote.
    function importar(arquivos, fornecedores) {
        // Caminhos (os arquivos que esperavam o requisito já vêm assim).
        const lista = Array.from(arquivos).map(a => /^(file|content):/.test(a.toString()) ? Api.caminho(a.toString()) : a.toString())
        if (importando || lista.length === 0)
            return
        const selecao = Api.chamar("compras_espera_guardar", { caminhos: lista })
        if (!selecao.ok) {
            ServicosDaTela.avisar(selecao.erro, "erro")
            return
        }
        importando = true
        const novas = []
        const erros = []
        const conflitos = []
        const jaVistas = new Set(naoImportadas.map(c => chaveDaNota(c)))
        // T108 / T111: notas já em Compras, peças novas cadastradas e itens duvidosos para conferência.
        let jaEmCompras = 0
        let pecasCadastradas = 0
        let pendenciasIdentificacao = 0
        pendentes = []
        arquivosSumidos = []
        errosImportacao = []
        resumoImportacao = ""
        function terminar() {
            buscar()
            tela.guardarNaoImportadas(conflitos, jaVistas)
            // N1 da 2ª conferência da T108: UMA mensagem só, no abismo (023; os textos são os de 024/04 §3.4). Com arquivo
            // que não entrou, ela é o erro, e o que entrou vai com os motivos, na janelinha.
            const partes = []
            // Uma nota sozinha abre a Compra dela, que já diz que entrou.
            if (novas.length > 1 || (novas.length === 1 && (pecasCadastradas + pendenciasIdentificacao + jaEmCompras
                                                            + conflitos.length + erros.length) > 0))
                partes.push(contar(novas.length, "1 nota importada.", " notas importadas."))
            if (pecasCadastradas > 0)
                partes.push(contar(pecasCadastradas, "1 peça nova.", " peças novas."))
            if (pendenciasIdentificacao > 0)
                partes.push(contar(pendenciasIdentificacao, "1 item a decidir.", " itens a decidir."))
            if (jaEmCompras > 0)
                partes.push(contar(jaEmCompras, "1 nota já estava aqui.", " notas já estavam aqui."))
            const deOutroCnpj = new Set(conflitos.map(c => chaveDaNota(c))).size
            if (deOutroCnpj > 0)
                partes.push(contar(deOutroCnpj, "1 nota é de outro CNPJ e não entrou.", " notas são de outro CNPJ e não entraram."))
            const resumo = partes.join(" ")
            if (erros.length > 0) {
                tela.resumoImportacao = resumo
                tela.errosImportacao = erros.slice()
                // Com uma nota só entrando, a tela da vez passa a ser a da nota: a frase diz onde estão os motivos.
                ServicosDaTela.avisar(fraseDosQueNaoEntraram()
                                      + (novas.length !== 1 ? "" : erros.length === 1 ? " O motivo está em Compras." : " Os motivos estão em Compras."), "erro",
                                      { botao: "Ver os motivos", acao: () => tela.verMotivos(), assunto: "importacao_de_notas", lugar: "" })
            } else if (resumo !== "")
                ServicosDaTela.avisar(resumo, "ok", pendenciasIdentificacao > 0
                    ? { botao: "Conferir itens", destino: { funcao: "TelaPendenciasXml" }, assunto: "importacao_de_notas" }
                    : { assunto: "importacao_de_notas" })
            if (novas.length === 1)
                ServicosDaTela.abrir("TelaCompra", { compraId: novas[0].id })
        }
        // FALHA-04: uma chave para a importação deste lote.
        const chaveLote = Api.novaChave()
        const pedido = { caminhos: lista, guardarEspera: true }
        if (fornecedores)
            pedido.fornecedoresEscolhidos = fornecedores
        Api.gravarDemorado("compra_importar", pedido,
                           lista.length > 1 ? "Importando " + lista.length + " arquivos…" : "Importando o XML…", r => {
            tela.importando = false
            const leu = tela.lerEspera()
            if (r.ok) {
                if (r.dados.fornecedoresConferir?.length) {
                    escolhaFornecedor.conferir(r.dados.fornecedoresConferir, fornecedores, fichas => {
                        if (fichas && tela.visible)
                            tela.importar(lista, fichas)
                    })
                    return
                }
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
            } else if (ServicosDaTela.guiar(r.campo, "Sem ele, não dá para saber se a nota é sua.", ok => tela.voltouDaGuia(ok), "",
                                            () => [importarAgora, verOsQueEsperam].find(b => tela.pendentes.length > 0 && b.visible) || null)) {
                // Falta o CNPJ da loja: a navegação guiada leva a
                // Configurações › Loja; os arquivos ficam esperando aqui.
                if (!leu) {
                    tela.arquivosDaEspera = lista
                    tela.pendentes = lista
                    tela.faltaCnpj = true
                }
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
        if (lerEspera())
            return
        if (!satisfeito || pendentes.length === 0)
            return
        const c = Api.chamar("arquivos_conferir", { arquivos: pendentes })
        if (c.ok && c.dados.faltam.length > 0) {
            pendentes = c.dados.existem
            arquivosSumidos = c.dados.faltam.map(a => nomeArquivo(a))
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
    function guardarNaoImportadas(conflitos, jaVistas) {
        if (!jaVistas)
            jaVistas = new Set(naoImportadas.map(c => chaveDaNota(c)))
        const mapa = {}
        const atual = naoImportadas.map(x => {
            const copia = Object.assign({}, x, { arquivos: arquivosDaNota(x).slice() })
            mapa[chaveDaNota(copia)] = copia
            return copia
        })
        let primeiraNova = null
        for (const c of conflitos) {
            const k = chaveDaNota(c)
            // A releitura já trouxe o resumo. Mostrar os itens só da primeira nota
            // nova desta importação, com a resposta que acabou de chegar.
            if (!primeiraNova && !jaVistas.has(k))
                primeiraNova = c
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
    function descartarNaoImportada(c) {
        if (!c || travaDescartar.running)
            return
        travaDescartar.restart()
        const linha = naoImportadas.find(x => chaveDaNota(x) === chaveDaNota(c))
        let saiu = true
        outras.refazerNoLugar(() => listaDasNotas.noMesmoLugar(() => {
            if (linha && linha.id)
                saiu = tirarDaEspera({notas:[linha.id]})
            else
                naoImportadas = naoImportadas.filter(x => chaveDaNota(x) !== chaveDaNota(c))
        }))
        if (saiu)
            ServicosDaTela.avisar(c.numero ? "A nota " + c.numero + " foi descartada." : "A nota foi descartada.", "info",
                                  { assunto: "nota_descartada" })
    }

    function nomeArquivo(url) {
        let t = url.toString()
        if (/^(file|content):/i.test(t)) {
            try {
                t = decodeURIComponent(t)
            } catch (e) {
                // Mesmo com um endereço malformado, mostrar o nome e o motivo da recusa.
            }
        }
        return t.substring(Math.max(t.lastIndexOf("/"), t.lastIndexOf("\\")) + 1)
    }

    function focarBusca() {
        busca.focar()
    }

    // O Esc e a seta fazem o mesmo (D-V3, decidida pelo dono em 07/11/2026:
    // com a busca preenchida, os dois voltam direto). limparBuscaAntes só
    // limparia a busca antes se a regra mudasse em Main.
    function aoEsc(daSeta) {
        if (busca.texto !== "" && ServicosDaTela.limparBuscaAntes(daSeta)) {
            busca.texto = ""
            buscar()
        } else {
            ServicosDaTela.voltar()
        }
    }

    Timer {
        id: espera
        interval: 200
        onTriggered: tela.buscar()
    }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta
        onActivated: seletor.open()
    }

    Keys.onDownPressed: lista.andarNaLista(1)
    Keys.onUpPressed: lista.andarNaLista(-1)

    FileDialog {
        id: seletor
        // D-IMG-6: informa explicitamente que dá para selecionar vários arquivos.
        title: "Escolha os XMLs das notas de compra (ou arquivos .zip / .rar)"
        fileMode: FileDialog.OpenFiles
        // Começa na pasta Downloads, onde costumam ficar os XML baixados do e-mail.
        currentFolder: StandardPaths.standardLocations(StandardPaths.DownloadLocation)[0]
        nameFilters: ["XML, ZIP ou RAR (*.xml *.XML *.zip *.ZIP *.rar *.RAR)", "Todos os arquivos (*)"]
        onAccepted: tela.importar(selectedFiles)
        onRejected: if (tela.visible) tela.focarBusca()
    }

    // T107 (texto Q do proprietário, 21/11/2026): uma pasta inteira, com as subpastas, como em Peças › Trazer
    // cadastros pelo XML. A pasta vai à mesma importação dos arquivos (o núcleo lê os XMLs, .zip e .rar de dentro).
    FolderDialog {
        id: seletorPasta
        title: "Escolha a pasta com os XMLs das notas de compra"
        currentFolder: StandardPaths.standardLocations(StandardPaths.DownloadLocation)[0]
        onAccepted: tela.importar([selectedFolder])
        onRejected: if (tela.visible) tela.focarBusca()
    }

    JanelinhaDoConteudo {
        id: conflitoCnpj
        // Ela espera uma decisão sobre a nota.
        soInforma: false
        function mostrar(c) {
            notaDeOutroCnpj.mostrar(c)
            open()
        }
        // T054 (pedido do proprietário, 20/11/2026): com a janelinha aberta, o
        // "Mostrar valores" do canto da tela continua à vista e clicável, no
        // mesmo lugar (é o mesmo controle, que passa para cima do véu).
        onOpened: cabecalhoDeCompras.levarOlho(conflitoCnpj)
        onClosed: cabecalhoDeCompras.devolverOlho()
        ConflitoCnpj {
            id: notaDeOutroCnpj
            onDescartar: c => tela.descartarNaoImportada(c)
        }
    }

    // 023: as listas que moravam nas faixas da tela.
    JanelinhaDoConteudo {
        id: janelaDaEspera
        ArquivosQueEsperam {
            nomes: tela.pendentes.map(a => tela.nomeArquivo(a))
            sumidos: tela.arquivosSumidos
            faltaCnpj: tela.faltaCnpj
            onImportarAgora: tela.importar(tela.pendentes)
            onDesistir: tela.tirarDaEspera({arquivos:tela.arquivosDaEspera})
        }
    }
    JanelinhaDoConteudo {
        id: janelaDasNotas
        NotasDeOutroCnpj {
            id: listaDasNotas
            notas: tela.naoImportadas
            onVer: nota => tela.verNota(nota)
            onDescartar: nota => tela.descartarNaoImportada(nota)
        }
    }
    JanelinhaDoConteudo {
        id: janelaDosMotivos
        ArquivosNaoEntraram {
            motivos: tela.errosImportacao
            oQueEntrou: tela.resumoImportacao
            onTirarDaLista: {
                if (JSON.stringify(tela.errosImportacao) !== JSON.stringify(tela.motivosDaEspera)) {
                    // A falha de leitura não substituiu os motivos do lote anterior no banco.
                    tela.errosImportacao = tela.motivosDaEspera
                    tela.resumoImportacao = ""
                } else if (tela.tirarDaEspera({recusados:true,motivosVistos:tela.errosImportacao}))
                    tela.resumoImportacao = ""
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.medida.margem
        anchors.bottomMargin: 0
        anchors.topMargin: Tema.fino ? (Tema.baixo ? Tema.e1 : Tema.e3) : Tema.medida.topo
        spacing: Tema.baixo ? Tema.e1 : Tema.medio ? Tema.e2 : Tema.e3

        Cabecalho {
            id: cabecalhoDeCompras
            sensivel: true
            titulo: "Compras"
            subtitulo: Tema.baixo ? ""
                                  : "Importe o XML da NF-e ou arraste os arquivos para esta tela."
            Layout.fillWidth: true
            Botao {
                text: "Escolher uma pasta"
                visible: !Tema.celular
                pequeno: Tema.estreito
                leftPadding: Tema.baixo ? Tema.e1 : Tema.estreito ? Tema.medida.entreNumeros : Tema.medida.entreCartoes
                rightPadding: leftPadding
                icone: Tema.estreito ? "" : "pasta"
                tipo: "secundario"
                onClicked: seletorPasta.open()
            }
            Botao {
                text: "Importar XML"
                pequeno: Tema.estreito
                leftPadding: Tema.baixo ? Tema.e1 : Tema.estreito ? Tema.medida.entreNumeros : Tema.medida.entreCartoes
                rightPadding: leftPadding
                icone: Tema.estreito ? "" : "importar"
                atalho: "F2"
                ToolTip.text: "XML, ZIP ou RAR, vários de uma vez"
                ToolTip.visible: hovered
                onClicked: seletor.open()
            }
        }

        Faixa {
            id: fila
            readonly property bool detalhar: width >= Tema.medida.janelinhaMaxima && tela.height >= Tema.medida.botaoPequeno * 20
            visible: esperandoImportar.pede
            Layout.fillWidth: true
            preenchimento: detalhar ? Tema.e3 : trabalhosParados.semLugar ? 0 : Tema.e1
            espacamento: Tema.e1
            titulo: detalhar ? "Esperando para importar" : ""
            Nota {
                visible: fila.detalhar
                text: tela.pendentes.slice(0, 6).map(tela.nomeArquivo).join(" · ")
                      + (tela.pendentes.length > 6 ? " e mais " + (tela.pendentes.length - 6) : "")
                      + (tela.arquivosSumidos.length ? "  Fora da pasta: " + tela.arquivosSumidos.join(", ") : "")
                maximumLineCount: 2
                elide: Text.ElideRight
                Layout.fillWidth: true
            }
            TrabalhoParado {
                id: esperandoImportar
                objectName: "faixaEsperandoImportar"
                readonly property bool pede: tela.pendentes.length > 0 || tela.arquivosSumidos.length > 0
                visible: pede
                colunaDosBotoes: fila.detalhar ? width : 0
                Chip {
                    anchors.verticalCenter: parent.verticalCenter
                    texto: fila.detalhar && tela.pendentes.length > 0
                           ? tela.contar(tela.pendentes.length, "1 arquivo selecionado", " arquivos selecionados") : ""
                }
                Botao {
                    id: verOsQueEsperam
                    objectName: "botaoVerArquivosQueEsperam"
                    text: "Ver os arquivos"
                    tipo: fila.detalhar ? "discreto" : "secundario"
                    pequeno: true
                    onClicked: janelaDaEspera.open()
                }
                Botao {
                    visible: fila.detalhar
                    text: "Desistir"
                    tipo: "secundario"
                    pequeno: true
                    onClicked: tela.tirarDaEspera({arquivos:tela.arquivosDaEspera})
                }
                frase: trabalhosParados.semLugar && tela.pendentes.length > 0
                       ? (tela.faltaCnpj ? "Falta o CNPJ da loja." : "Arquivos em espera.") : tela.fraseDaEspera()
                Botao {
                    id: importarAgora
                    objectName: "botaoImportarAgora"
                    visible: tela.pendentes.length > 0 && !Tema.estreito
                    text: "Importar agora"
                    tipo: "principal"
                    pequeno: true
                    onClicked: tela.importar(tela.pendentes)
                }
            }
        }

        Faixa {
            visible: notasDeOutroCnpj.pede
            Layout.fillWidth: true
            preenchimento: fila.detalhar ? Tema.e3 : trabalhosParados.semLugar ? 0 : Tema.e1
            espacamento: Tema.e1
            titulo: fila.detalhar ? "Notas de outro CNPJ" : ""
            subtitulo: "Nenhum item destas notas entrou na loja."
            TrabalhoParado {
                id: notasDeOutroCnpj
                objectName: "faixaNotasDeOutroCnpj"
                readonly property bool pede: tela.naoImportadas.length > 0
                visible: pede
                colunaDosBotoes: fila.detalhar ? width : 0
                frase: tela.contar(tela.naoImportadas.length, "1 nota é de outro CNPJ.", " notas são de outro CNPJ.")
                Botao {
                    objectName: "botaoVerNotasDeOutroCnpj"
                    text: "Ver as notas"
                    tipo: "secundario"
                    pequeno: true
                    onClicked: janelaDasNotas.open()
                }
            }
            CabecalhoLista {
                visible: fila.detalhar
                Layout.fillWidth: true
                colunasDaLista: [{titulo: "Nota", largura: Tema.e5 * 5}, {titulo: "Fornecedor"},
                                  {titulo: "Arquivo", largura: outras.width / 3}, {titulo: "", largura: Tema.medida.linha * 2}]
            }
            ListaBase {
                id: outras
                objectName: "notasDaFila"
                visible: fila.detalhar
                Layout.fillWidth: true
                Layout.preferredHeight: Math.min(contentHeight, tela.height * 0.4,
                    Math.max(Tema.medida.linha, tela.height - Tema.medida.janelinha - (fila.visible ? fila.height : 0)
                             - (trabalhosParados.visible ? trabalhosParados.implicitHeight : 0)))
                model: tela.naoImportadas
                delegate: LinhaBase {
                    id: outra
                    required property int index
                    required property var modelData
                    readonly property var arquivos: modelData.arquivos || []
                    readonly property string arquivo: (arquivos[0] || modelData.arquivo || "")
                            + (arquivos.length > 1 ? " (+" + (arquivos.length - 1) + (arquivos.length === 2 ? " arquivo)" : " arquivos)") : "")
                    nomeDaLinha: [modelData.numero, modelData.emitenteNome, arquivo].join(", ")
                    ordemDaLinha: index
                    onAbriuLinha: tela.verNota(modelData)
                    Text {
                        text: outra.modelData.numero || "—"
                        textFormat: Text.PlainText
                        font: Tema.letra.lista
                        color: outra.corDoTexto
                        wrapMode: Text.Wrap
                        Layout.preferredWidth: Tema.e5 * 5
                    }
                    Text {
                        text: outra.modelData.emitenteNome || "Fornecedor"
                        textFormat: Text.PlainText
                        font: Tema.letra.lista
                        color: outra.corDoTexto
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                    }
                    Text {
                        text: outra.arquivo
                        textFormat: Text.PlainText
                        font: Tema.letra.lista
                        color: outra.corDoTexto
                        wrapMode: Text.Wrap
                        Layout.preferredWidth: outras.width / 3
                    }
                    larguraDosBotoes: Tema.medida.linha * 2
                    botoesDaLinha: Botao {
                        text: "Descartar"
                        tipo: "perigoSuave"
                        pequeno: true
                        onClicked: tela.descartarNaoImportada(outra.modelData)
                    }
                }
            }
        }

        Pilulas {
            nome: "Quais compras mostrar"
            pequenas: trabalhosParados.semLugar
            visible: tela.itens.length > 0 || busca.texto !== "" || tela.aguardandoAutorizacao > 0 || tela.negadasAutorizacao > 0 || tela.filtro !== ""
                     || Object.keys(buscas.textos).some(k => k !== "compras/" && !!buscas.textos[k])
            modelo: {
                const m = [
                    { id: "", nome: "Todas" },
                    { id: "aguardando_autorizacao", nome: "Aguardando conferência" + (tela.aguardandoAutorizacao > 0 ? " · " + tela.aguardandoAutorizacao : "") }
                ]
                if (!trabalhosParados.semLugar || tela.negadasAutorizacao || tela.filtro === "negada" || buscas.textos["compras/negada"])
                    m.push({ id: "negada", nome: "Bloqueadas" + (tela.negadasAutorizacao > 0 ? " · " + tela.negadasAutorizacao : "") })
                // 016 T038 (contrato §5): o "Abrir Compras →" do assistente abre com "Prontas para lançar".
                if (tela.filtro === "prontas" || buscas.textos["compras/prontas"])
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

        // 023: o que está parado à espera de alguém, uma frase para cada coisa, até resolver. O que acabou de acontecer (o
        // resumo da importação, a nota descartada) vai para o abismo e não ocupa lugar aqui.
        ColumnLayout {
            id: trabalhosParados
            // A conferência com o filtro ligado é uma explicação comprida: ela não empurra os botões das outras.
            readonly property real coluna: Math.max(...[naoEntraram, conferencia]
                                                       .map(t => t.pede && !t.filtrada ? t.larguraDaFrase : 0))
            // Na menor janela, a busca e a lista precisam do lugar: "Importar agora" mora só na janelinha dos arquivos, e quem
            // lembra da conferência é a pílula "Aguardando conferência".
            readonly property bool semLugar: Tema.baixo && Tema.fino
            visible: naoEntraram.pede || conferencia.pede
            spacing: Tema.estreito ? Tema.e2 : Tema.e1
            Layout.fillWidth: true

            TrabalhoParado {
                id: naoEntraram
                objectName: "faixaNaoEntraram"
                readonly property bool pede: tela.errosImportacao.length > 0
                visible: pede
                colunaDosBotoes: trabalhosParados.coluna
                frase: tela.fraseDosQueNaoEntraram()
                Botao {
                    objectName: "botaoVerMotivos"
                    text: "Ver os motivos"
                    tipo: "secundario"
                    pequeno: true
                    onClicked: tela.verMotivos()
                }
            }
            TrabalhoParado {
                id: conferencia
                objectName: "faixaConferencia"
                readonly property bool filtrada: tela.filtro === "aguardando_autorizacao"
                readonly property bool pede: filtrada || (tela.aguardandoAutorizacao > 0 && !trabalhosParados.semLugar)
                visible: pede
                colunaDosBotoes: filtrada ? 0 : trabalhosParados.coluna
                frase: !filtrada
                       ? tela.contar(tela.aguardandoAutorizacao, "1 nota espera a conferência no portal da NF-e.",
                                     " notas esperam a conferência no portal da NF-e.")
                       : tela.aguardandoAutorizacao > 0
                         ? "Clique em Conferir na nota para copiar a chave, consultar no portal da NF-e e registrar o protocolo antes de lançar."
                         : "Todas as notas de compra já tiveram a autorização conferida."
                Botao {
                    objectName: conferencia.filtrada ? "botaoMostrarTodasConferencia" : "botaoVerConferencia"
                    text: conferencia.filtrada ? "Mostrar todas" : "Conferir"
                    tipo: "secundario"
                    pequeno: true
                    onClicked: {
                        if (!conferencia.filtrada && tela.aguardandoAutorizacao === 1) {
                            const r = Api.chamar("compras_listar", { filtro: "aguardando_autorizacao", limite: 2 })
                            if (r.ok && r.dados.length === 1 && r.dados[0].podeLancar === false) {
                                ServicosDaTela.abrir("TelaCompra", { compraId: r.dados[0].id, abrirConferenciaAoAbrir: true })
                                return
                            }
                        }
                        tela.filtro = conferencia.filtrada ? "" : "aguardando_autorizacao"
                        tela.buscar()
                    }
                }
            }
        }

        Campo {
            id: busca
            icone: "busca"
            dica: Tema.estreito ? "Buscar compra ou data de emissão"
                                : "Buscar por fornecedor, número da nota, chave, peça ou emissão"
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

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            SuperficieCartao {
                visible: tela.itens.length > 0
                width: parent.width
                readonly property real topo: colunas.visible ? colunas.height : Tema.baixo ? 0 : Tema.raioCartao
                readonly property real livre: parent.height - Tema.e3 - topo - Tema.raioCartao
                // Se a última linha e a folga cabem juntas, não role só pela folga.
                height: topo + Tema.raioCartao + (lista.contentHeight <= livre ? lista.contentHeight
                        : colunas.visible && livre >= Tema.medida.linhaDupla
                        ? Math.floor(livre / Tema.medida.linhaDupla) * Tema.medida.linhaDupla : Math.max(0, livre))
                CabecalhoLista {
                    id: colunas
                    visible: !Tema.estreito && width >= Tema.medida.janelinhaMaxima
                    width: parent.width
                    colunasDaLista: [{titulo: "Emissão", largura: Tema.medida.folgaLinha * 5},
                        {titulo: "NF", largura: Tema.e5 * 5}, {titulo: "Fornecedor"},
                        {titulo: "Situação", largura: Tema.medida.alvo * 8},
                        {titulo: "Total", largura: Tema.e5 * 7 + Tema.e3, direita: true}]
                }
                ListaBase {
                    id: lista
                    objectName: "listaDeCompras"
                    anchors.fill: parent
                    anchors.topMargin: parent.topo
                    anchors.bottomMargin: Tema.raioCartao
                    footer: FolgaDoFim { objectName: "fimDeListaDeCompras" }
                    model: tela.itens
                    linhasPorPagina: Math.max(1, Math.floor(height / Tema.medida.linhaDupla))
                    onCurrentIndexChanged: lembranca.mudou()
                    delegate: LinhaCompra {
                        required property var modelData
                        required property int index
                        item: modelData
                        indice: index
                        temAcaoConferir: tela.aguardandoAutorizacao > 0
                        onAbrir: tela.abrirCompra(index)
                        onConferir: tela.conferirCompra(index)
                    }
                }
            }
            Flickable {
                visible: tela.buscou && !tela.itens.length && (busca.texto !== "" || tela.filtro !== "aguardando_autorizacao")
                anchors.fill: parent
                contentHeight: Math.max(height, vazio.implicitHeight + Tema.e4)
                boundsBehavior: Flickable.StopAtBounds
                clip: true
                ArrastoLista {}
                EstadoVazio {
                    id: vazio
                    readonly property bool primeira: !busca.texto && !tela.filtro
                    width: parent.width
                    height: parent.height
                    titulo: primeira ? "Nenhuma nota ainda" : ""
                    texto: primeira ? "Use os XMLs das notas dos fornecedores. O estoque e o financeiro só mudam quando a nota for lançada."
                         : busca.texto !== "" ? "Nenhuma compra combina com “" + busca.texto + "”."
                         : tela.filtro === "negada" ? "Nenhuma nota bloqueada."
                         : tela.filtro === "rascunho" ? "Nenhuma compra em rascunho."
                         : tela.filtro === "prontas" ? "Nenhuma compra pronta para lançar." : "Nenhuma compra lançada."
                    acao: primeira ? "Importar XML" : ""
                    iconeDaAcao: "importar"
                    onAcionado: seletor.open()
                }
            }
        }
    }

    DropArea {
        anchors.fill: parent
        keys: ["text/uri-list"]
        onDropped: evento => { if (evento.hasUrls) tela.importar(evento.urls) }
        Faixa {
            visible: parent.containsDrag
            anchors.centerIn: parent
            titulo: "Solte aqui para importar"
        }
    }

    StackView.onActivated: {
        if (ServicosDaTela.retornandoDeF11)
            return
        if (!lembranca.lida) {
            const comDestino = filtro !== "" || buscaInicial !== ""
            lembranca.trouxe = comDestino
            lembranca.ler()
            buscas.iniciar()
            if (!comDestino)
                filtro = buscas.ultima("compras", ["", "aguardando_autorizacao", "negada", "prontas", "rascunho", "lancada"],
                                       filtro, f => { tela.filtro = f; tela.buscar() })
            buscas.mostrar(busca, "compras", filtro, comDestino, "", buscaInicial)
        } else {
            compraAoVoltar = selecionada()
        }
        lerEspera()
        buscar()
        busca.focarCursor()
        abrirVista()
    }
}
