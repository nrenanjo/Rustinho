import QtQuick
import QtQuick.Layouts
import rustinho

FocusScope {
    id: painel
    required property string consulta
    required property bool fornecedor
    property alias numeros: lugarDosNumeros.data
    required numeros
    property int dias: 30
    property var dados: null
    property bool falha: false
    readonly property bool vazio: !!dados && lista.count === 0
    readonly property bool estreito: Tema.estreito || width < Tema.medida.janelinhaLista
    readonly property var colunas: fornecedor
        ? [{titulo: "Fornecedor"}, {titulo: "Notas", largura: Tema.medida.linhaDupla, direita: true},
           {titulo: "Comprado", largura: Tema.medida.linhaDupla * 2, direita: true},
           {titulo: "Participação", largura: Tema.medida.linhaDupla * 2, direita: true}]
        : [{titulo: "Cliente"}, {titulo: "Compras", largura: Tema.medida.campo * 2, direita: true},
           {titulo: "Média", largura: Tema.medida.setaJanelinha * 3, direita: true},
           {titulo: "Deve", largura: Tema.medida.setaJanelinha * 3, direita: true},
           {titulo: "Total", largura: Tema.medida.campo * 3, direita: true}]
    // 016 T011. Se os cartões não deixam espaço para uma linha inteira,
    // eles passam a rolar com os nomes. A mensagem vazia também precisa
    // de lugar antes da nota do rodapé.
    readonly property bool rolarTopo: height < topo.implicitHeight + Tema.medida.linhaDupla * 2

    function carregar() {
        const r = Api.chamar(consulta, { dias: dias })
        dados = r.ok ? r.dados : null
        falha = !r.ok
        if (!r.ok)
            ServicosDaTela.avisar(r.erro, "erro")
    }

    onDiasChanged: carregar()
    Component.onCompleted: carregar()

    Column {
        id: topo
        parent: painel.rolarTopo && lista.headerItem ? lista.headerItem : painel
        width: painel.width
        spacing: Tema.e3
        Item {
            id: lugarDosNumeros
            width: topo.width
            height: childrenRect.height
        }
        Linha {
            width: parent.width
            Titulo {
                text: painel.fornecedor ? "Fornecedores" : "Clientes que mais compraram"
                font: Tema.letra.tituloCartao
                Layout.fillWidth: true
                wrapMode: Text.Wrap
            }
            Botao {
                visible: !painel.fornecedor
                pequeno: true
                text: "Ver clientes"
                onClicked: ServicosDaTela.abrir("TelaPessoas", { papel: "cliente" })
            }
        }
        CabecalhoLista {
            width: parent.width
            visible: !painel.estreito && lista.count > 0
            colunasDaLista: painel.colunas
        }
    }

    SuperficieCartao {
        y: painel.rolarTopo ? 0 : topo.height
        width: parent.width
        height: parent.height - y
        visible: !painel.rolarTopo
    }
    ListaBase {
        id: lista
        objectName: painel.fornecedor ? "listaDeFornecedoresDoPainel" : "listaDeClientesDoPainel"
        anchors.fill: parent
        anchors.topMargin: painel.rolarTopo ? 0 : topo.height
        header: Item {
            width: lista.width
            height: painel.rolarTopo ? topo.implicitHeight : 0
        }
        model: painel.dados ? painel.dados.itens : []
        delegate: LinhaPessoaPainel {
            fornecedor: painel.fornecedor
            colunas: painel.colunas
            estreito: painel.estreito
            verTotal: !fornecedor || painel.dados?.resultados === true
        }
        // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
        // A nota vai no fim da lista (como no Fluxo): fora dela, tomava a faixa de baixo.
        footer: Column {
            width: lista.width
            spacing: Tema.e2
            Column {
                id: avisoVazio
                objectName: "mensagemVaziaDoPainel"
                width: parent.width
                visible: painel.vazio
                spacing: Tema.e2
                Titulo {
                    text: painel.fornecedor ? "Nenhuma compra lançada no período" : "Nenhuma venda com cliente neste período."
                    font: Tema.letra.tituloCartao
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    width: parent.width
                }
                Nota {
                    text: painel.fornecedor ? "As notas de compra (XML) lançadas no estoque aparecem aqui, por fornecedor."
                                           : "Escolha o cliente ao vender para ele aparecer aqui."
                    horizontalAlignment: Text.AlignHCenter
                    width: parent.width
                }
            }
            Nota {
                visible: !painel.fornecedor
                text: "Só entram as vendas com cliente cadastrado."
                padding: Tema.e3
                font: Tema.letra.apoio
                width: parent.width
            }
            FolgaDoFim {
                objectName: painel.fornecedor ? "fimDeListaDeFornecedoresDoPainel" : "fimDeListaDeClientesDoPainel"
                width: parent.width
            }
        }
    }
}
