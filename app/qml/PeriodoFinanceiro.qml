import QtQuick

// Os dois períodos mensais são comuns. O atalho curto pertence à seção.
QtObject {
    objectName: "periodoFinanceiro"
    required property Item inicio
    required property Item fim
    required property string atalho
    property string periodo: "mes"
    signal aplicado()

    function datas(p, hoje) {
        const h = hoje || new Date()
        const f = d => Qt.formatDate(d, "dd/MM/yyyy")
        const ano = h.getFullYear(), mes = h.getMonth(), dia = h.getDate()
        if (p === "mes")
            return [f(new Date(ano, mes, 1)), f(h)]
        if (p === "passado")
            return [f(new Date(ano, mes - 1, 1)), f(new Date(ano, mes, 0))]
        if (p === atalho && p === "semana")
            return [f(new Date(ano, mes, dia - 6)), f(h)]
        if (p === atalho && p === "quinzena")
            return [f(new Date(ano, mes, dia <= 15 ? 1 : 16)), f(h)]
        return [inicio.texto, fim.texto]
    }

    function usar(p) {
        periodo = p
        const faixa = datas(p)
        inicio.texto = faixa[0]
        fim.texto = faixa[1]
        aplicado()
    }
}
