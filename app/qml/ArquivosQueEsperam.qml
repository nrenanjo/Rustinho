import QtQuick
import QtQuick.Layouts
import rustinho

// Compras (023): os arquivos que esperam para ser importados, com o nome inteiro, e os que não estão mais no lugar.
// Fechar não muda nada: eles continuam esperando.
ConteudoDoAviso {
    id: espera
    property var nomes: []
    property var sumidos: []
    property bool faltaCnpj: false
    signal importarAgora()
    signal desistir()

    readonly property int quantos: nomes.length + sumidos.length
    titulo: "Arquivos que esperam"
    botoes: nomes.length > 0
            ? [{ nome: "Importar agora", tipo: "principal", fazer: () => espera.importarAgora() },
               { nome: "Desistir", tipo: "perigoSuave", fica: true, fazer: () => espera.desistir() }]
            : [{ nome: "Tirar da lista", tipo: "secundario", fica: true, fazer: () => espera.desistir() }]
    onQuantosChanged: if (quantos === 0) terminou()
    lista: quadro

    Nota {
        text: espera.nomes.length === 0
              ? "Não encontrei estes arquivos na pasta de origem. Coloque-os de volta para importar."
              : espera.faltaCnpj
                ? "Eles entram assim que a loja tiver o CNPJ. Se você clicar em “Importar agora”, eu levo você até lá."
                : "Nada entrou ainda. Quando quiser, é só importar."
        font: Tema.letra.corpo
        Layout.fillWidth: true
    }
    ListaDoConteudo {
        id: quadro
        listaDoQuadro.objectName: "listaArquivosQueEsperam"
        listaDoQuadro.soParaLer: true
        listaDoQuadro.Accessible.name: "Arquivos que esperam para ser importados"
        modeloDoQuadro: espera.nomes.map(n => ({ nome: n, sumiu: false }))
                                      .concat(espera.sumidos.map(n => ({ nome: n, sumiu: true })))
        linhaDoQuadro: LinhaBase {
            id: arquivo
            required property int index
            required property var modelData
            objectName: "arquivoQueEspera" + index
            ordemDaLinha: index
            nomeDaLinha: modelData.nome + (modelData.sumiu ? ", não está mais no lugar" : "")
            ColumnLayout {
                spacing: Tema.e1
                Layout.fillWidth: true
                Text {
                    text: arquivo.modelData.nome
                    textFormat: Text.PlainText
                    font: arquivo.letraDoNome
                    color: arquivo.corDoNome
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
                Text {
                    visible: arquivo.modelData.sumiu
                    text: "Não está mais no lugar."
                    font: Tema.letra.apoio
                    color: arquivo.corDoApoio
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
            }
        }
    }
}
