pragma ComponentBehavior: Bound
import QtQuick

// T022 (016, D16, T5-1; contrato_telas §9): o QR do código de recuperação, desenhado da matriz que o núcleo devolve
// (uma lista de linhas de '0' e '1', com a zona quieta de 4 módulos). Só retângulos: sem Image, sem endereço e sem
// "data:", para a imagem do segredo não passar por nenhum cache nem arquivo. O fundo é claro e os módulos são
// escuros em todos os temas (o leitor de QR precisa do contraste certo; o QR invertido muitos leitores não leem).
// Cada módulo tem a mesma largura inteira de pixels (sem meio pixel e sem suavização), centrado no quadrado.
// O despejo dos testes não desce dentro dele (segredoNoDespejo): diz só que o QR existe e o tamanho.
Rectangle {
    id: qr
    property var matriz: []
    property real tamanho: 176
    property bool segredoNoDespejo: true
    readonly property int modulos: matriz && matriz.length ? matriz.length : 0
    readonly property int passo: modulos > 0 ? Math.max(1, Math.floor(tamanho / modulos)) : 1
    // As posições dos módulos escuros (linha × módulos + coluna).
    readonly property var escuros: {
        const lista = []
        for (let y = 0; y < modulos; y++) {
            const linha = String(matriz[y])
            for (let x = 0; x < linha.length && x < modulos; x++)
                if (linha.charAt(x) === "1")
                    lista.push(y * modulos + x)
        }
        return lista
    }
    implicitWidth: tamanho
    implicitHeight: tamanho
    width: tamanho
    height: tamanho
    color: "#ffffff"
    smooth: false
    antialiasing: false
    Accessible.role: Accessible.Graphic
    Accessible.name: "QR com o mesmo código de recuperação"

    Item {
        x: Math.floor((qr.width - qr.passo * qr.modulos) / 2)
        y: Math.floor((qr.height - qr.passo * qr.modulos) / 2)
        width: qr.passo * qr.modulos
        height: width
        Repeater {
            model: qr.escuros
            delegate: Rectangle {
                required property int modelData
                // O nome existe para o despejo: se um dia ele descer aqui dentro, cada módulo vira uma linha GEO: e a
                // conferência (T-20, M-T022a) reprova.
                objectName: "moduloDoQr"
                x: (modelData % qr.modulos) * qr.passo
                y: Math.floor(modelData / qr.modulos) * qr.passo
                width: qr.passo
                height: qr.passo
                color: "#000000"
                smooth: false
                antialiasing: false
            }
        }
    }
}
