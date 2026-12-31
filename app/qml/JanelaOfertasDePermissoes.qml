import QtQuick
import QtQuick.Layouts
import rustinho

// 017 (T011; desenho v2 §1.1, S9): as permissões de criar gerentes que outro gerente deixou para quem acabou de entrar. Uma
// oferta por vez, a maior primeiro. "Aceitar" pede a senha; "Agora não", a seta e o Esc não gastam nada, e a oferta volta na
// próxima entrada.
Painel {
    id: janelaOfertas
    objectName: "janelaOfertas"
    property var ofertas: []
    readonly property var oferta: ofertas.length > 0 ? ofertas[0] : null
    property bool pedindoSenha: false
    property bool enviando: false
    property string erroGeral: ""
    property string chave: ""

    function quantas(n) {
        return n === 1 ? "1 permissão de criar gerentes" : n + " permissões de criar gerentes"
    }

    titulo: "Permissões para você"
    width: Math.min(Tema.medida.janelinhaSenha, Tema.largura - 24)
    voltarUmPasso: () => enviando
    onClosed: {
        if (enviando)
            Api.esperarNaJanela("vagas_aceitar", espera.texto)
        senha.texto = ""
    }

    function abrir(lista) {
        feitoNela = false
        mostrar(lista)
        if (oferta && !opened)
            open()
        aceitar.forceActiveFocus()
    }
    function mostrar(lista) {
        ofertas = lista
        pedindoSenha = false
        erroGeral = ""
        senha.texto = ""
        senha.erro = ""
        chave = Api.novaChave()
    }
    // A próxima oferta, ou o fim.
    function proxima() {
        const resto = ofertas.slice(1)
        if (resto.length === 0) {
            close()
            return
        }
        mostrar(resto)
        aceitar.forceActiveFocus()
    }
    function confirmar() {
        if (enviando || !oferta)
            return
        if (!pedindoSenha) {
            pedindoSenha = true
            senha.focar()
            return
        }
        if (senha.texto === "") {
            senha.erro = "Digite a sua senha de gerente."
            senha.focar()
            return
        }
        erroGeral = ""
        senha.erro = ""
        enviando = true
        Api.gravarDemorado("vagas_aceitar", { de: oferta.de, senha: senha.texto }, espera.texto, r => {
            enviando = false
            if (r.ok) {
                feitoNela = true
                ServicosDaTela.avisar("Pronto: você recebeu " + quantas(r.dados.quantas) + ".", "ok")
                if (opened)
                    proxima()
                return
            }
            if (!opened || r.campo === "sessao") {
                if (opened)
                    close()
                else
                    ServicosDaTela.avisar(r.erro, "erro")
                return
            }
            senha.texto = ""
            if (r.campo === "senha")
                senha.erro = r.erro
            else
                erroGeral = r.erro
            senha.focar()
        }, chave, true)
    }

    contentItem: ColumnLayout {
        spacing: 18
        MioloDaJanelinha {
            enabled: !janelaOfertas.enviando
            Text {
                objectName: "textoDaOferta"
                text: janelaOfertas.oferta ? (janelaOfertas.oferta.nome || "Outro gerente") + " quer deixar para você "
                                             + janelaOfertas.quantas(janelaOfertas.oferta.quantas) + "." : ""
                textFormat: Text.PlainText
                color: Tema.tintaNo(palette.window)
                font: Tema.letra.corpo
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Campo {
                id: senha
                objectName: "senhaDeQuemAceita"
                visible: janelaOfertas.pedindoSenha
                rotulo: "Sua senha de gerente"
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: janelaOfertas.confirmar()
            }
        }
        TextoErro {
            objectName: "erroDaOferta"
            text: janelaOfertas.erroGeral
        }
        Progresso {
            id: espera
            objectName: "esperaDaOferta"
            visible: janelaOfertas.enviando
            texto: "Conferindo a senha… pode levar alguns segundos."
            Layout.fillWidth: true
        }
        Flow {
            visible: !janelaOfertas.enviando
            spacing: 10
            layoutDirection: Qt.RightToLeft
            Layout.fillWidth: true
            Botao {
                id: aceitar
                objectName: "aceitarOferta"
                text: "Aceitar"
                icone: "check"
                width: Math.min(implicitWidth, parent.width)
                onClicked: janelaOfertas.confirmar()
            }
            Botao {
                objectName: "agoraNao"
                text: "Agora não"
                tipo: "secundario"
                width: Math.min(implicitWidth, parent.width)
                onClicked: janelaOfertas.proxima()
            }
        }
    }
}
