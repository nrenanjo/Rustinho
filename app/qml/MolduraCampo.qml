import QtQuick
import rustinho

// O desenho do campo (024, 01 §7.1), um só para o Campo, a AreaTexto e a Selecao, nos seis estados: normal, focado,
// preenchido, inválido, desabilitado e validado. Preenchido engrossa o fio, sem mudar a cor; focado e inválido acendem
// um brilho em volta. A barra de busca é uma cápsula escura com o brilho do tema.
Rectangle {
    id: moldura
    property string estado: "normal"
    property bool busca: false
    property bool fixo: false          // campo só de leitura
    property string nome: ""           // para os testes: nome + "Caixa" e nome + "Brilho"
    property color superficie: Tema.fundo   // o que está embaixo do campo
    readonly property bool apagado: estado === "desabilitado"
    readonly property color cor: {
        const base = busca ? Tema.buscaFundo : fixo ? Tema.campoFixo : Tema.campo
        return apagado ? _apagar(base) : base
    }
    // O fundo e o contorno do desabilitado, a meio caminho do que está embaixo.
    function _apagar(c) { return Tema.superficie(Qt.rgba(c.r, c.g, c.b, Tema.opacidadeDesabilitado), superficie) }
    // Na barra de busca, escura nos quatro modos, o erro e o válido usam as cores claras.
    readonly property color corDeErro: busca ? Tema.roxoVermelhoClaro : Tema.vermelhoNo(cor)
    readonly property color corDeValido: busca ? Tema.roxoVerdeClaro : Tema.verdeEscuroNo(cor)
    readonly property bool aceso: estado === "focado" || estado === "invalido"

    objectName: nome !== "" ? nome + "Caixa" : ""
    radius: busca ? height / 2 : Math.min(Tema.medida.raioCampo, height / 2)
    color: cor
    // Só quando as duas pontas têm cores diferentes: no desenho sem placa de vídeo, o degradê deixa a curva serrilhada.
    gradient: busca && !apagado && !Qt.colorEqual(Tema.buscaFundo, Tema.buscaFundoFim) ? barra : null
    border.width: busca ? (aceso ? 3 : 2) : estado === "normal" || apagado ? 1 : 2
    border.color: apagado ? _apagar(busca ? Tema.buscaContorno : Tema.contornoCampo)
                  : estado === "invalido" ? corDeErro
                  : estado === "valido" ? corDeValido
                  : busca ? Tema.buscaContorno
                  : estado === "focado" ? Tema.foco : Tema.contornoCampo

    Gradient {
        id: barra
        orientation: Gradient.Horizontal
        GradientStop { position: 0; color: Tema.buscaFundo }
        GradientStop { position: 1; color: Tema.buscaFundoFim }
    }

    // O brilho em volta do campo, por fora, sem cobrir o texto.
    Rectangle {
        objectName: moldura.nome !== "" ? moldura.nome + "Brilho" : ""
        anchors.fill: parent
        anchors.margins: -4
        radius: moldura.radius + 4
        color: "transparent"
        border.width: 4
        border.color: moldura.estado === "invalido" ? Tema.erroBrilhoNo(moldura.cor) : Tema.focoBrilho
        visible: !moldura.busca && moldura.aceso
    }

    // O brilho da barra de busca: uma imagem do modo em uso (identidade/gerar_brilho_busca.py), atrás da cápsula, que
    // só estica no meio. Ela é desenhada para a barra de 52; nas outras alturas, cresce ou encolhe por inteiro.
    BorderImage {
        id: brilhoDaBusca
        readonly property int alcance: 12
        readonly property int barraDaImagem: 52
        z: -1
        visible: moldura.busca && !moldura.apagado
        scale: moldura.height / barraDaImagem
        transformOrigin: Item.TopLeft
        x: -alcance * scale
        y: -alcance * scale
        width: moldura.width / Math.max(0.01, scale) + 2 * alcance
        height: barraDaImagem + 2 * alcance
        border.left: alcance + barraDaImagem / 2
        border.right: alcance + barraDaImagem / 2
        opacity: moldura.aceso ? 0.85 : 0.45
        source: moldura.busca ? "qrc:/qt/qml/rustinho/icone/brilho-busca-"
                                + (moldura.estado === "invalido" ? "erro" : Tema.modo.replace("_", "-")) + ".png" : ""
    }
}
