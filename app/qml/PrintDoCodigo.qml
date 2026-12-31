import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import QtCore
import rustinho

// T024 (016, D17, D18, D31): o "Print" do código de recuperação.
// - O diálogo de salvar do sistema abre ANTES de qualquer desenho; o cartão só é desenhado e gravado depois da
//   escolha (a ponte faz as duas coisas de uma vez). Cancelar não grava nada, não avisa e não fecha a janelinha.
// - Sugestão: a pasta Imagens e o nome `Rustinho-<AAAA-MM-DD>.png` (sem a loja e sem a palavra "código").
// - O destino passa pelos avisos (D31): a pasta das cópias recusa e o diálogo abre de novo; nuvem ou rede pergunta,
//   com "Escolher outro lugar" (principal) e "Salvar aqui mesmo assim".
// - R2.8: a gravação roda fora da linha da janela. Enquanto isso a janelinha "Salvando a imagem…" fica à vista e segura
//   os cliques (o "Anotei" fecharia o código antes de se saber se a imagem saiu); a resposta chega no sinal `salvou`.
// - Os dados do cartão ficam aqui só até o fim da escolha (salvou, cancelou, deu erro ou a janelinha fechou).
// - No build de teste, a opção dos destinos de teste responde no lugar do diálogo (S-13); no programa da loja a
//   ponte devolve sempre "" e o diálogo de verdade abre.
Item {
    id: printDoCodigo
    visible: false

    property string dados: ""
    property string nome: "Rustinho.png"
    // Revisão 36, R1: o despejo dos testes diz se o diálogo de salvar está aberto (o P7 confere no programa da loja).
    readonly property bool dialogoAberto: dialogoSalvar.visible
    // O pedido que está gravando (0 = nenhum) e o endereço dele, para a pergunta da nuvem.
    property int pedido: 0
    property string enderecoDoPedido: ""

    readonly property string fraseDasCopias: "Esta é a pasta das cópias de segurança. Guardar o código junto delas "
                                             + "tira a proteção das cópias. Escolha outro lugar."
    readonly property string fraseDaNuvem: "Esta pasta é copiada para a internet (ou para outro computador). Quem "
                                           + "entrar lá vê o código."
    readonly property string fraseSalvo: "Imagem salva. Leve este arquivo para fora deste computador."

    // `dadosDoCartao`: o JSON {codigo, matriz, loja, computador, geradoEm}.
    function comecar(dadosDoCartao, geradoEm) {
        if (pedido !== 0)
            return
        dados = dadosDoCartao
        nome = Sistema.nome_do_print(geradoEm)
        escolher()
    }

    function limpar() {
        dados = ""
        if (typeof Sistema.esquecer_destino_cartao === "function")
            Sistema.esquecer_destino_cartao()
    }

    // O aviso do gravador ainda precisa chegar pelo número do pedido.
    // Depois do sinal de publicação, só o resultado final informa se gravou.
    function encerrarSessao() {
        limpar()
        enderecoDoPedido = ""
        if (dialogoSalvar.visible)
            dialogoSalvar.close()
        if (pedido !== 0) {
            Sistema.desistir_cartao(pedido)
            salvandoImagem.close()
        }
    }

    function escolher() {
        if (dados === "")
            return
        if (typeof Sistema.esquecer_destino_cartao === "function")
            Sistema.esquecer_destino_cartao()
        const teste = Sistema.destino_de_teste_do_print()
        if (teste === "cancelar") {
            limpar()
            return
        }
        if (teste !== "") {
            salvar(teste, false)
            return
        }
        const imagens = StandardPaths.standardLocations(StandardPaths.PicturesLocation)
        const pasta = imagens.length > 0 ? imagens[0] : StandardPaths.standardLocations(StandardPaths.HomeLocation)[0]
        dialogoSalvar.currentFolder = pasta
        dialogoSalvar.selectedFile = pasta + "/" + nome
        dialogoSalvar.open()
    }

    // `chegou`: a resposta de um "salvando", que veio pelo sinal; sem ela, pede a gravação.
    function salvar(endereco, mesmoAssim, chegou) {
        if (!chegou && (dados === "" || pedido !== 0))
            return
        let r
        try {
            r = chegou || JSON.parse(Sistema.salvar_cartao_do_codigo(endereco, dados, mesmoAssim))
        } catch (e) {
            r = { situacao: "erro", erro: "Não deu para montar a imagem. O código continua na tela: anote no papel." }
        }
        if (r.situacao === "salvando") {
            enderecoDoPedido = endereco
            pedido = r.pedido
            salvandoImagem.open()
        } else if (r.situacao === "salvo") {
            limpar()
            ServicosDaTela.avisar(fraseSalvo, "ok")
        } else if (r.situacao === "copias") {
            ServicosDaTela.avisar(fraseDasCopias, "erro")
            escolher()
        } else if (r.situacao === "outro_lugar") {
            // Revisão 32, achado 5 (contrato §9 "Depois"): não gravou aí; avisa e o diálogo abre de novo.
            ServicosDaTela.avisar(r.erro, "erro")
            escolher()
        } else if (r.situacao === "substituir") {
            if (dados === "") {
                limpar()
                return
            }
            ServicosDaTela.confirmarComOutro("Substituir o arquivo?",
                                     "Já existe um arquivo com esse nome na pasta escolhida. Se substituir, o arquivo anterior será perdido.",
                                     "Substituir", () => salvar(endereco, true), "Escolher outro lugar",
                                     () => escolher(), () => limpar())
        } else if (r.situacao === "nuvem") {
            // A janelinha do código fechou durante a conferência: não há mais o que gravar.
            if (dados === "")
                return
            ServicosDaTela.confirmarComOutro("Salvar nesta pasta?", fraseDaNuvem, "Salvar aqui mesmo assim",
                                     () => salvar(endereco, true), "Escolher outro lugar", () => escolher(),
                                     () => limpar())
        } else {
            limpar()
            ServicosDaTela.avisar(r.erro || "Não deu para montar a imagem. O código continua na tela: anote no papel.", "erro")
        }
    }

    Connections {
        target: Sistema
        function onSalvou(numero, resposta) {
            if (numero !== printDoCodigo.pedido)
                return
            const endereco = printDoCodigo.enderecoDoPedido
            printDoCodigo.enderecoDoPedido = ""
            printDoCodigo.pedido = 0
            salvandoImagem.close()
            printDoCodigo.salvar(endereco, false, JSON.parse(resposta))
        }
    }

    // Como a espera das funções demoradas (Main.qml), por cima da janelinha do código. Ela e o véu aparecem aos poucos:
    // num disco rápido nem chegam a piscar.
    Painel {
        id: salvandoImagem
        soInforma: true
        objectName: "salvandoImagem"
        comSeta: false
        closePolicy: Popup.NoAutoClose
        width: Math.min(460, Tema.largura - 40)
        titulo: "Salvando a imagem…"
        tamanhoTitulo: 26
        enter: Transition {
            NumberAnimation {
                property: "opacity"
                from: 0
                to: 1
                duration: Tema.duracaoEsmaecer(220)
                easing.type: Easing.InQuad
            }
        }
        // O véu do Painel, com a entrada devagar. Os toques na tela de trás já param no véu da janelinha do código.
        Overlay.modal: Rectangle {
            color: salvandoImagem.noVao ? "transparent" : Tema.veu
            Behavior on opacity {
                NumberAnimation {
                    duration: Tema.duracaoEsmaecer(220)
                    easing.type: Easing.InQuad
                }
            }
        }
        contentItem: ColumnLayout {
            spacing: 12
            Nota {
                text: "Num pen drive ou numa pasta de rede pode demorar um pouco. Não feche o Rustinho até terminar."
                Layout.fillWidth: true
            }
            // A barra andando mostra que o Rustinho não parou (o tempo que falta não é conhecido).
            Rectangle {
                implicitHeight: 8
                radius: 4
                color: Tema.sombraNo(0.1, palette.window)
                clip: true
                Layout.fillWidth: true
                Rectangle {
                    id: faixaSalvando
                    width: parent.width * (Tema.movimentoReduzido ? 0.45 : 0.32)
                    x: Tema.movimentoReduzido ? (parent.width - width) / 2 : 0
                    height: parent.height
                    radius: 4
                    color: Tema.azulEscuroNo(palette.window)
                    NumberAnimation on x {
                        running: salvandoImagem.visible && !Tema.movimentoReduzido
                        loops: Animation.Infinite
                        from: -faixaSalvando.width
                        to: faixaSalvando.parent.width
                        duration: 1300
                    }
                }
            }
        }
    }

    FileDialog {
        id: dialogoSalvar
        objectName: "dialogoSalvarPrint"
        title: "Salvar a imagem"
        fileMode: FileDialog.SaveFile
        // A ponte só pede a confirmação com o arquivo já identificado.
        options: FileDialog.DontConfirmOverwrite
        defaultSuffix: "png"
        nameFilters: ["Imagem PNG (*.png)"]
        onAccepted: printDoCodigo.salvar(selectedFile.toString(), false)
        onRejected: printDoCodigo.limpar()
    }
}
