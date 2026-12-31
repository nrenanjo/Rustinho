import QtQuick
import rustinho

// T038. Só oferecer o desfazer quando for possível dizer o que vai voltar.
QtObject {
    function textoDesfazerLote(itens, varios) {
        const criadas = itens.filter(i => i.acao === "criar").length
        const ligacoes = itens.filter(i => i.acao === "ligar").length
        const descartes = itens.filter(i => i.acao === "descartar").length
        const partes = []
        if (criadas > 0)
            partes.push((criadas === 1 ? "1 peça criada será " : criadas + " peças criadas serão ")
                        + (varios ? (criadas === 1 ? "desativada (ela já pode estar em outro caixa)"
                                                   : "desativadas (elas já podem estar em outro caixa)")
                                  : (criadas === 1 ? "apagada" : "apagadas")))
        if (ligacoes > 0)
            partes.push(ligacoes === 1 ? "1 ligação volta a ser como era" : ligacoes + " ligações voltam a ser como eram")
        partes.push(itens.length === 1 ? "o item volta para as pendências" : "os " + itens.length + " itens voltam para as pendências")
        let texto = partes.length === 1 ? partes[0]
                  : partes.slice(0, -1).join(", ") + " e " + partes[partes.length - 1]
        texto = texto.charAt(0).toUpperCase() + texto.slice(1) + "."
        if (descartes > 0)
            texto += " Você poderá decidir de novo sobre os itens descartados."
        return texto
    }

    function pedir(lote, depois) {
        const r = Api.chamar("xml_lote_itens", { lote: lote, preverDesfazer: true })
        const previa = r.ok && r.dados
        if (!previa || !Array.isArray(previa.itens) || previa.itens.length === 0
                || typeof previa.desativarCriadas !== "boolean") {
            ServicosDaTela.avisar("Não foi possível conferir os itens do lote. Nada foi alterado. Tente de novo.", "erro")
            return
        }
        const pedido = { lote: lote, desativarCriadas: previa.desativarCriadas }
        const texto = textoDesfazerLote(previa.itens, previa.desativarCriadas)
        ServicosDaTela.confirmarComManter("Desfazer este lote?", texto, "Desfazer", () => {
            ServicosDaTela.chamarGerente("xml_lote_desfazer", pedido, depois, Api.novaChave())
        }, "perigo", "Manter")
    }
}
