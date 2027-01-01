import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Templates as T
import rustinho

// Campo de texto com rótulo em cima e mensagem de erro embaixo.
// Se `sugestoes` tiver itens, mostra uma lista enquanto a pessoa digita.
ColumnLayout {
    id: campo
    property string rotulo: ""
    // O título que não cabe na largura do campo quebra a linha, em vez de ser cortado. Numa linha com dois campos, cada
    // um guarda a altura que o título do outro pede (`alturaDoTitulo`), e as caixas ficam na mesma altura.
    property bool tituloInteiro: false
    property real alturaDoTitulo: 0
    readonly property real tituloPede: titulo.implicitHeight
    property alias texto: entrada.text
    property alias dica: entrada.placeholderText
    property alias entrada: entrada
    // T077: a caixa desenhada, para a luz da guia abraçar só ela (sem o rótulo).
    readonly property Item caixaDaLuz: entrada.background
    property string erro: ""
    property bool numerico: false
    property bool senha: false
    // Dados comuns mantêm a edição pelo foco. Para um grupo do olho, o foco
    // por si só nunca libera o texto, nem se a autorização vencer ao digitar.
    property bool sensivel: false
    property string grupoPrivado: ""
    // Só para a contagem manual que começa vazia. O conteúdo continua mascarado.
    property bool aceitaDigitacaoCoberta: false
    readonly property bool privadoCoberto: grupoPrivado !== "" && Tema.ocultarGrupo(grupoPrivado)
    readonly property bool escondido: grupoPrivado !== "" ? privadoCoberto : sensivel && Tema.oculto && !entrada.activeFocus
    onPrivadoCobertoChanged: {
        if (privadoCoberto) {
            if (entrada)
                entrada.deselect()
            if (lista && lista.visible)
                lista.close()
        }
    }
    property bool somenteLeitura: false
    property bool maiusculas: false
    property string prefixo: ""
    property string sufixo: ""
    property int maximo: 200
    property int tamanhoFonte: 16
    property real altura: busca ? Tema.medida.busca : Tema.medida.campo
    property string icone: ""
    // O selo dentro do campo, à direita ("F11" na busca do Início e de Peças). Sem nada, não aparece.
    property string atalho: ""
    // Celular: botão de câmera no fim do campo, para ler código de barras.
    property bool camera: false
    readonly property bool comCamera: camera && Tema.celular
    // Botão com ícone no fim do campo (ex.: "baixo" para abrir uma lista).
    property string acao: ""
    readonly property bool comBotao: comCamera || acao !== ""
    property var sugestoes: []
    property var filtradas: []
    // P-ICO (diretriz do proprietário, 18/11 e 20/11/2026):
    // - Lupa removida de todas as barras de pesquisa (funcionalidade e cápsula preservadas).
    // - Botões reais de colar e copiar levados aos campos de preenchimento (sem reduzir área útil em campos curtos).
    // - Campos sensíveis: `podeColar: true` só nos campos de convite e de código do caixa novo; em senhas/PIN, nem colar nem copiar.
    property bool colarCopiar: icone === "busca"
    property bool podeColar: false
    // Colar e Copiar também param no Tab (024, 05 §13.2: a busca do Início). Nos outros campos, só as teclas de sempre.
    property bool botoesNoTab: false
    // Ao restaurar (024, RF-70), a pessoa vê a senha ou o código que digita: `podeVer` põe no campo o botão de esconder, e
    // o texto nasce à vista. À vista ou escondida, a senha não se copia nem se cola.
    property bool podeVer: false
    property bool aVista: podeVer
    readonly property bool senhaAberta: senha && podeVer && aVista
    property bool semAcoesTexto: false
    readonly property bool busca: icone === "busca" || colarCopiar
    readonly property bool cabeAcoesFormulario: !busca && !semAcoesTexto && !numerico
                                                && entrada.width >= (conferir !== "" ? 260 : 220)
    readonly property bool mostrarColar: !privadoCoberto && (busca || podeColar || (!senha && !somenteLeitura && cabeAcoesFormulario))
    readonly property bool mostrarCopiar: !privadoCoberto && (busca || (!senha && !escondido && cabeAcoesFormulario))
    readonly property real ladoBotaoInterno: busca ? (Tema.celular ? 48 : 40) : (Tema.celular ? 40 : 30)
    // H01 (7.1): os controles da direita ficam lado a lado, cada um no seu
    // espaço, da borda para dentro: Copiar, a câmera (ou o botão de ação), o
    // atalho (F11) e o sufixo.
    readonly property real larguraColar: mostrarColar ? ladoBotaoInterno + (busca ? 8 : 4) : 0
    readonly property real larguraCopiar: mostrarCopiar ? ladoBotaoInterno + (busca ? 8 : 4) : 0
    readonly property real larguraBotao: (comBotao ? 44 : 0) + (mostrarVer ? ladoBotaoInterno + 4 : 0)
    readonly property bool mostrarVer: senha && podeVer
    // 0.9.18: a superfície embaixo (o rótulo e o erro, fora do campo).
    readonly property color superficie: palette.window
    readonly property color corDoCampo: moldura.cor
    readonly property color corApagadaDentro: busca && enabled ? Tema.buscaDica : Tema.apagadoNo(corDoCampo)

    // ---- Os seis estados do campo (0.9.18, ordem visual §6) ----
    // normal, focado, preenchido, inválido, desabilitado e validado. Validado:
    // a tela diz (valido: true) ou a ponte confere o texto no núcleo sem abrir
    // o banco ("documento" = CPF ou CNPJ, "cpf", "cnpj" ou "gtin"). Fica
    // verde só quando o número está completo e certo; o núcleo continua
    // conferindo ao salvar (o erro dele aparece como sempre). O código de
    // barras é a exceção (T087): o que não é GTIN é aceito, e a ficha mostra
    // a pílula "Cód.não-GTIN" em vez de recusar.
    property bool valido: false
    property string conferir: ""
    readonly property bool validoAgora: valido || (conferir !== "" && confere(entrada.text))
    readonly property string estado: !enabled ? "desabilitado"
        : erro !== "" ? "invalido"
        : entrada.activeFocus ? "focado"
        : validoAgora ? "valido"
        : entrada.text !== "" ? "preenchido" : "normal"

    function cpfValido(t) { return confere(t, "cpf") }
    function cnpjValido(t) { return confere(t, "cnpj") }
    function gtinValido(t) { return confere(t, "gtin") }
    function confere(t, tipo) {
        return typeof Sistema !== "undefined" && typeof Sistema.conferir_campo === "function"
               && Sistema.conferir_campo(tipo || conferir, t)
    }

    // Botão redondo dentro do campo (colar e copiar — busca e campos de preenchimento P-ICO).
    component BotaoInterno: Rectangle {
        id: botaoInterno
        property string nome: ""
        property string dica: ""
        property real lado: 40
        property bool modoBusca: true
        property color corSuperficie: Tema.papel
        property real tamanhoIcone: modoBusca ? 22 : 16
        // Colar e copiar têm as teclas de sempre; o botão que só existe aqui entra no Tab.
        property bool noTab: false
        // Para leitores de tela e para os testes das telas (--textos-da-tela).
        readonly property string nomeAcessivel: dica
        signal acionado()
        width: lado
        height: lado
        radius: height / 2
        anchors.verticalCenter: parent.verticalCenter
        color: modoBusca
               ? (toque.pressed ? Qt.rgba(1, 1, 1, 0.18) : toque.containsMouse ? Qt.rgba(1, 1, 1, 0.1) : "transparent")
               : (toque.pressed ? Tema.sombraNo(0.14, corSuperficie) : toque.containsMouse ? Tema.sombraNo(0.07, corSuperficie) : "transparent")
        Icone {
            anchors.centerIn: parent
            nome: botaoInterno.nome
            tamanho: botaoInterno.tamanhoIcone
            cor: botaoInterno.modoBusca ? Tema.buscaIcone : Tema.apagadoNo(botaoInterno.corSuperficie)
        }
        // A15 (0.9.18): no celular, a área de toque de cada botão interno tem pelo menos 48 × 48 dp,
        // mantendo o desenho visual compacto (mesmo padrão de toqueCamera).
        readonly property real margemToque: Tema.celular ? -Math.max(0, Math.ceil((Tema.toqueMinimo - lado) / 2)) : 0
        // MouseArea (e não TapHandler): fica com o toque só para si, sem o
        // campo de texto embaixo roubar o toque para abrir o teclado.
        MouseArea {
            id: toque
            anchors.fill: parent
            anchors.margins: botaoInterno.margemToque
            hoverEnabled: true
            preventStealing: true
            cursorShape: Qt.PointingHandCursor
            onClicked: botaoInterno.acionado()
        }
        activeFocusOnTab: noTab && visible
        border.width: activeFocus ? 2 : 0
        // Na barra de busca, escura, o anel é claro.
        border.color: modoBusca ? Tema.buscaIcone : Tema.foco
        Keys.onPressed: evento => {
            if (evento.key !== Qt.Key_Space && evento.key !== Qt.Key_Return && evento.key !== Qt.Key_Enter)
                return
            evento.accepted = true
            if (!evento.isAutoRepeat)
                botaoInterno.acionado()
        }
        ToolTip.visible: toque.containsMouse && !Tema.celular
        ToolTip.delay: 600
        ToolTip.text: dica
        Accessible.role: Accessible.Button
        Accessible.name: dica
    }

    // As barras comuns já são buscas. Seletores de texto sem lupa podem declarar a mesma função.
    property bool pesquisa: false
    readonly property bool pesquisaDeTexto: busca || pesquisa
    property string corretor: ""
    property alias moduloCorretor: modulo
    function _teclaDoCorretor(evento, sondar) {
        return !!modulo.item && typeof PreferenciasCorretor !== "undefined"
            && PreferenciasCorretor.tratarTecla(modulo.item, evento, sondar)
    }
    property var valorEnviado: null
    property bool participa: visible
    // O corretor troca a palavra em dois passos (apagar e escrever). Enquanto isso a tela não é avisada: quem avisa,
    // com o texto pronto, é o concluirSugestao().
    property bool trocandoPalavra: false
    function concluirSugestao() {
        lista.close()
        _avisarEditado()
    }
    function _avisarEditado() {
        if (campo.maiusculas && entrada.text !== entrada.text.toUpperCase()) {
            const posicao = entrada.cursorPosition
            entrada.text = entrada.text.toUpperCase()
            entrada.cursorPosition = posicao
        }
        campo.erro = ""
        campo.editado()
    }

    signal editado()
    signal confirmado()
    signal saiu()
    signal acionado()

    spacing: 5
    Layout.alignment: Qt.AlignTop
    // Por padrão não estica; quem usar decide (Layout.fillWidth: true).
    Layout.fillWidth: false

    // No celular, trocar de tela não abre o teclado sozinho: o cursor só
    // pula de campo se o teclado já estiver aberto (a pessoa está digitando).
    function podeFocar() {
        return !Tema.celular || Qt.inputMethod.visible
    }
    // 016 (achado da tel87h, 10/12): um campo da TELA não tira o foco de uma janelinha aberta. A tela que volta
    // (StackView.onActivated) põe o foco na busca; se uma janelinha abriu nesse instante (o aviso de fechar com uma
    // gravação terminando), o foco saía dela e o Esc deixava de fechá-la. O campo de dentro de uma janelinha (ela
    // fica sob a camada das janelinhas, T.Overlay) foca como sempre. O foco adiado volta quando a última janelinha
    // fecha, se o campo ainda estiver à vista.
    property string _focoAdiado: ""
    // B3 (10/12): o campo que saiu de vista (a janelinha dele fechou, a tela saiu) esquece o foco adiado; senão ele
    // ficava velho e roubava o foco de outra janelinha na próxima troca.
    onVisibleChanged: {
        if (!campo.visible)
            campo._focoAdiado = ""
    }
    function _janelinhaPorCima() {
        const fechando = ServicosDaTela.janelinhasFechando
        // Revisão 28 (achado 1): uma janelinha ainda na saída animada (fora do registro desde o `aboutToHide`, guarda
        // A4) também segura o foco: no Qt 6.12, o foco dado durante a saída se perde quando ela termina.
        if (fechando.some(p => ServicosDaTela.janelinhaFechando(p)))
            return true
        const abertas = ServicosDaTela.janelinhasAbertas
        if (!abertas.some(p => p && p.opened))
            return false
        const camada = T.Overlay.overlay
        let naCamada = false
        for (let p = campo.parent; p; p = p.parent)
            if (p === camada) {
                naCamada = true
                break
            }
        if (!naCamada)
            return true
        // B3 (10/12): dentro de uma janelinha, o campo espera se outra janelinha abriu depois dela, por cima.
        const ehMinha = (pp) => {
            if (!pp || !pp.contentItem)
                return false
            for (let x = campo.parent; x; x = x.parent)
                if (x === pp.contentItem)
                    return true
            return false
        }
        const minha = abertas.findIndex(ehMinha)
        return minha >= 0 && abertas.some((p, i) => i > minha && p && p.opened)
    }
    function _adiar(modo) {
        if (!_janelinhaPorCima())
            return false
        _focoAdiado = modo
        // Revisão Sonnet (B4): os testes contam os adiamentos (TESTE_FOCO_ADIADO) para provar que a guarda agiu.
        const nome = entrada.objectName !== "" ? entrada.objectName : campo.objectName
        ServicosDaTela.anotarFocoAdiado(nome)
        return true
    }
    Connections {
        target: campo._focoAdiado !== "" ? ServicosDaTela : null
        // Revisão 28: não precisa ouvir a lista das que estão saindo. O `closed` tira a janelinha do registro de
        // novo (a lista muda), e nessa hora ela já não está visível, então não segura mais o foco.
        function onJanelinhasAbertasChanged() {
            if (campo._janelinhaPorCima())
                return
            const modo = campo._focoAdiado
            campo._focoAdiado = ""
            if (!campo.visible)
                return
            if (modo === "sempre")
                campo.focarSempre()
            else if (modo === "cursor")
                campo.focarCursor()
            else
                campo.focarNoFim()
        }
    }
    function focar() {
        if (podeFocar())
            focarSempre()
    }
    function focarSempre() {
        if (_adiar("sempre"))
            return
        entrada.forceActiveFocus()
        entrada.selectAll()
    }
    function focarCursor() {
        if (podeFocar() && !_adiar("cursor"))
            entrada.forceActiveFocus()
    }
    // T081 F3: ao continuar um rascunho, o cursor vai para o fim do que já foi escrito, sem selecionar
    // (selecionar tudo fazia a primeira tecla apagar o nome inteiro: trabalho perdido).
    function focarNoFim() {
        if (!podeFocar() || _adiar("fim"))
            return
        entrada.forceActiveFocus()
        entrada.deselect()
        entrada.cursorPosition = entrada.length
    }

    // O número digitado nas pílulas dos prazos, que a tela manda para cá (Pilulas.numeroPara). No campo de número, entra no
    // lugar do que havia, como quando se chega pelo Tab; nos outros (o número do 1º cheque), só quando ainda está vazio: um
    // número já escrito não ganha, sem a pessoa ver, um algarismo a mais. Se não couber ou o campo não puder receber, nada
    // muda: nem o texto, nem o lugar do cursor, nem a tela é avisada.
    function receberNumero(n) {
        if (!visible || !enabled || entrada.readOnly || _janelinhaPorCima() || (!numerico && entrada.length > 0) || n.length > maximo)
            return false
        entrada.forceActiveFocus()
        if (numerico)
            entrada.clear()
        // O próprio campo avisa a tela, como quando a pessoa escreve nele.
        entrada.insert(entrada.length, n)
        entrada.cursorPosition = entrada.length
        return true
    }

    // P-ICO: reutiliza a mesma função real de colar e copiar na busca e nos campos editáveis.
    function colar() {
        if (entrada.readOnly || (campo.senha && !campo.podeColar))
            return
        // T023 (parecer 122 M-5): sem nada copiado, o campo fica como está (selecionar tudo e colar nada o apagaria).
        if (!entrada.canPaste) {
            ServicosDaTela.avisar("Não há nada copiado.", "info")
            return
        }
        entrada.forceActiveFocus()
        entrada.selectAll()
        entrada.paste()
        if (campo.maiusculas && entrada.text !== entrada.text.toUpperCase())
            entrada.text = entrada.text.toUpperCase()
        campo.erro = ""
        campo.editado()
    }
    function copiar() {
        if (campo.senha || campo.escondido)
            return
        if (entrada.text === "") {
            ServicosDaTela.avisar(campo.busca ? "A busca está vazia: nada para copiar." : "Nada para copiar.", "info")
            return
        }
        const de = entrada.selectionStart
        const ate = entrada.selectionEnd
        entrada.selectAll()
        entrada.copy()
        entrada.select(de, ate)
        ServicosDaTela.avisar("Copiado.", "ok")
    }

    // As teclas de apagar a linha, na senha: do ponto `de` até o fim.
    function _apagarSemCopiar(de) {
        if (entrada.readOnly || de >= entrada.length)
            return
        entrada.deselect()
        entrada.remove(de, entrada.length)
    }

    function semAcento(s) {
        const de = "áàâãäéèêëíìîïóòôõöúùûüçñÁÀÂÃÄÉÈÊËÍÌÎÏÓÒÔÕÖÚÙÛÜÇÑ"
        const para = "aaaaaeeeeiiiiooooouuuucnAAAAAEEEEIIIIOOOOOUUUUCN"
        let r = ""
        for (let i = 0; i < s.length; i++) {
            const k = de.indexOf(s[i])
            r += k >= 0 ? para[k] : s[i]
        }
        return r.toLowerCase()
    }

    function filtrar() {
        const t = semAcento(entrada.text.trim())
        if (privadoCoberto || t === "" || !campo.sugestoes || campo.sugestoes.length === 0) {
            lista.close()
            return
        }
        let inicio = [], meio = []
        for (let i = 0; i < campo.sugestoes.length; i++) {
            const s = campo.sugestoes[i]
            const n = semAcento(s)
            if (n === t)
                continue
            if (n.startsWith(t))
                inicio.push(s)
            else if (n.indexOf(t) >= 0)
                meio.push(s)
            if (inicio.length >= 8)
                break
        }
        campo.filtradas = inicio.concat(meio).slice(0, 8)
        if (campo.filtradas.length > 0 && !lista.foraDaTela) {
            vista.currentIndex = -1
            lista.open()
        } else {
            lista.close()
        }
    }

    function escolher(valor) {
        if (privadoCoberto)
            return
        entrada.text = valor
        lista.close()
        campo.erro = ""
        campo.editado()
    }

    Rotulo {
        id: titulo
        text: campo.rotulo
        visible: text !== ""
        color: campo.erro !== "" ? Tema.vermelhoNo(campo.superficie) : Tema.apagadoNo(campo.superficie)
        wrapMode: campo.tituloInteiro ? Text.Wrap : Text.NoWrap
        verticalAlignment: Text.AlignBottom
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        Layout.preferredHeight: Math.max(implicitHeight, campo.alturaDoTitulo)
    }

    TextField {
        id: entrada
        // Para os testes das telas (--textos-da-tela): onde está a busca.
        objectName: (campo.colarCopiar && campo.icone !== "busca") ? "buscaDaInicio" : campo.busca ? "campoDeBusca" : ""
        Layout.fillWidth: true
        implicitWidth: 120
        // A15 (0.9.18): no celular, a área de toque do campo tem pelo menos
        // 48 dp de altura (Tema.toqueMinimo); o desenho do campo fica da
        // altura de sempre (campo.altura), no meio. No computador, igual.
        implicitHeight: Math.max(campo.altura, Tema.toqueMinimo)
        topInset: (implicitHeight - campo.altura) / 2
        bottomInset: topInset
        font.family: Tema.texto
        font.pixelSize: campo.tamanhoFonte
        color: !campo.enabled ? campo.corApagadaDentro : campo.busca ? Tema.buscaTexto : Tema.tintaNo(campo.corDoCampo)
        placeholderTextColor: !campo.enabled ? campo.corApagadaDentro : campo.busca ? Tema.buscaDica : Tema.dica
        // O que fica dentro do campo (o atalho "F11") sabe a cor embaixo.
        palette.window: Tema.superficie(campo.corDoCampo)
        selectionColor: Tema.atual
        selectedTextColor: Tema.tintaAtual
        echoMode: (campo.senha && !campo.senhaAberta) || campo.escondido ? TextInput.Password : TextInput.Normal
        // A senha à vista continua sendo segredo: não vai para o despejo dos textos da tela.
        readonly property bool segredoNoDespejo: campo.senhaAberta || campo.privadoCoberto
        Accessible.passwordEdit: campo.senha || campo.privadoCoberto
        passwordMaskDelay: campo.privadoCoberto ? 0 : Qt.styleHints.passwordMaskDelay
        passwordCharacter: "•"
        horizontalAlignment: campo.numerico ? TextInput.AlignRight : TextInput.AlignLeft
        verticalAlignment: TextInput.AlignVCenter
        readOnly: campo.somenteLeitura || (campo.privadoCoberto && !campo.aceitaDigitacaoCoberta)
        maximumLength: campo.maximo
        readonly property bool temIconeVisivel: campo.icone !== "" && campo.icone !== "busca"
        leftPadding: (campo.mostrarColar && temIconeVisivel ? campo.larguraColar + 32
                      : campo.mostrarColar ? campo.larguraColar + (campo.busca ? 2 : 6)
                      : temIconeVisivel ? 48 : 12)
                     + (campo.prefixo !== "" ? textoPrefixo.implicitWidth + 6 : 0)
        rightPadding: 12 + (campo.sufixo !== "" ? textoSufixo.implicitWidth + 6 : 0)
                      + (textoAtalho.visible ? textoAtalho.implicitWidth + 16 : 0)
                      + campo.larguraBotao
                      + campo.larguraCopiar
                      + (marcaValido.visible ? 26 : 0)
        // A senha à vista não se seleciona com o mouse: no Linux, só selecionar já copia.
        selectByMouse: !campo.senhaAberta && !campo.privadoCoberto
        onSelectedTextChanged: {
            if (campo.privadoCoberto && selectionStart !== selectionEnd)
                deselect()
        }
        // E soltar o botão do mouse copia o que estiver selecionado, mesmo pelo teclado: à vista, nada fica selecionado.
        onReleased: {
            if (campo.senhaAberta || campo.privadoCoberto)
                deselect()
        }
        // Celular: sem "texto previsto" (o teclado manda cada letra direto;
        // evita letras trocadas de lugar). Números quando o campo é de número.
        inputMethodHints: Qt.ImhNoPredictiveText
                          | (campo.numerico ? Qt.ImhPreferNumbers : Qt.ImhNone)
                          | (campo.maiusculas ? Qt.ImhPreferUppercase : Qt.ImhNone)
                          | (campo.senha ? Qt.ImhSensitiveData | Qt.ImhNoAutoUppercase : Qt.ImhNone)
                          | (campo.privadoCoberto ? Qt.ImhSensitiveData | Qt.ImhHiddenText : Qt.ImhNone)

        background: MolduraCampo {
            id: moldura
            nome: campo.objectName !== "" ? campo.objectName : entrada.objectName
            estado: campo.estado
            busca: campo.busca
            fixo: campo.somenteLeitura
            superficie: campo.superficie
        }
        // Validado: a marca verde no fim do campo (onde não tem outro botão).
        Icone {
            id: marcaValido
            objectName: campo.objectName !== "" ? campo.objectName + "Valido" : ""
            visible: campo.estado === "valido" && !campo.comBotao && campo.sufixo === "" && !textoAtalho.visible
                     && !campo.busca
            nome: "check"
            tamanho: 18
            cor: moldura.corDeValido
            anchors.right: parent.right
            anchors.rightMargin: 12 + campo.larguraCopiar + campo.larguraBotao
            anchors.verticalCenter: parent.verticalCenter
        }

        // P-ICO: a lupa (`icone === "busca"`) não é mais exibida em nenhuma tela ou barra de pesquisa.
        Icone {
            visible: entrada.temIconeVisivel
            nome: campo.icone
            tamanho: 22
            cor: campo.busca ? Tema.buscaIcone : Tema.apagado
            anchors.left: parent.left
            anchors.leftMargin: campo.mostrarColar ? campo.larguraColar + 4 : 15
            anchors.verticalCenter: parent.verticalCenter
        }
        // Colar (à esquerda) e copiar (à direita), na busca e nos campos editáveis (P-ICO).
        BotaoInterno {
            visible: campo.mostrarColar
            nome: "colar"
            dica: campo.busca ? "Colar na busca" : "Colar"
            noTab: campo.botoesNoTab
            lado: campo.ladoBotaoInterno
            modoBusca: campo.busca
            corSuperficie: campo.corDoCampo
            anchors.left: parent.left
            anchors.leftMargin: campo.busca ? 6 : 4
            onAcionado: campo.colar()
        }
        BotaoInterno {
            visible: campo.mostrarCopiar
            nome: "copiar"
            dica: campo.busca ? "Copiar a busca" : "Copiar"
            noTab: campo.botoesNoTab
            lado: campo.ladoBotaoInterno
            modoBusca: campo.busca
            corSuperficie: campo.corDoCampo
            anchors.right: parent.right
            anchors.rightMargin: campo.busca ? 6 : 4
            onAcionado: campo.copiar()
        }
        BotaoInterno {
            objectName: campo.objectName !== "" ? campo.objectName + "Ver" : ""
            visible: campo.mostrarVer
            noTab: true
            nome: campo.aVista ? "olhoRiscado" : "olho"
            dica: campo.aVista ? "Esconder o que digito" : "Ver o que digito"
            lado: campo.ladoBotaoInterno
            modoBusca: false
            tamanhoIcone: 20
            corSuperficie: campo.corDoCampo
            anchors.right: parent.right
            anchors.rightMargin: 6 + campo.larguraCopiar + (campo.comBotao ? 44 : 0)
            onAcionado: campo.aVista = !campo.aVista
        }
        // A senha não recebe o texto copiado nem pelo botão do meio do mouse, nem pelo menu do botão direito (Qt 6.9 ou
        // mais novo; por isso ele é procurado aqui, e não declarado).
        MouseArea {
            anchors.fill: parent
            enabled: campo.senha && !campo.podeColar
            acceptedButtons: Qt.MiddleButton
        }
        Component.onCompleted: {
            const doQt = campo.senha && !campo.podeColar ? entrada.ContextMenu : undefined
            // Ler antes de tirar: o menu só nasce quando alguém o lê, e tirar o que ainda não nasceu não vale.
            if (doQt && doQt.menu)
                doQt.menu = null
        }
        Rectangle {
            // Para os testes das telas acharem o botão (GEO:), quando o campo tem nome.
            objectName: campo.objectName !== "" ? campo.objectName + "Acao" : ""
            visible: campo.comBotao
            width: 40
            height: 40
            radius: 20
            color: toqueCamera.pressed ? (campo.busca ? Qt.rgba(1, 1, 1, 0.18) : Tema.verde) : "transparent"
            anchors.right: parent.right
            anchors.rightMargin: 6 + campo.larguraCopiar
            anchors.verticalCenter: parent.verticalCenter
            Icone {
                anchors.centerIn: parent
                nome: campo.comCamera ? "camera" : campo.acao
                tamanho: 24
                cor: campo.busca ? Tema.buscaIcone : Tema.tintaNo(campo.corDoCampo)
            }
            // MouseArea (e não TapHandler): fica com o toque só para si, sem o
            // campo de texto embaixo roubar o toque para abrir o teclado.
            MouseArea {
                id: toqueCamera
                anchors.fill: parent
                anchors.margins: -6
                preventStealing: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    if (!campo.comCamera) {
                        campo.acionado()
                        return
                    }
                    ServicosDaTela.lerCodigo(codigo => {
                        entrada.text = codigo
                        campo.editado()
                        campo.confirmado()
                    })
                }
            }
        }
        Rotulo {
            id: textoAtalho
            visible: campo.atalho !== "" && !Tema.celular && !Tema.estreito
            text: campo.atalho
            color: campo.corApagadaDentro
            font.pixelSize: Tema.letra.selo.pixelSize
            font.letterSpacing: 1
            anchors.right: parent.right
            anchors.rightMargin: 16 + campo.larguraCopiar + campo.larguraBotao
            anchors.verticalCenter: parent.verticalCenter
        }
        Text {
            id: textoPrefixo
            text: campo.prefixo
            textFormat: Text.PlainText
            visible: text !== ""
            anchors.left: parent.left
            anchors.leftMargin: campo.mostrarColar ? campo.larguraColar + (campo.busca ? 2 : 6) : entrada.temIconeVisivel ? 48 : 12
            anchors.verticalCenter: parent.verticalCenter
            color: campo.corApagadaDentro
            font.family: Tema.texto
            font.pixelSize: campo.tamanhoFonte - 2
        }
        Text {
            id: textoSufixo
            text: campo.sufixo
            textFormat: Text.PlainText
            visible: text !== ""
            anchors.right: parent.right
            anchors.rightMargin: 12 + campo.larguraCopiar + campo.larguraBotao
                                 + (textoAtalho.visible ? textoAtalho.implicitWidth + 16 : 0)
            anchors.verticalCenter: parent.verticalCenter
            color: campo.corApagadaDentro
            font.family: Tema.texto
            font.pixelSize: campo.tamanhoFonte - 2
        }

        onTextEdited: {
            if (campo.trocandoPalavra)
                return
            campo._avisarEditado()
            if (campo.sugestoes && campo.sugestoes.length > 0)
                campo.filtrar()
        }
        onAccepted: {
            if (lista.visible && vista.currentIndex >= 0)
                campo.escolher(campo.filtradas[vista.currentIndex])
            else
                campo.confirmado()
        }
        onActiveFocusChanged: {
            if (activeFocus) {
                // Entrou pelo Tab: seleciona tudo, para digitar por cima.
                if (focusReason === Qt.TabFocusReason || focusReason === Qt.BacktabFocusReason)
                    selectAll()
            } else {
                lista.close()
                campo.saiu()
            }
        }
        Loader {
            id: modulo
            anchors.fill: parent
            readonly property bool usar: (campo.pesquisaDeTexto || campo.corretor.trim() !== "")
                && !entrada.readOnly && !campo.numerico && !campo.senha && !campo.sensivel && !campo.grupoPrivado && !campo.conferir
            property bool pronto: false
            function ajustar() {
                if (!pronto)
                    return
                if (!usar)
                    source = ""
                else
                    setSource("Corretor.qml", {alvo: campo})
            }
            onUsarChanged: ajustar()
            Component.onCompleted: { pronto = true; ajustar() }
        }
        Keys.onShortcutOverride: evento => {
            if (evento.key === Qt.Key_Escape && campo._teclaDoCorretor(evento, true))
                evento.accepted = true
        }
        Keys.onPressed: (evento) => {
            if (campo._teclaDoCorretor(evento, false)) {
                evento.accepted = true
                return
            }
            // P-ICO: em senhas e PINs, bloqueia também atalhos de teclado (copiar/recortar sempre;
            // colar bloqueado salvo onde `podeColar` é verdadeiro: convite e código do caixa novo).
            if ((campo.senha || campo.privadoCoberto) && (evento.matches(StandardKey.Copy) || evento.matches(StandardKey.Cut))) {
                evento.accepted = true
                return
            }
            if ((campo.privadoCoberto || (campo.senha && !campo.podeColar)) && evento.matches(StandardKey.Paste)) {
                evento.accepted = true
                return
            }
            // No Linux, o Ctrl+U apaga a linha e, antes, a copia; à vista, a senha iria inteira para a área de transferência.
            // Aqui ele e o Ctrl+K (apagar até o fim) só apagam.
            if (campo.senha || campo.privadoCoberto) {
                const comCtrl = tecla => Qt.platform.os === "linux" && evento.key === tecla && evento.modifiers === Qt.ControlModifier
                const tudo = evento.matches(StandardKey.DeleteCompleteLine) || comCtrl(Qt.Key_U)
                if (tudo || evento.matches(StandardKey.DeleteEndOfLine) || comCtrl(Qt.Key_K)) {
                    evento.accepted = true
                    campo._apagarSemCopiar(tudo ? 0 : entrada.cursorPosition)
                    return
                }
            }
            evento.accepted = false
        }
        Keys.onDownPressed: (evento) => {
            if (campo._teclaDoCorretor(evento, false)) {
                evento.accepted = true
                return
            }
            if (lista.visible) {
                vista.currentIndex = Math.min(vista.currentIndex + 1, vista.count - 1)
                evento.accepted = true
            } else {
                evento.accepted = false
            }
        }
        Keys.onUpPressed: (evento) => {
            if (campo._teclaDoCorretor(evento, false)) {
                evento.accepted = true
                return
            }
            if (lista.visible) {
                vista.currentIndex = Math.max(vista.currentIndex - 1, -1)
                evento.accepted = true
            } else {
                evento.accepted = false
            }
        }
        Keys.onEscapePressed: (evento) => {
            if (campo._teclaDoCorretor(evento, false)) {
                evento.accepted = true
                return
            }
            if (lista.visible) {
                lista.close()
                evento.accepted = true
            } else {
                evento.accepted = false
            }
        }
    }

    Text {
        readonly property bool ehAviso: true
        ProtecaoAviso {}
        text: campo.erro
        textFormat: Text.PlainText
        visible: text !== ""
        color: Tema.vermelhoNo(campo.superficie)
        font.family: Tema.texto
        font.pixelSize: 14
        wrapMode: Text.WordWrap
        Layout.fillWidth: true
        Layout.preferredWidth: 1
    }

    Popup {
        id: lista
        readonly property bool foraDaTela: entrada.activeFocus && campo.filtradas.length > 0
                                            && !ServicosDaTela.cursorNaTela(entrada)
        onForaDaTelaChanged: if (foraDaTela) close()
        // Logo abaixo do desenho do campo (no celular, a área de toque é maior). Sem lugar embaixo, acima dele; e, se nem ali
        // couberem todas, elas rolam.
        readonly property real meio: entrada.y + entrada.height / 2
        readonly property Item camada: visible ? campo.Overlay.overlay : null
        readonly property rect lugar: camada ? ServicosDaTela.lugarParaAbrir(camada) : Qt.rect(0, 0, 0, 0)
        // Pela soma, e não por mapToItem: muda também quando algo em volta rola.
        readonly property real meioNaJanela: {
            let y = meio
            if (camada) {
                let p = campo
                while (p) {
                    y += p.y
                    p = p.parent
                }
            }
            return y
        }
        readonly property real acima: meioNaJanela - campo.altura / 2 - 4 - lugar.y - 8
        readonly property real abaixo: lugar.y + lugar.height - meioNaJanela - campo.altura / 2 - 4 - 8
        // A15: no celular, cada sugestão com 48 dp de altura.
        readonly property real cada: Math.max(34, Tema.toqueMinimo)
        readonly property real folgas: topPadding + bottomPadding
        readonly property bool paraCima: camada !== null && campo.filtradas.length * cada + folgas > abaixo && acima > abaixo
        // Sempre sugestões inteiras.
        height: Math.min(campo.filtradas.length, camada ? Math.max(1, Math.floor(((paraCima ? acima : abaixo) - folgas) / cada)) : 8) * cada + folgas
        y: paraCima ? meio - campo.altura / 2 - 4 - height : meio + campo.altura / 2 + 4
        x: entrada.x
        width: Math.max(entrada.width, 220)
        padding: 4
        closePolicy: Popup.CloseOnPressOutsideParent
        background: Rectangle {
            color: Tema.papel
            radius: 8
            border.width: 1
            border.color: Tema.sombra(0.12)
        }
        contentItem: Item {
            implicitHeight: vista.contentHeight
            ListView {
                ArrastoLista { id: arrastoLista1 }
                id: vista
                anchors.fill: parent
                clip: true
                implicitHeight: contentHeight
                model: campo.filtradas
                currentIndex: -1
                boundsBehavior: Flickable.StopAtBounds
                // À vista desde o começo quando há mais do que cabe.
                ScrollBar.vertical: ScrollBar {
                    policy: ScrollBar.AlwaysOn
                    visible: vista.contentHeight > vista.height + 1
                }
                delegate: ItemDelegate {
                    PointHandler { onGrabChanged: (t, p) => arrastoLista1.observar(t, p) }
                    id: sugestao
                    required property var modelData
                    required property int index
                    width: vista.width
                    height: lista.cada
                    text: modelData
                    font.family: Tema.texto
                    font.pixelSize: 15
                    highlighted: vista.currentIndex === index
                    // H10 (extensão): a sugestão é um dado (uma marca, um local...).
                    // O rótulo padrão do Qt lê como HTML o texto que parece HTML (e,
                    // no Qt 6.12, um "<img …>" nele fecha o programa) e some com o
                    // "&". Aqui é texto puro, com o desenho do padrão: as cores do
                    // estilo, uma linha, reticências no fim.
                    contentItem: Text {
                        text: sugestao.text
                        textFormat: Text.PlainText
                        font: sugestao.font
                        color: Tema.tintaNo(Tema.superficie(sugestao.background.color, lista.background.color), sugestao.highlighted ? undefined : sugestao.palette.text)
                        elide: Text.ElideRight
                        verticalAlignment: Text.AlignVCenter
                    }
                    background: Rectangle {
                        radius: 6
                        color: parent.highlighted ? Tema.azul : (parent.hovered ? Tema.sombra(0.06) : "transparent")
                    }
                    onClicked: campo.escolher(modelData)
                }
            }
            // BUG-20261118-54N7: descarta cliques nas sugestões enquanto as telas se movem (N6).
            MouseArea {
                anchors.fill: parent
                z: 1000
                enabled: ServicosDaTela.descartandoCliqueNoMovimento === true
                acceptedButtons: Qt.AllButtons
            }
        }
    }
}
