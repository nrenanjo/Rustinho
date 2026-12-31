import QtQuick

QtObject {
    // As cores de cada tema, pelo nome da função (024, 01 §2.1). Os nomes de antes saem todos daqui de baixo.
    readonly property var modos: _comApelidos({
        dely: {
            fundo: "#EDE8EF", fundoAlto: "#F9E6F0", fundoBaixo: "#E4D8F0",
            cartao: "#FDFDFD", janelinhaFim: "#F7F1FB",
            destaqueInicio: "#EAD9F1", destaqueFim: "#E2D0ED", destaqueNaLinha: "#E5D2EB",
            cartaoEscolhaSobre: "#DFC1EB",
            atualSobre: "#930776", atualBaixo: "#7A0662",
            zebra: "#F4EBF6", selecao: "#EED7F1", circulo: "#F0E4F6",
            cabecalhoInicio: "#EAD7F0", cabecalhoFim: "#E4D6F3",
            campo: "#FFFFFF", contornoCampo: "#886F90", contornoLeve: "#DFCDE6",
            secundario: "#FFFFFF", secundarioSobre: "#F5ECF9",
            tintaEscura: "#26142D", tintaClara: "#FFF5FF", tintaSuave: "#5F5068",
            acao: "#AB0988", acaoInicio: "#D21CAA", acaoFim: "#BB179E",
            sobreAcao: "#FFFFFF", acaoViva: "#D41CAC", foco: "#981170",
            erro: "#8F2749", atencao: "#6C4B0C", certo: "#285C43", info: "#52427C",
            buscaFundo: "#3C3643", buscaFundoFim: "#3C3643", buscaContorno: "#E15DC8",
            iconeBusca: "#FFF5FF", dicaBusca: "#E6D6EB",
            estrela: "#C93FB0", nomeSaudacao: "#CE1EAA",
            chipFeito: "#E7F6EF", chipNovas: "#F2E5F8", chipEscolhas: "#FFF3DA",
            barraFeito: "#4F9B82", barraNovas: "#DB66C1", barraEscolhas: "#E4B558",
            trilho: "#E1D1EC",
            selo: _selosDeDia("#F0E4F6", "#5A3A66")
        },
        "dely-noite": {
            fundo: "#160C24", fundoAlto: "#23113A", fundoBaixo: "#1B1030",
            cartao: "#3E2851", janelinhaFim: "#352246",
            destaqueInicio: "#5A3F6E", destaqueFim: "#4B3566", destaqueNaLinha: "#5A3F6E",
            cartaoEscolhaSobre: "#4A3464",
            atualSobre: "#FFC0F6", atualBaixo: "#FFE0FB",
            zebra: "#2F1D43", selecao: "#5A3463", circulo: "#523A66",
            cabecalhoInicio: "#523A66", cabecalhoFim: "#4A3563",
            campo: "#21152D", contornoCampo: "#AF91BB", contornoLeve: "#6E5482",
            secundario: "#4A3260", secundarioSobre: "#523A66",
            tintaEscura: "#26142D", tintaClara: "#FFF5FF", tintaSuave: "#D8C2E5",
            acao: "#F2A7ED", acaoInicio: "#F6B9F1", acaoFim: "#E796E1",
            sobreAcao: "#26142D", acaoViva: "#EE5FD6", foco: "#FFA7EA",
            erro: "#FFAFBD", atencao: "#F9CB7D", certo: "#A7DEB4", info: "#CBBFFF",
            buscaFundo: "#100A18", buscaFundoFim: "#100A18", buscaContorno: "#EE5FD6",
            iconeBusca: "#FFF5FF", dicaBusca: "#D8C2E5",
            estrela: "#D99BD4", nomeSaudacao: "#F2A7ED",
            chipFeito: "#193E36", chipNovas: "#472654", chipEscolhas: "#49331D",
            barraFeito: "#6DC7A6", barraNovas: "#EC91DC", barraEscolhas: "#F0BF66",
            trilho: "#574064",
            selo: _selosDeNoite("#523A66", "#FFF5FF", "#4C2234")
        },
        cerejeira: {
            fundo: "#FBE8EA", fundoAlto: "#FBDCE3", fundoBaixo: "#F1DFF1",
            cartao: "#FFFEFE", janelinhaFim: "#FFF5F4",
            destaqueInicio: "#F8D8E3", destaqueFim: "#EFD5EA", destaqueNaLinha: "#EDCEDC",
            cartaoEscolhaSobre: "#F5B8CC",
            atualSobre: "#A0064C", atualBaixo: "#860540",
            zebra: "#F8E7EB", selecao: "#F6D9E6", circulo: "#FFE3EC",
            cabecalhoInicio: "#F3D6E2", cabecalhoFim: "#EDD6EC",
            campo: "#FFFCFA", contornoCampo: "#9A6B81", contornoLeve: "#EFCBD8",
            secundario: "#FFFEFE", secundarioSobre: "#FFF0F4",
            tintaEscura: "#311529", tintaClara: "#FFF5F8", tintaSuave: "#6B4A5C",
            acao: "#BD075A", acaoInicio: "#E0106A", acaoFim: "#CC0457",
            sobreAcao: "#FFFFFF", acaoViva: "#F81E7C", foco: "#A7125C",
            erro: "#8C274A", atencao: "#6A470C", certo: "#2D5C39", info: "#553E78",
            buscaFundo: "#5B1B3C", buscaFundoFim: "#47102D", buscaContorno: "#FF689E",
            iconeBusca: "#FFF2F6", dicaBusca: "#F5D6E1",
            estrela: "#B9749F", nomeSaudacao: "#CF065B",
            chipFeito: "#E7F6EF", chipNovas: "#FFE4EE", chipEscolhas: "#FFF3DA",
            barraFeito: "#4F9B82", barraNovas: "#F56296", barraEscolhas: "#E4B558",
            trilho: "#F3CEDC",
            selo: _selosDeDia("#FFE3EC", "#7A2A4A")
        },
        "cerejeira-noite": {
            fundo: "#151427", fundoAlto: "#241630", fundoBaixo: "#1B1A38",
            cartao: "#4C2230", janelinhaFim: "#411D28",
            destaqueInicio: "#743441", destaqueFim: "#642C39", destaqueNaLinha: "#743441",
            cartaoEscolhaSobre: "#632A37",
            atualSobre: "#FFCBDF", atualBaixo: "#FFE9F1",
            zebra: "#3C1B25", selecao: "#70293E", circulo: "#68303E",
            cabecalhoInicio: "#68303E", cabecalhoFim: "#642D3B",
            campo: "#30161E", contornoCampo: "#B995A0", contornoLeve: "#84505D",
            secundario: "#5C2836", secundarioSobre: "#68303E",
            tintaEscura: "#311529", tintaClara: "#FFF5F8", tintaSuave: "#EAC9D1",
            acao: "#FFAECD", acaoInicio: "#FFBDD6", acaoFim: "#F79BC0",
            sobreAcao: "#311529", acaoViva: "#FF5C9E", foco: "#F8BF83",
            erro: "#FFABB9", atencao: "#FBCE86", certo: "#AEE0B4", info: "#CEC3FA",
            buscaFundo: "#110F20", buscaFundoFim: "#110F20", buscaContorno: "#FF5C9E",
            iconeBusca: "#FFF2F6", dicaBusca: "#E6C9E4",
            estrela: "#E59AB8", nomeSaudacao: "#FFAECD",
            chipFeito: "#1A3D38", chipNovas: "#50243F", chipEscolhas: "#49331D",
            barraFeito: "#6DC7A6", barraNovas: "#FA8DB6", barraEscolhas: "#F0BF66",
            trilho: "#604055",
            selo: _selosDeNoite("#68303E", "#FFF5F8", "#6C2939")
        }
    })

    // Selos e avisos de cor (01 §2.3). O neutro varia por tema e, à noite, o fundo de perigo suave também.
    function _selosDeDia(fundo, texto) {
        return {certo: {fundo: "#E3F5EE", texto: "#184735"}, atencao: {fundo: "#FDF3DA", texto: "#6C4B0C"},
                erro: {fundo: "#FFE6EA", texto: "#8F2749"}, perigo: {fundo: "#FCE9ED", texto: "#8F2749"},
                neutro: {fundo: fundo, texto: texto}}
    }
    function _selosDeNoite(fundo, texto, fundoPerigo) {
        return {certo: {fundo: "#1E3A2E", texto: "#A7DEB4"}, atencao: {fundo: "#443318", texto: "#F9CB7D"},
                erro: {fundo: "#4C2234", texto: "#FFB5C1"}, perigo: {fundo: fundoPerigo, texto: "#FFB5C1"},
                neutro: {fundo: fundo, texto: texto}}
    }

    // O olho (01 §2.5), igual de dia e de noite. alto, meio e baixo: o degradê da pílula; sobre*: com o mouse em cima.
    readonly property var olhos: ({
        dely: {
            fechado: {alto: "#7C339E", meio: "#52217A", baixo: "#4A1974",
                      sobreAlto: "#8A3DAE", sobreMeio: "#5C2786", sobreBaixo: "#542080",
                      fio: "#C860EB", desenho: "#DAB0FC", risco: "#FECFFD", brilhoDoRisco: "#80E85EF1"},
            aberto: {alto: "#BF80EC", meio: "#B97BE8", baixo: "#AE6DE1",
                     sobreAlto: "#C68BF0", sobreMeio: "#C285EE", sobreBaixo: "#B676E6",
                     fio: "#F4D2FF", desenho: "#4D1582", pupila: "#4D1582", luz: "#F0C8F8"}
        },
        cerejeira: {
            fechado: {alto: "#C1175D", meio: "#8C1343", baixo: "#4F1128",
                      sobreAlto: "#CC2A6D", sobreMeio: "#9B1D50", sobreBaixo: "#5E1A34",
                      fio: "#DD1364", desenho: "#FDCED9", risco: "#FDCED9", brilhoDoRisco: "#DD1364"},
            aberto: {alto: "#FDCADB", meio: "#FBBFD3", baixo: "#F894B5",
                     sobreAlto: "#FED6E3", sobreMeio: "#FCCBDC", sobreBaixo: "#F9A3C0",
                     fio: "#FFE4EE", desenho: "#5D0F29", pupila: "#DF1F69", luz: "#FFE4EE"}
        }
    })

    // Nomes de antes da 024: ficam até ninguém mais usar (T170).
    function _comApelidos(temas) {
        for (const p of Object.values(temas)) {
            p.painel = p.cartao
            p.borda = p.contornoCampo
            p.cabecalho = p.cabecalhoInicio
            p.cartaoDestaque = p.destaqueInicio
            p.busca = p.buscaFundo
            p.pronto = p.certo
        }
        return temas
    }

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
