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
    property string nomePeca: ""
    property var rascunho: null
    readonly property var campos: visible && (quantidade.texto || motivo.texto)
        ? {qual: "ajuste", quantidade: quantidade.texto, motivo: motivo.texto, chave: chave} : null
    onCamposChanged: if (visible && rascunho) rascunho.mudouJanelinha()
    voltarUmPasso: () => !!rascunho && rascunho.sairDaJanelinha(ajuste)
    // O núcleo lê inclusive milhar e vírgula. Exibir a diferença nunca altera a contagem enviada.
    property bool recontagem: false
    readonly property var conta: {
        if (!visible || !quantidade.texto.trim()) return null
        if (quantidade.texto.trim().startsWith("-")) return {ok:false, erro:"A quantidade não pode ser negativa."}
        return Api.chamar("numero_somar", {tipo:"quantidade", somar:[quantidade.texto], subtrair:[estoqueAtual]})
    }
    readonly property string diferenca: conta?.ok ? conta.dados.texto : ""
    readonly property bool podeAjustar: diferenca !== "" && (diferenca !== "0" || recontagem)
    property string produtoId: ""
    property string estoqueAtual: "0"
    property string unidade: "UN"
    // FALHA-04: chave deste ajuste (nova a cada vez que a janela abre).
    property string chave: ""

    signal ajustado(var ficha)

    width: Math.min(Tema.medida.janelinha, Tema.largura - Tema.e3 * 2)


    function abrirCom(id, atual, unidadePeca, anterior) {
        chave = anterior?.chave || Api.novaChave()
        produtoId = id
        estoqueAtual = atual
        unidade = unidadePeca
        quantidade.texto = anterior?.quantidade || ""
        quantidade.erro = ""
        motivo.texto = anterior?.motivo || ""
        motivo.erro = ""
        open()
    }

    function confirmar() {
        // D-09: a senha do gerente vale para este ajuste, com estes números.
        ServicosDaTela.chamarGerente("estoque_ajustar",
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
        spacing: Tema.e4
        // Faltando altura (janela baixa, o vão dos avisos aberto), só o miolo rola: o botão fica sempre à vista.
        MioloDaJanelinha {
            espacoDoMiolo: Tema.e4
            campoAVista: true
            Nota {
                text: "O sistema mostra " + ajuste.estoqueAtual + " " + ajuste.unidade
                      + (ajuste.nomePeca ? " de " + ajuste.nomePeca : "") + ". Fica registrado quem ajustou e por quê."
                wrapMode: Text.Wrap
                font: Tema.letra.corpo
                Layout.fillWidth: true
            }
            Campo {
                id: quantidade
                rotulo: "Quantidade contada agora"
                sufixo: ajuste.unidade
                numerico: true
                maximo: 14
                Layout.fillWidth: true
                onConfirmado: motivo.focar()
            }
            Nota {
                objectName: "diferencaEstoque"
                visible: !!ajuste.conta
                text: !ajuste.conta ? "" : !ajuste.conta.ok ? ajuste.conta.erro
                    : ajuste.diferenca === "0" ? (ajuste.recontagem ? "O saldo confere. Confirme a recontagem dos caixas." : "O estoque não muda.")
                    : (ajuste.diferenca.startsWith("-") ? "Vai diminuir em " + ajuste.diferenca.slice(1)
                       : "Vai aumentar em " + ajuste.diferenca) + " " + ajuste.unidade + "."
                font: Tema.letra.corpo
                Layout.fillWidth: true
            }
            Campo {
                id: motivo
                corretor: "estoque_ajustar"
                valorEnviado: d => d.motivo
                rotulo: "Motivo"
                dica: "Ex.: contagem do mês"
                maximo: 120
                Layout.fillWidth: true
                onConfirmado: if (ajuste.podeAjustar) ajuste.confirmar()
            }
            Flow {
                spacing: Tema.e2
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
        }
        Linha {
            spacing: Tema.e2
            Layout.alignment: Qt.AlignRight
            Layout.topMargin: Tema.e1
            Botao {
                text: "Ajustar"
                enabled: ajuste.podeAjustar
                icone: "check"
                onClicked: ajuste.confirmar()
            }
        }
    }

    onOpened: quantidade.focar()
}
