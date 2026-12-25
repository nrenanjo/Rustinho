import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Parados: peças com estoque que não vendem há muito tempo (dinheiro
// parado na prateleira). As mais caras primeiro.
FocusScope {
    id: secao
    readonly property var janela: ApplicationWindow.window
    property var dados: null
    property bool buscou: false
    // O topo (cartões, busca e filtros) rola junto com a lista onde ele tomaria quase toda a altura: no celular e na janela
    // estreita.
    readonly property bool topoRola: Tema.celular || Tema.fino
    property Item casaDoTopo: lugarDoTopo
    readonly property bool vazia: buscou && lista.count === 0
    readonly property string tituloDoVazio: busca.texto !== "" ? "Nada encontrado" : "Nenhuma peça parada"
    readonly property string textoDoVazio: busca.texto !== "" ? "" :
        "Aparece aqui a peça com estoque que não vende (nem entra) há mais tempo do que os dias escolhidos."
    property string erroDias: ""

    // A-1 da revisão do VIS2 (16/11/2026): no celular a busca fica dentro da lista (topoNaLista), e a lista, quando
    // troca o modelo, dá o foco à 1ª linha: a busca perdia o foco a cada recarga (200 ms depois da tecla), e só 1 ou 2
    // letras entravam. Se a busca tinha o foco, ele e o cursor voltam depois da troca (sem selecionar o texto).
    function carregar() {
        const comFoco = busca.entrada.activeFocus
        const cursor = busca.entrada.cursorPosition
        carregarDados()
        if (comFoco)
            Qt.callLater(() => {
                // A tela pode ter fechado antes de a vez acabar: aí nada dela existe mais.
                if (!busca || busca.entrada.activeFocus)
                    return
                busca.entrada.forceActiveFocus()
                busca.entrada.cursorPosition = Math.min(cursor, busca.entrada.text.length)
            })
    }
    function carregarDados() {
        const r = Api.chamar("estoque_parados", { texto: busca.texto })
        if (r.ok) {
            dados = r.dados
            if (!dias.entrada.activeFocus)
                dias.texto = String(r.dados.dias)
        } else {
            janela.avisar(r.erro, "erro")
        }
        buscou = true
    }
    function salvarDias() {
        if (!dados || dias.texto === String(dados.dias))
            return
        const r = Api.chamar("estoque_dias", { qual: "parado", dias: dias.texto })
        erroDias = r.ok ? "" : r.erro
        if (r.ok)
            carregar()
    }
    function aoEsc() {
        if (busca.texto !== "") {
            busca.texto = ""
            carregar()
            return true
        }
        return false
    }

    Timer { id: espera; interval: 200; onTriggered: secao.carregar() }

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        // Onde o topo fica quando não rola com a lista (topoNaLista).
        Item {
            id: lugarDoTopo
            // Pelo lugar, e não por `topoRola`: assim o topo só some depois de mudar (MudarDeLugar), com o foco junto.
            visible: secao.casaDoTopo === lugarDoTopo
            implicitHeight: topo.implicitHeight
            Layout.fillWidth: true
        }
        ColumnLayout {
            id: topo
            // Fora do arranjo da seção, com a altura natural dele (B-1 da revisão do VIS2).
            parent: secao.casaDoTopo
            width: secao.topoRola ? lista.larguraUtil : lugarDoTopo.width
            height: implicitHeight
            y: secao.topoRola && lista.headerItem ? lista.headerItem.y : 0
            spacing: 12

            Linha {
                // T042: por cima da linha da barra de pesquisa logo abaixo: o halo da barra passa atrás, não por cima.
                z: 1
                colunasEstreito: 2
                spacing: 12
                Layout.fillWidth: true
                CartaoNumero {
                    rotulo: "Peças paradas"
                    prefixo: ""
                    valor: secao.dados ? String(secao.dados.quantidade) : ""
                    nota: secao.dados ? "mais de " + secao.dados.dias + " dias" : ""
                }
                // D-09: o dinheiro parado é pelo custo: só para quem vê os
                // resultados. O cartão fica (sem esconder: veja D-10).
                CartaoNumero {
                    readonly property bool pode: !!secao.dados && secao.dados.resultados
                    rotulo: "Dinheiro parado"
                    sensivel: pode
                    prefixo: pode ? "R$ " : ""
                    valor: secao.dados ? (pode ? secao.dados.valor : "—") : ""
                    nota: secao.dados && !pode ? "só o gerente" : "pelo custo"
                    cor: Tema.cartaoDestaque
                }
                CartaoNumero {
                    rotulo: "Nunca venderam"
                    prefixo: ""
                    valor: secao.dados ? String(secao.dados.nuncaVenderam) : ""
                }
            }

            Linha {
                spacing: 14
                Layout.fillWidth: true
                Campo {
                    id: busca
                    icone: "busca"
                    altura: 46
                    tamanhoFonte: 16
                    dica: "Procurar: peça, código, marca ou local"
                    Layout.fillWidth: true
                    onEditado: espera.restart()
                }
                Text {
                    text: "Parada depois de"
                    color: Tema.tintaSuaveNo(palette.window)
                    font.family: Tema.serifa
                    font.italic: true
                    font.pixelSize: 15
                }
                Campo {
                    id: dias
                    numerico: true
                    maximo: 3
                    sufixo: "dias"
                    altura: 46
                    tamanhoFonte: 16
                    erro: secao.erroDias
                    Layout.preferredWidth: 120
                    onConfirmado: secao.salvarDias()
                    // Sair, e não o topo mudando de lugar com a pessoa ainda digitando.
                    onSaiu: if (!mudanca.mudando) secao.salvarDias()
                }
            }

            EstadoVazio {
                visible: secao.vazia && secao.topoRola
                titulo: secao.tituloDoVazio
                texto: secao.textoDoVazio
                Layout.fillWidth: true
                Layout.topMargin: 20
            }
        }

        ListView {
            ArrastoLista {}
            id: lista
            // A geometria da lista para os roteiros (GEO:listaDoEstoque; R-5 da re-revisão 3).
            objectName: "listaDoEstoque"
            // T042: no celular, o topo (cartões e barra de pesquisa) rola dentro desta lista, que recorta o que passa da
            // borda (o halo da barra era cortado). A lista começa Tema.buscaAlcance antes e acaba depois, com essa margem
            // por dentro: o conteúdo fica no mesmo lugar e com a mesma largura (larguraUtil). No computador, nada muda.
            readonly property real folgaDoHalo: secao.topoRola ? Tema.buscaAlcance : 0
            readonly property real larguraUtil: width - 2 * folgaDoHalo
            Layout.leftMargin: -folgaDoHalo
            Layout.rightMargin: -folgaDoHalo
            leftMargin: folgaDoHalo
            rightMargin: folgaDoHalo
            // R11: se a folga muda com a seção aberta (girar o tablet, mudar o tamanho da janela), o conteúdo volta ao lugar.
            onFolgaDoHaloChanged: contentX = -folgaDoHalo
            header: secao.topoRola ? espacoDoTopo : null
            // 016 T011 (D20, caso C): no celular, o espaço do rodapé de sempre; no computador, a folga do fim.
            footer: Tema.celular ? espacoDoRodape : folgaDoFim
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6
            model: secao.dados ? secao.dados.itens : []
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: Rectangle {
                id: linha
                required property var modelData
                required property int index
                readonly property var p: modelData
                width: lista.larguraUtil
                implicitHeight: Math.max(62, conteudoParado.implicitHeight + 12)
                radius: Tema.raio
                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                readonly property bool par: (index + 1) % 2 === 0
                color: Tema.faixa(linha.par)
                palette.window: Tema.superficie(color)
                RowLayout {
                    id: conteudoParado
                    anchors.fill: parent
                    anchors.leftMargin: 18
                    anchors.rightMargin: 16
                    spacing: 14
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        Text {
                            text: linha.p.nome + (linha.p.marca ? " · " + linha.p.marca : "")
                            textFormat: Text.PlainText
                            color: Tema.tintaDaFaixa(linha.par)
                            font.family: Tema.titulo
                            font.weight: Font.Bold
                            font.pixelSize: 20
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                            PressaoLinha { id: pressaoLinha1 }
                            TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) secao.janela.abrir("TelaPeca", { produtoId: linha.p.produtoId }) } }
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                        }
                        // Quando falta largura, a linha quebra em vez de cortar a data da última venda ou compra.
                        TextoEmPedacos {
                            pedacos: [Tema.estreito ? linha.p.ha : "", "cód. " + linha.p.codigo, linha.p.local ? "local " + linha.p.local : "", linha.p.ultimaVenda, linha.p.ultimaCompra]
                            color: Tema.tintaSuaveDaFaixa(linha.par)
                            font.family: Tema.serifa
                            font.italic: true
                            font.pixelSize: 13
                            maximumLineCount: 3
                            Layout.fillWidth: true
                        }
                    }
                    Chip {
                        visible: !Tema.estreito
                        texto: linha.p.ha
                        color: Tema.vela(0.5)
                        corTexto: Tema.tintaSuave
                    }
                    ColumnLayout {
                        spacing: 0
                        Layout.preferredWidth: Tema.estreito ? -1 : 130
                        Text {
                            visible: linha.p.valor !== ""
                            text: "R$ " + Tema.valor(linha.p.valor)
                            textFormat: Text.PlainText
                            color: Tema.tintaDaFaixa(linha.par)
                            font.family: Tema.texto
                            font.weight: Font.Bold
                            font.pixelSize: 17
                            Layout.alignment: Qt.AlignRight
                        }
                        Text {
                            text: "tem " + linha.p.estoque + " " + linha.p.unidade
                            textFormat: Text.PlainText
                            color: Tema.tintaSuaveDaFaixa(linha.par)
                            font.family: Tema.texto
                            font.pixelSize: 12
                            Layout.alignment: Qt.AlignRight
                        }
                    }
                }
            }
            // Com o topo rolando junto, o estado vazio vem no fim dele.
            VazioDaLista {
                parent: lista
                anchors.fill: parent
                visible: secao.vazia && !secao.topoRola
                titulo: secao.tituloDoVazio
                texto: secao.textoDoVazio
            }
        }
        Nota {
            id: rodape
            // Fala das peças da lista: sem nenhuma, ficaria por cima do estado vazio.
            visible: !secao.vazia
            text: "Ideias para peça parada: promoção no balcão, trocar com o fornecedor ou oferecer às oficinas."
            font.pixelSize: 12
            Layout.fillWidth: true
        }
    }

    // I8 (VIS-C8-02, 15/11/2026): no celular, o cabeçalho fixo da tela tomava quase toda a altura e a lista ficava
    // com poucos dp (as linhas e o estado vazio escondidos). Lá, o topo desta seção (cartões, busca e filtros) rola
    // junto com a lista: fica dentro dela, no lugar do cabeçalho (`espacoDoTopo`). Também na janela estreita. As
    // linhas continuam sob demanda (o ListView só cria as que aparecem), mesmo com milhares de peças.
    Component {
        id: espacoDoTopo
        Item { width: lista.larguraUtil; height: topo.implicitHeight + 12 }
    }
    // A nota de rodapé também vai para dentro da lista (no fim), no celular: fora dela, tomava altura e ficava
    // por cima das linhas cortadas na borda.
    // 016 T011 (D20, caso C): no computador, a nota de rodapé também fica dentro da lista, no fim, e a folga vem
    // depois dela. Fora da lista, a nota tomava a faixa de baixo e a lista não chegava à borda.
    Component {
        id: folgaDoFim
        Column {
            width: lista.larguraUtil
            Item { width: parent.width; height: rodape.implicitHeight + 12 }
            FolgaDoFim { objectName: "fimDeListaDoEstoque"; width: parent.width }
        }
    }
    Component {
        id: espacoDoRodape
        Item { width: lista.larguraUtil; height: rodape.implicitHeight + 12 }
    }
    function rodapeNaLista() {
        rodape.parent = lista.contentItem
        rodape.x = 0
        rodape.width = Qt.binding(() => lista.larguraUtil)
        rodape.y = Qt.binding(() => lista.footerItem ? lista.footerItem.y + 12 : 0)
    }
    // Mudar de lugar tiraria o foco de quem está no topo (busca, dias, pílula): ele fica onde estava, com o cursor.
    MudarDeLugar { id: mudanca }
    function topoNaLista() {
        mudanca.levar(topo, () => casaDoTopo = topoRola ? lista.contentItem : lugarDoTopo)
    }
    onTopoRolaChanged: {
        topoNaLista()
        Qt.callLater(lista.positionViewAtBeginning)
    }

    Component.onCompleted: {
        rodapeNaLista()
        topoNaLista()
        carregar()
        busca.focar()
    }
}
