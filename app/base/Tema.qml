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
    readonly property color fundo: paleta.fundo
    readonly property color pergaminho: paleta.painel
    readonly property color azul: paleta.zebra
    readonly property color verde: paleta.zebra
    readonly property color rosa: paleta.selecao
    readonly property color amarelo: paleta.cabecalho
    readonly property color papel: paleta.campo
    readonly property color tinta: escuro ? paleta.tintaClara : paleta.tintaEscura
    readonly property color tintaSuave: escuro ? paleta.dicaBusca : paleta.tintaEscura
    readonly property color apagado: tintaSuave
    readonly property color dourado: paleta.atencao
    readonly property color verdeEscuro: paleta.pronto
    readonly property color vermelho: paleta.erro
    readonly property color azulEscuro: paleta.acao
    readonly property color claro: escuro ? paleta.tintaEscura : paleta.tintaClara
    // Vermelho sobre a linha escolhida (magenta nos três temas: branco).
    readonly property color vermelhoSobre: tintaAtual
    readonly property color rosaSobre: paleta.selecao
    // Texto de exemplo nos campos: 4,5:1 também no campo cinza de só leitura (#E6E1E8) (BUG-20261208-L5CO).
    readonly property color dica: tintaSuave
    // "Minha senha", páginas 172 e 409. Nos claros a sombra separa o branco do fundo.
    readonly property color cartao: paleta.cartao
    readonly property color cartaoDestaque: paleta.cartaoDestaque
    readonly property int alturaSombraCartao: 9
    function sombraCartao(peso) { return Qt.rgba(0.055, 0.016, 0.078, peso * (escuro ? 0.6 : 0.24)) }
    function cartaoAlternado(par) { return par ? cartaoDestaque : cartao }
    function cartaoSobre(base) { return Qt.colorEqual(base, cartao) ? cartaoDestaque : cartao }
    readonly property color bordaCartao: paleta.borda
    readonly property color atencao: paleta.cabecalho
    readonly property color bordaAtencao: paleta.atencao
    readonly property color critico: paleta.selecao
    readonly property color bordaCritico: paleta.erro
    readonly property color informativo: paleta.zebra
    readonly property color bordaInformativo: paleta.info

    // Botão secundário (normal, mouse em cima, apertado) e o texto dele.
    readonly property color botao: paleta.zebra
    readonly property color botaoSobre: paleta.cabecalho
    readonly property color botaoBaixo: paleta.selecao
    readonly property color cartaoEscolha: cartaoDestaque
    readonly property color tintaBotao: tinta
    // Botão principal (magenta, a cor da identidade, nos três temas) com
    // mouse em cima e apertado, e o texto dele.
    readonly property color principal: paleta.acao
    readonly property color sobrePrincipal: claro
    readonly property color principalSobre: escuro ? Qt.lighter(principal, 1.08) : Qt.darker(principal, 1.08)
    readonly property color principalBaixo: escuro ? Qt.lighter(principal, 1.16) : Qt.darker(principal, 1.16)
    readonly property color perigoSobre: escuro ? Qt.lighter(vermelho, 1.08) : Qt.darker(vermelho, 1.08)
    readonly property color perigoBaixo: escuro ? Qt.lighter(vermelho, 1.16) : Qt.darker(vermelho, 1.16)

    // Linha escolhida numa lista (magenta nos três temas) e o texto.
    readonly property color atual: principal
    readonly property color tintaAtual: sobrePrincipal
    // Selo (chip) dentro da linha escolhida: um véu escuro deixa o texto
    // branco legível sobre o magenta.
    readonly property color chipAtual: superficie(sombraNo(0.07, atual), atual)
    // Pílulas: a escolhida no fundo da tela e a escolhida dentro de uma faixa
    // (subpílulas, pílulas num painel), com o texto de cada uma.
    readonly property color pilulaAtiva: principal
    readonly property color sobrePilulaAtiva: sobrePrincipal
    readonly property color subpilulaAtiva: principal
    readonly property color sobreSubpilulaAtiva: sobrePrincipal
    // A faixa das subpílulas (Configurações › Simultaneidade).
    readonly property color faixaSubpilulas: paleta.cabecalho
    // Barras de pesquisa (campo com a lupa e a busca da Início). T042
    // (17/11/2026), a referência definitiva do dono: a mesma cápsula nos três
    // temas, cinza-escura (a cor medida na imagem), com o texto, o texto
    // indicativo e os ícones brancos, o contorno magenta com o fio claro no
    // meio e o halo magenta difuso e amplo em volta (Campo.qml).
    readonly property color buscaFundo: paleta.busca
    readonly property color buscaBorda: paleta.acao
    readonly property color buscaTexto: paleta.iconeBusca
    readonly property color buscaDica: paleta.dicaBusca
    readonly property color buscaIcone: buscaTexto
    readonly property color buscaFio: "#FFF2FD"
    // O halo: a luz magenta da referência (mais viva que o contorno), até
    // buscaAlcance px do contorno. Na tela estreita (celular), o halo cabe na
    // margem da tela (Tema.margem), para não ser cortado na borda.
    readonly property color buscaLuz: "#F82EF2"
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
    readonly property color pilulaClara: paleta.cabecalho
    readonly property color pilulaClaraSobre: paleta.selecao
    readonly property color seletorFundo: paleta.cabecalho
    readonly property color seletorAtivo: principal
    // Campo só de leitura.
    readonly property color campoFixo: paleta.zebra

    // ---- Estados dos campos (0.9.18, ordem visual §6) ----
    // Normal (contorno fino), focado (contorno magenta com brilho), preenchido
    // (contorno um pouco mais forte), inválido (vermelho com brilho),
    // desabilitado (apagado) e validado (verde). Contraste das bordas: 3:1.
    readonly property color foco: paleta.foco
    readonly property color focoBrilho: Qt.rgba(foco.r, foco.g, foco.b, 0.28)
    function erroBrilhoNo(sup) { const c = vermelhoNo(sup); return Qt.rgba(c.r, c.g, c.b, 0.24) }
    readonly property color bordaCampo: sombra(0.16)
    readonly property color bordaPreenchido: sombra(0.34)
    readonly property real opacidadeDesabilitado: 0.5

    // ---- Vidro roxo (0.9.18, ordem visual §9: a seta de retorno) ----
    // Um roxo translúcido, com contorno fino claro e um brilho em cima: sobre o
    // fundo roxo ou escuro, um vidro claro; sobre um painel claro, um vidro
    // roxo. A cor da seta continua a de maior contraste (setaNo).
    function _vidroEscuro(sup) { return luminancia(sup) < 0.18 }
    function vidroNo(sup) { return _vidroEscuro(sup) ? Qt.rgba(0.98, 0.78, 0.96, 0.16) : Qt.rgba(0.47, 0.01, 0.45, 0.10) }
    function vidroSobreNo(sup) { return _vidroEscuro(sup) ? Qt.rgba(0.98, 0.78, 0.96, 0.26) : Qt.rgba(0.47, 0.01, 0.45, 0.17) }
    function vidroBaixoNo(sup) { return _vidroEscuro(sup) ? Qt.rgba(0.98, 0.78, 0.96, 0.34) : Qt.rgba(0.47, 0.01, 0.45, 0.24) }
    function vidroBordaNo(sup) { return _vidroEscuro(sup) ? Qt.rgba(1, 0.86, 0.98, 0.42) : Qt.rgba(0.47, 0.01, 0.45, 0.32) }
    function vidroBrilhoNo(sup) { return _vidroEscuro(sup) ? Qt.rgba(1, 1, 1, 0.20) : Qt.rgba(1, 1, 1, 0.55) }

    // ---- Planeta Roxo: as faixas das listas e o texto claro ----
    readonly property color roxoFaixaClara: pergaminho
    readonly property color roxoFaixaEscura: azul
    readonly property color roxoTintaClara: paletaNoturna.tintaClara
    readonly property color roxoTintaSuaveClara: paletaNoturna.dicaBusca
    readonly property color roxoApagadoClaro: paletaNoturna.borda
    readonly property color roxoVermelhoClaro: paletaNoturna.erro
    readonly property color roxoVerdeClaro: paletaNoturna.pronto
    readonly property color roxoAzulClaro: paletaNoturna.acao
    readonly property color roxoDouradoClaro: paletaNoturna.atencao

    // Branco por cima da faixa (deixa mais claro): no escuro, bem mais leve.
    function vela(a) { return superficie(Qt.rgba(1, 1, 1, escuro ? a * 0.16 : a), fundo) }
    // Tinta por cima (bordas, mouse em cima): no escuro, vira claro.
    function sombra(a) { return escuro ? Qt.rgba(0.96, 0.94, 0.9, a * 1.4) : roxo ? Qt.rgba(0.14, 0.1, 0.15, a) : Qt.rgba(0.16, 0.15, 0.13, a) }
    // Texto secundário na linha escolhida (o magenta, nos três temas): o
    // texto (a ≥ 0,5) fica inteiro, porque sobre o magenta qualquer
    // transparência fica abaixo de 4,5:1; o fundo leve (a < 0,5) continua
    // transparente.
    function claroSuave(a) { return a >= 0.5 ? tintaAtual : Qt.rgba(tintaAtual.r, tintaAtual.g, tintaAtual.b, a) }
    // Véu atrás das janelas que abrem por cima.
    readonly property color veu: roxo ? Qt.rgba(0.12, 0, 0.12, 0.55) : escuro ? Qt.rgba(0, 0, 0, 0.7) : Qt.rgba(0.16, 0.04, 0.18, 0.35)

    function luminancia(c) { return paletas.luminancia(c) }
    function escura(sup) { return luminancia(sup) < 0.18 }
    function superficie(cor, base) {
        return comporSobre(cor, base === undefined ? fundo : base)
    }
    function comporSobre(cor, base) { return paletas.comporSobre(cor, base) }
    function tintaNo(sup, preferida) { return paletas.tintaNo(modo.replace("_", "-"), superficie(sup), preferida) }
    function tintaSuaveNo(sup) {
        return tintaNo(sup, escura(sup) ? paletaNoturna.dicaBusca : paletaDiurna.tintaEscura)
    }
    function apagadoNo(sup) {
        const cor = escura(sup) ? paletaNoturna.borda : paletaDiurna.borda
        const a = luminancia(cor) + 0.05, b = luminancia(sup) + 0.05
        return Math.max(a, b) / Math.min(a, b) >= 4.5 ? cor : tintaSuaveNo(sup)
    }
    function vermelhoNo(sup) { return escura(sup) ? paletaNoturna.erro : paletaDiurna.erro }
    function verdeEscuroNo(sup) { return escura(sup) ? paletaNoturna.pronto : paletaDiurna.pronto }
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
    function azulEscuroDaFaixa(par) { return azulEscuroNo(faixa(par)) }
    function douradoDaFaixa(par) { return douradoNo(faixa(par)) }

    // ---- Seta de retorno (V-2 e V-4, 0.9.18; componente Seta.qml) ----
    // Área de toque: 40 × 40 px no computador, 48 × 48 dp no celular.
    readonly property int toqueSeta: celular ? 48 : 40
    // D-V1, decidida pelo dono na correção definitiva do botão de retorno
    // (07/11/2026): só a seta, como em comoficará.png, sem texto, legenda ou
    // nome de destino ao lado (Seta.qml).
    function setaNo(sup) { return tintaNo(sup) }

    // ---- Olho: esconde CPF/CNPJ, custo, lucro, comissões e saldos ----
    // Começa sempre escondido e vale para todas as telas.
    property bool oculto: true

    // H10 (7.2): o dado que entra num texto formatado (Text.StyledText) vai
    // escapado: "<", ">" e "&" aparecem como foram digitados, sem virar
    // marcação (uma variação "<i>P</i>" não deixa o resto em itálico).
    function escapar(t) {
        return String(t === undefined || t === null ? "" : t)
            .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
    }

    // CPF/CNPJ escondido, mantendo o formato ("•••.•••.•••-••").
    function sigilo(t) {
        return oculto && t ? String(t).replace(/[0-9A-Za-z]/g, "•") : (t || "")
    }
    // Texto com valores em reais dentro ("lucro R$ 12,00"): com o olho
    // fechado, os valores somem e o resto do texto fica.
    function sigiloTexto(t) {
        return oculto && t ? String(t).replace(/R\$ ?-?[\d.]+,\d\d/g, "R$ •••") : (t || "")
    }
    // Valor em dinheiro escondido (sem dar ideia do tamanho).
    function valor(t) {
        return oculto && t !== undefined && t !== null && String(t) !== "" ? "•••,••" : (t === undefined || t === null ? "" : String(t))
    }
    // Percentual escondido.
    function pct(t) {
        return oculto && t ? "••" : (t || "")
    }

    // ---- Tamanho da janela (a janela principal atualiza) ----
    // Estreito = celular em pé ou janela pequena: as telas viram uma coluna
    // só, que rola como um feed.
    property real largura: 1280
    property real altura: 760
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

    // ---- Medidas ----
    readonly property real raio: 11                 // cantos das faixas (3 mm no livro)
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
}
