import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Usuários: quem usa o Rustinho. Todos têm acesso a todas as funções.
FocusScope {
    id: tela
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Usuários"
    // Se um gerente liberou esta tela para um caixa, acaba ao sair dela.
    Component.onDestruction: Api.chamar("gerente_encerrar")
    readonly property var janela: ApplicationWindow.window
    property var usuarios: []
    // Decisão 1 do proprietário (25/11/2026): quem não é gerente abre esta tela sem a senha, mas só vê o "Sair"
    // (trocar de pessoa no caixa não depende do gerente). O resto continua pedindo a senha.
    property bool soSair: false
    property var editando: null      // usuário aberto à direita (null = novo)
    // Celular: a lista e a ficha aparecem uma de cada vez.
    property bool mostrarFicha: false

    // No celular, com a ficha na tela, a seta e o Esc voltam à lista (o
    // botão "Voltar à lista" saiu na correção definitiva do botão de
    // retorno, 07/11/2026); senão, voltam à tela de antes.
    function aoEsc(daSeta) {
        if (Tema.estreito && mostrarFicha) {
            mostrarFicha = false
            return
        }
        janela.voltar()
    }

    function carregar() {
        const r = Api.chamar("usuarios_listar")
        if (r.ok)
            usuarios = r.dados
    }

    // FALHA-04: chave do salvar (nova ao começar um usuário novo ou editar um).
    property string chave: Api.novaChave()
    // 010 (T018): a pessoa em edição é um gerente da Beta (tem conta de gerente): "Ativo" fica travado.
    readonly property bool gerenteDaBeta: !!(editando && editando.contasDeGerente > 0)

    function novo() {
        chave = Api.novaChave()
        mostrarFicha = true
        editando = null
        nome.texto = ""
        comissao.texto = ""
        ativo.checked = true
        senha.texto = ""
        senha2.texto = ""
        virarGerente.checked = false
        senhaGerente.texto = ""
        limparErros()
        nome.focar()
    }

    function editar(u) {
        chave = Api.novaChave()
        mostrarFicha = true
        editando = u
        nome.texto = u.nome
        comissao.texto = u.comissao
        ativo.checked = u.ativo
        senha.texto = ""
        senha2.texto = ""
        virarGerente.checked = false
        senhaGerente.texto = ""
        limparErros()
        nome.focar()
    }

    function limparErros() {
        nome.erro = ""
        senha.erro = ""
        senha2.erro = ""
        comissao.erro = ""
        senhaGerente.erro = ""
    }

    function salvar() {
        limparErros()
        janela.chamarGerente("usuario_salvar", {
            id: editando ? editando.id : "",
            nome: nome.texto,
            ativo: ativo.checked,
            senha: senha.texto,
            senha2: senha2.texto,
            comissao: comissao.texto,
            // 010 (T009, P0): virar gerente (sem marcar, o papel não muda).
            gerente: virarGerente.checked ? true : undefined,
            senha_gerente: virarGerente.checked ? senhaGerente.texto : ""
        }, r => {
            if (r.ok) {
                janela.avisar(editando ? "Usuário alterado." : "Usuário criado.", "ok")
                carregar()
                janela.atualizarEstado()
                const salvo = usuarios.find(u => u.id === r.dados.id)
                if (salvo)
                    editar(salvo)
                if (Tema.estreito)
                    mostrarFicha = false
            } else {
                const campos = { nome: nome, senha: senha, senha2: senha2, comissao: comissao, senha_gerente: senhaGerente }
                const alvo = campos[r.campo]
                if (alvo) {
                    alvo.erro = r.erro
                    alvo.focar()
                } else {
                    janela.avisar(r.erro, "erro")
                }
            }
        }, chave)
    }

    function quando(iso) {
        if (!iso)
            return "nunca entrou"
        return "último acesso " + Qt.formatDateTime(new Date(iso), "dd/MM/yyyy 'às' HH:mm")
    }

    Shortcut {
        sequence: "F2"
        // B3 da revisão R6: no modo "só Sair" não há ficha para gravar.
        enabled: tela.StackView.status === StackView.Active && !tela.soSair
        onActivated: tela.salvar()
    }

    Linha {
        anchors.fill: parent
        anchors.margins: Tema.margem
        anchors.topMargin: Tema.margem - 12
        spacing: 22

        ColumnLayout {
            visible: !Tema.estreito || !tela.mostrarFicha
            spacing: 14
            Layout.fillWidth: true
            Layout.fillHeight: true

            Cabecalho {
                sensivel: true
                titulo: "Usuários"
                subtitulo: tela.soSair ? "Para trocar de pessoa no caixa, toque em Sair."
                                       : "Todos acessam todas as funções. Cada um entra com o próprio nome e senha."
                Layout.fillWidth: true
                // T084 (texto O): na tela larga o formulário de criação fica sempre à direita e o botão era
                // redundante; na estreita, o formulário não fica à vista e o botão é a entrada para ele.
                Botao {
                    visible: Tema.estreito && !tela.soSair
                    text: "Novo usuário"
                    icone: "mais"
                    onClicked: tela.novo()
                }
                // R1 / D-AUD-3 (decisão do proprietário, 25/11/2026): "Sair" encerra a sessão de
                // quem está usando e volta à entrada, sem fechar o Rustinho: outra pessoa assume
                // o caixa com o próprio usuário (cada venda fica no nome de quem fez).
                Botao {
                    objectName: "botaoSairDaConta"
                    text: "Sair"
                    icone: "sair"
                    tipo: "discreto"
                    onClicked: janela.trocarUsuario()
                }
            }

            // Decisão 1: só o "Sair"; mexer nos usuários continua com a senha do gerente.
            Nota {
                visible: tela.soSair
                text: "Para mexer nos usuários (criar, mudar senha, desativar), é preciso a senha do gerente."
                Layout.fillWidth: true
            }
            Botao {
                visible: tela.soSair
                objectName: "botaoUsuariosComGerente"
                text: "Mexer nos usuários (senha do gerente)"
                tipo: "secundario"
                onClicked: tela.janela.comGerente("usuarios", () => {
                    tela.soSair = false
                    tela.carregar()
                })
            }
            // No modo "só Sair", o resto da coluna fica vazio (o conteúdo fica no alto, não no meio).
            Item {
                visible: tela.soSair
                Layout.fillHeight: true
            }
            ListView {
                id: lista
                visible: !tela.soSair
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 6
                model: tela.usuarios
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                delegate: Rectangle {
                    id: linha
                    required property var modelData
                    required property int index
                    readonly property bool aberto: tela.editando && tela.editando.id === modelData.id
                    width: lista.width
                    height: 76
                    radius: Tema.raio
                    // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                    readonly property bool par: (index + 1) % 2 === 0
                    color: aberto ? Tema.atual : Tema.faixa(linha.par)
                    palette.window: Tema.superficie(color)
                    opacity: modelData.ativo ? 1 : 0.6

                    Text {
                        x: 16
                        y: -2
                        text: linha.modelData.nome.charAt(0).toUpperCase()
                        textFormat: Text.PlainText
                        font.family: Tema.titulo
                        font.italic: true
                        font.weight: Font.DemiBold
                        font.pixelSize: 56
                        color: linha.aberto ? Tema.tintaAtual : Tema.douradoDaFaixa(linha.par)
                    }
                    ColumnLayout {
                        anchors.left: parent.left
                        anchors.leftMargin: 70
                        anchors.right: parent.right
                        anchors.rightMargin: 20
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 0
                        RowLayout {
                            spacing: 8
                            Layout.fillWidth: true
                            Text {
                                text: linha.modelData.nome + (linha.modelData.voce ? "  (você)" : "") + (linha.modelData.ativo ? "" : "  · desativado")
                                textFormat: Text.PlainText
                                color: linha.aberto ? Tema.tintaAtual : Tema.tintaDaFaixa(linha.par)
                                font.family: Tema.titulo
                                font.weight: Font.Bold
                                font.pixelSize: 24
                                elide: Text.ElideRight
                                Layout.minimumWidth: 0
                                Layout.fillWidth: true
                            }
                            // DP-27 (0.9.19-dev.1): marca clara de gerente na lista de Usuários.
                            Chip {
                                visible: linha.modelData.gerente === true
                                texto: "Gerente"
                                color: linha.aberto ? Tema.chipAtual : Tema.verde
                                corTexto: linha.aberto ? Tema.tintaAtual : Tema.verdeEscuro
                            }
                        }
                        Text {
                            text: tela.quando(linha.modelData.ultimoAcesso) + (linha.modelData.senhaFraca ? "  ·  senha curta" : "")
                                  + (linha.modelData.contasDeGerente > 1 ? "  ·  duas contas de gerente" : "")
                            textFormat: Text.PlainText
                            color: linha.aberto ? Tema.claroSuave(0.75) : Tema.tintaSuaveDaFaixa(linha.par)
                            font.family: Tema.serifa
                            font.italic: true
                            font.pixelSize: 14
                            Layout.fillWidth: true
                        }
                    }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: tela.editar(linha.modelData) }
                }
            }
        }

        // Revisão 31, M5: a ficha rola quando não cabe (com "Tornar gerente" marcado, o "Salvar" passava da borda).
        ScrollView {
            id: rolagemDaFicha
            objectName: "rolagemDaFicha"
            visible: !tela.soSair && (!Tema.estreito || tela.mostrarFicha)
            Layout.preferredWidth: 400
            Layout.fillHeight: true
            Layout.alignment: Qt.AlignTop
            Layout.topMargin: Tema.estreito ? 0 : 92
            contentWidth: availableWidth
            clip: true
        Faixa {
            width: rolagemDaFicha.availableWidth
            titulo: tela.editando ? "Alterar usuário" : "Novo usuário"
            color: Tema.pergaminho
            Campo {
                id: nome
                rotulo: "Nome"
                dica: "Como aparece na tela de entrada"
                maximo: 40
                Layout.fillWidth: true
                onConfirmado: senha.focar()
            }
            Campo {
                id: comissao
                sensivel: true
                rotulo: "Comissão nas vendas"
                dica: "Sem comissão"
                sufixo: "%"
                numerico: true
                maximo: 6
                Layout.preferredWidth: 200
                onConfirmado: senha.focar()
            }
            Marcar {
                id: ativo
                objectName: "usuarioAtivo"
                text: "Ativo (pode entrar no Rustinho)"
                // 010 (T018; desenho A §8.2 e §8.4, B-8): um gerente da Beta (com conta) não é desativado pelo cadastro.
                enabled: !tela.gerenteDaBeta
                // O Marcar não muda de cara quando travado: esmaecido, não parece clicável.
                opacity: enabled ? 1 : 0.5
            }
            Nota {
                objectName: "notaGerenteTravado"
                visible: tela.gerenteDaBeta
                text: tela.editando && tela.editando.voce
                      ? "Para sair da loja, use 'Sair da loja' em Minha conta."
                      : "Um gerente não desativa outro gerente. Cada gerente sai da loja pela própria conta."
                Layout.fillWidth: true
            }
            // 010 (T018; desenho A §8.2, R10b): mais de uma conta de gerente na mesma pessoa (só num ataque).
            Nota {
                objectName: "notaDuasContas"
                visible: !!(tela.editando && tela.editando.contasDeGerente > 1)
                text: "Há duas contas de gerente para esta pessoa. Se uma delas não foi criada por ela, avise os outros gerentes."
                Layout.fillWidth: true
            }
            // 010 (T009, P0; T005 P5, G8): tornar a pessoa gerente. Numa loja da Beta, isso cria a conta de gerente
            // dela: a senha de gerente dela vai nos campos de senha abaixo, e um gerente confirma com a senha dele.
            Marcar {
                id: virarGerente
                objectName: "virarGerente"
                // Revisão 31, B-16 e B-17: só para o gerente na tela; ao desmarcar, a senha digitada sai.
                // `janela` (ApplicationWindow.window) é nula enquanto a tela não está numa janela, ao ser criada ou
                // ao sair (o TypeError do A12 do telas_seta_esc).
                visible: !!(janela && janela.estado && janela.estado.usuario && janela.estado.usuario.gerente)
                         && !(tela.editando && tela.editando.gerente)
                text: "Tornar gerente"
                // Parecer 77, B-8: um gerente fica sempre ativo (o núcleo recusa um gerente inativo): ao marcar, o
                // "Ativo" é marcado junto.
                onCheckedChanged: {
                    if (checked)
                        ativo.checked = true
                    else
                        senhaGerente.texto = ""
                }
            }
            Nota {
                visible: virarGerente.checked
                text: "A pessoa cria aqui a senha de gerente dela. Para confirmar, você digita a sua senha de gerente "
                      + "no último campo."
                Layout.fillWidth: true
            }
            // 010 (T018; B-8): a senha de um gerente da Beta não se troca pelo cadastro (o núcleo recusa). Os campos
            // saem, e a nota diz onde trocar: a própria, em "Minha senha"; a de outro gerente, só ele.
            Nota {
                objectName: "notaSenhaDoGerente"
                visible: tela.gerenteDaBeta
                text: tela.editando && tela.editando.voce
                      ? "Para trocar a sua senha, use 'Minha senha' em Configurações, na aba Loja."
                      : "A senha de um gerente só ele mesmo troca. Se ele esqueceu, ele usa o código de recuperação."
                Layout.fillWidth: true
            }
            Rotulo {
                visible: !tela.gerenteDaBeta
                text: virarGerente.checked ? "Senha de gerente dela"
                      : tela.editando ? "Trocar a senha (deixe em branco para manter)" : "Senha"
                wrapMode: Text.WordWrap
                elide: Text.ElideNone
                Layout.fillWidth: true
                Layout.topMargin: 6
            }
            Campo {
                id: senha
                visible: !tela.gerenteDaBeta
                senha: true
                // M-28 (010, T013): o mínimo de gerente é 4, como o de operador.
                dica: virarGerente.checked ? "Senha de gerente (pelo menos 4 caracteres)"
                      : tela.editando
                      ? (tela.editando.gerente ? "Nova senha (pelo menos 4 caracteres)" : "Nova senha")
                      : "Pelo menos 4 caracteres"
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: senha2.focar()
            }
            Campo {
                id: senha2
                visible: !tela.gerenteDaBeta
                senha: true
                dica: "Repita a senha"
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: virarGerente.checked ? senhaGerente.focar() : tela.salvar()
            }
            Campo {
                id: senhaGerente
                objectName: "senhaDoGerenteQuePromove"
                visible: virarGerente.checked
                senha: true
                rotulo: "Senha de um gerente (para confirmar)"
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: tela.salvar()
            }
            Linha {
                spacing: 10
                Layout.fillWidth: true
                Layout.topMargin: 4
                Botao {
                    visible: !!tela.editando
                    text: "Novo"
                    tipo: "discreto"
                    icone: "mais"
                    onClicked: tela.novo()
                }
                Item { Layout.fillWidth: true }
                Botao {
                    text: "Salvar"
                    icone: "check"
                    atalho: "F2"
                    onClicked: tela.salvar()
                }
            }
        }
        }
    }

    Component.onCompleted: {
        if (!soSair)
            carregar()
        novo()
        mostrarFicha = false
    }
    StackView.onActivated: if ((!janela || !janela.retornandoDeF11) && !Tema.estreito) nome.focar()
}
