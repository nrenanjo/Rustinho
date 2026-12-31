import QtQuick
import QtQuick.Layouts
import rustinho

// Configurações → Laya (025): o que ele é e os disjuntores, sem a senha do gerente (pedidos do dono, 29/12/2026).
ColunasConfig {
    id: secao
    property var dados: null

    function receber(r) {
        if (!r.ok)
            ServicosDaTela.avisar(r.erro, "erro")
        // Na falha, a caixa volta a mostrar o que está valendo.
        dados = r.ok ? r.dados : dados ? Object.assign({}, dados) : null
    }
    function mudar(chave, valor) {
        const pedido = {}
        pedido[chave] = valor
        receber(Api.chamar("laya_salvar", pedido))
    }
    Component.onCompleted: receber(Api.chamar("laya_ler"))

    component Disjuntor: Marcar {
        required property string chave
        objectName: "laya_" + chave
        enabled: !!secao.dados
        checked: !!secao.dados && secao.dados[chave]
        Layout.fillWidth: true
        onClicked: secao.mudar(chave, checked)
    }

    Faixa {
        objectName: "escolhasLaya"
        titulo: "Laya"
        Layout.fillWidth: true
        Layout.preferredWidth: 2
        Layout.alignment: Qt.AlignTop
        Nota {
            objectName: "oQueEoLaya"
            text: "O Laya ajuda a achar a peça certa. Funciona neste computador, sem internet, e aprende com as escolhas feitas aqui. Você decide se aceita a sugestão."
            font: Tema.letra.corpo
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
        Disjuntor { chave: "buscas"; text: "Laya nas buscas de peças" }
        Disjuntor { chave: "assistente"; text: "Laya no assistente de XML" }
    }
    Faixa {
        objectName: "situacaoLaya"
        titulo: "Neste computador"
        Layout.fillWidth: true
        Layout.preferredWidth: 3
        Layout.alignment: Qt.AlignTop
        Disjuntor { chave: "seguir"; text: "Seguir o computador" }
        Nota {
            text: "Com “Seguir o computador” ligado, o Rustinho compara só as palavras se a leitura das descrições demorar. Desligue essa opção para o Laya ler as descrições mesmo se demorar."
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
        Nota {
            objectName: "comoOLayaEsta"
            visible: !!secao.dados && secao.dados.disponivel && (secao.dados.buscas || secao.dados.assistente)
            text: !visible ? ""
                : secao.dados.soPalavras ? "O arquivo do Laya não abriu. O Rustinho continua comparando as palavras."
                : !secao.dados.seguir ? "Ativo agora: o Laya lê sempre."
                : secao.dados.velocidade === "boa" ? "Ativo agora: este computador dá conta do Laya."
                : secao.dados.velocidade === "lenta" ? "Ativo agora: este computador está lento para o Laya. Quase sempre valem as palavras."
                : "Ativo agora: a velocidade será medida na próxima busca."
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
        Nota {
            objectName: "quantoOLayaAprendeu"
            text: !secao.dados ? "As opções do Laya não abriram. Volte a esta parte daqui a pouco."
                : !secao.dados.disponivel ? "O Laya não veio neste computador. O Rustinho funciona normalmente sem ele."
                : secao.dados.aprendidas === 0 ? "Ele ainda não aprendeu com nenhuma escolha neste computador."
                : secao.dados.aprendidas === 1 ? "Ele já aprendeu com 1 escolha."
                : "Ele já aprendeu com " + secao.dados.aprendidas + " escolhas."
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
    }
}
