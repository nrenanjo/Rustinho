#!/usr/bin/env python3
"""024 T063. O cartão, a sombra dele, o título de cartão e o cartão de número (01 §2.4 e §7.1), nos quatro modos.

- a 1 px da borda, nos quatro lados, o cartão se separa do papel de parede em pelo menos 1,20:1; hoje o alto dá 1,16 no
  Dely e 1,09 no Cerejeira ("cartão sem contraste", dono, 20/12);
- o cartão em destaque também, chapado e em degradê, no papel de parede, na linha alternada e dentro de cartão branco; e o
  quadro da decisão da compra, com o de dentro dele, em cada tipo de linha;
- a sombra some de vez onde o Tema diz que acaba; é uma imagem do tema em uso, sem camada fora da tela por cartão;
- o anel de foco aparece por inteiro, em cima de qualquer cor de cartão;
- o título do cartão tem 20 de altura, em caixa normal; o número é o da letra dos textos, e o olho continua a escondê-lo;
- cartões de número na mesma linha (a Linha das telas) têm a mesma altura, em uma fileira ou em duas, e a sobra da tela não
  os estica;
- num cartão baixo (o aviso de uma linha, de 40 a 46) ou estreito, a sombra não se parte num degrau seco: por fora, é a de
  um cartão grande, a do alto em cima e a de baixo embaixo; e os lados continuam a 1,20:1.

Roda a 100% e a 150% (a imagem em dobro). Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_cartao.py
[raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = """
import QtQuick
import QtQuick.Layouts
import QtTest
import rustinho

Item {
    width: 760; height: 520

    Rectangle {
        id: fundo
        anchors.fill: parent
        color: Tema.fundo
        // Como na janela do Rustinho: quem pinta um fundo diz a cor dele.
        palette.window: Tema.fundo
        SuperficieCartao { id: cartao; x: 60; y: 60; width: 240; height: 140 }
        Faixa {
            id: faixa
            x: 340; y: 20; width: 340
            titulo: "Dados da peça"
            subtitulo: "o que aparece na etiqueta"
            Rectangle { id: miolo; Layout.fillWidth: true; implicitHeight: 20 }
        }
        // Como nas telas: a Linha dos cartões em cima e, embaixo, uma lista que fica com a sobra.
        ColumnLayout {
            id: coluna
            x: 20; y: 280; width: 640; height: 600
            Linha {
                id: linha
                colunasEstreito: 2
                Layout.fillWidth: true
                CartaoNumero { id: total; rotulo: "Total"; valor: "1.234,50"; sensivel: true }
                CartaoNumero { id: comNota; rotulo: "Vencido"; valor: "99,00"; nota: "3 contas, a mais antiga de outubro"; notaEmbaixo: true }
                CartaoNumero { id: escondido; visible: false; rotulo: "Sumido"; alturaMinima: 200 }
                CartaoNumero { id: terceiro; rotulo: "Vence hoje"; valor: "1,00" }
                CartaoNumero { id: quarto; rotulo: "Próximos 7 dias"; valor: "2,00" }
            }
            Item { Layout.fillWidth: true; Layout.fillHeight: true }
        }
        Item {
            id: branco
            anchors.fill: parent
            visible: false
            Rectangle {
                id: folha
                anchors.fill: parent
                color: Tema.cartao
                palette.window: color
                SuperficieCartao { id: dentro; x: 60; y: 60; width: 240; height: 140; color: Tema.cartaoDestaque }
            }
        }
        LinhaItemCompra { id: compra; width: 520; visible: false; item: ({ordem:1, descricao:"Filtro", fator:"1"}) }
        // Cartões baixos e estreitos, longe uns dos outros, e um grande igual a eles para comparar.
        Rectangle {
            id: mesa
            anchors.fill: parent
            visible: false
            property color corDoCartao: Tema.cartao
            property bool naLinha: false
            palette.window: color
            SuperficieCartao { id: grande; x: 40; y: 40; width: 200; height: 120; color: mesa.corDoCartao; dentroDeLinha: mesa.naLinha }
            Repeater {
                id: baixos
                model: [24, 30, 36, 40, 44, 46, 50, 56]
                SuperficieCartao {
                    x: 40 + (index % 6) * 120; y: index < 6 ? 220 : 330; width: 60; height: modelData
                    color: mesa.corDoCartao; dentroDeLinha: mesa.naLinha
                }
            }
            Repeater {
                id: estreitos
                model: [24, 30, 36, 44, 50]
                SuperficieCartao { x: 270 + index * 96; y: 330; width: modelData; height: 80; color: mesa.corDoCartao; dentroDeLinha: mesa.naLinha }
            }
        }
    }

    // O grabImage corta a foto nas medidas do item sem contar a escala: por aqui ela sai inteira a 150%.
    Item { id: lente; width: fundo.width * Screen.devicePixelRatio; height: fundo.height * Screen.devicePixelRatio }

  TestCase {
    name: "Cartao024"
    when: windowShown
    readonly property var modos: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]

    function luz(c) {
        const canal = v => v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)
        return 0.2126 * canal(c.r) + 0.7152 * canal(c.g) + 0.0722 * canal(c.b)
    }
    function razao(a, b) { const x = luz(a) + 0.05, y = luz(b) + 0.05; return Math.max(x, y) / Math.min(x, y) }
    function todos(item, achar, lista) {
        lista = lista || []
        if (achar(item)) lista.push(item)
        for (const f of item.children) todos(f, achar, lista)
        return lista
    }
    function nosModos() { return modos.map(m => ({tag: m})) }
    // A cor a `d` píxeis da borda, no meio de cada lado (a foto é em píxeis da tela; as medidas, em unidades do Rustinho).
    function lados(foto, d) {
        const e = Screen.devicePixelRatio, c = cartao
        const p = (x, y) => foto.pixel(Math.floor(x * e), Math.floor(y * e))
        const meioX = c.x + c.width / 2, meioY = c.y + c.height / 2
        return {alto: p(meioX, c.y - d), baixo: p(meioX, c.y + c.height + d - 0.5),
                esquerda: p(c.x - d, meioY), direita: p(c.x + c.width + d - 0.5, meioY), dentro: p(meioX, meioY)}
    }
    function init() {
        Tema.largura = 1280; Tema.altura = 760
        fundo.color = Qt.binding(() => Tema.fundo)
        cartao.color = Qt.binding(() => Tema.cartao)
        cartao.focoDoCartao = false
        cartao.emDestaque = false
        branco.visible = false
        compra.visible = false
        mesa.visible = false
    }
    function cleanupTestCase() { Tema.tema = "dely"; Tema.oculto = true }

    function test_quatro_lados_data() { return nosModos() }
    function test_quatro_lados(d) {
        Tema.tema = d.tag
        const ruins = []
        for (const f of ["fundo", "fundoAlto", "fundoBaixo"]) {
            if (Tema[f] === undefined) continue
            fundo.color = Tema[f]
            wait(40)
            const l = lados(grabImage(fundo), 1)
            verify(Qt.colorEqual(l.dentro, Tema.cartao))
            for (const lado of ["alto", "baixo", "esquerda", "direita"]) {
                const r = razao(l.dentro, l[lado])
                if (!(r >= 1.2)) ruins.push(f + "/" + lado + " " + r.toFixed(2))
            }
        }
        compare(ruins.join("; "), "", "o cartão some do fundo")
    }

    // Os lados de `c` que não chegam a 1,20 a 1 px da borda.
    function fracos(foto, c, nome) {
        const e = Screen.devicePixelRatio, o = c.mapToItem(fundo, 0, 0), ruins = []
        const p = (x, y) => foto.pixel(Math.floor((o.x + x) * e), Math.floor((o.y + y) * e))
        const l = c.width, a = c.height
        const pares = {alto: [p(l / 2, -1), p(l / 2, 4)], baixo: [p(l / 2, a + 0.5), p(l / 2, a - 4)],
                       esquerda: [p(-1, a / 2), p(4, a / 2)], direita: [p(l + 0.5, a / 2), p(l - 4, a / 2)]}
        for (const lado in pares) {
            const r = razao(pares[lado][0], pares[lado][1])
            if (!(r >= 1.2)) ruins.push(nome + "/" + lado + " " + r.toFixed(2))
        }
        return ruins
    }

    function test_destaque_data() { return nosModos() }
    function test_destaque(d) {
        Tema.tema = d.tag
        let ruins = []
        // O papel de parede vai de um canto ao outro; a janela diz a cor do meio dele.
        for (const degrade of [false, true]) {
            cartao.emDestaque = degrade
            cartao.color = Tema.cartaoDestaque
            for (const f of ["fundo", "fundoAlto", "fundoBaixo"]) {
                fundo.color = Tema[f]
                wait(40)
                ruins = ruins.concat(fracos(grabImage(lente), cartao, f + (degrade ? "/degradê" : "")))
            }
        }
        cartao.emDestaque = false
        branco.visible = true
        for (const f of ["cartao", "zebra"]) {
            folha.color = Tema[f]
            wait(40)
            ruins = ruins.concat(fracos(grabImage(lente), dentro, f))
        }
        compare(ruins.join("; "), "", "o cartão em destaque some")
    }

    // Os quadros da compra (a decisão e, dentro dela, a pergunta do preço), em cada tipo de linha.
    function test_sombraDoCartao_data() { return nosModos() }
    function test_sombraDoCartao(d) {
        Tema.tema = d.tag
        const nome = (cor, atras, curta) => { const s = Tema.sombraDoCartao(cor, atras, curta); return s ? s.nome : "" }
        compare(nome(Tema.cartao, Tema.fundo), "cartao")
        compare(nome(Tema.cartao, Tema.zebra, true), "leve")
        compare(nome(Tema.cartaoDestaque, Tema.fundo), Tema.escuro ? "cartao" : "destaque")
        compare(nome(Tema.cartaoDestaque, Tema.cartao), Tema.escuro ? "cartao" : "destaque")
        compare(nome(Tema.destaqueNaLinha, Tema.cartao, true), Tema.escuro ? "leve" : "", "o quadro da linha já se separa pela cor")
        // Uma cena que não diz a cor de trás traz a do sistema, clara ou escura: vale a do papel de parede.
        for (const s of ["#efefef", "#202020"]) {
            compare(nome(Tema.cartao, Qt.lighter(s, 1)), "cartao")
            compare(nome(Tema.cartaoDestaque, Qt.lighter(s, 1)), Tema.escuro ? "cartao" : "destaque")
        }
    }

    function test_compra_data() { return nosModos() }
    function test_compra(d) {
        Tema.tema = d.tag
        compra.visible = true
        let ruins = []
        for (const [n, acao] of [[1, ""], [2, ""], [2, "ligar"], [3, "ligar"], [2, "ignorar"]]) {
            compra.item = {ordem: n, acao: acao, descricao: "Filtro", unidade: "UN", quantidade: "2", fator: "1", quantidadePecas: "2",
                           custoUnitario: "10,00", peca: acao !== "ligar" ? null : {id: "p", codigo: "PSL600", nome: "Filtro", unidade: "UN",
                           custoAtual: "12,00", custoBaixou: true, baixarPreco: false, precoAtual: "30,00", precoNovo: "30,00", precoSeBaixar: "25,00"}}
            assentar(fundo, 40)
            const quadros = todos(compra, i => i.focoDoCartao !== undefined && i.visible)
            compare(quadros.length, acao === "ligar" ? 2 : 1)
            const f = grabImage(lente)
            quadros.forEach((q, i) => ruins = ruins.concat(fracos(f, q, (acao || "falta decidir") + " " + n + (i ? " preço" : ""))))
        }
        compare(ruins.join("; "), "", "o quadro da compra some")
    }

    function test_sombra_data() { return nosModos() }
    function test_sombra(d) {
        Tema.tema = d.tag
        wait(40)
        const foto = grabImage(fundo), s = Tema.sombraCartao
        const perfil = []
        for (let i = 1; i <= s.desce + s.desfoque; i += 3) perfil.push(razao(lados(foto, i).baixo, Tema.fundo))
        for (let i = 1; i < perfil.length; ++i)
            verify(perfil[i] <= perfil[i - 1] + 0.004, "a sombra tem degrau: " + perfil.map(v => v.toFixed(3)))
        verify(perfil[0] > 1.03, "não há sombra embaixo")
        const fora = lados(foto, s.desce + s.desfoque + 1)
        verify(Qt.colorEqual(fora.baixo, Tema.fundo) && Qt.colorEqual(fora.esquerda, Tema.fundo), "a sombra passa de onde acaba")
        const imagens = todos(cartao, i => i.source !== undefined && String(i.source).indexOf("sombra-") >= 0)
        compare(imagens.length, 1)
        compare(imagens[0].status, Image.Ready)
        const cor = d.tag.endsWith("_noite") ? "noite" : d.tag
        verify(String(imagens[0].source).indexOf("sombra-cartao-" + cor) >= 0, "sombra de outro tema: " + imagens[0].source)
        compare(todos(cartao, i => i.layer !== undefined && i.layer.enabled).length, 0, "camada fora da tela por cartão")
        verify(todos(cartao, () => true).length <= 3, "o cartão ficou mais pesado")
    }

    // A sombra do cartão baixo ou estreito, por fora, contra a do grande: a do alto em cima, a de baixo embaixo (e a da
    // esquerda e a da direita, no estreito). Fica de fora só a faixa do meio, onde as duas se encontram.
    function test_baixo_data() { return nosModos() }
    function test_baixo(d) {
        Tema.tema = d.tag
        mesa.visible = true
        const e = Screen.devicePixelRatio, ruins = []
        for (const [nome, cor, atras, naLinha] of [["no fundo", "cartao", "fundo", false], ["destaque", "cartaoDestaque", "fundo", false],
                                                   ["destaque no branco", "cartaoDestaque", "cartao", false], ["na linha", "cartao", "zebra", true]]) {
            mesa.color = Tema[atras]
            mesa.corDoCartao = Tema[cor]
            mesa.naLinha = naLinha
            wait(40)
            const f = grabImage(lente), j = grande.jeitoDaSombra
            verify(j !== null, "sem sombra: " + nome)
            const p = (x, y) => f.pixel(Math.floor(x * e), Math.floor(y * e))
            const sombra = (c, x, y) => razao(p(c.x + x, c.y + y), mesa.color)
            // Até onde a sombra vai, de cada lado.
            const passos = ate => [1, 2, 3, 4, 6, 8, 10, 13, 16, 20, 24, 28].filter(v => v <= ate + 1)
            // O maior desvio de cada cartão, para dizer quais se partem.
            const pior = {}
            const comparar = (c, x, y, xg, yg) => {
                const v = Math.abs(sombra(c, x, y) - sombra(grande, xg, yg)), k = c.width + "x" + c.height
                if (!(k in pior) || v > pior[k]) pior[k] = v
            }
            for (let k = 0; k < baixos.count; ++k) {
                const c = baixos.itemAt(k), meio = c.height / 2
                verify(c.jeitoDaSombra === j)
                for (let y = -(j.desfoque - j.desce) - 2; y <= c.height + j.desce + j.desfoque + 2; ++y) {
                    if (y >= meio - 1 && y <= meio + j.desce + 1)
                        continue
                    const yg = y < meio ? y : grande.height - (c.height - y)
                    for (const dx of passos(j.desfoque)) {
                        comparar(c, -dx, y, -dx, yg)
                        comparar(c, c.width - 0.5 + dx, y, grande.width - 0.5 + dx, yg)
                    }
                }
                // E os lados continuam a 1,20:1 a 1 px (o mais baixo, de 24 e de 30, não existe nas telas).
                if (c.height >= 36)
                    for (const [lado, x0, x1] of [["esquerda", -1, 4], ["direita", c.width + 0.5, c.width - 4]]) {
                        const r = razao(p(c.x + x0, c.y + meio), p(c.x + x1, c.y + meio))
                        if (!(r >= 1.2)) ruins.push(nome + " " + c.height + "/" + lado + " " + r.toFixed(2))
                    }
            }
            for (let k = 0; k < estreitos.count; ++k) {
                const c = estreitos.itemAt(k), meio = c.width / 2
                for (let x = -j.desfoque - 2; x <= c.width + j.desfoque + 2; ++x) {
                    if (x >= meio - 1 && x <= meio + 1)
                        continue
                    const xg = x < meio ? x : grande.width - (c.width - x)
                    for (const dy of passos(j.desfoque - j.desce))
                        comparar(c, x, -dy, xg, -dy)
                    for (const dy of passos(j.desfoque + j.desce))
                        comparar(c, x, c.height - 0.5 + dy, xg, grande.height - 0.5 + dy)
                }
            }
            const partidos = Object.keys(pior).filter(k => !(pior[k] <= 0.005)).map(k => k + " " + pior[k].toFixed(3))
            if (partidos.length)
                ruins.push(nome + ": " + partidos.join(", "))
        }
        compare(ruins.join("; "), "", "a sombra do cartão baixo se parte")
    }

    function test_foco_data() { return nosModos() }
    function test_foco(d) {
        Tema.tema = d.tag
        for (const cor of [Tema.cartao, Tema.cartaoDestaque, Tema.atual]) {
            cartao.color = cor
            cartao.focoDoCartao = false
            wait(30)
            const e = Screen.devicePixelRatio
            cartao.focoDoCartao = true
            wait(30)
            const com = grabImage(fundo)
            // Do meio de cada lado para dentro: o anel aparece e contrasta com o cartão.
            for (const [nome, x, y, dx, dy] of [["alto", 180, 60, 0, 1], ["baixo", 180, 199, 0, -1], ["esquerda", 60, 130, 1, 0], ["direita", 299, 130, -1, 0]]) {
                let maior = 1
                for (let i = 0; i < 8; ++i)
                    maior = Math.max(maior, razao(com.pixel(Math.floor((x + dx * i) * e), Math.floor((y + dy * i) * e)), cor))
                verify(maior >= 3, "sem anel no lado " + nome + " em " + cor + ": " + maior.toFixed(2))
            }
            verify(Qt.colorEqual(com.pixel(Math.floor(180 * e), Math.floor(130 * e)), cor))
        }
    }

    function test_faixa() {
        const t = faixa.rotuloDoTitulo
        compare(t.font.pixelSize, 20)
        compare(t.font.weight, Font.DemiBold)
        compare(t.font.family, Tema.texto)
        compare(t.font.capitalization, Font.MixedCase)
        compare(t.font.letterSpacing, 0)
        compare(faixa.preenchimento, 26)
        compare(miolo.mapToItem(faixa, 0, 0).x, 26)
        compare(faixa.radius, 24)
        verify(faixa.notaDoSubtitulo.visible && t.mapToItem(faixa, 0, 0).x + t.width <= faixa.notaDoSubtitulo.mapToItem(faixa, 0, 0).x)
        Tema.largura = 400
        assentar(fundo, 20)
        compare(faixa.preenchimento, 16)
        // Estreito: o título comprido quebra e não passa por cima de nada.
        faixa.width = 200
        faixa.titulo = "Diferenças entre os caixas da loja"
        assentar(fundo, 30)
        verify(t.contentWidth <= t.width + 1 && t.mapToItem(faixa, 0, 0).y + t.height <= faixa.notaDoSubtitulo.mapToItem(faixa, 0, 0).y)
        faixa.width = 340
        faixa.titulo = "Dados da peça"
    }

    function numero(c) { return todos(c, i => i.text !== undefined && String(i.text).startsWith("R$"))[0] }
    function test_numero() {
        Tema.oculto = false
        assentar(fundo, 30)
        const n = numero(total)
        compare(n.font.family, Tema.texto)
        compare(n.font.weight, Font.Bold)
        compare(n.font.pixelSize, 28)
        compare(n.text, "R$ 1.234,50")
        Tema.oculto = true
        compare(n.text, "R$ •••,••", "o olho fechado mostra o valor")
        compare(total.height, comNota.height, "alturas diferentes na mesma linha")
        verify(comNota.notaInferior.visible && comNota.notaInferior.font.pixelSize >= 13)
        verify(comNota.notaInferior.mapToItem(comNota, 0, 0).y + comNota.notaInferior.height <= comNota.height, "a nota passa do cartão")
        verify(total.height < 200, "um cartão escondido não conta")
        // A Linha das telas: uma fileira, todos iguais e alinhados, sem esticar com a sobra de baixo.
        for (const c of [total, comNota, terceiro, quarto]) {
            compare(c.height, comNota.alturaPropria, "altura de " + c.rotulo)
            compare(c.y, total.y, "desalinhado: " + c.rotulo)
        }
        // Estreito, em duas fileiras: iguais em cada uma.
        Tema.largura = 400
        coluna.width = 360
        assentar(fundo, 60)
        verify(terceiro.y > total.y)
        compare(total.height, comNota.height, "alturas diferentes na mesma linha, estreito")
        compare(terceiro.height, quarto.height, "alturas diferentes na segunda linha, estreito")
        verify(total.height <= comNota.alturaPropria && terceiro.height <= comNota.alturaPropria, "a sobra da tela esticou os cartões")
        coluna.width = 640
        Tema.largura = 1280
        compare(total.radius, 20)
    }
  }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    casos = ["Cartao024::" + c for c in sys.argv[2:]]
    codigo = max(bancada.rodar(raiz, CENA, casos=casos, escala=e) for e in ("1", "1.5"))
    imagens = [f"sombra-{t}-{c}{f}.png" for t in ("leve", "cartao", "janelinha") for c in ("dely", "cerejeira", "noite") for f in ("", "@2x")]
    faltam = [i for i in imagens if not (raiz / "app/icone" / i).is_file()]
    if faltam:
        print("REPROVADO: faltam imagens da sombra: " + ", ".join(faltam))
    raise SystemExit(codigo or bool(faltam))
