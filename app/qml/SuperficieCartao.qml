import QtQuick
import rustinho

// O cartão: quadro sem contorno, com a sombra nos quatro lados (024, 01 §2.4 e §7.1).
Rectangle {
    id: superficieCartao
    property bool focoDoCartao: false
    // O cartão em destaque de uma tela: a cor vai do começo ao fim do degradê. Quem só dá a cor continua chapado.
    property bool emDestaque: false
    // O quadro que mora numa linha de lista ou dentro de outro cartão.
    property bool dentroDeLinha: false
    color: emDestaque ? Tema.destaqueInicio : Tema.cartao
    gradient: emDestaque ? degradeDoDestaque : null
    radius: Tema.raioCartao
    border.width: 0
    palette.window: color

    Gradient {
        id: degradeDoDestaque
        GradientStop { position: 0; color: Tema.destaqueInicio }
        GradientStop { position: 1; color: Tema.destaqueFim }
    }

    // Nas opções da grade, mudar a cor com o mouse ou a seleção não muda a direção nem a força da sombra.
    property bool deEscolha: false
    // Quem pinta um fundo diz a cor dele em palette.window: a sombra depende do que está atrás do cartão.
    readonly property var jeitoDaSombra: deEscolha ? Tema.sombraEscolha
        : Tema.sombraDoCartao(color, parent ? parent.palette.window : Tema.fundo, dentroDeLinha)

    Sombra {
        visible: superficieCartao.jeitoDaSombra !== null
        jeito: superficieCartao.jeitoDaSombra || Tema.sombraCartao
    }

    // O anel de foco fica do lado de dentro: aparece inteiro também na borda de uma lista que corta o que passa dela.
    Rectangle {
        objectName: "anelDoCartao"
        z: 1
        anchors.fill: parent
        anchors.margins: 3
        visible: superficieCartao.focoDoCartao
        radius: Math.max(0, Math.min(superficieCartao.radius, superficieCartao.height / 2) - 3)
        color: "transparent"
        border.width: 2
        border.color: Tema.paletas.contraste(Tema.foco, superficieCartao.color) >= 3 ? Tema.foco : Tema.tintaNo(superficieCartao.color)
    }
}
