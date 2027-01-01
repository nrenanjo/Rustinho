import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import rustinho

// Entrada: cada pessoa clica no próprio nome e digita a senha.
FocusScope {
    id: tela
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Entrada"
    readonly property var daLoja: ServicosDaTela.estado
    readonly property var rolagem: acesso.rolagem
    readonly property var coluna: acesso.coluna
    property int recusas: 0
    property var usuarios: []
    property int escolhido: -1
    readonly property bool precisaReparo: !!daLoja?.repararRegistro
    property string arquivoReparo: ""
    property var conflito: null
    property var conferencias: []
    property bool restaurando: false
    function limparReparo() {
        arquivoReparo = ""
        conflito = null
        conferencias = []
        senhaReparo.texto = ""
        senhaReparo.erro = ""
    }
    function proporReparo(url) {
        if (!precisaReparo || escolhido < 0 || restaurando)
            return
        limparReparo()
        senha.texto = ""
        arquivoReparo = Api.caminho(url)
        senhaReparo.focarSempre()
    }
    function conferir(origem) {
        if (!conflito || restaurando || conflito.sugestao !== "manual" && conflito.sugestao !== origem)
            return
        conferencias = conferencias.concat([{revisao: conflito.revisao, origem, conferiSefaz: true}])
        conflito = null
        senhaReparo.focarSempre()
    }
    function restaurar() {
        if (!precisaReparo || restaurando || conflito || !arquivoReparo || !usuarios[escolhido])
            return
        const pedido = {arquivo: arquivoReparo, gerente: usuarios[escolhido].id,
                        senha: senhaReparo.texto, conferencias}
        senhaReparo.texto = ""
        senhaReparo.erro = ""
        restaurando = true
        Api.chamarDemorado("inicio_restaurar", pedido, "Restaurando a loja…", r => {
            restaurando = false
            if (r.ok) {
                limparReparo()
                ServicosDaTela.atualizarEstado()
                ServicosDaTela.trocarPara("TelaEntrar")
                ServicosDaTela.avisar("Cópia restaurada. Entre com seu nome e senha.", "ok")
                return
            }
            const partes = (r.campo || "").split(".")
            if (partes.length === 3 && partes[0] === "notaFiscal" && ["manual", "copia", "computador"].includes(partes[1])) {
                conflito = {revisao: partes[2], sugestao: partes[1], aviso: r.erro}
                Qt.callLater(() => { rolagem.contentY = Math.max(0, rolagem.contentHeight - rolagem.height) })
                return
            }
            senhaReparo.erro = r.erro
            senhaReparo.focarSempre()
        })
    }
    FileDialog {
        id: arquivo
        title: "Escolha a cópia da loja"
        nameFilters: ["Backup do Rustinho (*.rbk)"]
        onAccepted: tela.proporReparo(selectedFile)
    }
    // 010 (T017): a senha é conferida fora da linha da janela (a senha de um gerente abre o cadeado dele, o que leva
    // alguns segundos). Enquanto confere, a janela mostra "Conferindo a senha…"; a resposta só chega a esta tela
    // enquanto ela está à vista (o mesmo caminho das janelinhas da senha do gerente).
    property int pedidoAperto: 0
    readonly property bool opened: tela.visible

    function carregar() {
        const r = Api.chamar("usuarios_entrada")
        usuarios = r.ok ? r.dados : []
        const pessoa = acesso.ler().pessoa
        const indice = usuarios.length === 1 ? 0 : usuarios.findIndex(u => u.id === pessoa)
        if (indice >= 0)
            escolher(indice)
        else if (r.ok && pessoa)
            acesso.guardar(null)
    }

    function escolher(indice) {
        if (restaurando)
            return
        limparReparo()
        if (escolhido !== indice)
            recusas = 0
        escolhido = indice
        acesso.guardar({pessoa: usuarios[indice].id})
        senha.erro = ""
        senha.texto = ""
        senha.focarSempre()
        // H20 (7.2): com muitos usuários no celular, a senha e o Entrar
        // podem ficar abaixo da dobra: a tela rola até eles.
        Qt.callLater(mostrarSenha)
    }

    function mostrarSenha() {
        const p = linhaSenha.mapToItem(coluna, 0, 0)
        const fim = coluna.y + p.y + linhaSenha.height + Tema.margem
        if (fim > rolagem.contentY + rolagem.height) {
            const dest = Math.min(rolagem.contentHeight - rolagem.height, fim - rolagem.height)
            if (ServicosDaTela.temRolagemSuave)
                ServicosDaTela.rolarSuave(rolagem, dest)
            else
                rolagem.contentY = dest
        }
    }

    function entrar() {
        if (escolhido < 0 || pedidoAperto !== 0)
            return
        senha.erro = ""
        Api.chamarAperto(tela, "entrar", { id: usuarios[escolhido].id, senha: senha.texto, mostraCodigo: true }, r => {
            if (r.ok) {
                acesso.guardar(null)
                ServicosDaTela.entrou(r.dados)
            } else {
                recusas++
                senha.erro = r.erro
                senha.focarSempre()
            }
        })
    }

    // T023 (parecer 116, M-1): a seta ou o Esc durante "Conferindo a senha…" desistiu (Api.desistirDoAperto); a
    // pessoa continua aqui, com a senha limpa e o foco nela, para digitar de novo.
    function desistiuDoAperto() {
        senha.texto = ""
        Qt.callLater(() => {
            if (tela.escolhido >= 0 && tela.visible)
                senha.focarSempre()
        })
    }

    MolduraDeAcesso {
        id: acesso
        anchors.fill: parent
        chave: "TelaEntrar"
        legenda: [tela.daLoja.loja, tela.daLoja.caixa].filter(Boolean).join(" · ")

        Titulo {
            text: "Quem está usando?"
            font: Tema.letra.tituloJanelinha
            Layout.fillWidth: true
        }
        Grid {
            id: cartoes
            columns: Tema.estreito ? 2 : 3
            rowSpacing: Tema.medida.entreNumeros
            columnSpacing: rowSpacing
            Layout.fillWidth: true
            Repeater {
                id: pessoas
                model: tela.usuarios
                delegate: SuperficieCartao {
                    id: cartao
                    required property var modelData
                    required property int index
                    readonly property bool marcado: tela.escolhido === index
                    readonly property alias alvo: foco
                    width: Math.floor((cartoes.width - (cartoes.columns - 1) * cartoes.columnSpacing) / cartoes.columns)
                    height: Tema.estreito ? 2 * Tema.medida.seta : 3 * Tema.medida.alvo
                    radius: Tema.medida.raioNumero
                    color: marcado ? Tema.selecao : Tema.cartao
                    deEscolha: true
                    focoDoCartao: foco.activeFocus

                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: Tema.estreito ? Tema.e2 : Tema.e4
                        width: Tema.estreito ? Tema.medida.seta : 3 * Tema.e5
                        height: width
                        radius: width / 2
                        color: cartao.marcado ? Tema.acao : Tema.circulo
                        Titulo {
                            anchors.centerIn: parent
                            text: cartao.modelData.nome.charAt(0).toUpperCase()
                            font.pixelSize: Tema.letra.numero.pixelSize
                            color: cartao.marcado ? Tema.sobreAcao : Tema.acao
                        }
                    }
                    Text {
                        id: nomeDoCartao
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: Tema.e3
                        width: parent.width - 2 * Tema.e2
                        text: cartao.modelData.nome
                        textFormat: Text.PlainText
                        horizontalAlignment: Text.AlignHCenter
                        font.family: Tema.texto
                        font.weight: Font.DemiBold
                        font.pixelSize: Tema.letra.corpo.pixelSize
                        color: Tema.tinta
                        // Nos homônimos, o número que os distingue vem no fim.
                        elide: Text.ElideMiddle
                    }
                    Item {
                        id: foco
                        objectName: "pessoaDaEntrada_" + cartao.index
                        anchors.fill: parent
                        activeFocusOnTab: true
                        focus: cartao.index === 0 && tela.escolhido < 0
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: cartao.modelData.nome
                        Accessible.checked: cartao.marcado
                        Accessible.onPressAction: tela.escolher(cartao.index)
                        ToolTip.visible: nomeDoCartao.truncated && (sobre.hovered || activeFocus)
                        ToolTip.text: Tema.dicaSegura(cartao.modelData.nome)
                        function mover(passo) {
                            const outra = pessoas.itemAt(cartao.index + passo)
                            if (outra)
                                outra.alvo.forceActiveFocus()
                        }
                        Keys.onLeftPressed: mover(-1)
                        Keys.onRightPressed: mover(1)
                        Keys.onUpPressed: mover(-cartoes.columns)
                        Keys.onDownPressed: mover(cartoes.columns)
                        Keys.onReturnPressed: tela.escolher(cartao.index)
                        Keys.onEnterPressed: tela.escolher(cartao.index)
                        Keys.onSpacePressed: tela.escolher(cartao.index)
                    }
                    PressaoLinha { id: pressaoLinha1 }
                    TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) tela.escolher(cartao.index) } }
                    HoverHandler { id: sobre; cursorShape: Qt.PointingHandCursor }
                }
            }
        }
        ColumnLayout {
            id: linhaSenha
            visible: tela.escolhido >= 0 && !tela.arquivoReparo
            spacing: Tema.e4
            Layout.fillWidth: true
            Campo {
                id: senha
                rotulo: tela.escolhido >= 0 ? "Senha de " + tela.usuarios[tela.escolhido].nome : "Senha"
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: tela.entrar()
            }
            Nota {
                visible: tela.recusas >= 2
                Layout.fillWidth: true
                font: Tema.letra.apoio
                text: "Esqueceu a senha? Se você é operador, peça a um gerente para trocá-la em Usuários."
            }
            Botao {
                text: "Entrar"
                atalho: "Enter"
                icone: "direita"
                Layout.fillWidth: true
                onClicked: tela.entrar()
            }
        }
        ColumnLayout {
            visible: tela.precisaReparo
            enabled: !tela.restaurando
            Layout.fillWidth: true
            Nota {
                Layout.fillWidth: true
                text: "Não foi possível ler o registro da loja. Para restaurar uma cópia, escolha o nome de um gerente e use a senha atual dele."
            }
            Botao {
                objectName: "escolherReparo"
                text: "Escolher cópia da loja…"
                visible: !tela.arquivoReparo
                enabled: tela.escolhido >= 0 && tela.pedidoAperto === 0
                onClicked: arquivo.open()
            }
            Nota {
                visible: !!tela.arquivoReparo
                Layout.fillWidth: true
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                text: tela.conflito ? tela.conflito.aviso :
                      "Ao confirmar, os dados serão substituídos pelos da cópia " + tela.arquivoReparo
                      + ". Antes disso, o Rustinho guarda uma cópia dos dados atuais."
            }
            Botao {
                objectName: "reparoComputador"
                visible: !!tela.conflito && tela.conflito.sugestao !== "copia"
                text: "Conferi na SEFAZ e escolho o computador"
                onClicked: tela.conferir("computador")
            }
            Botao {
                objectName: "reparoCopia"
                visible: !!tela.conflito && tela.conflito.sugestao !== "computador"
                text: "Conferi na SEFAZ e escolho a cópia"
                onClicked: tela.conferir("copia")
            }
            Campo {
                id: senhaReparo
                objectName: "senhaReparo"
                visible: !!tela.arquivoReparo && !tela.conflito
                Layout.fillWidth: true
                Layout.maximumWidth: Tema.medida.janelinhaSenha
                rotulo: "Senha atual de " + (tela.usuarios[tela.escolhido]?.nome || "")
                senha: true
                maximo: 256
                onConfirmado: tela.restaurar()
            }
            Linha {
                visible: !!tela.arquivoReparo
                Layout.fillWidth: true
                Botao {
                    objectName: "confirmarReparo"
                    visible: !tela.conflito
                    text: tela.conferencias.length ? "Registrar e restaurar" : "Restaurar a cópia"
                    onClicked: tela.restaurar()
                }
                Botao { text: "Cancelar restauração"; tipo: "secundario"; onClicked: tela.limparReparo() }
            }
        }
        ColumnLayout {
            visible: !tela.arquivoReparo
            spacing: 0
            Layout.fillWidth: true
            LinkAcao {
                objectName: "esqueciMinhaSenha"
                text: "Esqueci minha senha"
                enabled: tela.pedidoAperto === 0
                onClicked: {
                    senha.texto = ""
                    senha.erro = ""
                    const u = tela.usuarios[tela.escolhido]
                    esqueci.abrir(u?.nome, u?.id, "")
                }
            }
            Nota {
                objectName: "senhaDeOperadorNaEntrada"
                font: Tema.letra.apoio
                text: "A senha de operador é trocada por um gerente da loja."
                Layout.fillWidth: true
            }
        }
    }

    JanelaEsqueciASenha {
        id: esqueci
        onSenhaTrocada: (texto, usuarioId) => {
            ServicosDaTela.avisar(texto, "ok")
            const indice = tela.usuarios.findIndex(u => u.id === usuarioId)
            if (indice >= 0) {
                tela.escolher(indice)
            } else {
                tela.escolhido = -1
                senha.texto = ""
                senha.erro = ""
            }
        }
    }

    Component.onCompleted: carregar()
    StackView.onActivated: {
        if (escolhido >= 0)
            senha.focarSempre()
    }
    // A tela saiu com a senha ainda em conferência: desiste (a errada conta do mesmo jeito, no núcleo).
    StackView.onDeactivating: {
        limparReparo()
        if (pedidoAperto !== 0) {
            Api.cancelarAperto(pedidoAperto)
            pedidoAperto = 0
        }
    }

}
