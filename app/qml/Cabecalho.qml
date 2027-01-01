import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Topo das telas: a seta de retorno (só a seta, no vidro do tema), o título grande à direita dela, na mesma faixa
// (016, item 5: pedido do dono), e, à direita, os botões e o olho. O desenho é o do TopoComSeta, comum às telas e
// às janelinhas.
TopoComSeta {
    id: cabecalho
    // Os testes das telas acham o topo da tela por este nome (no celular, sem
    // a seta, ele é a referência do lugar da tela). Não muda nada na tela.
    objectName: "cabecalhoDaTela"
    // T042: o cabeçalho fica por cima do que vem logo abaixo dele (em quase
    // todas as telas, a barra de pesquisa): o halo da barra passa ATRÁS dos
    // botões e do título, como na referência, e não por cima deles.
    z: 1
    property bool mostrarVoltar: true
    // Pedido do proprietário (18/11/2026): no celular (Android), sem a seta
    // (o TopoComSeta já a esconde lá). O "voltar" do Android (botão e gesto)
    // faz o mesmo, pelo mesmo caminho (Keys.onBackPressed → janela.retornar,
    // no Main). O computador continua com ela.
    comSeta: mostrarVoltar
    // Um controle por cabeçalho, sempre ligado ao mesmo olho da sessão.
    property bool sensivel: true

    // V-2/V-3 (0.9.18): a seta faz o mesmo que o Esc, pelo mesmo caminho
    // (janela.retornar): a tela decide com aoEsc, se tiver; senão, volta.
    // Nenhuma tela trata a seta à parte.
    onVoltar: ServicosDaTela.retornar(true)

    // 016 T080 (pedido do dono, 09/12): o olho, só com o ícone, é o primeiro
    // dos botões da tela (na ficha da peça, ao lado da Etiqueta), e não mais
    // o canto do topo. Declarado aqui, ele entra na linha dos botões antes
    // dos botões que a tela põe.
    // T054 (pedido do proprietário, 20/11/2026): o olho em si sobe para cima
    // do véu enquanto uma janelinha que pediu (levarOlho) está aberta, no
    // mesmo lugar e com a mesma cara. É o mesmo controle: nada de outro olho.
    Item {
        id: lugarDoOlho
        visible: cabecalho.sensivel
        implicitWidth: olho.implicitWidth
        implicitHeight: olho.implicitHeight
        width: implicitWidth
        height: implicitHeight
        Olho { id: olho }
        // A camada do olho: do tamanho dele, exatamente no lugar dele, por
        // cima da janelinha (aberta depois dela), sem véu, sem pegar o
        // teclado e sem fechar sozinha. Fora da área de uma janelinha, o
        // toque só chega ao que está dentro de uma camada; por isso o olho
        // vai para esta, e não para a janelinha.
        Popup {
            id: camadaDoOlho
            // Uma nota pode abrir por cima da lista. A camada já estava
            // aberta, por isso a ordem de abertura sozinha não basta.
            z: cabecalho._janelinhaDoOlho ? cabecalho._janelinhaDoOlho.z + 1 : 0
            x: 0
            y: 0
            width: lugarDoOlho.width
            height: lugarDoOlho.height
            padding: 0
            margins: 0
            modal: false
            dim: false
            focus: false
            closePolicy: Popup.NoAutoClose
            background: null
            contentItem: Item { id: casaDoOlho }
        }
    }

    property var _janelinhaDoOlho: null
    readonly property var janelaAtiva: {
        const abertas = ServicosDaTela.janelinhasAbertas
        return visible && sensivel && abertas && abertas.length ? abertas[abertas.length - 1] : null
    }
    onJanelaAtivaChanged: {
        if (janelaAtiva)
            levarOlho(janelaAtiva)
        else if (_janelinhaDoOlho)
            devolverOlho()
    }
    Binding {
        target: olho
        property: "parent"
        when: cabecalho._janelinhaDoOlho !== null && cabecalho.sensivel
        value: casaDoOlho
    }
    // A janelinha (um Painel aberto) que mostra valores chama ao abrir e ao
    // fechar. Sem ela, o olho fica junto dos botões, como sempre.
    function levarOlho(janelinha) {
        if (!cabecalho.sensivel)
            return
        cabecalho._janelinhaDoOlho = janelinha
        camadaDoOlho.open()
    }
    function devolverOlho() {
        // O fechamento da nota ainda pode deixar a lista aberta.
        if (janelaAtiva) {
            levarOlho(janelaAtiva)
            return
        }
        cabecalho._janelinhaDoOlho = null
        camadaDoOlho.close()
    }
}
