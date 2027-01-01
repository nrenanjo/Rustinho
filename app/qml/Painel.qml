import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Templates as T
import rustinho

// Janelinha por cima da tela (pop-up), com o fundo do Rustinho.
// V-4 (0.9.18): a seta de retorno no canto de cima, à esquerda (como em
// comoficará.png). A seta e o Esc fazem o mesmo: fecham a janelinha sem
// fazer nada. Quem precisa de mais ao fechar usa onClosed (ex.: a devolução
// feita volta para a tela de antes). Os botões de texto que só fechavam
// ("Cancelar", "Voltar", "Fechar") saíram; os que fazem algo ficam.
// 023 (dono, 30/12/2026): ela abre dentro do vão que parte a tela, logo abaixo do que a pessoa tocou, e a tela em volta fica
// como está. A seta é a do vão, no canto de cima dele. Aberta por cima de outra, toma o lugar dela no mesmo vão; ao fechar, a
// de antes volta como estava. Onde não há vão (celular, janela baixa demais), abre no meio da janela, sobre o véu.
Popup {
    id: painel
    property color cor: Tema.cartao
    property bool comSeta: true
    // Decisão 1a do proprietário (18/11/2026): no celular (Android), a
    // janelinha não tem a seta. O "voltar" do Android (botão e gesto) a fecha:
    // o Qt do Android trata a tecla Voltar como o Esc (CloseOnEscape). O
    // conteúdo sobe para o lugar da seta. O computador continua com ela.
    readonly property bool mostraSeta: comSeta && !Tema.celular
    // O lugar dela no vão, que é da janela (Main, TelaPartida).
    readonly property Item folhaDoVao: ServicosDaTela.folhaDoVao
    readonly property bool noVao: folhaDoVao !== null
    readonly property real folgaDeFora: Tema.estreito ? 8 : 16
    // A seta fica no canto do vão, ao lado da janelinha. Sem lugar ali, ela ganha uma faixa em cima.
    readonly property real ladoDaSeta: Tema.margem + Tema.medida.setaJanelinha + Tema.e4
    readonly property real faixaDaSeta: noVao && (folhaDoVao.width - width) / 2 < ladoDaSeta ? Tema.medida.setaJanelinha + folgaDeFora : 0
    // A altura do vão que ela pede.
    readonly property real alturaNoVao: Math.ceil(height + 2 * folgaDeFora + faixaDaSeta)
    parent: noVao ? folhaDoVao : undefined
    x: _lugarX
    y: _lugarY
    // O Qt responde em `x` e `y` onde a janelinha está de fato, o que depende da altura dela: quem ajuda a dar essa altura
    // (o título na faixa da seta) lê daqui.
    readonly property real _lugarX: noVao ? Math.round((folhaDoVao.width - width) / 2) : 0
    readonly property real _lugarY: noVao ? folgaDeFora + faixaDaSeta : 0
    // Com outra por cima no mesmo vão, ela continua aberta, sem aparecer. Some o que há nela, e não ela: a `opacity` dela é de
    // quem esconde a consulta durante uma espera (ConferirConsulta), e duas ligações na mesma propriedade desfazem uma à outra
    // na ordem errada (a janelinha ficava invisível depois).
    readonly property bool _esperaEmbaixo: noVao && opened && !_eDeCima
    // O `contentItem`, visto só com ela pronta: na que nasce de um createObject, o Qt o põe depois e não avisa.
    property Item _conteudo: null
    Binding {
        target: painel._conteudo
        property: "opacity"
        value: 0
        when: painel._esperaEmbaixo
    }
    property int pedidoAperto: 0
    function cancelarAperto() {
        if (pedidoAperto !== 0) {
            Api.cancelarAperto(pedidoAperto)
            pedidoAperto = 0
        }
    }
    // Quando a tela troca com a janelinha aberta, a pessoa fica sabendo que a pergunta ficou sem resposta (Main.qml,
    // fecharJanelinhas). `soInforma`: não pergunta nada, ou mostra o que já foi feito. `feitoNela`: algo foi gravado com
    // ela aberta nesta abertura (Metas salvas, a unidade apagada por baixo da "Unidade"); o recado não diz então que nada
    // foi feito. Gravar não responde a pergunta: só a pessoa responde.
    property bool soInforma: false
    property bool feitoNela: false
    // O botão de um aviso vai levar a outra tela (Main.qml, janelinhasDaoLugar): guarda o que a pessoa fez e devolve true, e
    // a janela a fecha. Sem a função, ela não sai da frente, e o aviso espera.
    property var darLugar: null
    modal: true
    focus: true
    anchors.centerIn: noVao ? undefined : T.Overlay.overlay
    // 024 T071 (01 §4): quatro larguras. Esta, para quem não pede outra; e, em Tema.medida, janelinhaSenha (460),
    // janelinhaLista (720) e janelinhaMaxima (840).
    width: Math.min(Tema.medida.janelinha, Tema.largura - 24)
    // H06 (7.2): a janelinha nunca passa da janela (fica uma folga em cima e
    // embaixo). A que pode ficar mais alta que isso rola o miolo e deixa os
    // botões à vista (ex.: o Receber da venda, com crediário em 1366 × 768).
    // 024 T071: só aqui se diz quanta altura há. Quem precisa dela pergunta a `alturaMaxima`, e não a Tema.altura, que é a
    // da janela inteira: com o vão dos avisos aberto, a janelinha tem menos (04 §1.4).
    // No vão, é o que sobra depois do que tem de continuar à vista em cima dele e das pílulas.
    property real alturaLivre: noVao ? ServicosDaTela.alturaNoVao : T.Overlay.overlay ? T.Overlay.overlay.height : Tema.altura
    // No vão, nunca tão baixa que não caibam o título, um campo inteiro e os botões: na janela pequena, com uma linha tocada e um
    // aviso, é o cabeçalho da tela que cede. As pílulas, não: ficam à vista embaixo dela. A que precisa de mais lugar que isso
    // diz quanto em `conteudoMinimo`.
    property real conteudoMinimo: 0
    readonly property real alturaMinima: !noVao ? 160
        : Math.min(topPadding + bottomPadding + Math.max(conteudoMinimo, _alturaDoPe + Math.max(92, _rolagem ? _rolagem.Layout.minimumHeight : 0)),
                   (folhaDoVao.parent ? folhaDoVao.parent.height - ServicosDaTela.alturaDasPilulas : alturaLivre) - 2 * folgaDeFora - faixaDaSeta)
    readonly property real alturaMaxima: Math.max(alturaMinima, alturaLivre - 2 * folgaDeFora - faixaDaSeta)
    height: Math.min(implicitHeight, alturaMaxima)
    padding: Tema.estreito ? 18 : Tema.medida.folgaJanelinha
    // O que não couber rola por dentro, com o título e os botões à vista (dono, 30/12/2026). Quem escreve a janelinha como uma
    // coluna simples (os campos e, no fim, o erro e os botões) não precisa saber disso: ao nascer, o que está antes deles passa
    // para um MioloDaJanelinha. A que já tem o dela, ou uma lista que cresce com ela, fica como está.
    // O que nela rola, quando a altura dele não sai da altura dela.
    property Flickable _rolagem: null
    readonly property real _alturaDoPe: _rolagem && _rolagem.visible ? _conteudo.implicitHeight - _rolagem.implicitHeight : 62
    Component { id: umMiolo; MioloDaJanelinha { campoAVista: true } }
    function _porNumMiolo() {
        const coluna = [_conteudo].concat(Array.from(_conteudo.children)).find(i => i instanceof ColumnLayout)
        if (!coluna)
            return
        const itens = Array.from(coluna.children)
        const eLayout = i => i instanceof ColumnLayout || i instanceof RowLayout || i instanceof GridLayout
        const rola = i => i instanceof Flickable ? i.Layout.fillHeight || i.Layout.preferredHeight < 0
                                                 : eLayout(i) && Array.from(i.children).some(rola)
        // Num layout, só conta se há nele o que role: o Qt 6.12 diz que todos crescem, e o 6.8, só os que mandam crescer.
        const cresce = i => rola(i) || (!eLayout(i) && i.Layout.fillHeight)
        const jaTem = itens.find(cresce)
        if (jaTem) {
            if (jaTem instanceof MioloDaJanelinha || (jaTem instanceof Flickable && jaTem.Layout.preferredHeight < 0))
                _rolagem = jaTem
            return
        }
        const deBotoes = i => i instanceof Botao || Array.from(i.children).some(f => f instanceof Botao)
        let pe = itens.length
        while (pe > 0 && (pe === itens.length ? deBotoes(itens[pe - 1])
                                              : itens[pe - 1] instanceof Botao || itens[pe - 1] instanceof TextoErro))
            pe--
        if (pe === 0)
            return
        const miolo = umMiolo.createObject(coluna, { espacoDoMiolo: coluna.spacing })
        coluna.children = [miolo].concat(itens.slice(pe))
        for (const i of itens.slice(0, pe))
            miolo.conteudoDoMiolo.push(i)
        _rolagem = miolo
    }
    Component.onCompleted: {
        _conteudo = contentItem
        _porNumMiolo()
    }
    // 016, item 5 (R5.5, T2-10): o título e o subtítulo da janelinha ficam no topo, à direita da seta (TopoComSeta);
    // o conteúdo não põe mais o próprio Titulo.
    property string titulo: ""
    property string subtitulo: ""
    property real tamanhoTitulo: Tema.estreito ? 28 : Tema.baixo ? 30 : Tema.letra.tituloJanelinha.pixelSize
    readonly property bool _comTitulo: titulo !== "" || subtitulo !== ""
    readonly property bool _temTopo: (mostraSeta && !noVao) || _comTitulo
    // O conteúdo começa logo abaixo do topo (a seta e o título), com folga visual (doc 12, ponto 10). No vão não há cartão em
    // volta: em cima e embaixo basta a folga de fora, e o título fica na altura da seta.
    topPadding: _temTopo ? Math.max(0, topoDoPainel.y + topoDoPainel.height + (_comTitulo ? 14 : 8)) : noVao ? 0 : padding
    bottomPadding: noVao ? 8 : padding
    // T058 (pedido do proprietário, 20/11/2026): a janelinha com passos (ex.:
    // a pendência aberta dentro da lista de pendências) dá a função
    // voltarUmPasso, que volta um passo e devolve true; quando não há passo
    // para voltar, devolve false e a seta e o Esc fecham, como sempre. Sem a
    // função, nada muda.
    property var voltarUmPasso: null
    function retornar() {
        if (typeof painel.voltarUmPasso === "function" && painel.voltarUmPasso())
            return
        painel.close()
    }
    // 024 T071 (05 §8): na pergunta sem um botão que guarde, o foco nasce na seta, que não perde nada. Sem seta (celular),
    // fica com a janelinha, e o Enter não faz nada.
    function focarNaSeta() {
        const s = !mostraSeta ? null : noVao ? setaDoVao
                  : Array.from(topoDoPainel.children).find(c => c.objectName === "setaDeRetorno")
        if (s)
            s.forceActiveFocus()
        else
            contentItem.forceActiveFocus()
    }
    closePolicy: typeof voltarUmPasso === "function" ? Popup.NoAutoClose : Popup.CloseOnEscape
    // T054-R1 da revisão: o Esc desta janelinha só vale quando ela é a de cima
    // de todas (a última do registro da janela). Com outra por cima (a senha
    // do gerente, "Qual é a peça?"), o Esc é só da de cima, sem depender da
    // ordem em que o Qt entrega a tecla.
    readonly property bool _eDeCima: {
        const lista = ServicosDaTela.janelinhasAbertas
        return !lista || lista.length === 0 || lista[lista.length - 1] === painel
    }
    Shortcut {
        // O "voltar" do Android chega como Back (com CloseOnEscape, o Qt o
        // tratava como o Esc).
        sequences: ["Esc", "Back"]
        enabled: painel.opened && typeof painel.voltarUmPasso === "function" && painel._eDeCima
        onActivated: painel.retornar()
    }
    // Enquanto a janelinha é modal, o Qt só entrega os atalhos dela.
    Shortcut {
        sequence: "F12"
        autoRepeat: false
        enabled: painel.opened && painel._eDeCima && !!ServicosDaTela.idDaPessoa()
        onActivated: Tema.trocarOlho()
    }
    Shortcut {
        sequence: "F11"
        enabled: painel.opened && painel._eDeCima && !!painel.guardaDoPainel?.comando
        onActivated: ServicosDaTela.buscarDoPainel()
    }
    // A-1 da revisão (C8, caso 7): a janela sabe quais janelinhas estão abertas, na ordem, para fechar e reabrir a
    // cadeia inteira (a ficha da conta e a pergunta do motivo) quando a guia leva a outra tela.
    // A destruição também limpa uma abertura sem closed, só na geração que a recebeu.
    property int _geracaoDoRegistro: -1
    function _mesmoRegistro() {
        return painel._geracaoDoRegistro === ServicosDaTela.geracao
    }
    function _limparRegistro() {
        if (painel._mesmoRegistro())
            ServicosDaTela.registrarJanelinha(painel, false)
        if (painel._mesmoRegistro())
            ServicosDaTela.marcarFechando(painel, false)
        painel._geracaoDoRegistro = -1
    }
    Connections {
        target: painel
        // Antes de ela tomar o cursor: o vão se abre embaixo do que a pessoa tocou, ou do campo em que ela está.
        function onAboutToShow() {
            ServicosDaTela.acharLugarDoVao()
        }
        function onAboutToHide() {
            painel.cancelarAperto()
            // A4 (revisão 24, T054): sai do registro já no começo do fechar, no mesmo gesto. O `closed` vem depois da
            // transição de saída; com saída animada, a janelinha sairia do registro depois de o erro ser marcado, e o
            // erro do gesto sumiria sozinho.
            // Revisão 28 (achado 1): até o `closed`, ela fica na lista das que estão saindo; o foco adiado espera.
            // Entra na lista ANTES de sair do registro: a saída do registro já acorda o foco adiado do Campo.
            if (painel._mesmoRegistro())
                ServicosDaTela.marcarFechando(painel, true)
            if (painel._mesmoRegistro())
                ServicosDaTela.registrarJanelinha(painel, false)
        }
        function onOpened() {
            painel.feitoNela = false
            painel._geracaoDoRegistro = ServicosDaTela.geracao
            ServicosDaTela.registrarJanelinha(painel, true)
            if (painel._mesmoRegistro())
                ServicosDaTela.marcarFechando(painel, false)
        }
        function onClosed() {
            painel._limparRegistro()
        }
    }
    Component.onDestruction: {
        painel.cancelarAperto()
        painel._limparRegistro()
    }
    // O pop-up herda as cores da janela, não da tela: diz a sua superfície.
    // No vão, o conteúdo fica direto no preto, sem cartão em volta (dono, 30/12/2026).
    palette.window: noVao ? Tema.abismo : Tema.superficie(painel.cor)
    T.Overlay.modal: Rectangle {
        // No vão, a tela em volta continua clara; só não responde.
        color: painel.noVao ? "transparent" : Tema.veu
        // BUG-20261120-TJ8X: bloqueia tanto MouseArea quanto TapHandler da tela atrás do véu modal.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            hoverEnabled: true
        }
        TapHandler {
            acceptedButtons: Qt.AllButtons
            grabPermissions: PointerHandler.CanTakeOverFromAnything
        }
    }
    background: Rectangle {
        // Os testes das telas sabem por este nome que há uma janelinha aberta.
        objectName: "fundoDaJanelinha"
        opacity: painel._esperaEmbaixo ? 0 : 1
        color: painel.noVao ? "transparent" : painel.cor
        radius: Tema.raioJanelinha
        // No preto do vão não há sombra a ver, e ela passaria por cima da tela em volta.
        Sombra { jeito: Tema.sombraJanelinha; visible: !painel.noVao }
        // BUG-20261120-TJ8X: absorve toques no fundo da janelinha para não vazarem a TapHandlers abaixo.
        // T035 da 005 (M-1 da R13): com a política padrão, este TapHandler só pegava posse PASSIVA, e o CLIQUE DO MOUSE
        // numa linha tocável DENTRO da janelinha (ex.: um cliente na lista da nova encomenda) chegava também ao
        // TapHandler da linha da tela de trás (escolhia a encomenda atrás). No toque (celular) não vazava. Com
        // ReleaseWithinBounds ele toma a posse exclusiva do clique que chega ao fundo, e a entrega não desce.
        // T036 (B-1 da R14): ApprovesTakeOverByAnything deixa um handler do conteúdo (um DragHandler, por exemplo) tomar
        // a posse quando o gesto dele começa; sem isso, um arrasto com o mouse dentro da janelinha não andaria.
        TapHandler {
            acceptedButtons: Qt.AllButtons
            gesturePolicy: TapHandler.ReleaseWithinBounds
            grabPermissions: PointerHandler.CanTakeOverFromAnything | PointerHandler.ApprovesTakeOverByAnything
        }
        // T033 da 005 (M-1 da R12): o TapHandler acima não ACEITA o clique (a entrega continua para baixo). Um clique que
        // nenhum controle da janelinha aceita (num botão desligado, por exemplo o "Trocar" com impedimento) atravessava
        // a janelinha modal e chegava ao TapHandler de uma linha da tela de trás: abria o detalhe de uma nota por baixo,
        // e o Esc seguinte fechava esse detalhe, e não a janelinha. O MouseArea aceita o clique, e ele para aqui.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
        }
        // 016, item 5 (R5.1, R5.5): a seta e, à direita dela, o título da janelinha (o topo comum).
        TopoComSeta {
            id: topoDoPainel
            comSeta: painel.comSeta && !painel.noVao
            titulo: painel.titulo
            subtitulo: painel.subtitulo
            tamanhoTitulo: painel.tamanhoTitulo
            tamanhoSeta: Tema.medida.setaJanelinha
            descidaSeta: 0
            // O vidro da seta um pouco à esquerda do conteúdo, como no print,
            // com folga das bordas da janelinha (0.9.18: a seta tem vidro). Sem
            // a seta (celular), o título começa onde começa o conteúdo.
            // Na faixa da seta (janela estreita), o título sobe para o lado dela (dono, 30/12/2026).
            readonly property bool naFaixa: painel.faixaDaSeta > 0 && !mostraSeta
            x: mostraSeta ? Math.max(8, painel.padding - 12)
               : naFaixa ? Tema.margem + setaDoVao.tamanho + Tema.e2 - painel._lugarX : painel.padding
            // No vão, o centro da primeira linha do título na altura do centro da seta.
            y: mostraSeta ? (Tema.estreito ? 8 : 20) : !painel.noVao ? painel.padding
               : naFaixa ? Math.max(-painel._lugarY, painel.folgaDeFora - painel._lugarY + Math.round(setaDoVao.tamanho / 2 - _centro))
               : Math.max(0, Math.round(setaDoVao.tamanho / 2 - _centro))
            width: Math.max(0, (naFaixa ? painel.folhaDoVao.width - Tema.margem - painel._lugarX : painel.width - painel.padding) - x)
            onVoltar: painel.retornar()
        }
        // A seta do vão: sempre no canto de cima dele, à esquerda (dono, 30/12/2026). É desta janelinha, e não do vão, para o
        // teclado chegar a ela. Numa que só fecha pelo próprio botão, ela fica apagada.
        Seta {
            id: setaDoVao
            visible: painel.noVao
            enabled: painel.comSeta
            opacity: enabled ? 1 : 0.4
            palette.window: Tema.superficie(painel.cor)
            tamanho: Tema.medida.setaJanelinha
            x: Tema.margem - painel.x
            y: painel.folgaDeFora - painel.y
            onClicked: painel.retornar()
        }
    }
}
