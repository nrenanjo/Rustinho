import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Templates as T
import QtQuick.Layouts
import rustinho

// Janela para acertar o estoque com a quantidade contada na prateleira.
Painel {
    id: ajuste
    // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
    titulo: "Ajustar estoque"
    tamanhoTitulo: 32
    property string produtoId: ""
    property string estoqueAtual: "0"
    property string unidade: "UN"
    // FALHA-04: chave deste ajuste (nova a cada vez que a janela abre).
    property string chave: ""

    signal ajustado(var ficha)

    width: Math.min(520, Tema.largura - 24)


    function abrirCom(id, atual, unidadePeca) {
        chave = Api.novaChave()
        produtoId = id
        estoqueAtual = atual
        unidade = unidadePeca
        quantidade.texto = ""
        quantidade.erro = ""
        motivo.texto = ""
        motivo.erro = ""
        open()
    }

    function confirmar() {
        // D-09: a senha do gerente vale para este ajuste, com estes números.
        ApplicationWindow.window.chamarGerente("estoque_ajustar",
                { produtoId: produtoId, quantidade: quantidade.texto, motivo: motivo.texto }, r => ajuste.depoisDeAjustar(r), chave)
    }
    function depoisDeAjustar(r) {
        if (r.ok) {
            close()
            ajustado(r.dados)
        } else if (r.campo === "motivo") {
            motivo.erro = r.erro
            motivo.focar()
        } else {
            quantidade.erro = r.erro
            quantidade.focar()
        }
    }

    contentItem: ColumnLayout {
        spacing: 16
        Nota {
            text: "O sistema mostra " + ajuste.estoqueAtual + " " + ajuste.unidade + ". Digite quanto tem na prateleira agora; fica registrado quem ajustou e por quê."
            font.pixelSize: 16
            Layout.fillWidth: true
        }
        Campo {
            id: quantidade
            rotulo: "Quantidade contada agora"
            sufixo: ajuste.unidade
            numerico: true
            maximo: 14
            tamanhoFonte: 20
            altura: 46
            Layout.preferredWidth: 220
            onConfirmado: motivo.focar()
        }
        Campo {
            id: motivo
            corretor: "estoque_ajustar"
            valorEnviado: d => d.motivo
            rotulo: "Motivo"
            dica: "Ex.: contagem do mês"
            maximo: 120
            Layout.fillWidth: true
            onConfirmado: ajuste.confirmar()
        }
        Flow {
            spacing: 8
            Layout.fillWidth: true
            Repeater {
                model: ["Contagem", "Avaria ou perda", "Correção de cadastro", "Devolução ao fornecedor"]
                delegate: Botao {
                    required property string modelData
                    text: modelData
                    tipo: "secundario"
                    pequeno: true
                    onClicked: {
                        motivo.texto = modelData
                        motivo.erro = ""
                        motivo.focar()
                    }
                }
            }
        }
        Linha {
            spacing: 10
            Layout.alignment: Qt.AlignRight
            Layout.topMargin: 6
            Botao {
                text: "Ajustar"
                icone: "check"
                onClicked: ajuste.confirmar()
            }
        }
    }

    onOpened: quantidade.focar()
}
