import QtQuick
import QtQuick.Layouts
import rustinho

// 016, item 4 (DONO-3; T051): o aviso curto com o cartão das notificações do Início (degradê rosa, borda, título,
// texto e ícone, as cores fixas iguais nos três temas). Fica NO ALTO, abaixo da faixa do modo seguro e da orientação
// da guia, e reserva o próprio espaço: enquanto aparece, a janela desce as telas por `alturaNoAlto`, então ele não
// cobre o cabeçalho, os campos nem os botões (regra do topo de 15/11).
//
// O comportamento é a proposta (a) da Decisão 4a, a máquina de estados do contrato §12:
// - ok e info contam 4 s; o erro não conta tempo;
// - o erro sai com o toque, com uma troca de tela DEPOIS do gesto que o criou (o erro de um gesto que avisa e volta
//   pertence à tela de chegada), quando uma janelinha fecha ou abre depois do gesto, ou quando um aviso diferente
//   chega com ele à vista há 5 s ou mais (só o erro velho é trocado);
// - um aviso diferente entra na fila (até 3; cheia, sai o mais antigo); a fila nunca troca o erro sozinha;
// - o aviso igual (mesmo tipo e texto) não repete: só renova o tempo.
// O aviso não pega o foco: o Esc continua voltando de tela.
Rectangle {
    id: aviso
    objectName: "cartaoDoAviso"
    property string tipo: "info"
    property string texto: ""
    // Onde começa: abaixo da faixa do modo seguro e da orientação da guia (Main.qml).
    property real topo: 0
    readonly property real espaco: 10
    // Aparecendo agora. O espaço reservado depende disto, e não da animação da opacidade (não oscila).
    property bool ativo: false
    readonly property real alturaNoAlto: ativo ? height + 2 * espaco : 0
    // O Main liga: a tela de cima da pilha e quantas janelinhas estão abertas.
    property var telaAtual: null
    property int janelinhas: 0

    readonly property string titulo: tipo === "erro" ? "Atenção" : tipo === "ok" ? "Pronto" : "Para saber"
    readonly property color fixaFundoInicio: "#F6C2DC"
    readonly property color fixaFundoMeio: "#F8CDD7"
    readonly property color fixaFundoFim: "#FCDAC5"
    readonly property color fixaBorda: "#B43C8A"
    readonly property color fixaTitulo: "#1F1423"
    readonly property color fixaTexto: "#2C1E31"
    readonly property real folgaX: Tema.estreito ? 16 : 22
    readonly property real ladoDoIcone: 18

    anchors.horizontalCenter: parent.horizontalCenter
    y: topo + espaco
    // Acima do véu do destaque da guia (Guia.qml, z 1400): a regra do topo diz que nada o cobre (15/11/2026).
    z: 1500
    radius: 12
    gradient: Gradient {
        orientation: Gradient.Horizontal
        GradientStop { position: 0.0; color: aviso.fixaFundoInicio }
        GradientStop { position: 0.52; color: aviso.fixaFundoMeio }
        GradientStop { position: 1.0; color: aviso.fixaFundoFim }
    }
    border.width: 1.5
    border.color: fixaBorda
    // A largura do texto, até a da tela menos 80 px; na janela estreita, a largura toda menos 24 px.
    readonly property real larguraMaxima: Tema.estreito ? parent.width - 24 : parent.width - 80
    readonly property real sobraDoTexto: 2 * folgaX + ladoDoIcone + 8
    // A medida arredondada PARA CIMA: a largura natural tem fração (216,39 px) e o layout dá ao texto um número inteiro
    // (216); com menos que a medida, o texto curto quebrava em duas linhas ("Configurações / salvas.").
    width: Tema.estreito ? larguraMaxima
                         : Math.min(Math.ceil(Math.max(medidaTitulo.implicitWidth, medidaTexto.implicitWidth))
                                    + sobraDoTexto, larguraMaxima)
    height: coluna.implicitHeight + 28
    opacity: ativo ? 1 : 0
    visible: opacity > 0

    // O leitor de tela anuncia "<título>: <texto>", com o texto inteiro (o cartão pode cortar na 4ª linha).
    Accessible.role: Accessible.AlertMessage
    Accessible.name: titulo + ": " + Tema.sigiloTexto(texto)

    // Só a medida da largura natural (sem quebra); não aparecem.
    Text { id: medidaTitulo; visible: false; text: aviso.titulo; font: tituloDoAviso.font; textFormat: Text.PlainText }
    Text { id: medidaTexto; visible: false; text: textoDoAviso.text; font: textoDoAviso.font; textFormat: Text.PlainText }

    ColumnLayout {
        id: coluna
        x: aviso.folgaX
        y: 14
        width: aviso.width - aviso.sobraDoTexto
        spacing: 3
        Text {
            id: tituloDoAviso
            objectName: "tituloDoAviso"
            text: aviso.titulo
            textFormat: Text.PlainText
            color: aviso.fixaTitulo
            font.family: Tema.texto
            font.weight: Font.Bold
            font.pixelSize: Tema.estreito ? 16 : 18
            Layout.fillWidth: true
        }
        Text {
            id: textoDoAviso
            objectName: "textoDoAviso"
            // Com o olho fechado, os valores em dinheiro viram "R$ •••" (R4.6), e voltam ao abrir o olho.
            text: Tema.sigiloTexto(aviso.texto)
            // O que vem do núcleo aparece literal, com "<", ">" e "&" (R4.4).
            textFormat: Text.PlainText
            color: aviso.fixaTexto
            font.family: Tema.texto
            font.pixelSize: Tema.estreito ? 14 : 15
            lineHeight: 1.1
            wrapMode: Text.WordWrap
            // Até 4 linhas; passando disso, a 4ª termina em "…" (T2-14).
            maximumLineCount: 4
            elide: Text.ElideRight
            Layout.fillWidth: true
        }
    }

    // O ícone, sempre escuro, no canto de cima à direita, na posição do da notificação do Início.
    Icone {
        objectName: "iconeDoAviso"
        visible: aviso.tipo !== "erro"
        nome: aviso.tipo === "ok" ? "check" : "info"
        cor: aviso.fixaTitulo
        tamanho: aviso.ladoDoIcone
        width: aviso.ladoDoIcone
        height: aviso.ladoDoIcone
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.topMargin: 14
        anchors.rightMargin: 14
    }
    Image {
        objectName: "iconeDoAviso"
        visible: aviso.tipo === "erro"
        source: "qrc:/qt/qml/rustinho/icone/alerta-preto.png"
        width: aviso.ladoDoIcone
        height: Math.round(aviso.ladoDoIcone * 1222 / 1287)
        sourceSize.width: 36
        fillMode: Image.PreserveAspectFit
        smooth: true
        mipmap: true
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.topMargin: 14
        anchors.rightMargin: 14
    }

    // Só o esmaecer, sem deslizar; mais curto com o movimento reduzido (Tema.duracaoEsmaecer).
    Behavior on opacity { NumberAnimation { duration: Tema.duracaoEsmaecer(160) } }

    // Só para os testes (INT9-R7, 19/11/2026): como o último aviso fechou ("toque", "tempo", "tela", "janelinha" ou
    // "troca"), dito na leitura dos textos da tela (TESTE_AVISO_FECHADO, Main.escreverTextos).
    property string fechadoPor: ""
    // A fila: [{texto, tipo}], até 3.
    property var fila: []
    // Quando o aviso à vista apareceu (ms), para a regra dos 5 s do erro.
    property real desde: 0
    // O erro pertence à tela e às janelinhas do fim do gesto que o criou (marcado depois do gesto).
    property var telaDoErro: null
    property int janelinhasDoErro: -1

    Timer {
        id: tempo
        objectName: "tempoDoAviso"
        interval: 4000
        onTriggered: {
            if (aviso.ativo && aviso.tipo !== "erro")
                aviso.sair("tempo")
        }
    }

    ProtecaoAviso {}
    MouseArea {
        anchors.fill: parent
        TapHandler {
            onTapped: {
                if (aviso.ativo)
                    aviso.sair("toque")
            }
        }
    }

    onTelaAtualChanged: {
        if (ativo && tipo === "erro" && telaDoErro !== null && telaAtual !== telaDoErro) {
            fila = []
            fechadoPor = "tela"
            ativo = false
        }
    }
    onJanelinhasChanged: {
        if (ativo && tipo === "erro" && janelinhasDoErro >= 0 && janelinhas !== janelinhasDoErro)
            sair("janelinha")
    }

    function marcarDonoDoErro() {
        if (!ativo || tipo !== "erro")
            return
        telaDoErro = telaAtual
        janelinhasDoErro = janelinhas
    }

    // Não apaga o fechadoPor: quando o próximo vem da fila (ou troca o erro velho), o motivo da saída do anterior
    // fica para os testes ("toque", "troca"...). Só um aviso que chega sem nenhum à vista o zera (mostrar).
    function exibir(t, tp) {
        texto = t
        tipo = tp
        ativo = true
        desde = Date.now()
        telaDoErro = null
        janelinhasDoErro = -1
        if (tp === "erro") {
            tempo.stop()
            // Depois do gesto: um erro avisado junto com um voltar() fica na tela de chegada.
            Qt.callLater(marcarDonoDoErro)
        } else {
            tempo.restart()
        }
    }

    function sair(por) {
        fechadoPor = por
        if (fila.length > 0) {
            const resto = fila.slice()
            const proximo = resto.shift()
            fila = resto
            exibir(proximo.texto, proximo.tipo)
        } else {
            ativo = false
        }
    }

    function enfileirar(t, tp) {
        if (fila.some(f => f.texto === t && f.tipo === tp))
            return
        const nova = fila.slice()
        nova.push({ texto: t, tipo: tp })
        // Revisão 35, achado 2: com a fila cheia, sai o ok ou o info mais antigo; um erro ainda não visto fica (só
        // sai o erro mais antigo quando a fila inteira é de erros).
        while (nova.length > 3) {
            const comum = nova.findIndex(f => f.tipo !== "erro")
            nova.splice(comum >= 0 ? comum : 0, 1)
        }
        fila = nova
    }

    // A entrada de sempre (Main.avisar). O nome e a forma não mudam, para os roteiros antigos continuarem valendo.
    function mostrar(t, tipoAviso) {
        const tp = tipoAviso || "info"
        const tx = String(t === undefined || t === null ? "" : t)
        if (!ativo) {
            fechadoPor = ""
            exibir(tx, tp)
            return
        }
        if (tx === texto && tp === tipo) {
            // O igual não repete: só renova o tempo (no erro, nada muda).
            if (tp !== "erro")
                tempo.restart()
            return
        }
        if (tipo === "erro" && Date.now() - desde >= 5000) {
            // Só o erro velho é trocado pelo aviso novo; a fila segue atrás.
            fechadoPor = "troca"
            exibir(tx, tp)
            return
        }
        enfileirar(tx, tp)
    }
}
