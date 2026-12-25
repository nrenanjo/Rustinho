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
    // 017 (T011): a janelinha da saída leva aqui para cadastrar quem vai cuidar da loja, ou para definir a senha de alguém.
    property bool comecarNovo: false
    property string pessoaParaAbrir: ""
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
        // 010 (T021, P2; desenho A §5.5): quantos gerentes quem está na tela ainda pode criar (null fora da Beta).
        const q = Api.chamar("gerentes_que_posso_criar")
        podeCriar = q.ok ? q.dados.quantos : null
        // Parecer 81, B-3b: com 0, o porquê e o que fazer vêm do núcleo (sem mudanças, passar permissões não resolve).
        motivoSemCriar = q.ok && q.dados.motivo ? q.dados.motivo : ""
        // T021 (P4, R10i): criar um gerente também gasta uma mudança da conta; antes da última, a ficha avisa.
        const m = Api.chamar("p4_mudancas_restantes")
        mudancasRestantes = m.ok && typeof m.dados.restantes === "number" ? m.dados.restantes : -1
    }

    property var podeCriar: null
    property string motivoSemCriar: ""
    property int mudancasRestantes: -1
    // Quem está na tela é gerente, e a pessoa aberta ainda não é: dá para torná-la gerente.
    readonly property bool cabeTornarGerente: !!(janela && janela.estado && janela.estado.usuario
                                                 && janela.estado.usuario.gerente)
                                              && !(editando && editando.gerente) && !saiu

    // FALHA-04: chave do salvar (nova ao começar um usuário novo ou editar um).
    property string chave: Api.novaChave()
    // 010 (T018): a pessoa em edição é um gerente da Beta (tem conta de gerente): "Ativo" fica travado.
    readonly property bool gerenteDaBeta: !!(editando && editando.contasDeGerente > 0)
    // 017 (N-1): quem saiu da loja (por vontade, ou por falta de uso) volta com um cadastro novo: neste, o núcleo recusa
    // ativar, tornar gerente e dar senha.
    readonly property bool saiu: !!(editando && editando.saiuDaLoja)
    readonly property bool semCamposDeSenha: gerenteDaBeta || saiu

    property bool rolarAteConfirmacao: false
    Timer {
        id: fimDaRolagem
        interval: 800
        onTriggered: tela.rolarAteConfirmacao = false
    }
    // Parecer 81, B-4: rola a ficha até o campo ficar inteiro à vista (o Enter e o "Tornar gerente" levam a um campo
    // que pode estar abaixo da parte visível).
    function mostrarNaFicha(item) {
        const f = rolagemDaFicha.contentItem
        if (!item || !f || f.contentY === undefined)
            return
        const p = item.mapToItem(f.contentItem, 0, 0)
        if (p.y + item.height > f.contentY + f.height)
            f.contentY = Math.max(0, Math.min(p.y + item.height + 8 - f.height, f.contentHeight - f.height))
        else if (p.y < f.contentY)
            f.contentY = Math.max(0, p.y - 8)
    }

    // Quem anda pelo teclado (o Tab, ou o Enter que passa ao campo seguinte) pode chegar a um campo fora da parte
    // visível da ficha (janela baixa): a ficha rola até o campo inteiro (com o rótulo dele).
    Connections {
        target: tela.Window.window
        function onActiveFocusItemChanged() {
            const coluna = senha.parent
            let item = tela.Window.window ? tela.Window.window.activeFocusItem : null
            while (item && item.parent !== coluna)
                item = item.parent
            if (item)
                tela.mostrarNaFicha(item)
        }
    }

    // Parecer 83, B-N2: volta a ficha ao começo (o "Novo" e a escolha de outro usuário levam ao nome, no topo).
    function topoDaFicha() {
        const f = rolagemDaFicha.contentItem
        if (f && f.contentY !== undefined)
            f.contentY = 0
    }

    function novo() {
        chave = Api.novaChave()
        mostrarFicha = true
        editando = null
        // Parecer 83, B-N2: a ficha nova começa do topo, sem rolagem pendente.
        rolarAteConfirmacao = false
        topoDaFicha()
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
        rolarAteConfirmacao = false
        topoDaFicha()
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

    readonly property var daLoja: ServicosDaTela.estado
    // `criarESair`: a pessoa já viu que a saída dela passa a valer com este gerente.
    function salvar(criarESair) {
        if (virarGerente.checked && daLoja.saidaEsperando && criarESair !== true) {
            // 017 (desenho v2 §2.1; V14-B6).
            ServicosDaTela.confirmarComManter("Criar este gerente?", "Sua saída vai valer quando este gerente for criado.",
                                              "Criar e sair", () => tela.salvar(true), "perigo", "Cancelar")
            return
        }
        limparErros()
        // T023 (parecer 116, M-4): "Tornar gerente" cria a conta de gerente (o cadeado leva alguns segundos): a gravação
        // roda fora da linha da janela, com a espera na tela.
        janela.chamarGerenteDemorado("usuario_salvar", {
            id: editando ? editando.id : "",
            nome: nome.texto,
            ativo: ativo.checked,
            senha: senha.texto,
            senha2: senha2.texto,
            comissao: comissao.texto,
            // 010 (T009, P0): virar gerente (sem marcar, o papel não muda).
            gerente: virarGerente.checked ? true : undefined,
            senha_gerente: virarGerente.checked ? senhaGerente.texto : ""
        }, "Salvando…", r => {
            if (r.ok) {
                janela.avisar(editando ? "Usuário alterado." : "Usuário criado.", "ok")
                carregar()
                janela.atualizarEstado()
                // 017: a saída que esperava valeu. Quem saiu da loja já está voltando para a entrada, com o motivo; quem
                // deixou de ser gerente continua, no Início.
                const eu = daLoja.usuario
                if (criarESair === true && !(eu && eu.gerente)) {
                    if (eu && ServicosDaTela.trocarPara("TelaInicio"))
                        ServicosDaTela.avisar("Pronto: a loja tem outro gerente, e agora você é operador.", "ok")
                    return
                }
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
        // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
        anchors.bottomMargin: 0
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
            // 010 (T021, P6; desenho A §9.4, B-23, doc 23 R7): a loja sem gerente não tem remédio na Beta; a tela
            // previne recomendando um segundo gerente enquanto a loja tem um só (com conta de gerente).
            Nota {
                objectName: "notaSegundoGerente"
                visible: !tela.soSair && tela.usuarios.filter(u => u.contasDeGerente > 0).length === 1
                text: "Recomendado: ter pelo menos dois gerentes. Com um só, se ele não puder mais entrar, ninguém "
                      + "aprova computadores nem cria gerentes nesta loja."
                Layout.fillWidth: true
            }
            ListView {
                ArrastoLista {}
                id: lista
                objectName: "listaDeUsuarios"
                // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
                footer: FolgaDoFim { objectName: "fimDeListaDeUsuarios" }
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
                                // 017 (A-5): quem saiu da loja já vem do núcleo com "(saiu)" no nome.
                                text: (linha.modelData.nomeNaLista || linha.modelData.nome) + (linha.modelData.voce ? "  (você)" : "")
                                      + (linha.modelData.ativo || linha.modelData.saiuDaLoja ? "" : "  · desativado")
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
                                  + (linha.modelData.semSenha ? "  ·  ainda sem senha" : "")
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
                    PressaoLinha { id: pressaoLinha1 }
                    TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) tela.editar(linha.modelData) } }
                }
            }
        }

        // Revisão 31, M5: a ficha rola quando não cabe (com "Tornar gerente" marcado, o "Salvar" passava da borda).
        // Parecer 81, B-4: o "Novo" e o "Salvar" ficam no pé, fora da parte que rola: sempre à vista, e a parte que
        // rola só cresce até o tamanho da ficha (o pé fica logo abaixo dela, não no fim da janela).
        ColumnLayout {
            id: colunaDaFicha
            visible: !tela.soSair && (!Tema.estreito || tela.mostrarFicha)
            // Um layout dentro de outro estica por padrão: sem isto a ficha dividia a largura com a lista.
            Layout.fillWidth: false
            Layout.preferredWidth: 400
            Layout.fillHeight: true
            Layout.alignment: Qt.AlignTop
            Layout.topMargin: Tema.estreito ? 0 : 92
            spacing: 6
        ScrollView {
            ArrastoLista {}
            id: rolagemDaFicha
            objectName: "rolagemDaFicha"
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.maximumHeight: contentHeight
            contentWidth: availableWidth
            clip: true
            // Os campos do "Tornar gerente" entram no layout depois da marca: a ficha rola quando ela cresce.
            onContentHeightChanged: if (tela.rolarAteConfirmacao) tela.mostrarNaFicha(senhaGerente)
            onHeightChanged: if (tela.rolarAteConfirmacao) tela.mostrarNaFicha(senhaGerente)
        Faixa {
            width: rolagemDaFicha.availableWidth
            titulo: tela.editando ? "Alterar usuário" : "Novo usuário"
            Campo {
                id: nome
                corretor: "usuario_salvar"
                valorEnviado: d => d.nome
                rotulo: "Nome"
                dica: "Como aparece na tela de entrada"
                maximo: 40
                Layout.fillWidth: true
                // T023 (parecer 116, B-2): no gerente da Beta os campos de senha não aparecem; o Enter segue para a
                // comissão, e dela salva.
                onConfirmado: tela.semCamposDeSenha ? comissao.focar() : senha.focar()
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
                onConfirmado: {
                    if (tela.semCamposDeSenha)
                        tela.salvar()
                    else
                        senha.focar()
                }
            }
            Marcar {
                id: ativo
                objectName: "usuarioAtivo"
                text: "Ativo (pode entrar no Rustinho)"
                // 010 (T018; desenho A §8.2 e §8.4, B-8): um gerente da Beta (com conta) não é desativado pelo cadastro.
                enabled: !tela.gerenteDaBeta
                visible: !tela.saiu
            }
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                objectName: "notaSaiuDaLoja"
                visible: tela.saiu
                text: "Esta pessoa saiu da loja. Para ela voltar, crie um usuário novo."
                Layout.fillWidth: true
            }
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                objectName: "notaSemSenha"
                visible: !!(tela.editando && tela.editando.semSenha)
                text: "Esta pessoa ainda não tem senha. Crie a senha dela aqui embaixo."
                Layout.fillWidth: true
            }
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                objectName: "notaGerenteTravado"
                visible: tela.gerenteDaBeta
                text: tela.editando && tela.editando.voce
                      ? "Para deixar de ser gerente ou sair da loja, use 'Minha conta' em Configurações, na aba Loja."
                      : "Um gerente não desativa outro gerente."
                Layout.fillWidth: true
            }
            // 010 (T018; desenho A §8.2, R10b): mais de uma conta de gerente na mesma pessoa (só num ataque).
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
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
                // T021 (P2): sem mais gerentes para criar, a opção some, e a nota abaixo diz o que fazer.
                visible: tela.cabeTornarGerente && tela.podeCriar !== 0
                text: "Tornar gerente"
                // Parecer 77, B-8: um gerente fica sempre ativo (o núcleo recusa um gerente inativo): ao marcar, o
                // "Ativo" é marcado junto.
                onCheckedChanged: {
                    if (checked) {
                        ativo.checked = true
                        // Parecer 81, B-4: os campos novos aparecem abaixo; a ficha rola até o último deles (agora e
                        // quando o layout crescer, por um instante).
                        tela.rolarAteConfirmacao = true
                        fimDaRolagem.restart()
                        Qt.callLater(tela.mostrarNaFicha, senhaGerente)
                    } else {
                        tela.rolarAteConfirmacao = false
                        senhaGerente.texto = ""
                    }
                }
            }
            // 010 (T021, P2; desenho A §5.5, PD1): quantos gerentes ainda dá para criar. Com 0, o texto do núcleo
            // com o porquê (`acao::pode_criar`: sem vagas, sem mudanças ou a loja no limite de contas).
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso { visible: tela.podeCriar === 0 }
                objectName: "notaPodeCriar"
                visible: tela.cabeTornarGerente && typeof tela.podeCriar === "number"
                text: tela.podeCriar === 0
                      ? (tela.motivoSemCriar || "Você não pode criar mais gerentes agora.")
                      : tela.podeCriar === 1 ? "Você ainda pode criar 1 gerente."
                                             : "Você ainda pode criar " + tela.podeCriar + " gerentes."
                Layout.fillWidth: true
            }
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                objectName: "notaUltimaMudanca"
                visible: virarGerente.checked && tela.mudancasRestantes === 1
                text: "Esta é a última mudança desta conta. Depois dela, não dará mais para trocar a senha nem criar gerentes com ela, mas a conta continua entrando normalmente."
                Layout.fillWidth: true
            }
            Nota {
                visible: virarGerente.checked
                // T021 (parecer 40, B-6): a recomendação da senha de gerente, como na boas-vindas e em "Minha senha".
                // Curta: a ficha é estreita, e uma nota longa empurra os campos para fora da vista.
                text: "A pessoa cria aqui a senha de gerente dela (recomendamos uma frase curta). Para confirmar, "
                      + "você digita a sua senha de gerente no último campo."
                Layout.fillWidth: true
            }
            // 010 (T018; B-8): a senha de um gerente da Beta não se troca pelo cadastro (o núcleo recusa). Os campos
            // saem, e a nota diz onde trocar: a própria, em "Minha senha"; a de outro gerente, só ele.
            Nota {
                objectName: "notaSenhaDoGerente"
                visible: tela.gerenteDaBeta
                text: tela.editando && tela.editando.voce
                      ? "Para trocar a sua senha, use 'Minha senha' em Configurações, na aba Loja."
                      // T023 (§3.1; pareceres 110 A-2, 113 M-1 e 117 M-5): o código de recuperação só restaura a cópia
                      // de segurança; nesta versão, ninguém troca a senha esquecida de um gerente. Não prometer.
                      : "A senha de um gerente só ele mesmo troca, em 'Minha senha'."
                Layout.fillWidth: true
            }
            Rotulo {
                visible: !tela.semCamposDeSenha
                text: virarGerente.checked ? "Senha de gerente dela"
                      : tela.editando ? "Trocar a senha (deixe em branco para manter)" : "Senha"
                wrapMode: Text.WordWrap
                elide: Text.ElideNone
                Layout.fillWidth: true
                Layout.topMargin: 6
            }
            Campo {
                id: senha
                visible: !tela.semCamposDeSenha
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
                objectName: "repitaASenha"
                visible: !tela.semCamposDeSenha
                senha: true
                dica: "Repita a senha"
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: {
                    if (!virarGerente.checked) {
                        tela.salvar()
                        return
                    }
                    senhaGerente.focar()
                    tela.mostrarNaFicha(senhaGerente)
                }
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
                // Parecer 83, B-N1: o campo ganha lugar no layout depois da marca; a rolagem segue o lugar dele (com a
                // ficha já no limite da janela, a altura dela não muda e só a posição do campo avisa).
                onYChanged: if (tela.rolarAteConfirmacao) tela.mostrarNaFicha(senhaGerente)
                onHeightChanged: if (tela.rolarAteConfirmacao) tela.mostrarNaFicha(senhaGerente)
            }
        }
        }
        SuperficieCartao {
            objectName: "peDaFicha"
            Layout.fillWidth: true
            // 016 T011 (revisão 16): o cartão termina Tema.margem antes da borda, como as listas.
            Layout.bottomMargin: Tema.margem
            radius: Tema.raio
            implicitHeight: barraDaFicha.implicitHeight + 24
            Linha {
                id: barraDaFicha
                x: Tema.estreito ? 16 : 22
                y: 12
                width: parent.width - 2 * x
                spacing: 10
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
        Item { Layout.fillHeight: true }
        }
    }

    Component.onCompleted: {
        if (!soSair)
            carregar()
        novo()
        mostrarFicha = comecarNovo
        const pessoa = pessoaParaAbrir !== "" ? usuarios.find(u => u.id === pessoaParaAbrir) : undefined
        if (pessoa) {
            editar(pessoa)
            // O que falta nela é a senha.
            if (pessoa.semSenha)
                Qt.callLater(senha.focar)
        }
    }
    StackView.onActivated: if ((!janela || !janela.retornandoDeF11) && !Tema.estreito) nome.focar()
}
