import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Parados: peças com estoque que não vendem há muito tempo (dinheiro
// parado na prateleira). As mais caras primeiro.
ListaDoEstoque {
    id: secao
    property var dados: null
    readonly property bool compacto: width < Tema.medida.janelinhaMaxima
    readonly property bool resultado: dados?.resultados === true
    // Com o olho fechado, o custo some com o título, como na ficha da peça.
    readonly property bool unitario: !Tema.ocultarGrupo("resultados") && resultado && dados.itens.some(p => !!p.custoUnitario)
    readonly property real ultima: Tema.medida.linhaDupla * 3
    readonly property real estoque: Tema.medida.linhaDupla + Tema.medida.subaba
    readonly property real custo: Tema.medida.linhaDupla * 2 + Tema.e6
    readonly property real valor: Tema.medida.linhaDupla * 2 + Tema.e4
    property bool buscou: false
    campoDaBusca: busca
    function retomarBuscas(memoria) {
        if (memoria.mostrar(busca, "parados", ""))
            carregar()
    }
    listaDeItens: lista
    topoDaBusca: topo
    lugarFixo: lugarDoTopo
    rodapeDaLista: rodape
    readonly property bool vazia: buscou && lista.count === 0
    readonly property string tituloDoVazio: busca.texto !== "" ? "Nada encontrado" : "Nenhuma peça parada"
    readonly property string textoDoVazio: busca.texto !== "" ? "" :
        "Aparece aqui a peça com estoque que não vende (nem entra) há mais tempo do que os dias escolhidos."
    property string erroDias: ""

    onConsultar: {
        const r = Api.chamar("estoque_parados", { texto: busca.texto })
        if (r.ok) {
            dados = r.dados
            if (!dias.entrada.activeFocus)
                dias.texto = String(r.dados.dias)
        } else {
            ServicosDaTela.avisar(r.erro, "erro")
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

    Timer { id: espera; interval: 200; onTriggered: secao.carregar() }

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
                columns: Tema.fino ? 1 : 4
                rowSpacing: Tema.e2
                columnSpacing: Tema.e3
                Layout.fillWidth: true
                Text {
                    text: "Parada depois de"
                    color: Tema.tintaSuaveNo(palette.window)
                    font: Tema.letra.apoio
                }
                Pilulas {
                    nome: "Tempo sem vender"
                    pequenas: true
                    Layout.fillWidth: Tema.fino
                    modelo: [{ id: "60", nome: "60 dias" }, { id: "90", nome: "90 dias" },
                             { id: "180", nome: "180 dias" }, { id: "365", nome: "12 meses" }]
                    atual: dias.texto
                    onEscolhido: id => { dias.texto = id; secao.salvarDias() }
                }
                Campo {
                    id: dias
                    numerico: true
                    maximo: 3
                    sufixo: "dias"
                    erro: secao.erroDias
                    dica: "Outro"
                    Layout.preferredWidth: Tema.medida.linhaDupla + Tema.medida.subaba
                    onConfirmado: secao.salvarDias()
                    // Sair, e não o topo mudando de lugar com a pessoa ainda digitando.
                    onSaiu: if (!secao.movendoTopo) secao.salvarDias()
                }
                Item { visible: !Tema.fino; Layout.fillWidth: true }
            }
            Linha {
                // T042: por cima da linha da barra de pesquisa logo abaixo: o halo da barra passa atrás, não por cima.
                z: 1
                colunasEstreito: 2
                spacing: Tema.e3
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
                    emDestaque: true
                }
                CartaoNumero {
                    rotulo: "Nunca venderam"
                    prefixo: ""
                    valor: secao.dados ? String(secao.dados.nuncaVenderam) : ""
                }
            }

            Linha {
                spacing: Tema.medida.entreNumeros
                Layout.fillWidth: true
                Campo {
                    id: busca
                    icone: "busca"
                    dica: "Procurar: peça, código, marca ou local"
                    Layout.fillWidth: true
                    onEditado: espera.restart()
                }
            }

            EstadoVazio {
                visible: secao.vazia && secao.topoRola
                titulo: secao.tituloDoVazio
                texto: secao.textoDoVazio
                Layout.fillWidth: true
                Layout.topMargin: Tema.e5
            }
        }

        QuadroDaLoja {
            compacto: secao.compacto
            halo: lista.folgaDoHalo
            colunas: [{titulo: "Peça"}, {titulo: "Última venda", largura: secao.ultima},
                      {titulo: "Estoque", largura: secao.estoque, direita: true}]
                .concat(secao.unitario ? [{titulo: "Custo unitário (R$)", largura: secao.custo, direita: true}] : [])
                .concat(secao.resultado ? [{titulo: "Valor parado (R$)", largura: secao.valor, direita: true}] : [])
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
                delegate: LinhaBase {
                    id: linha
                    required property var modelData
                    required property int index
                    readonly property var p: modelData
                    readonly property string ultima: p.dataUltimaVenda || p.ultimaVenda || "Nunca vendeu"
                    readonly property string estoque: p.estoque + " " + p.unidade
                    readonly property string custo: secao.unitario && p.custoUnitario ? Tema.valor(p.custoUnitario) : ""
                    readonly property string valor: secao.resultado ? Tema.valor(p.valor) : ""
                    readonly property string nota: [p.codigo, p.marca, p.local ? "local " + p.local : ""].filter(Boolean).join(" · ")
                    readonly property string historico: [p.ha, p.ultimaCompra].filter(Boolean).join(" · ")
                    width: lista.larguraUtil
                    ordemDaLinha: index
                    duasLinhas: true
                    nomeDaLinha: [p.nome, nota, ultima, historico, estoque, custo, valor].filter(Boolean).join(", ")
                    onAbriuLinha: ServicosDaTela.abrir("TelaPeca", { produtoId: p.produtoId })
                    ColunaDaLoja {
                        titulo: linha.p.nome
                        apoio: secao.compacto ? [linha.nota, linha.ultima, linha.historico, linha.estoque,
                            linha.custo ? "Custo R$ " + linha.custo : "", linha.valor ? "Valor parado R$ " + linha.valor : ""].filter(Boolean).join(" · ") : linha.nota
                        quebrar: secao.compacto
                    }
                    ColunaDaLoja {
                        visible: !secao.compacto
                        largura: secao.ultima
                        titulo: linha.ultima
                        apoio: linha.p.dataUltimaVenda ? linha.p.ha : linha.p.ultimaCompra || linha.p.ha
                        dica: [linha.ultima, linha.historico].join("\n")
                    }
                    ColunaDaLoja {
                        visible: !secao.compacto
                        largura: secao.estoque
                        direita: true
                        titulo: linha.estoque
                    }
                    ColunaDaLoja {
                        visible: !secao.compacto && secao.unitario
                        largura: secao.custo
                        direita: true
                        titulo: linha.custo
                    }
                    ColunaDaLoja {
                        visible: !secao.compacto && secao.resultado
                        largura: secao.valor
                        direita: true
                        titulo: linha.valor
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
        }
        Nota {
            id: rodape
            parent: lista.contentItem
            // Fala das peças da lista: sem nenhuma, ficaria por cima do estado vazio.
            visible: !secao.vazia
            text: "Ideias para peça parada: promoção no balcão, trocar com o fornecedor ou oferecer às oficinas."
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
