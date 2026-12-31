import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Janela para escolher uma peça (usada na compra).
Painel {
    id: janela
    // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
    titulo: "Qual é a peça?"
    property string referencia: ""
    property bool paraComissao: false
    property bool paraOrdem: false
    signal novoServico()
    property var itens: []
    readonly property string idMarcado: itens[lista.currentIndex]?.id || ""
    // Texto da lista que está na tela: Enter só escolhe se a lista é deste texto.
    property string itensDe: ""
    property string erroBusca: ""
    // 025: o item do XML que espera a peça ("": a busca não veio de um) e o texto com que a busca dele começou.
    property string pendencia: ""
    property string textoDaPendencia: ""

    signal escolhida(string produtoId)

    width: Math.min(Tema.medida.janelinhaMaxima, Tema.largura - 2 * Tema.e3)
    conteudoMinimo: coluna.implicitHeight - quadro.implicitHeight + quadro.Layout.minimumHeight
    property string ajudaVazia: ""
    property bool temMais: false
    property int lidas: 0
    property string continuar: ""
    property bool acrescentando: false
    readonly property int tamanhoParte: 100

    // A escolha pode vir de dois itens da mesma nota. Só retomar o mesmo contexto e pelo id da peça.
    property string origem: ""
    property string documento: ""
    property string repor: ""
    property int lerAte: 0
    property bool retomando: false
    LembrancaDaTela {
        id: memoria
        nomeDaTela: "EscolherPeca/" + janela.origem
        retrato: () => ({referencia: janela.referencia, pendencia: janela.pendencia, inicio: janela.textoDaPendencia,
                         documento: janela.documento, texto: busca.texto, id: janela.idMarcado,
                         lidas: janela.lidas})
        aplicar: e => {
            if (e.documento === janela.documento && e.inicio === janela.textoDaPendencia && e.pendencia === janela.pendencia
                    && e.referencia === janela.referencia && typeof e.texto === "string") {
                busca.texto = e.texto
                janela.repor = e.id || ""
                janela.lerAte = e.lidas || janela.tamanhoParte
            }
        }
    }

    // ESCP. A referência mostra o item inteiro. Só a descrição fornece o termo inicial.
    function abrirPorDescricao(referencia, descricao, pendencia) {
        const termo = String(descricao || "").split(/\s+/).find(p => p.length > 2)
        abrirCom(referencia, termo ? termo.toLowerCase() : "", pendencia)
    }

    function abrirCom(referencia, textoInicial, pendencia) {
        espera.stop()
        janela.pendencia = pendencia || ""
        textoDaPendencia = textoInicial || ""
        janela.referencia = referencia || ""
        busca.texto = textoInicial || ""
        const tela = janela.parent
        origem = paraOrdem ? "oficina" : paraComissao ? "comissao" : janela.pendencia ? "xml"
            : tela?.nomeNaNavegacao === "Etiquetas" ? "etiquetas" : referencia ? "compra" : "encomendas"
        documento = tela?.osId || tela?.compraId || tela?.rascunhoId || ""
        repor = ""
        retomando = true
        memoria.ler()
        janela.open()
        buscar()
        if (repor) {
            while (temMais && lidas < lerAte && !itens.some(p => p.id === repor)) {
                if (!maisUmaParte())
                    break
            }
            lista.currentIndex = itens.findIndex(p => p.id === repor)
        }
        retomando = false
    }

    function buscar(digitando) {
        laya.largar()
        temMais = false
        lidas = 0
        continuar = ""
        const dados = pedidoDaParte()
        if (digitando) {
            Api.consultar(laya.canal, "produtos_buscar", dados, r => {
                if (dados.texto === busca.texto)
                    mostrarBusca(r)
            })
        } else {
            mostrarBusca(Api.chamar("produtos_buscar", dados))
        }
    }

    function mostrarBusca(r) {
        if (r.ok) {
            erroBusca = ""
            itens = r.dados.itens
            anotarParte(r.dados)
            itensDe = busca.texto
            lista.currentIndex = itens.length > 0 ? 0 : -1
            lista.positionViewAtBeginning()
            pedirAoLaya()
        } else {
            itens = []
            itensDe = ""
            lista.currentIndex = -1
            erroBusca = r.erro || "Não consegui buscar as peças."
        }
    }

    function pedidoDaParte() {
        return { texto: busca.texto, inativas: false, limite: tamanhoParte, deslocamento: lidas, continuar: continuar }
    }
    function anotarParte(d) {
        temMais = !!d.temMais && d.itens.length > 0 && d.lidas > lidas
        lidas = d.lidas || 0
        continuar = d.continuar || ""
    }
    function maisUmaParte() {
        if (!visible || !temMais || acrescentando || espera.running || itensDe !== busca.texto)
            return false
        acrescentando = true
        const r = Api.chamar("produtos_buscar", pedidoDaParte())
        if (r.ok) {
            const vistas = new Set(itens.map(p => p.id))
            const novas = r.dados.itens.filter(p => !vistas.has(p.id))
            anotarParte(r.dados)
            const indice = lista.currentIndex, y = lista.contentY - lista.originY
            lista.semRolar(() => {
                itens = itens.concat(novas)
                lista.currentIndex = indice
            })
            lista.contentY = lista.originY + y
        } else {
            temMais = false
            ServicosDaTela.avisar(r.erro, "erro", {botao: "Tentar de novo", acao: () => janela.buscar()})
        }
        acrescentando = false
        return r.ok
    }
    function pertoDoFim() {
        if (!temMais || acrescentando || retomando || !lista.count)
            return
        if (lista.currentIndex >= lista.count - 12 || lista.atYEnd && lista.contentY > lista.originY
                || lista.indexAt(lista.width / 2, lista.contentY + lista.height - 1) >= lista.count - 30)
            Qt.callLater(maisUmaParte)
    }
    function andar(passo) {
        if (lista.currentIndex + passo >= lista.count)
            maisUmaParte()
        laya.andar(lista, passo)
    }

    // A lista já está na tela; ele só arruma a ordem. Num item do XML, antes de a pessoa mudar a busca, vale o que ele sugere
    // para o item inteiro, e não para a primeira palavra.
    LayaNaBusca { id: laya }
    function pedirAoLaya() {
        const doItem = pendencia !== "" && busca.texto === textoDaPendencia
        const texto = busca.texto
        const depois = r => {
            if (!janela.visible || itensDe !== texto || busca.texto !== texto)
                return
            const manter = lista.currentIndex > 0 || lista.currentIndex === 0 && (laya.marcou || itens[0]?.id === repor)
            const marcada = manter ? itens[lista.currentIndex].id : ""
            const achadas = itens.map(p => p.id)
            itens = laya.arrumar(itens, r)
            // Uma peça que a busca comum não achou só entra pela mão da pessoa, e nunca pelo Enter de quem não a marcou.
            lista.currentIndex = marcada !== "" ? itens.findIndex(p => p.id === marcada)
                                                : itens.length > 0 && achadas.includes(itens[0].id) ? 0 : -1
        }
        if (doItem)
            laya.sugerir(pendencia, depois)
        else
            laya.pedir(texto, false, depois)
    }

    function escolher(indice) {
        if (laya.acabouDeTrocar())
            return
        if (erroBusca !== "" || espera.running || itensDe !== busca.texto) {
            espera.stop()
            buscar()
            return
        }
        if (indice >= 0 && indice < itens.length) {
            const id = itens[indice].id
            // O item do XML ligado à peça já ensina sozinho.
            if (pendencia === "")
                laya.aprender(itensDe, id)
            janela.escolhida(id)
            janela.close()
        }
    }

    Timer {
        id: espera
        interval: 160
        onTriggered: janela.buscar(true)
    }

    // Com pouca altura, a nota fica ao lado da busca e a dica ao lado do botão.
    readonly property bool juntar: !Tema.fino && alturaLivre - 2 * folgaDeFora - faixaDaSeta
        < topPadding + (noVao ? Tema.e2 : padding) + Tema.medida.busca + lista.anchors.topMargin
        + Tema.medida.linhaDupla + Tema.medida.botao + (nota.visible ? nota.implicitHeight : 0)
        + dicaTeclas.implicitHeight + (nota.visible ? 4 : 3) * (Tema.baixo ? Tema.e1 : Tema.e3)
    bottomPadding: juntar || noVao ? Tema.e2 : padding
    contentItem: ColumnLayout {
        id: coluna
        spacing: Tema.baixo || janela.juntar ? Tema.e1 : Tema.e3
        Keys.onDownPressed: janela.andar(1)
        Keys.onUpPressed: janela.andar(-1)
        Keys.onPressed: e => {
            if (e.key === Qt.Key_PageDown || e.key === Qt.Key_PageUp) {
                janela.andar(e.key === Qt.Key_PageDown ? lista.linhasPorPagina : -lista.linhasPorPagina)
                e.accepted = true
            }
        }

        GridLayout {
            Layout.fillWidth: true
            columns: janela.juntar ? 2 : 1
            rowSpacing: coluna.spacing
            columnSpacing: Tema.e3
            Nota {
                id: nota
                z: 1
                objectName: "nomeNaNota"
                visible: janela.referencia.trim() !== "" && !janela.paraComissao && !janela.paraOrdem
                text: "Na nota: " + janela.referencia
                // Nome de peça sem nenhum espaço também quebra: antes ele saía da janelinha.
                wrapMode: Text.Wrap
                font: Tema.letra.apoio
                Layout.fillWidth: true
            }
            Campo {
                id: busca
                icone: "busca"
                // B8B1-10 (auditoria, 0.9.18): no celular, a câmera lê o código
                // de barras, como na busca de Peças e de Etiquetas. (O F11 é da
                // janela inteira: aqui ele agiria na tela de baixo, então fica
                // sem a marca "F11".)
                camera: true
                objectName: "buscaDaEscolha"
                altura: Tema.medida.busca
                tamanhoFonte: Tema.letra.lista.pixelSize
                dica: "Qualquer código, nome, modelo, marca ou carro"
                Layout.fillWidth: true
                onEditado: { janela.repor = ""; espera.restart(); memoria.mudou() }
                // Leitor rápido: a lista ainda é do texto de antes. Mostra a deste
                // texto e espera outro Enter (nunca escolhe a peça errada).
                onConfirmado: janela.escolher(lista.currentIndex)
            }
        }
        SuperficieCartao {
            id: quadro
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: lista.anchors.topMargin + (janela.juntar ? Tema.medida.linha : Tema.medida.linhaDupla)
            implicitHeight: lista.anchors.topMargin + (lista.count ? lista.contentHeight : Math.max(Tema.medida.linhaDupla, vazio.implicitHeight + Tema.e4))
            radius: cabecalho.visible ? Tema.raioCartao : 0
            LinhaPeca.CabecalhoPecas {
                id: cabecalho
                objectName: "cabecalhoDaEscolha"
                width: parent.width
            }
            ListaBase {
                id: lista
                objectName: "listaDaEscolha"
                anchors.fill: parent
                anchors.topMargin: cabecalho.visible ? cabecalho.height : 0
                model: janela.itens
                onContentYChanged: janela.pertoDoFim()
                onAtYEndChanged: if (atYEnd) janela.pertoDoFim()
                onCurrentIndexChanged: {
                    janela.pertoDoFim()
                    if (janela.opened && !janela.retomando)
                        memoria.mudou()
                }
                delegate: LinhaPeca {
                    required property var modelData
                    required property int index
                    item: modelData
                    indice: index
                    atual: lista.currentIndex === index
                    onAbrir: janela.escolher(index)
                }
            }
            Nota {
                id: vazio
                anchors.centerIn: lista
                width: parent.width - Tema.e4
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                visible: janela.itens.length === 0
                readonly property bool ehAviso: true
                ProtecaoAviso { visible: janela.erroBusca !== "" }
                text: janela.erroBusca !== "" ? janela.erroBusca + " Pressione Enter para tentar de novo."
                    : janela.paraComissao || janela.paraOrdem ? "Nenhuma peça ou serviço encontrado."
                    : "Nenhuma peça encontrada." + (janela.ajudaVazia ? " " + janela.ajudaVazia
                        : janela.referencia && !janela.pendencia ? " Feche e escolha “Cadastrar nova”." : "")
                font: Tema.letra.corpo
            }
        }
        GridLayout {
            Layout.fillWidth: true
            columns: janela.juntar ? 2 : 1
            rowSpacing: coluna.spacing
            columnSpacing: Tema.e3
            Nota {
                id: dicaTeclas
                Layout.fillWidth: true
                visible: !Tema.baixo || !Tema.fino
                text: "Use as setas para escolher e Enter para confirmar."
                font: Tema.letra.apoio
            }
            Linha {
                Layout.fillWidth: true
                colunasEstreito: janela.paraOrdem ? 2 : 1
                Item { Layout.fillWidth: true }
                Botao {
                    visible: janela.paraOrdem
                    tipo: "secundario"
                    text: Tema.fino ? "Novo serviço" : "Cadastrar serviço"
                    onClicked: {
                        janela.close()
                        janela.novoServico()
                    }
                }
                Botao {
                    text: Tema.fino ? "Usar" : janela.paraComissao || janela.paraOrdem ? "Usar este item" : "Usar esta peça"
                    icone: "check"
                    enabled: lista.currentIndex >= 0 && !espera.running && janela.itensDe === busca.texto
                    onClicked: janela.escolher(lista.currentIndex)
                }
            }
        }
    }

    onOpened: busca.focar()
    onClosed: {
        espera.stop()
        laya.largar()
        if (memoria.lida)
            memoria.esquecer()
    }
}
