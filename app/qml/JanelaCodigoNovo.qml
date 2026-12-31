import QtQuick
import QtQuick.Layouts
import rustinho

// 017 (T012; desenho v2 §4.1; decisão do proprietário de 22/12/2026): o gerente pede outro código para a própria conta, com a
// senha dele, e o de antes deixa de valer. Quem mostra o código, uma vez só, é a janelinha dele (Main).
Painel {
    id: codigoNovo
    objectName: "janelaCodigoNovo"
    signal gerado()

    property var previa: null
    property string mudou: ""
    Timer { id: segundoToque; interval: 500 }
    property bool enviando: false
    property string erroGeral: ""
    // Uma chave por abertura: o toque duplo e a nova tentativa são a mesma operação.
    property string chave: ""
    readonly property bool semMudancas: !!previa && !!previa.semMudancas

    titulo: "Gerar um código novo?"
    width: Math.min(Tema.medida.janelinha, Tema.largura - 24)
    voltarUmPasso: () => enviando
    onClosed: {
        if (enviando)
            Api.esperarNaJanela("codigo_de_recuperacao_gerar", espera.texto)
        senha.texto = ""
    }

    function abrir() {
        if (opened || enviando)
            return
        const r = Api.chamar("codigo_de_recuperacao_previa")
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        previa = r.dados
        mudou = ""
        segundoToque.stop()
        chave = Api.novaChave()
        erroGeral = ""
        senha.texto = ""
        senha.erro = ""
        open()
        if (semMudancas)
            focarNaSeta()
        else
            miolo.comecarEm(senha, focarNaSeta)
    }
    function gerar() {
        if (enviando || !opened || semMudancas || segundoToque.running)
            return
        erroGeral = ""
        senha.erro = ""
        if (senha.texto === "") {
            senha.erro = "Digite a sua senha de gerente."
            senha.focar()
            return
        }
        enviando = true
        const pedido = { senha: senha.texto, revisao: previa.revisao || "" }
        Api.gravarDemorado("codigo_de_recuperacao_gerar", pedido, espera.texto, r => {
            enviando = false
            if (r.ok && r.dados && r.dados.previa) {
                if (!opened)
                    return
                previa = r.dados.previa
                mudou = "A conta mudou. Confira de novo antes de continuar. "
                segundoToque.restart()
                focarNaSeta()
                miolo.contentY = 0
                return
            }
            if (r.ok && r.dados && r.dados.codigoPendente) {
                close()
                // Também com a janelinha já fechada pela troca de tela: o código existe, e só aparece uma vez.
                gerado()
                return
            }
            if (r.ok) {
                erroGeral = "Não deu para confirmar se o código foi gerado. Confira antes de tentar de novo."
                return
            }
            if (!opened || r.campo === "sessao") {
                if (opened)
                    close()
                else
                    ServicosDaTela.avisar(r.erro, "erro")
                return
            }
            if (r.campo === "senha") {
                senha.texto = ""
                senha.erro = r.erro
            } else {
                erroGeral = r.erro
            }
            senha.focar()
        }, chave, true)
    }

    // O aviso da última mudança aparece inteiro: ele, a senha e o botão.
    conteudoMinimo: ultima.visible ? 160 + 172 : 0
    contentItem: ColumnLayout {
        spacing: 18
        MioloDaJanelinha {
            id: miolo
            enabled: !codigoNovo.enviando
            campoAVista: true
            Text {
                objectName: "textoDoCodigoNovo"
                text: !codigoNovo.previa ? "" : codigoNovo.mudou + (codigoNovo.semMudancas ? codigoNovo.previa.semMudancas
                      : "O código aparece uma só vez. Anote ou salve a imagem. " + codigoNovo.previa.texto)
                textFormat: Text.PlainText
                color: Tema.tintaNo(palette.window)
                font: Tema.letra.corpo
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Campo {
                id: senha
                objectName: "senhaDoCodigoNovo"
                visible: !codigoNovo.semMudancas
                rotulo: "Sua senha de gerente"
                tituloInteiro: true
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: codigoNovo.gerar()
            }
        }
        Nota {
            id: ultima
            readonly property bool ehAviso: true
            ProtecaoAviso {}
            objectName: "ultimaMudancaDoCodigo"
            visible: text !== "" && !codigoNovo.semMudancas && !codigoNovo.enviando
            text: codigoNovo.previa && codigoNovo.previa.ultima ? codigoNovo.previa.ultima : ""
            Layout.fillWidth: true
            // Deixa espaço para o campo e a ação também na janela baixa.
            Layout.maximumHeight: Math.max(160, codigoNovo.alturaMaxima - codigoNovo.topPadding - codigoNovo.bottomPadding - 160)
            fontSizeMode: Text.Fit
            minimumPixelSize: 14
        }
        TextoErro {
            objectName: "erroDoCodigoNovo"
            text: codigoNovo.erroGeral
        }
        Progresso {
            id: espera
            objectName: "esperaDoCodigoNovo"
            visible: codigoNovo.enviando
            texto: "Conferindo a senha… pode levar alguns segundos."
            Layout.fillWidth: true
        }
        Botao {
            objectName: "confirmarCodigoNovo"
            visible: !codigoNovo.enviando && !codigoNovo.semMudancas
            enabled: !segundoToque.running
            text: "Gerar o código"
            Layout.alignment: Qt.AlignRight
            onClicked: codigoNovo.gerar()
        }
    }
}
