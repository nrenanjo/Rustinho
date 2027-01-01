pragma Singleton
import QtQuick
import rustinho

// Cores, fontes e medidas do Rustinho, tiradas do livro do Baralho Cigano.
QtObject {
    // O id não pode ser "tema": no QML o id vence a propriedade "tema" (0.9.18).
    id: raizDoTema

    property string tema: "dely"
    function normalizar(valor) {
        switch (valor) {
        case "amoled":
        case "roxo": return "dely_noite"
        case "dely_noite":
        case "cerejeira":
        case "cerejeira_noite": return valor
        default: return "dely"
        }
    }

    readonly property string modo: normalizar(tema)
    readonly property bool escuro: modo.endsWith("_noite")
    // Preserva as variantes de superfície e as faixas dos consumidores existentes.
    readonly property bool roxo: modo.startsWith("cerejeira")
    readonly property var paleta: paletas.modos[modo.replace("_", "-")]
    readonly property var paletaDiurna: paletas.modos[roxo ? "cerejeira" : "dely"]
    readonly property var paletaNoturna: paletas.modos[roxo ? "cerejeira-noite" : "dely-noite"]
    readonly property Paleta019 paletas: Paleta019 {}

    // P6 / MG-8 / MG-D1 (0.9.19-dev.1): preferência global de movimento reduzido.
    // "sistema" (padrão: seguir o computador/aparelho) | "ligado" | "desligado".
    property string modoMovimento: "sistema"
    property bool movimentoReduzidoSistema: false
    readonly property bool movimentoReduzido: modoMovimento === "ligado"
                                              || (modoMovimento === "sistema" && movimentoReduzidoSistema)
    function duracaoEsmaecer(ms) { return movimentoReduzido ? Math.min(ms, 80) : ms }
    function duracaoPosicao(ms) { return movimentoReduzido ? 0 : ms }
    // Cores da interface
    readonly property color chipFeito: paleta.chipFeito
    readonly property color chipNovas: paleta.chipNovas
    readonly property color chipEscolhas: paleta.chipEscolhas
    readonly property color barraFeito: paleta.barraFeito
    readonly property color barraNovas: paleta.barraNovas
    readonly property color barraEscolhas: paleta.barraEscolhas
    readonly property color trilho: paleta.trilho
    // ---- As cores, pelo nome da função (024, 01 §2.1). Tela nenhuma escolhe cor pelo nome do tema. ----
    // Papel de parede: canto alto-esquerdo, meio (a base dos cálculos) e canto baixo-direito.
    readonly property color fundoAlto: paleta.fundoAlto
    readonly property color fundo: paleta.fundo
    readonly property color fundoBaixo: paleta.fundoBaixo
    // Cartão, quadro, linha clara e janelinha (janelinhaFim: o fim do degradê dela).
    readonly property color cartao: paleta.cartao
    readonly property color janelinhaFim: paleta.janelinhaFim
    // Cartão em destaque, do começo ao fim do degradê.
    readonly property color destaqueInicio: paleta.destaqueInicio
    readonly property color destaqueFim: paleta.destaqueFim
    // O destaque dentro de uma linha de lista: de dia é mais forte, para se separar também da linha alternada.
    readonly property color destaqueNaLinha: paleta.destaqueNaLinha
    // Lista: linha alternada, cabeçalho (começo e fim) e linha atual.
    readonly property color zebra: paleta.zebra
    readonly property color cabecalhoInicio: paleta.cabecalhoInicio
    readonly property color cabecalhoFim: paleta.cabecalhoFim
    readonly property color selecao: paleta.selecao
    // O círculo atrás do ícone; a subaba ativa.
    readonly property color circulo: paleta.circulo
    // Campo de preencher e o contorno dele; o fio leve do botão e da pílula claros.
    readonly property color campo: paleta.campo
    readonly property color contornoCampo: paleta.contornoCampo
    readonly property color contornoLeve: paleta.contornoLeve
    // Botão claro, parado e com o mouse em cima.
    readonly property color secundario: paleta.secundario
    readonly property color secundarioSobre: paleta.secundarioSobre
    // Texto, e texto de apoio (rótulo, dica).
    readonly property color tinta: escuro ? paleta.tintaClara : paleta.tintaEscura
    readonly property color tintaSuave: paleta.tintaSuave
    // Link, ícone, trave e aba ativa; o degradê do botão principal e o texto dele.
    readonly property color acao: paleta.acao
    readonly property color acaoInicio: paleta.acaoInicio
    readonly property color acaoFim: paleta.acaoFim
    readonly property color sobreAcao: paleta.sobreAcao
    // A cor mais viva: borda do abismo, luz da guia e brilho da busca. Nunca em texto.
    readonly property color acaoViva: paleta.acaoViva
    readonly property color foco: paleta.foco
    // Recado de erro ou perigo; vence hoje ou no mínimo; pago, válido ou conferido.
    readonly property color erro: paleta.erro
    readonly property color atencao: paleta.atencao
    readonly property color certo: paleta.certo
    // A estrelinha de fixar e o nome da pessoa no Início.
    readonly property color estrela: paleta.estrela
    readonly property color nomeSaudacao: paleta.nomeSaudacao
    // Selos e avisos de cor, em pares: selo.certo.fundo e selo.certo.texto (certo, atencao, erro, neutro e perigo, o
    // botão de perigo suave). "Em aberto" é sempre neutro.
    readonly property var selo: paleta.selo
    // As cores do olho, por tema: olho.fechado e olho.aberto.
    readonly property var olho: paletas.olhos[roxo ? "cerejeira" : "dely"]

    // ---- Apelidos: os nomes de antes da 024, até ninguém mais usar (T170) ----
    readonly property color pergaminho: cartao
    readonly property color azul: zebra
    readonly property color verde: zebra
    readonly property color rosa: selecao
    readonly property color amarelo: cabecalhoInicio
    readonly property color papel: campo
    readonly property color apagado: tintaSuave
    readonly property color dourado: atencao
    readonly property color verdeEscuro: certo
    readonly property color vermelho: erro
    readonly property color azulEscuro: acao
    readonly property color claro: sobreAcao
    // Vermelho sobre a linha escolhida.
    readonly property color vermelhoSobre: tintaAtual
    // Texto de exemplo nos campos: 4,5:1 também no campo cinza de só leitura (#E6E1E8) (BUG-20261208-L5CO).
    readonly property color dica: tintaSuave
    readonly property color cartaoDestaque: destaqueInicio
    // A folga que as telas deixam embaixo do último cartão, para a sombra aparecer.
    readonly property int alturaSombraCartao: 9
    function cartaoAlternado(par) { return par ? cartaoDestaque : cartao }
    function cartaoSobre(base) { return Qt.colorEqual(base, cartao) ? cartaoDestaque : cartao }
    readonly property color bordaCartao: contornoCampo
    // Nome temporário do fundo que se chamava "atencao" (que agora é o texto): o lugar dele é selo.atencao.fundo.
    readonly property color atencaoFundo: selo.atencao.fundo
    readonly property color bordaAtencao: atencao
    readonly property color critico: selecao
    readonly property color bordaCritico: erro

    // Botão secundário (normal, mouse em cima, apertado) e o texto dele.
    readonly property color botao: zebra
    readonly property color botaoSobre: cabecalhoInicio
    readonly property color botaoBaixo: selecao
    readonly property color cartaoEscolha: cartaoDestaque
    // Sob o ponteiro ou apertada, a opção se distingue do repouso e do fundo da janelinha.
    readonly property color cartaoEscolhaSobre: paleta.cartaoEscolhaSobre
    readonly property color tintaBotao: tinta
    // Botão principal (magenta, a cor da identidade, nos três temas) com
    // mouse em cima e apertado, e o texto dele.
    readonly property color principal: acao
    readonly property color sobrePrincipal: claro
    readonly property color principalSobre: escuro ? Qt.lighter(principal, 1.08) : Qt.darker(principal, 1.08)
    readonly property color principalBaixo: escuro ? Qt.lighter(principal, 1.16) : Qt.darker(principal, 1.16)
    readonly property color perigoSobre: escuro ? Qt.lighter(vermelho, 1.08) : Qt.darker(vermelho, 1.08)
    readonly property color perigoBaixo: escuro ? Qt.lighter(vermelho, 1.16) : Qt.darker(vermelho, 1.16)

    // Linha escolhida numa lista (magenta nos três temas) e o texto.
    readonly property color atual: principal
    readonly property color atualSobre: paleta.atualSobre
    readonly property color atualBaixo: paleta.atualBaixo
    readonly property color tintaAtual: sobrePrincipal
    // Selo (chip) dentro da linha escolhida: um véu escuro deixa o texto
    // branco legível sobre o magenta.
    readonly property color chipAtual: superficie(sombraNo(0.07, atual), atual)
    // A faixa das subpílulas (Configurações › Simultaneidade).
    readonly property color faixaSubpilulas: cabecalhoInicio
    // Barras de pesquisa (campo com a lupa e a busca da Início). T042
    // (17/11/2026), a referência definitiva do dono: a mesma cápsula nos três
    // temas, cinza-escura (a cor medida na imagem), com o texto, o texto
    // indicativo e os ícones brancos, o contorno magenta com o fio claro no
    // meio e o halo magenta difuso e amplo em volta (Campo.qml).
    readonly property color buscaFundo: paleta.buscaFundo
    readonly property color buscaFundoFim: paleta.buscaFundoFim
    readonly property color buscaContorno: paleta.buscaContorno
    readonly property color buscaBorda: buscaContorno
    readonly property color buscaTexto: paleta.iconeBusca
    readonly property color buscaDica: paleta.dicaBusca
    readonly property color buscaIcone: buscaTexto
    // O halo: a luz magenta da referência (mais viva que o contorno), até
    // buscaAlcance px do contorno. Na tela estreita (celular), o halo cabe na
    // margem da tela (Tema.margem), para não ser cortado na borda.
    readonly property color buscaLuz: acaoViva
    readonly property real buscaAlcance: estreito ? 14 : 30
    // Quanto da luz (0 a 1) chega a d px do contorno, como medido na
    // referência em cada tema: no claro, mais curta; no escuro e no Planeta
    // Roxo, mais forte e mais longa (no roxo, quase inteira até uns 8 px).
    // Nos últimos pixels do alcance, a luz vai a zero, sem degrau.
    function buscaLuzEm(d) {
        const x = d * 30 / buscaAlcance
        const fim = 1 - Math.pow(Math.min(1, x / 30), 6)
        const luz = roxo && escuro ? Math.exp(-Math.pow(x / 18, 1.8))
                  : roxo ? 1.3 * Math.exp(-Math.pow(x / 18, 1.8))
                  : escuro ? Math.exp(-Math.pow(x / 14, 1.1))
                  : 0.78 * Math.exp(-Math.pow(x / 11, 1.4))
        return Math.min(1, luz) * fim
    }
    // Pílula do olho ("Mostrar valores") e do tema (sol, lua, planeta).
    readonly property color seletorAtivo: principal
    // Campo só de leitura.
    readonly property color campoFixo: zebra

    // ---- Estados dos campos (0.9.18, ordem visual §6) ----
    // Normal (contorno fino), focado (contorno magenta com brilho), preenchido
    // (contorno um pouco mais forte), inválido (vermelho com brilho),
    // desabilitado (apagado) e validado (verde). Contraste das bordas: 3:1.
    readonly property color focoBrilho: Qt.rgba(foco.r, foco.g, foco.b, 0.28)
    function erroBrilhoNo(sup) { const c = Qt.lighter(vermelhoNo(sup), 1); return Qt.rgba(c.r, c.g, c.b, 0.24) }
    readonly property color bordaCampo: contornoCampo
    // Mais forte que o contorno normal, até o campo novo engrossar o fio (T067).
    readonly property color bordaPreenchido: tintaSuave
    readonly property real opacidadeDesabilitado: 0.5

    // ---- Vidro roxo (0.9.18, ordem visual §9: a seta de retorno) ----
    // Um vidro da cor do tema (024: a cor da ação, e não mais um magenta fixo),
    // com contorno fino e um brilho em cima: claro sobre o fundo escuro, colorido
    // sobre o claro. Na seta, ele fica por cima do cartão (Seta.qml).
    function _vidroEscuro(sup) { return luminancia(sup) < 0.18 }
    function _vidro(sup, noEscuro, noClaro) {
        const c = Qt.lighter(azulEscuroNo(sup), 1)  // de texto para cor
        return Qt.rgba(c.r, c.g, c.b, _vidroEscuro(sup) ? noEscuro : noClaro)
    }
    function vidroNo(sup) { return _vidro(sup, 0.16, 0.10) }
    function vidroSobreNo(sup) { return _vidro(sup, 0.26, 0.17) }
    function vidroBaixoNo(sup) { return _vidro(sup, 0.34, 0.24) }
    function vidroBrilhoNo(sup) { return _vidroEscuro(sup) ? Qt.rgba(1, 1, 1, 0.20) : Qt.rgba(1, 1, 1, 0.55) }

    // ---- Planeta Roxo: as faixas das listas e o texto claro ----
    readonly property color roxoFaixaClara: pergaminho
    readonly property color roxoFaixaEscura: azul
    readonly property color roxoVermelhoClaro: paletaNoturna.erro
    readonly property color roxoVerdeClaro: paletaNoturna.certo

    // Branco por cima da faixa (deixa mais claro): no escuro, bem mais leve.
    function vela(a) { return superficie(Qt.rgba(1, 1, 1, escuro ? a * 0.16 : a), fundo) }
    // Tinta por cima (bordas, mouse em cima): no escuro, vira claro.
    function sombra(a) { return escuro ? Qt.rgba(0.96, 0.94, 0.9, a * 1.4) : roxo ? Qt.rgba(0.14, 0.1, 0.15, a) : Qt.rgba(0.16, 0.15, 0.13, a) }
    // Texto secundário na linha escolhida (o magenta, nos três temas): o
    // texto (a ≥ 0,5) fica inteiro, porque sobre o magenta qualquer
    // transparência fica abaixo de 4,5:1; o fundo leve (a < 0,5) continua
    // transparente.
    function claroSuave(a) { return a >= 0.5 ? tintaAtual : Qt.rgba(tintaAtual.r, tintaAtual.g, tintaAtual.b, a) }
    // ---- Sombras (024, 01 §2.4), desenhadas por Sombra.qml ----
    // Em píxeis: desce, desfoque (até onde vai) e dentro (quanto da imagem fica embaixo do cartão), os mesmos de
    // identidade/gerar_sombras.py. forca é a da sombra inteira; junto da borda sobra: no cartão, 12% embaixo, 8% dos
    // lados e 5% no alto (de noite, 45% embaixo); na leve, 10% embaixo (40%); na janelinha, 28% (60%); na do destaque,
    // de 20% no alto a 27% embaixo, e de 28% a 38% sobre o branco.
    readonly property color corSombra: escuro ? "#000000" : roxo ? "#7A1E46" : "#3A1446"
    readonly property var sombraLeve: ({nome: "leve", desce: 2, desfoque: 8, dentro: 20, forca: escuro ? 0.57 : 0.14})
    // Na grade as sombras se encontram. Mesma imagem e direção do botão, com menos tinta.
    readonly property var sombraEscolha: Object.assign({}, sombraLeve, {forca: escuro ? 0.22 : 0.055})
    readonly property var sombraCartao: ({nome: "cartao", desce: 6, desfoque: 22, dentro: 30, forca: escuro ? 0.63 : 0.17})
    readonly property var sombraDestaque: ({nome: "destaque", desce: 1, desfoque: 12, dentro: 30, forca: 0.5})
    readonly property var sombraDestaqueNoBranco: ({nome: "destaque", desce: 1, desfoque: 12, dentro: 30, forca: 0.72})
    readonly property var sombraJanelinha: ({nome: "janelinha", desce: 18, desfoque: 48, dentro: 42, forca: escuro ? 0.78 : 0.36})
    // A sombra só escurece o que está em volta: separa o cartão mais claro que o fundo e apaga o mais escuro (o destaque,
    // de dia). Esse leva a do destaque, que passa da cor dele nos quatro lados, e mais forte sobre o branco. `curta`: o
    // quadro que mora numa linha ou dentro de outro cartão; mais escuro que ela, já se separa pela cor, e não leva sombra
    // (null). Onde ninguém disse a cor de trás, vem a do sistema, que pode ser clara de noite: vale o papel de parede.
    function sombraDoCartao(cor, atras, curta) {
        const base = escura(atras) === escuro ? atras : fundo
        if (luminancia(cor) >= luminancia(base))
            return curta ? sombraLeve : sombraCartao
        if (paletas.contraste(cor, base) < 1.2)
            return sombraDestaque
        return curta ? null : sombraDestaqueNoBranco
    }
    // Véu atrás das janelas que abrem por cima.
    readonly property color veu: escuro ? Qt.rgba(0, 0, 0, 0.62) : Qt.rgba(tinta.r, tinta.g, tinta.b, 0.34)

    function luminancia(c) { return paletas.luminancia(c) }
    function escura(sup) { return luminancia(sup) < 0.18 }
    function superficie(cor, base) {
        return comporSobre(cor, base === undefined ? fundo : base)
    }
    function comporSobre(cor, base) { return paletas.comporSobre(cor, base) }
    // O preto do vão que parte a tela, o mesmo em todos os temas. O texto solto nele, fora de pílula, cartão ou campo, é branco,
    // também o rótulo e a explicação, que nas outras superfícies são mais suaves (dono, 30/12/2026).
    readonly property color abismo: "#000000"
    readonly property color tintaDoAbismo: "#FFFFFF"
    function noAbismo(sup) { return Qt.colorEqual(sup, abismo) }
    function tintaNo(sup, preferida) {
        return noAbismo(sup) && preferida === undefined ? tintaDoAbismo : paletas.tintaNo(modo.replace("_", "-"), superficie(sup), preferida)
    }
    function tintaSuaveNo(sup) {
        return noAbismo(sup) ? tintaDoAbismo : tintaNo(sup, (escura(sup) ? paletaNoturna : paletaDiurna).tintaSuave)
    }
    // O que está desligado: no abismo, o branco mais fraco, para não parecer ligado.
    function desligadoNo(sup) { return noAbismo(sup) ? Qt.alpha(tintaDoAbismo, 0.6) : apagadoNo(sup) }
    function apagadoNo(sup) {
        if (noAbismo(sup))
            return tintaDoAbismo
        const cor = escura(sup) ? paletaNoturna.contornoCampo : paletaDiurna.contornoCampo
        const a = luminancia(cor) + 0.05, b = luminancia(sup) + 0.05
        return Math.max(a, b) / Math.min(a, b) >= 4.5 ? cor : tintaSuaveNo(sup)
    }
    function vermelhoNo(sup) { return escura(sup) ? paletaNoturna.erro : paletaDiurna.erro }
    function verdeEscuroNo(sup) { return escura(sup) ? paletaNoturna.certo : paletaDiurna.certo }
    function azulEscuroNo(sup) { return escura(sup) ? paletaNoturna.acao : paletaDiurna.acao }
    function douradoNo(sup) { return escura(sup) ? paletaNoturna.atencao : paletaDiurna.atencao }
    function sombraNo(a, sup) { return escura(sup) ? Qt.rgba(1, 1, 1, a * 1.4) : sombra(a) }

    function faixa(par, a, b) {
        if (roxo)
            return par ? roxoFaixaEscura : roxoFaixaClara
        const base = par ? azul : pergaminho
        const camada = par ? b : a
        return camada === undefined ? base : superficie(camada, base)
    }
    function tintaDaFaixa(par) { return tintaNo(faixa(par)) }
    function tintaSuaveDaFaixa(par) { return tintaSuaveNo(faixa(par)) }
    function apagadoDaFaixa(par) { return apagadoNo(faixa(par)) }
    function vermelhoDaFaixa(par) { return vermelhoNo(faixa(par)) }
    function verdeEscuroDaFaixa(par) { return verdeEscuroNo(faixa(par)) }
    function douradoDaFaixa(par) { return douradoNo(faixa(par)) }

    // ---- Seta de retorno (V-2 e V-4, 0.9.18; componente Seta.qml) ----
    // D-V1, decidida pelo dono na correção definitiva do botão de retorno
    // (07/11/2026): só a seta, como em comoficará.png, sem texto, legenda ou
    // nome de destino ao lado (Seta.qml). Na cor da ação (024, 01 §7.1).
    function setaNo(sup) { return azulEscuroNo(sup) }

    // ---- Olho: esconde CPF/CNPJ, custo, lucro, comissões e saldos ----
    // T121. O olho abre os comuns na hora. A senha autoriza só os grupos
    // liberados pelo núcleo na tela atual, durante esta abertura.
    property bool oculto: true
    property bool protegidos: true
    property bool avisoOlho: false
    property int geracaoOlho: 0
    property var gruposProtegidos: []
    // Sem a janela principal (provas de componente), não há filtro de tela.
    // Na janela, listas vazias cobrem tudo enquanto se confere o novo acesso.
    property var gruposDaTela: null
    property var gruposLiberados: null
    // A janela identifica de onde vêm as cifras dos componentes compartilhados.
    // Um grupo explícito (inclusive "" para dados comuns) prevalece.
    property string grupoDeValores: ""
    readonly property bool olhoParcial: !oculto && gruposProtegidos.some(grupo =>
        (gruposDaTela === null || gruposDaTela.includes(grupo)) && ocultarGrupo(grupo))
    signal prepararOlho()
    signal pedirRevelacao(var depois)
    signal fecharOlho()

    function cobrirProtegidos() {
        protegidos = true
        avisoOlho = false
        // Cancelar também invalida a resposta que ainda estiver a caminho.
        geracaoOlho = geracaoOlho === 2147483647 ? 1 : geracaoOlho + 1
    }
    onOcultoChanged: {
        if (oculto) {
            cobrirProtegidos()
            if (gruposLiberados !== null)
                gruposLiberados = []
            fecharOlho()
        }
    }
    function trocarOlho() {
        if (!oculto) {
            oculto = true
            return
        }
        abrirComuns()
        if (olhoParcial)
            pedirRevelacao(null)
    }
    function abrirComuns() {
        cobrirProtegidos()
        prepararOlho()
        oculto = false
    }
    function comRevelacao(grupo, acao) {
        if (oculto)
            abrirComuns()
        if (!ocultarGrupo(grupo)) {
            acao()
            return
        }
        const pedido = geracaoOlho
        let usado = false
        pedirRevelacao(() => {
            if (!usado && geracaoOlho === pedido && !ocultarGrupo(grupo)) {
                usado = true
                acao()
            }
        })
    }
    function revelarOlho(geracao) {
        if (!oculto && geracao > 0 && geracao === geracaoOlho)
            protegidos = false
    }
    function ocultarGrupo(grupo) {
        if (grupo === "publico")
            return false
        if (oculto || !grupo)
            return oculto
        if (gruposDaTela !== null && !gruposDaTela.includes(grupo))
            return true
        if (gruposLiberados !== null && !gruposLiberados.includes(grupo))
            return true
        return protegidos && gruposProtegidos.includes(grupo)
    }
    function mascaraGrupo(t, grupo) {
        const texto = t === undefined || t === null ? "" : String(t)
        return texto && ocultarGrupo(grupo) ? "•••" : texto
    }

    // H10 (7.2): o dado que entra num texto formatado (Text.StyledText) vai
    // escapado: "<", ">" e "&" aparecem como foram digitados, sem virar
    // marcação (uma variação "<i>P</i>" não deixa o resto em itálico).
    function escapar(t) {
        return String(t === undefined || t === null ? "" : t)
            .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
    }

    // O balãozinho do Qt adivinha o formato: com "<" ele leria o texto como página, e com o `escapar` puro mostraria "&amp;"
    // no lugar do "&". Só o que tem "<" vai escapado, já como página.
    function dicaSegura(t) {
        const s = String(t === undefined || t === null ? "" : t)
        return /<|&lt;/.test(s) ? "<html>" + escapar(s).replace(/\n/g, "<br>") + "</html>" : s
    }

    // CPF/CNPJ escondido, mantendo o formato ("•••.•••.•••-••").
    function sigilo(t, grupo) {
        return ocultarGrupo(grupo) && t ? String(t).replace(/[0-9A-Za-z]/g, "•") : (t || "")
    }
    // Texto com valores em reais dentro ("lucro R$ 12,00"): com o olho
    // fechado, os valores somem e o resto do texto fica.
    function sigiloTexto(t, grupo) {
        const origem = grupo === undefined ? grupoDeValores : grupo
        if (!t || !ocultarGrupo(origem))
            return t || ""
        const s = String(t).replace(/R\$\s*-?[\d.]+,\d\d/g, "R$ •••")
        return origem === "financeiro" ? s.replace(/\bNF\s+[\d./-]+/gi, "NF •••") : s
    }
    // Tanto o filtro do histórico quanto a linha usam os mesmos detalhes.
    function grupoDoDetalhe(registro, texto) {
        const origem = (registro.acao || "").split(".")[0]
        if (origem === "olho")
            return "publico"
        if (origem === "comissao")
            return "comissao"
        if (["financeiro", "pagar", "cheque"].includes(origem))
            return "financeiro"
        if (["dre", "precos"].includes(origem))
            return "resultados"
        if (/^(custo|lucro|margem|% sobre o custo)/i.test(texto))
            return "custos_ficha"
        // Uma descrição digitada nunca reclassifica a origem da operação.
        if (/comiss[ãa]o|comiss[õo]es/i.test(texto))
            return "comissao"
        return ""
    }
    function detalhesVisiveis(r) {
        return (r.detalhes || []).map(d => {
            const g = grupoDoDetalhe(r, d)
            if (g)
                return mascaraGrupo(d, g)
            if (oculto && /CPF|CNPJ|Telefone|Celular|[\d.]+,\d\d/i.test(d))
                return "•••"
            return d
        })
    }
    // Valor em dinheiro escondido (sem dar ideia do tamanho).
    function valor(t, grupo) {
        const texto = t === undefined || t === null ? "" : String(t)
        return texto && ocultarGrupo(grupo === undefined ? grupoDeValores : grupo) ? "•••,••" : texto
    }
    // Percentual escondido.
    function pct(t, grupo) {
        return ocultarGrupo(grupo === undefined ? grupoDeValores : grupo) && t ? "••" : (t || "")
    }

    // ---- Tamanho da janela (a janela principal atualiza) ----
    // Estreito = celular em pé ou janela pequena: as telas viram uma coluna
    // só, que rola como um feed.
    property real largura: 1280
    property real altura: 760
    // Até onde vai a saudação do Início com o nome no tamanho cheio (TelaInicio): o enfeite começa depois dela.
    property real fimDaSaudacao: 0
    // Celular em pé (estreito) ou deitado (baixo): telas em uma coluna, com pílulas.
    readonly property bool baixo: altura < 560
    readonly property bool estreito: largura < 760 || (baixo && largura < 1100)
    // Só a largura: em pé é fino; deitado não (linhas de campos cabem lado a lado).
    readonly property bool fino: largura < 760
    readonly property bool celular: Qt.platform.os === "android" || Qt.platform.os === "ios" || simularCelular
    // Só para os testes das telas (A15, 0.9.18): o desenho do celular no
    // computador, numa tela virtual. A janela principal liga só com as opções
    // dos testes (--textos-da-tela --celular); no uso normal é sempre false.
    property bool simularCelular: false

    // ---- Medidas (024, 01 §4) ----
    // Folgas: e1 entre o ícone e o texto, e6 dentro do cartão.
    readonly property int e1: 4
    readonly property int e2: 8
    readonly property int e3: 12
    readonly property int e4: 16
    readonly property int e5: 20
    readonly property int e6: 26
    readonly property real raioCartao: 24
    readonly property real raioJanelinha: 28
    // Janela de altura média (1366 × 768 cai aqui): cabeçalho, abas e cartões de número mais juntos.
    readonly property bool medio: altura >= 560 && altura < 820
    // O resto das medidas dos modelos do dono. "margem" e "raioCampo" daqui são os novos; os de fora do grupo valem
    // até a última tela mudar.
    component Medidas: QtObject {
        readonly property int margem: raizDoTema.estreito ? 14 : raizDoTema.largura < 1100 ? 32 : 56
        // Onde começa o alto da tela: um só para todas, para a seta não sair do lugar de uma tela para a outra (D-V1).
        // Na janela curta todas sobem juntas: sobra lugar para a lista.
        readonly property real topo: raizDoTema.altura < linhaDupla * 9 ? raizDoTema.e2 : raizDoTema.medio ? raizDoTema.raioCartao : raizDoTema.e6 + raizDoTema.e1
        readonly property int entreCartoes: 18
        readonly property int entreNumeros: 14
        readonly property int raioNumero: 20
        readonly property int raioCampo: 14
        readonly property int raioMarcar: 6
        readonly property int botao: 44
        readonly property int botaoPequeno: 34
        readonly property int aba: 40
        readonly property int subaba: 32
        readonly property int campo: 44
        readonly property int busca: raizDoTema.medio ? 44 : 52
        readonly property int buscaInicio: 56
        readonly property int linha: 56
        readonly property int linhaDupla: 72
        readonly property int folgaLinha: 22    // dos lados da linha e do cabeçalho da lista
        readonly property int vaoLinha: 18      // entre as colunas dela
        readonly property int trave: 4
        readonly property int rotuloValor: 48
        readonly property int cabecalhoLista: 44
        readonly property int numero: raizDoTema.medio ? 72 : 86
        readonly property int selo: 26
        readonly property int seta: 48
        readonly property int setaJanelinha: 40
        readonly property int marcar: 22
        readonly property int alvo: 40          // o menor lugar de clicar, mesmo que o desenho seja menor
        readonly property int pilulaInicio: raizDoTema.estreito ? 64 : 68
        // O ramo da Cerejeira no alto do Início (PapelDeParede): começa depois da saudação e acaba antes do nome da loja.
        // A saudação e o nome da loja usam os mesmos números: nenhum texto passa por cima dele (01 §5). O nome da pessoa
        // vale mais que o enfeite: com um nome comprido o ramo encolhe e, sem lugar para o mínimo dele, some.
        readonly property real ramoDe: Math.max(raizDoTema.largura * 0.36, margem + 450, raizDoTema.fimDaSaudacao + 16)
        readonly property real ramoAte: Math.min(ramoDe + Math.min(raizDoTema.largura * 0.41, 620), raizDoTema.largura - margem - 200)
        readonly property int folgaJanelinha: 34
        readonly property int janelinhaSenha: 460
        readonly property int janelinha: 590
        readonly property int janelinhaLista: 720
        readonly property int janelinhaMaxima: 840
        readonly property int ficha: 1500       // ficha e formulário param aqui, no meio da janela larga
    }
    readonly property Medidas medida: Medidas {}
    // O ramo só existe na Cerejeira e quando sobra lugar para ele entre a saudação e o nome da loja.
    readonly property bool cabeRamo: roxo && !estreito && !baixo && medida.ramoAte - medida.ramoDe >= 250
    // Cantos das faixas (3 mm no livro): as linhas de lista, até a LinhaBase. Cartão usa raioCartao.
    readonly property real raio: 11
    readonly property real raioCampo: 7
    readonly property int margem: estreito ? 14 : 32
    readonly property int espaco: 16
    // Altura mínima de um botão ou campo para o dedo.
    readonly property int toque: celular ? 44 : 40
    // A15 (0.9.18): área de toque mínima de tudo o que se toca no celular,
    // 48 × 48 dp. Os componentes (Botao, Campo, Selecao, Marcar, Pilulas,
    // Olho, Aparencia) crescem a área de toque até aqui e deixam o desenho do
    // tamanho de sempre, no meio. No computador é 0: nada muda.
    readonly property int toqueMinimo: celular ? 48 : 0
    // "computador" no PC, "aparelho" no celular (nos textos).
    readonly property string aparelho: celular ? "aparelho" : "computador"

    // ---- Fontes (dentro do programa, não precisam estar instaladas) ----
    readonly property string caminho: "qrc:/qt/qml/rustinho/fontes/"
    property FontLoader _titulo500: FontLoader { source: raizDoTema.caminho + "CormorantGaramondAjustada-Medium.ttf" }
    property FontLoader _titulo600: FontLoader { source: raizDoTema.caminho + "CormorantGaramondAjustada-SemiBold.ttf" }
    property FontLoader _titulo700: FontLoader { source: raizDoTema.caminho + "CormorantGaramondAjustada-Bold.ttf" }
    property FontLoader _titulo500i: FontLoader { source: raizDoTema.caminho + "CormorantGaramondAjustada-MediumItalic.ttf" }
    property FontLoader _titulo600i: FontLoader { source: raizDoTema.caminho + "CormorantGaramondAjustada-SemiBoldItalic.ttf" }
    property FontLoader _sans400: FontLoader { source: raizDoTema.caminho + "source-sans-3-latin-400-normal.ttf" }
    property FontLoader _sans400i: FontLoader { source: raizDoTema.caminho + "source-sans-3-latin-400-italic.ttf" }
    property FontLoader _sans600: FontLoader { source: raizDoTema.caminho + "source-sans-3-latin-600-normal.ttf" }
    property FontLoader _sans700: FontLoader { source: raizDoTema.caminho + "source-sans-3-latin-700-normal.ttf" }
    property FontLoader _serif400: FontLoader { source: raizDoTema.caminho + "source-serif-4-latin-400-normal.ttf" }
    property FontLoader _serif400i: FontLoader { source: raizDoTema.caminho + "source-serif-4-latin-400-italic.ttf" }
    property FontLoader _serif600: FontLoader { source: raizDoTema.caminho + "source-serif-4-latin-600-normal.ttf" }
    property FontLoader _serif600i: FontLoader { source: raizDoTema.caminho + "source-serif-4-latin-600-italic.ttf" }

    // Títulos (Cormorant Garamond Ajustada): use com font.weight 500, 600 ou 700.
    readonly property string titulo: _titulo600.name

    // Texto (Source Sans 3): use com font.weight (Normal, DemiBold, Bold).
    readonly property string texto: _sans400.name

    // Texto com serifa (Source Serif 4), para descrições e notas.
    readonly property string serifa: _serif400.name

    // Nome do registro nas linhas das listas (0.9.18, ordem visual §3: texto
    // funcional sem serifa, como na imagem aprovada de Peças): Source Sans 3
    // em negrito, nos três temas. Os números de ordem (as capitulares
    // douradas: nº da venda, posição no carrinho e no ranking) continuam com
    // a fonte dos títulos.
    readonly property string fonteLinha: texto

    // ---- Letras, pelo papel de cada uma (024, 01 §3): font: Tema.letra.titulo ----
    // Nada abaixo de 13. Rótulo em caixa normal.
    component Letras: QtObject {
        readonly property int _titulo: raizDoTema.estreito ? 34 : raizDoTema.baixo ? 30 : 44
        readonly property int _saudacao: raizDoTema.estreito ? 34 : 50
        readonly property font saudacao: Qt.font({family: raizDoTema.titulo, weight: Font.DemiBold, pixelSize: _saudacao})
        readonly property font nome: Qt.font({family: raizDoTema.titulo, weight: Font.DemiBold, italic: true, pixelSize: _saudacao})
        readonly property font titulo: Qt.font({family: raizDoTema.titulo, weight: Font.DemiBold, pixelSize: _titulo})
        readonly property font tituloJanelinha: Qt.font({family: raizDoTema.titulo, weight: Font.DemiBold, pixelSize: 34})
        readonly property font subtitulo: Qt.font({family: raizDoTema.serifa, italic: true, pixelSize: 17})
        readonly property font tituloCartao: Qt.font({family: raizDoTema.texto, weight: Font.DemiBold, pixelSize: 20})
        readonly property font numero: Qt.font({family: raizDoTema.texto, weight: Font.Bold, pixelSize: 28})
        readonly property font corpo: Qt.font({family: raizDoTema.texto, pixelSize: 16})
        readonly property font lista: Qt.font({family: raizDoTema.texto, pixelSize: 17})
        readonly property font apoio: Qt.font({family: raizDoTema.texto, pixelSize: 14})
        readonly property font rotulo: Qt.font({family: raizDoTema.texto, weight: Font.DemiBold, pixelSize: 14})
        readonly property font selo: Qt.font({family: raizDoTema.texto, weight: Font.DemiBold, pixelSize: 13})
    }
    readonly property Letras letra: Letras {}
}
