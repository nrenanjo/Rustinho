import QtQuick

QtObject {
    readonly property var modos: ({
        dely: {
            fundo: "#F2E9F6", painel: "#FFFFFF", campo: "#FFFFFF",
            cartao: "#FDFDFD", cartaoDestaque: "#E5D2EB",
            zebra: "#F4EBF6", cabecalho: "#EAD7F0", selecao: "#EED7F1",
            busca: "#3F2748", iconeBusca: "#FFF5FF", dicaBusca: "#E6D6EB",
            acao: "#97117D", borda: "#79577F", foco: "#981170",
            erro: "#8F2749", atencao: "#6C4B0C", pronto: "#285C43", info: "#52427C",
            tintaEscura: "#26142D", tintaClara: "#FFF5FF"
        },
        "dely-noite": {
            fundo: "#160C24", painel: "#261738", campo: "#21152D",
            cartao: "#3E2851", cartaoDestaque: "#503A62",
            zebra: "#2A1A3D", cabecalho: "#38234B", selecao: "#482A52",
            busca: "#100A18", iconeBusca: "#FFF5FF", dicaBusca: "#D8C2E5",
            acao: "#F2A7ED", borda: "#B08ABA", foco: "#FFA7EA",
            erro: "#FFAFBD", atencao: "#F9CB7D", pronto: "#A7DEB4", info: "#CBBFFF",
            tintaEscura: "#26142D", tintaClara: "#FFF5FF"
        },
        cerejeira: {
            fundo: "#FFF1EF", painel: "#FFFAF7", campo: "#FFFCFA",
            cartao: "#FFFEFE", cartaoDestaque: "#EDCEDC",
            zebra: "#F8E7EB", cabecalho: "#F3D6E2", selecao: "#F6D9E6",
            busca: "#491C37", iconeBusca: "#FFF2F6", dicaBusca: "#F5D6E1",
            acao: "#A7125C", borda: "#87506A", foco: "#A7125C",
            erro: "#8C274A", atencao: "#6A470C", pronto: "#2D5C39", info: "#553E78",
            tintaEscura: "#311529", tintaClara: "#FFF5F8"
        },
        "cerejeira-noite": {
            fundo: "#151427", painel: "#211D35", campo: "#1B192D",
            cartao: "#392942", cartaoDestaque: "#503D57",
            zebra: "#2B223C", cabecalho: "#392942", selecao: "#482D48",
            busca: "#110F20", iconeBusca: "#FFF2F6", dicaBusca: "#E6C9E4",
            acao: "#FFAECD", borda: "#BF91AC", foco: "#F8BF83",
            erro: "#FFABB9", atencao: "#FBCE86", pronto: "#AEE0B4", info: "#CEC3FA",
            tintaEscura: "#311529", tintaClara: "#FFF5F8"
        }
    })

    function _linear(c) {
        return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4)
    }

    function luminancia(cor) {
        const c = typeof cor === "string" ? Qt.lighter(cor, 1) : cor
        return 0.2126 * _linear(c.r) + 0.7152 * _linear(c.g) + 0.0722 * _linear(c.b)
    }

    function comporSobre(cor, fundo) {
        const c = typeof cor === "string" ? Qt.lighter(cor, 1) : cor
        const f = typeof fundo === "string" ? Qt.lighter(fundo, 1) : fundo
        if (c.a === 1)
            return c
        const restante = 1 - c.a
        return Qt.rgba(c.r * c.a + f.r * restante,
                       c.g * c.a + f.g * restante,
                       c.b * c.a + f.b * restante, 1)
    }

    function contraste(a, b) {
        const x = luminancia(a) + 0.05
        const y = luminancia(b) + 0.05
        return Math.max(x, y) / Math.min(x, y)
    }

    function tintaNo(modo, superficie, preferida) {
        const p = modos[modo]
        if (preferida !== undefined && contraste(comporSobre(preferida, superficie), superficie) >= 4.5)
            return preferida
        const escura = contraste(p.tintaEscura, superficie)
        const clara = contraste(p.tintaClara, superficie)
        if (Math.max(escura, clara) >= 4.5)
            return escura >= clara ? p.tintaEscura : p.tintaClara
        return luminancia(superficie) >= 0.179 ? "#000000" : "#FFFFFF"
    }
}
