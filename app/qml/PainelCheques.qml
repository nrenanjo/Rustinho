import QtQuick
import QtQuick.Layouts
import rustinho

// Dados dos cheques (na venda e no Receber): quantos, bom para, banco e
// número. Os seguintes vêm um mês depois do outro, com o número em sequência.
SuperficieCartao {
    id: painel
    property var calc: null          // o "cheques" que volta do cálculo
    signal mudou()

    function dados() {
        return { quantidade: parseInt(quantidade.texto) || 1, primeiroBomPara: bomPara.texto,
                 banco: banco.texto, numero: numero.texto, emitente: "" }
    }
    function retrato() {
        return {quantidade: quantidade.texto, primeiroBomPara: bomPara.texto,
                banco: banco.texto, numero: numero.texto, prazo: prazo}
    }
    function restaurar(est) {
        if (!est || typeof est !== "object")
            return
        quantidade.texto = String(est.quantidade ?? "1")
        bomPara.texto = est.primeiroBomPara ?? ""
        banco.texto = est.banco ?? ""
        numero.texto = est.numero ?? ""
    }
    function limpar() {
        quantidade.texto = "1"
        bomPara.texto = ""
        banco.texto = ""
        numero.texto = ""
    }
    function daqui30() {
        const d = new Date()
        d.setDate(d.getDate() + 30)
        return Qt.formatDate(d, "dd/MM/yyyy")
    }
    // A pílula acesa sai do que está nos campos, para nunca dizer um prazo diferente da data que vai ser gravada: com outra
    // data ou outra quantidade (digitadas, ou de um rascunho de outro dia), nenhuma fica acesa.
    readonly property string prazo: {
        void calc  // refaz a conta do dia a cada cálculo
        const n = dados().quantidade, data = bomPara.texto.trim()
        if (data === "")
            return n === 1 ? "vista" : ""
        return data === daqui30() && n <= 3 ? String(30 * n) : ""
    }
    function usarPrazo(id) {
        const n = { vista: 1, "30": 1, "60": 2, "90": 3 }[id]
        quantidade.texto = String(n)
        bomPara.texto = id === "vista" ? "" : daqui30()
        mudou()
    }

    visible: !!calc && calc.valor !== "0,00"
    radius: Tema.raioCartao
    implicitHeight: coluna.implicitHeight + 2 * Tema.e3

    ColumnLayout {
        id: coluna
        x: Tema.e3
        y: Tema.e3
        width: parent.width - 2 * x
        spacing: Tema.e2
        RowLayout {
            spacing: Tema.e2
            Layout.fillWidth: true
            Rotulo { text: "Cheque"; Layout.fillWidth: true }
            Pilulas {
                nome: "Prazo dos cheques"
                numeroPara: numero
                pequenas: true
                modelo: [{ id: "vista", nome: "À vista" }, { id: "30", nome: "30" }, { id: "60", nome: "30/60" }, { id: "90", nome: "30/60/90" }]
                atual: painel.prazo
                onEscolhido: id => painel.usarPrazo(id)
            }
        }
        Linha {
            spacing: Tema.e2
            Layout.fillWidth: true
            Campo {
                id: numero
                rotulo: "Nº do 1º cheque"
                maximo: 20
                Layout.fillWidth: true
                onEditado: painel.mudou()
            }
            Campo {
                id: banco
                corretor: "venda_concluir receber_baixar"
                valorEnviado: d => d.cheques.banco
                rotulo: "Banco"
                dica: "opcional"
                maximo: 40
                Layout.fillWidth: true
                onEditado: painel.mudou()
            }
            Campo {
                id: quantidade
                rotulo: "Cheques"
                sufixo: "×"
                numerico: true
                maximo: 2
                texto: "1"
                Layout.preferredWidth: Tema.medida.campo * 2
                onEditado: painel.mudou()
            }
            Campo {
                id: bomPara
                rotulo: "Bom para (1º)"
                dica: "hoje"
                maximo: 10
                Layout.preferredWidth: Tema.medida.campo * 3
                onEditado: painel.mudou()
            }
        }
        Flow {
            spacing: Tema.e3
            visible: !!painel.calc && painel.calc.cheques.length > 1
            Layout.fillWidth: true
            Repeater {
                model: painel.calc ? painel.calc.cheques : []
                delegate: Text {
                    required property var modelData
                    text: (modelData.numero ? "nº " + modelData.numero + "  " : "") + modelData.bomPara + "  R$ " + modelData.valor
                    textFormat: Text.PlainText
                    color: Tema.tinta
                    font.family: Tema.texto
                    font.pixelSize: Tema.letra.apoio.pixelSize
                }
            }
        }
        Text {
            readonly property bool ehAviso: true
            ProtecaoAviso {}
            visible: text !== ""
            text: painel.calc && painel.calc.erro && painel.calc.campo !== "chequeNumero" ? painel.calc.erro : ""
            textFormat: Text.PlainText
            color: Tema.vermelho
            font.family: Tema.texto
            font.weight: Font.DemiBold
            font.pixelSize: Tema.letra.apoio.pixelSize
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }
    }
}
