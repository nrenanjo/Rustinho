import QtQuick
import rustinho

// Uma decisão por emitente, válida apenas para a leitura destes arquivos.
EscolherOpcao {
    id: painel
    property var grupos: []
    property var escolhas: ({})
    property int posicao: 0
    property var aoTerminar: null
    property string escolhido: ""
    readonly property var grupo: grupos[posicao] || {}
    readonly property var fichas: grupo.fichas || []

    titulo: "Qual é a ficha do fornecedor?"
    subtitulo: (grupo.nome || "") + (grupos.length > 1 ? " · " + (posicao + 1) + " de " + grupos.length : "")
               + "\n" + (fichas.some(f => f.ativo)
                            ? "Escolha uma ficha ativa. A compra e as parcelas ficarão na mesma ficha."
                            : "Não há ficha ativa. Volte e confira o cadastro do fornecedor.")
    indisponiveis: fichas.map(f => !f.ativo)
    function conferir(lista, anteriores, fim) {
        grupos = lista
        escolhas = Object.assign({}, anteriores || {})
        aoTerminar = fim
        posicao = 0
        mostrar()
    }
    function descricao(f) {
        const data = new Date(f.criadoEm)
        const quando = isNaN(data.getTime()) ? "" : Qt.formatDateTime(data, "dd/MM/yyyy 'às' HH:mm")
        return [f.nome, f.codigo, f.municipio, f.caixa, quando, f.ativo ? "" : "Inativa"]
                .filter(parte => !!parte).join(" · ")
    }
    function mostrar() {
        escolhido = ""
        const textos = fichas.map(f => descricao(f))
        abrir(textos.map((texto, i) => {
            const iguais = fichas.filter((f, j) => j !== i && textos[j] === texto)
            if (!iguais.length)
                return texto
            const id = fichas[i].id
            let n = 6
            while (n < id.length && iguais.some(f => f.id.slice(0, n) === id.slice(0, n)))
                n++
            return texto + " · Ficha " + id.slice(0, n)
        }), -1)
    }
    onEscolhida: i => {
        if (fichas[i]?.ativo)
            escolhido = fichas[i].id
    }
    onClosed: {
        if (!aoTerminar)
            return
        if (escolhido) {
            escolhas[grupo.documento] = escolhido
            if (posicao + 1 < grupos.length) {
                posicao++
                mostrar()
                return
            }
        }
        const fim = aoTerminar
        const resultado = escolhido ? escolhas : null
        aoTerminar = null
        grupos = []
        escolhas = {}
        fim(resultado)
    }
}
