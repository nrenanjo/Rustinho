import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Mais vendidos, com a curva ABC: as peças "A" fazem 80% do faturamento e
// são as que nunca podem faltar.
ListaDoEstoque {
    id: secao
    property var dados: null
    readonly property bool compacto: width < Tema.medida.janelinhaMaxima
    readonly property bool resultado: dados?.resultados === true
    readonly property real quantidade: Tema.medida.linhaDupla + Tema.medida.linha
    readonly property real valor: Tema.medida.linhaDupla * 2 + Tema.medida.campo
    readonly property real lucro: Tema.medida.linhaDupla * 2 + Tema.e3
    readonly property real curva: Tema.medida.linhaDupla + Tema.e2
    property int dias: 90
    property string ordem: "valor"
    property bool buscou: false
    campoDaBusca: busca
    property var buscasDaTela: null
    function retomarBuscas(memoria, comDestino) {
        const antes = dias + "/" + ordem
        const vista = comDestino ? antes : memoria.ultima("vendidos",
            ["30/valor", "30/quantidade", "90/valor", "90/quantidade", "365/valor", "365/quantidade"], antes)
        dias = Number(vista.split("/")[0])
        ordem = vista.split("/")[1]
        buscasDaTela = memoria
        if (memoria.mostrar(busca, "vendidos", vista, comDestino) || antes !== vista)
            carregar()
    }
    function mudarVista() {
        if (buscasDaTela) {
            espera.stop()
            buscasDaTela.mostrar(busca, "vendidos", dias + "/" + ordem)
        }
    }
    onDiasChanged: mudarVista()
    onOrdemChanged: mudarVista()
    listaDeItens: lista
    topoDaBusca: topo
    lugarFixo: lugarDoTopo
    rodapeDaLista: rodape
    controleDePosicao: lugar
    readonly property bool vazia: buscou && lista.count === 0
    readonly property string tituloDoVazio: busca.texto !== "" ? "Nada encontrado" : "Nenhuma venda no período"

    onConsultar: {
        const r = Api.chamar("estoque_mais_vendidos", { dias: dias, ordem: ordem, texto: busca.texto })
        if (r.ok)
            dados = r.dados
        else
            ServicosDaTela.avisar(r.erro, "erro")
        buscou = true
    }

    Timer { id: espera; interval: 200; onTriggered: secao.carregar() }
    TextMetrics { id: medidaDaDica; font: busca.entrada.font; text: busca.dica }

    ColumnLayout {
        anchors.fill: parent
        spacing: Tema.e3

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
            spacing: Tema.e3

            GridLayout {
                columns: Tema.fino ? 1 : 2
                Layout.fillWidth: true
                rowSpacing: Tema.e2
                columnSpacing: Tema.e3
                Pilulas {
                    Layout.fillWidth: false
                    nome: "Período"
                    pequenas: true
                    modelo: [{ id: "30", nome: "30 dias" }, { id: "90", nome: "90 dias" }, { id: "365", nome: "12 meses" }]
                    atual: String(secao.dias)
                    onEscolhido: id => {
                        secao.dias = parseInt(id)
                        secao.carregar()
                    }
                }
                Pilulas {
                    Layout.alignment: Tema.fino ? Qt.AlignLeft : Qt.AlignRight
                    Layout.fillWidth: false
                    nome: "Ordem da lista"
                    pequenas: true
                    modelo: [{ id: "valor", nome: "Por valor" }, { id: "quantidade", nome: "Por quantidade" }]
                    atual: secao.ordem
                    onEscolhido: id => {
                        secao.ordem = id
                        secao.carregar()
                    }
                }
            }

            Linha {
                // T042: por cima da linha da barra de pesquisa logo abaixo: o halo da barra passa atrás, não por cima.
                z: 1
                colunasEstreito: 2
                spacing: Tema.e3
                Layout.fillWidth: true
                // OLHO-1 e M4 da revisão: o valor vendido também some com o olho fechado ("mais vendidos" está na
                // decisão); a quantidade e a curva ABC ficam.
                CartaoNumero { rotulo: "Vendido"; emDestaque: true; sensivel: true; valor: secao.dados ? secao.dados.total : ""; corValor: Tema.verdeEscuro }
                // D-01: o lucro só para quem pode ver os resultados. O cartão fica
                // sempre (trocar "visible" dentro da linha embaralha no Qt 6.4, D-10).
                CartaoNumero {
                    readonly property bool pode: !!secao.dados && secao.dados.resultados
                    rotulo: "Lucro bruto"
                    sensivel: pode
                    prefixo: pode ? "R$ " : ""
                    valor: !secao.dados ? "" : pode ? secao.dados.lucro : "—"
                    nota: secao.dados && !pode ? "só o gerente" : ""
                }
                CartaoNumero {
                    rotulo: "Peças vendidas"
                    prefixo: ""
                    valor: secao.dados ? String(secao.dados.pecas) : ""
                    nota: "diferentes"
                }
                CartaoNumero {
                    rotulo: "Curva A"
                    prefixo: ""
                    valor: secao.dados ? String(secao.dados.curvaA) : ""
                    nota: "fazem 80% do valor"
                }
            }

            Linha {
                spacing: Tema.medida.entreNumeros
                Layout.fillWidth: true
                Campo {
                    id: busca
                    icone: "busca"
                    dica: "Procurar peça na lista"
                    Layout.fillWidth: true
                    // A dica cabe inteira: quando falta largura, quem cede são as pílulas, que passam para a linha de baixo.
                    readonly property bool manterLargura: true
                    Layout.minimumWidth: Tema.fino ? 0 : Math.ceil(medidaDaDica.advanceWidth) + entrada.leftPadding + entrada.rightPadding + 2
                    onEditado: espera.restart()
                }
            }

            EstadoVazio {
                visible: secao.vazia && secao.topoRola
                titulo: secao.tituloDoVazio
                Layout.fillWidth: true
                Layout.topMargin: Tema.e5
            }
        }

        QuadroDaLoja {
            compacto: secao.compacto
            halo: lista.folgaDoHalo
            colunas: [{titulo: "Peça"}, {titulo: "Quantidade", largura: secao.quantidade, direita: true},
                      {titulo: "Vendido (R$)", largura: secao.valor, direita: true}]
                .concat(secao.resultado ? [{titulo: "Lucro bruto (R$)", largura: secao.lucro, direita: true}] : [])
                .concat([{titulo: "Curva", largura: secao.curva}])
            ListaBase {
                anchors.fill: parent
                id: lista
                // A geometria da lista para os roteiros (GEO:listaDoEstoque; R-5 da re-revisão 3).
                objectName: "listaDoEstoque"
                // T042: no celular, o topo (cartões e barra de pesquisa) rola dentro desta lista, que recorta o que passa da
                // borda (o halo da barra era cortado). A lista começa Tema.buscaAlcance antes e acaba depois, com essa margem
                // por dentro: o conteúdo fica no mesmo lugar e com a mesma largura (larguraUtil). No computador, nada muda.
                readonly property real folgaDoHalo: secao.topoRola ? Tema.buscaAlcance : 0
                readonly property real larguraUtil: width - 2 * folgaDoHalo
                leftMargin: folgaDoHalo
                rightMargin: folgaDoHalo
                // R11: se a folga muda com a seção aberta (girar o tablet, mudar o tamanho da janela), o conteúdo volta ao lugar.
                onFolgaDoHaloChanged: contentX = -folgaDoHalo
                header: secao.topoRola ? espacoDoTopo : null
                // 016 T011 (D20, caso C): no celular, o espaço do rodapé de sempre; no computador, a folga do fim.
                footer: Tema.celular ? espacoDoRodape : folgaDoFim
                model: secao.dados ? secao.dados.itens : []
                LugarDaLista { id: lugar; lista: lista; comTab: false }
                EmDia {
                    ativo: secao.visible
                    comando: "estoque_mais_vendidos"
                    dados: ({ dias: secao.dias, ordem: secao.ordem, texto: busca.texto })
                    mostrado: secao.dados
                    lista: lista
                    esperar: espera.running
                    onMudou: lugar.refazer(() => secao.carregar())
                }
                delegate: LinhaBase {
                    id: linha
                    required property var modelData
                    required property int index
                    readonly property var v: modelData
                    readonly property string estoque: v.estoque === "0" || v.estoque.startsWith("-") ? "sem estoque" : "tem " + v.estoque
                    readonly property string q: v.quantidade + " " + v.unidade
                    readonly property string vendas: v.vendas + (v.vendas === 1 ? " venda" : " vendas")
                    readonly property string lucro: secao.resultado ? Tema.valor(v.lucro) : ""
                    readonly property string margem: secao.resultado && !Tema.ocultarGrupo("resultados") ? v.margem || "" : ""
                    width: lista.larguraUtil
                    ordemDaLinha: index
                    duasLinhas: true
                    nomeDaLinha: [v.posicao, v.nome, v.codigo, v.marca, estoque, q, vendas, Tema.valor(v.total),
                                   lucro, margem, "curva " + v.curva].filter(Boolean).join(", ")
                    onAbriuLinha: ServicosDaTela.abrir("TelaPeca", { produtoId: v.produtoId })
                    ColunaDaLoja {
                        visible: !secao.compacto
                        largura: Tema.medida.subaba
                        titulo: String(linha.v.posicao)
                        tinta: linha.corDoApoio
                        direita: true
                    }
                    ColunaDaLoja {
                        titulo: (secao.compacto ? linha.v.posicao + "  " : "") + linha.v.nome
                        apoio: [linha.v.codigo, linha.v.marca, linha.estoque,
                                secao.compacto ? linha.q + " · " + linha.vendas + " · R$ " + Tema.valor(linha.v.total) : "",
                                secao.compacto && linha.lucro ? "lucro R$ " + linha.lucro + " " + linha.margem : ""].filter(Boolean).join(" · ")
                        secundaria: linha.v.estoqueBaixo ? Tema.tintaNo(linha.corDoFundo, Tema.vermelho) : linha.corDoApoio
                        quebrar: secao.compacto
                    }
                    ColunaDaLoja {
                        visible: !secao.compacto
                        largura: secao.quantidade
                        direita: true
                        titulo: linha.q
                        apoio: linha.vendas
                    }
                    ColumnLayout {
                        visible: !secao.compacto
                        Layout.minimumWidth: secao.valor
                        Layout.maximumWidth: secao.valor
                        spacing: Tema.e1
                        ColunaDaLoja { largura: secao.valor; titulo: Tema.valor(linha.v.total); direita: true }
                        Rectangle {
                            Layout.alignment: Qt.AlignRight
                            implicitHeight: Tema.e1
                            implicitWidth: Math.max(Tema.e1, secao.valor * linha.v.parte)
                            radius: Tema.e1
                            color: Tema.acaoViva
                        }
                    }
                    ColunaDaLoja {
                        visible: !secao.compacto && secao.resultado
                        largura: secao.lucro
                        direita: true
                        titulo: linha.lucro
                        apoio: linha.margem
                    }
                    Item {
                        implicitHeight: selo.height
                        Layout.preferredWidth: secao.compacto ? selo.width : secao.curva
                        Chip {
                            id: selo
                            texto: linha.v.curva
                            funcao: texto === "A" ? "certo" : texto === "B" ? "neutro" : "atencao"
                            Accessible.name: "Curva " + texto
                        }
                    }
                }
                // Com o topo rolando junto, o estado vazio vem no fim dele.
                VazioDaLista {
                    parent: lista
                    anchors.fill: parent
                    visible: secao.vazia && !secao.topoRola
                    titulo: secao.tituloDoVazio
                }
            }
        }
        Nota {
            id: rodape
            parent: lista.contentItem
            // Fala das peças da lista: sem nenhuma, ficaria por cima do estado vazio.
            visible: !secao.vazia
            text: "Curva ABC pelo valor vendido: A = as peças que somam 80% do faturamento, B = os 15% seguintes, C = o resto."
            font.pixelSize: Tema.letra.apoio.pixelSize
            Layout.fillWidth: true
        }
    }

    // I8 (VIS-C8-02, 15/11/2026): no celular, o cabeçalho fixo da tela tomava quase toda a altura e a lista ficava
    // com poucos dp (as linhas e o estado vazio escondidos). Lá, o topo desta seção (cartões, busca e filtros) rola
    // junto com a lista: fica dentro dela, no lugar do cabeçalho (`espacoDoTopo`). Também na janela estreita. As
    // linhas continuam sob demanda (o ListView só cria as que aparecem), mesmo com milhares de peças.
    Component {
        id: espacoDoTopo
        Item { width: lista.larguraUtil; height: topo.implicitHeight + Tema.e3 }
    }
    // A nota de rodapé também vai para dentro da lista (no fim), no celular: fora dela, tomava altura e ficava
    // por cima das linhas cortadas na borda.
    // 016 T011 (D20, caso C): no computador, a nota de rodapé também fica dentro da lista, no fim, e a folga vem
    // depois dela. Fora da lista, a nota tomava a faixa de baixo e a lista não chegava à borda.
    Component {
        id: folgaDoFim
        Column {
            width: lista.larguraUtil
            Item { width: parent.width; height: rodape.implicitHeight + Tema.e3 }
            FolgaDoFim { objectName: "fimDeListaDoEstoque"; width: parent.width }
        }
    }
    Component {
        id: espacoDoRodape
        Item { width: lista.larguraUtil; height: rodape.implicitHeight + Tema.e3 }
    }
}
