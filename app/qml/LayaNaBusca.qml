import QtQuick
import rustinho

// O Laya numa busca de peças (025). A lista da busca comum aparece na hora, como sempre. A ordem dele e as peças "Parecidas"
// chegam depois. Sem resposta ou desligado, a lista fica como está. Se o arquivo não abrir, ainda se comparam as palavras.
QtObject {
    id: laya
    readonly property string canal: "laya-" + Api.novaChave()
    // Quando a lista mudou de ordem na frente da pessoa.
    property real trocouEm: 0
    // A primeira linha também pode ter sido escolhida com as setas.
    property bool marcou: false
    function marcar(lista, indice) {
        if (lista.count > 0) {
            marcou = true
            lista.currentIndex = Math.max(0, Math.min(indice, lista.count - 1))
        }
    }

    // O mesmo, na lista que sabe andar pelas linhas (pula os títulos dos blocos).
    function andar(lista, passo) {
        if (lista.count > 0) {
            marcou = true
            lista.andarNaLista(passo)
        }
    }

    // `depois(r)`: r.ordem são os ids das primeiras peças da lista e, no fim, os das parecidas; r.parecidas, as que a busca
    // comum não achou. Vem até duas vezes: a comparação de palavras, na hora, e a leitura do Laya, quando ela ainda pode mudar a
    // ordem. Num computador lento, a segunda pode não vir.
    function pedir(texto, inativas, depois, semResposta) {
        marcou = false
        if (texto.trim() === "")
            return largar()
        perguntar({ texto: texto, inativas: inativas, rapido: true }, depois, semResposta)
    }
    function perguntar(dados, depois, semResposta) {
        Api.consultar(canal, "laya_buscar", dados, r => {
            if (!r.ok || !r.dados) {
                if (semResposta)
                    semResposta()
                return
            }
            // Só as acrescentadas pelo Laya. A ordem também inclui as peças da busca comum.
            const provisoria = !!(dados.rapido && r.dados.falta)
            depois({ordem: r.dados.ordem, parecidas: r.dados.parecidas.map(marcarSugestao), provisoria: provisoria})
            if (provisoria)
                perguntar({ texto: dados.texto, inativas: dados.inativas, rapido: false }, depois, semResposta)
        })
    }
    function marcarSugestao(p) {
        return Object.assign({}, p, {sugeridaPeloLaya: true})
    }
    // O item do XML (a pendência): as peças do cadastro que podem ser ele vêm na frente.
    function sugerir(pendencia, depois) {
        marcou = false
        Api.consultar(canal, "laya_sugerir", { id: pendencia },
                      r => depois({ ordem: [], parecidas: [], sugestoes: r.ok && r.dados ? r.dados.sugestoes.map(marcarSugestao) : [] }))
    }
    function largar() {
        Api.esquecer(canal)
    }

    // O Enter ou o toque logo depois da troca era para a linha que estava ali antes: não vale.
    function acabouDeTrocar() {
        return Date.now() - trocouEm < 700
    }

    // A lista na ordem dele: as sugestões na frente e as parecidas no fim. A mesma lista: não mudou nada.
    function arrumar(itens, r) {
        // O cadastro pode ter mudado desde a busca. Vale o código exato que a pessoa já vê.
        const exatas = itens.filter(p => p.codigoExato)
        const sugeridas = exatas.concat((r.sugestoes || []).filter(p => !exatas.some(e => e.id === p.id)))
        const daqui = {}
        for (const p of itens)
            daqui[p.id] = p
        const primeiras = r.ordem.filter(id => daqui[id] && !daqui[id].codigoExato)
        const naFrente = sugeridas.map(p => p.id).concat(primeiras)
        const nova = sugeridas.concat(primeiras.map(id => daqui[id]), itens.filter(p => !naFrente.includes(p.id)),
                                      r.parecidas.filter(p => !daqui[p.id]))
        if (nova.length === itens.length && nova.every((p, i) => p.id === itens[i].id))
            // A sugestão pode já estar na frente. Mostrar a marca sem bloquear o Enter.
            return nova.some((p, i) => p.sugeridaPeloLaya !== itens[i].sugeridaPeloLaya) ? nova : itens
        trocouEm = Date.now()
        return nova
    }

    // A pessoa procurou por este texto e escolheu esta peça.
    function aprender(texto, produtoId) {
        if (texto.trim() !== "")
            Api.chamar("laya_aprender", { texto: texto, produtoId: produtoId })
    }

    Component.onDestruction: largar()
}
