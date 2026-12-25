#!/usr/bin/env python3
"""024 T067. Os campos de preencher (01 §7.1): Campo, CampoNumero, AreaTexto, Selecao, Marcar, Rotulo e TextoErro.

- 44 de altura e cantos de 14, iguais no Campo, na Selecao e na AreaTexto; a altura que uma tela pede continua valendo;
- os seis estados, medidos na foto, nos quatro modos: o contorno passa de 3:1 contra o campo e contra o cartão; preenchido
  engrossa o fio sem mudar a cor; foco e erro acendem o brilho em volta; o desabilitado se apaga;
- o rótulo sai em caixa normal, 14, e o recado de erro tem a cor do erro da superfície e a lua fina ao lado;
- o Marcar tem 40 de área de clique e um anel de foco que aparece também na caixa marcada;
- "12,5" vira "12,50" ao sair do campo;
- a senha nunca copia nem cola: nem pelos botões, nem pelas teclas, nem pelo botão do meio, nem pelo menu do botão direito;
  o Ctrl+U e o Ctrl+K do Linux apagam sem copiar;
- na restauração (`podeVer`), a pessoa vê o que digita e pode esconder, pelo mouse e pelo teclado, sem perder o texto nem a
  posição do cursor. Mesmo à vista, a senha não se copia, nem se seleciona com o mouse, nem sai no despejo da tela.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_campos.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import rustinho

Item {
    width: 900; height: 640

    Rectangle {
        id: fundo
        anchors.fill: parent
        color: Tema.cartao
        palette.window: color
        Campo { id: campo; objectName: "campo"; x: 40; y: 40; width: 300; rotulo: "Nome da peça" }
        Selecao { id: selecao; objectName: "selecao"; x: 380; y: 40; width: 300; rotulo: "Unidade"; modelo: ["", "Unidade", "Caixa"] }
        AreaTexto { id: area; objectName: "area"; x: 40; y: 150; width: 300; rotulo: "Observações" }
        CampoNumero { id: numero; x: 380; y: 150; width: 200; rotulo: "Preço"; tipoNumero: "dinheiro" }
        Campo { id: baixo; x: 600; y: 150; width: 120; altura: 32 }
        Campo { id: senha; objectName: "senha"; x: 40; y: 330; width: 300; rotulo: "Senha"; senha: true; onConfirmado: confirmacoes++; onEditado: edicoes++ }
        Loader { id: aVista; x: 380; y: 330; width: 300 }
        Campo { id: convite; x: 40; y: 420; width: 300; rotulo: "Convite"; senha: true; podeColar: true }
        Marcar { id: marcar; x: 380; y: 420; text: "Mostrar inativas" }
        ColumnLayout {
            x: 40; y: 500; width: 260
            TextoErro { id: erro }
        }
        TextInput { id: prancheta; x: 700; y: 600; width: 100; height: 20 }
        Item { id: longe; x: 860; y: 600; width: 10; height: 10; focus: true }
    }
    Guia { id: guia }
    property int confirmacoes: 0
    property int edicoes: 0

    // O grabImage corta a foto nas medidas do item sem contar a escala: por aqui ela sai inteira.
    Item { id: lente; width: fundo.width * Screen.devicePixelRatio; height: fundo.height * Screen.devicePixelRatio }

  TestCase {
    name: "Campos024"
    when: windowShown
    readonly property var modos: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]
    property var ruins: []

    function luz(c) {
        const canal = v => v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)
        return 0.2126 * canal(c.r) + 0.7152 * canal(c.g) + 0.0722 * canal(c.b)
    }
    function razao(a, b) { const x = luz(a) + 0.05, y = luz(b) + 0.05; return Math.max(x, y) / Math.min(x, y) }
    function cor(c) { return typeof c === "string" ? Qt.lighter(c, 1) : c }
    function longeDe(a, b) { a = cor(a); b = cor(b); return Math.abs(a.r - b.r) + Math.abs(a.g - b.g) + Math.abs(a.b - b.b) }
    function todos(item, achar, lista) {
        lista = lista || []
        if (achar(item)) lista.push(item)
        for (const f of item.children) todos(f, achar, lista)
        return lista
    }
    function nosModos() { return modos.map(m => ({tag: m})) }
    function exigir(ok, texto) { if (!ok) ruins.push(texto) }
    function fechar(d) { compare(ruins.join("; "), "", d ? d.tag : "") }
    function init() { ruins = []; limpar() }
    function limpar() {
        Tema.largura = 1280; Tema.altura = 760; Tema.oculto = true
        fundo.color = Qt.binding(() => Tema.cartao)
        for (const c of [campo, area]) { c.enabled = true; c.erro = ""; c.texto = "" }
        campo.valido = false
        selecao.enabled = true; selecao.erro = ""; selecao.indice = 0
        senha.texto = ""; numero.texto = ""
        marcar.enabled = true; marcar.checked = false
        erro.text = ""
        aVista.sourceComponent = null
        confirmacoes = 0; edicoes = 0
        Api.respostas = {}
        longe.forceActiveFocus()
    }
    function cleanupTestCase() { Tema.tema = "dely" }

    // A caixa desenhada de cada campo e a foto dela, por colunas de píxeis a partir da borda esquerda (negativo = por fora).
    function caixas() { return [["Campo", campo, campo.entrada.background], ["Selecao", selecao, selecao.combo.background], ["AreaTexto", area, area.entrada.background]] }
    function borda(foto, caixa, x) {
        const e = Screen.devicePixelRatio, p = caixa.mapToItem(fundo, x + 0.5, caixa.height / 2)
        return foto.pixel(Math.floor(p.x * e), Math.floor(p.y * e))
    }

    function test_medidas() {
        for (const [nome, , caixa] of caixas()) {
            exigir(caixa.radius === 14, nome + " com cantos de " + caixa.radius)
            exigir(nome === "AreaTexto" ? caixa.height >= 84 : caixa.height === 44, nome + " com altura de " + caixa.height)
        }
        exigir(numero.entrada.background.height === 44 && numero.entrada.background.radius === 14, "CampoNumero")
        exigir(selecao.combo.font.pixelSize === campo.entrada.font.pixelSize, "letra da Selecao " + selecao.combo.font.pixelSize)
        exigir(baixo.entrada.background.height === 32 && baixo.entrada.background.radius <= 16, "a altura pedida pela tela não vale")
        fechar()
    }

    function estados(nome, c) {
        const com = {normal: () => {}, preenchido: () => { if (nome === "Selecao") c.indice = 1; else c.texto = "Filtro" },
                     focado: () => (c.combo || c.entrada).forceActiveFocus(), invalido: () => { c.erro = "Falta o nome." },
                     desabilitado: () => { c.enabled = false }}
        if (nome === "Campo")
            com.valido = () => { c.texto = "Filtro"; c.valido = true }
        return com
    }
    // A luz da guia abraça o campo: o contorno dela tem o canto do campo, no Campo e na Selecao.
    function test_luz_da_guia() {
        const antes = Tema.modoMovimento, cantos = []
        Tema.modoMovimento = "desligado"
        for (const c of [campo, selecao]) {
            guia.destacar(c, null, false, null, [c])
            tryVerify(() => guia.destacando && guia.luzes.length === 1, 3000, "a luz não acendeu")
            const l = todos(guia, i => i.objectName === "luzGuia")[0], caixa = c.caixaDaLuz
            cantos.push([l.width - caixa.width, l.height - caixa.height, l.raio - caixa.radius])
        }
        guia.semDestaque(true)
        tryVerify(() => !guia.destacando, 2000)
        Tema.modoMovimento = antes
        compare(cantos, [[0, 0, 0], [0, 0, 0]], "a luz não tem o tamanho e o canto do campo (largura, altura, canto)")
    }

    function test_estados_data() { return nosModos() }
    function test_estados(d) {
        Tema.tema = d.tag
        for (const sup of ["cartao", "fundo"]) for (const [nome, c, caixa] of caixas()) {
            fundo.color = Tema[sup]
            const visto = {}, com = estados(nome, c)
            for (const e in com) {
                limpar()
                fundo.color = Tema[sup]
                com[e]()
                compare(c.estado, e, nome)
                wait(30)
                const f = grabImage(lente)
                visto[e] = {fora: borda(f, caixa, -2), um: borda(f, caixa, 0), dois: borda(f, caixa, 1), dentro: borda(f, caixa, 4)}
            }
            const v = visto, n = nome + " em " + sup + ", "
            const contorno = {normal: Tema.contornoCampo, preenchido: Tema.contornoCampo, focado: Tema.foco, invalido: Tema.erro, valido: Tema.certo}
            for (const e in contorno) {
                if (!v[e])
                    continue
                exigir(longeDe(v[e].um, contorno[e]) < 0.02, n + e + ": contorno " + v[e].um + " em vez de " + contorno[e])
                exigir(razao(v[e].um, v[e].dentro) >= 3 && razao(v[e].um, fundo.color) >= 3, n + e + ": contorno fraco")
                // Só o normal tem o fio fino.
                exigir((longeDe(v[e].dois, v[e].um) < 0.02) === (e !== "normal"), n + e + ": fio de " + v[e].dois)
                // O brilho em volta é do foco e do erro.
                exigir((longeDe(v[e].fora, fundo.color) > 0.06) === (e === "focado" || e === "invalido"), n + e + ": por fora " + v[e].fora)
            }
            // No cartão claro o fundo do campo quase não muda: quem mostra o desabilitado é o contorno, a meio caminho.
            exigir(longeDe(v.desabilitado.dentro, v.normal.dentro) > 0.02 || longeDe(Tema.campo, fundo.color) < 0.05, n + "o desabilitado parece ligado")
            const forca = longeDe(v.desabilitado.um, fundo.color) / longeDe(v.normal.um, fundo.color)
            exigir(forca > 0.3 && forca < 0.7, n + "o contorno do desabilitado tem " + forca.toFixed(2) + " da força do normal")
        }
        // Escrito e apagado: o texto do campo desabilitado perde força, mas continua legível.
        limpar()
        for (const c of [campo, area]) {
            c.texto = "Filtro"
            const ligado = razao(c.entrada.color, c.entrada.background.color)
            c.enabled = false
            const desligado = razao(c.entrada.color, c.entrada.background.color)
            exigir(desligado < ligado && desligado >= 4.5, "texto desabilitado " + desligado.toFixed(2) + " e ligado " + ligado.toFixed(2))
        }
        fechar(d)
    }

    function test_rotulo_data() { return nosModos() }
    function test_rotulo(d) {
        Tema.tema = d.tag
        for (const [c, texto] of [[campo, "Nome da peça"], [selecao, "Unidade"], [area, "Observações"]]) {
            const r = todos(c, i => i.text === texto && i.font !== undefined)[0]
            verify(!!r, texto)
            exigir(r.font.capitalization === Font.MixedCase && r.font.letterSpacing === 0, texto + " em maiúsculas")
            exigir(r.font.pixelSize === 14 && r.font.weight === Font.DemiBold, texto + " com letra de " + r.font.pixelSize)
            exigir(razao(r.color, Tema.cartao) >= 4.5, texto + " apagado")
        }
        // O recado do erro fica junto do campo, na cor do erro daquela superfície.
        for (const c of [campo, selecao, area]) {
            c.erro = "Falta preencher."
            for (const sup of [Tema.cartao, cor(Tema.paletas.modos["dely-noite"].fundo), cor(Tema.paletas.modos.dely.fundo)]) {
                fundo.color = sup
                const r = todos(c, i => i.text === "Falta preencher." && i.visible)[0]
                exigir(!!r && Qt.colorEqual(r.color, Tema.vermelhoNo(sup)) && razao(r.color, sup) >= 4.5, "o recado do erro some")
            }
        }
        fechar(d)
    }

    function test_texto_do_erro_data() { return nosModos() }
    function test_texto_do_erro(d) {
        Tema.tema = d.tag
        compare(erro.visible, false)
        for (const texto of ["Falta o valor.", "O valor recebido é menor que o total da venda, e falta escolher como a pessoa vai pagar o resto."]) {
            erro.text = texto
            wait(30)
            compare(erro.font.pixelSize, 15)
            const luas = todos(erro, i => i.nome !== undefined && i.traco !== undefined && i.visible)
            compare(luas.length, 1, "sem o ícone")
            const lua = luas[0]
            verify(lua.nome === "luaFina" && lua.traco !== "" && Qt.colorEqual(lua.cor, erro.color))
            verify(erro.leftPadding >= lua.x + lua.width + 4, "o texto passa por cima da lua")
            // Na altura da primeira linha.
            const linha = erro.contentHeight / erro.lineCount
            verify(lua.y > -2 && lua.y + lua.height < linha + 2, "a lua não está na primeira linha")
        }
        verify(erro.lineCount > 1)
        for (const sup of [Tema.cartao, cor(Tema.paletas.modos["cerejeira-noite"].fundo), cor(Tema.paletas.modos.cerejeira.fundo)]) {
            fundo.color = sup
            verify(Qt.colorEqual(erro.color, Tema.vermelhoNo(sup)) && razao(erro.color, sup) >= 4.5, "a cor não é a da superfície")
        }
    }

    function test_marcar_data() { return nosModos() }
    function test_marcar(d) {
        Tema.tema = d.tag
        const q = marcar.indicator
        exigir(marcar.height >= 40 && marcar.width >= 40, "área de " + marcar.width + "x" + marcar.height)
        exigir(q.width === 22 && q.height === 22 && q.radius === 6, "quadradinho " + q.width + ", canto " + q.radius)
        for (const y of [2, marcar.height - 2]) {
            const antes = marcar.checked
            mouseClick(marcar, 11 + marcar.leftPadding, y)
            exigir(marcar.checked !== antes, "o clique a " + y + " não marca")
        }
        const p = (f, x) => { const o = q.mapToItem(fundo, x + 0.5, 11), e = Screen.devicePixelRatio; return f.pixel(Math.floor(o.x * e), Math.floor(o.y * e)) }
        for (const sup of ["cartao", "fundo"]) for (const marcado of [false, true]) {
            fundo.color = Tema[sup]
            marcar.checked = marcado
            longe.forceActiveFocus()
            wait(30)
            const sem = grabImage(lente)
            if (!marcado)
                exigir(razao(p(sem, 0), Tema[sup]) >= 3 && razao(p(sem, 0), Tema.campo) >= 3, "contorno fraco em " + sup)
            marcar.forceActiveFocus(Qt.TabFocusReason)
            wait(30)
            const com = grabImage(lente)
            let maior = 0
            for (let x = -5; x < 3; ++x)
                maior = Math.max(maior, razao(p(sem, x), p(com, x)))
            exigir(maior >= 3, "o foco não aparece na caixa " + (marcado ? "marcada" : "vazia") + " em " + sup + ": " + maior.toFixed(2))
        }
        fechar(d)
    }

    function test_numero() {
        Api.respostas = {numero_formatar: d => ({ok: true, dados: {texto: d.texto === "12,5" ? "12,50" : d.texto}})}
        mouseClick(numero.entrada)
        for (const t of ["1", "2", ",", "5"]) keyClick(t)
        compare(numero.texto, "12,5")
        keyClick(Qt.Key_Tab)
        compare(numero.entrada.activeFocus, false)
        compare(numero.texto, "12,50")
        // Vazio e recusa ficam como estão.
        for (const [antes, resposta] of [["", {ok: true, dados: {texto: "0,00"}}], ["abc", {ok: false, erro: "Prova"}]]) {
            Api.respostas = {numero_formatar: resposta}
            numero.texto = antes
            numero.entrada.forceActiveFocus()
            longe.forceActiveFocus()
            compare(numero.texto, antes)
        }
    }

    // ---- A senha ----
    function copiado() { prancheta.text = ""; prancheta.paste(); return prancheta.text }
    function porNaPrancheta(t) { prancheta.text = t; prancheta.selectAll(); prancheta.copy(); compare(copiado(), t); prancheta.text = "" }
    function semCopiarNemColar(c, nome) {
        const e = c.entrada
        c.texto = "cofre123"
        porNaPrancheta("OUTRA")
        e.forceActiveFocus()
        for (const [tecla, mod, oque] of [[Qt.Key_C, Qt.ControlModifier, "Ctrl+C"], [Qt.Key_X, Qt.ControlModifier, "Ctrl+X"],
                                          [Qt.Key_Insert, Qt.ControlModifier, "Ctrl+Insert"], [Qt.Key_Delete, Qt.ShiftModifier, "Shift+Delete"],
                                          [Qt.Key_V, Qt.ControlModifier, "Ctrl+V"], [Qt.Key_Insert, Qt.ShiftModifier, "Shift+Insert"]]) {
            c.texto = "cofre123"
            e.selectAll()
            keyClick(tecla, mod)
            exigir(copiado() === "OUTRA", nome + ": " + oque + " copiou")
            exigir(c.texto === "cofre123", nome + ": " + oque + " mudou o texto para " + c.texto)
            e.forceActiveFocus()
        }
        // O Ctrl+U e o Ctrl+K do Linux apagam (e avisam a tela da mudança), mas não levam a senha para a área de
        // transferência; no campo só de leitura, não fazem nada.
        let avisos = 0
        const contar = () => avisos++
        c.editado.connect(contar)
        for (const [tecla, oque, fica] of [[Qt.Key_U, "Ctrl+U", ""], [Qt.Key_K, "Ctrl+K", "cof"]]) {
            for (const fixo of [true, false]) {
                c.somenteLeitura = fixo
                c.texto = "cofre123"
                avisos = 0
                e.forceActiveFocus()
                e.deselect()
                e.cursorPosition = 3
                keyClick(tecla, Qt.ControlModifier)
                exigir(copiado() === "OUTRA", nome + ": " + oque + " copiou")
                exigir(c.texto === (fixo ? "cofre123" : fica) && avisos === (fixo ? 0 : 1),
                       nome + ": " + oque + (fixo ? " (só leitura)" : "") + " deixou '" + c.texto + "', com " + avisos + " avisos")
            }
        }
        c.editado.disconnect(contar)
        c.texto = "cofre123"
        e.forceActiveFocus()
        c.copiar()
        c.colar()
        exigir(copiado() === "OUTRA" && c.texto === "cofre123", nome + ": os botões copiam ou colam")
        exigir(!c.mostrarColar && !c.mostrarCopiar, nome + ": há botão de colar ou copiar")
        exigir(todos(c, i => i.nomeAcessivel !== undefined && i.visible && /Colar|Copiar/.test(i.nomeAcessivel)).length === 0, nome + ": botão à vista")
        // O menu do botão direito (Qt 6.9 ou mais novo) não abre.
        e.selectAll()
        mouseClick(e, 60, e.height / 2, Qt.RightButton)
        wait(60)
        const doQt = e.ContextMenu
        exigir(!doQt || !doQt.menu, nome + ": o menu do botão direito oferece copiar e colar")
        if (doQt && doQt.menu) {
            doQt.menu.close()
            tryVerify(() => !doQt.menu.visible)
        }
        // O botão do meio, que no Linux cola o que está selecionado, para num lugar que não faz nada.
        const guardas = todos(e, i => i.acceptedButtons === Qt.MiddleButton && i.enabled && i.visible && i.width === e.width && i.height === e.height)
        exigir(guardas.length === 1, nome + ": o botão do meio chega ao texto")
    }
    function test_senha() {
        semCopiarNemColar(senha, "senha")
        compare(senha.entrada.echoMode, TextInput.Password)
        compare(todos(senha, i => i.nomeAcessivel !== undefined && i.visible).length, 0, "a senha comum não tem botão nenhum")
        // O convite continua aceitando colar, e nunca copia.
        porNaPrancheta("ABCD-1234")
        convite.colar()
        compare(convite.texto, "ABCD-1234")
        convite.entrada.selectAll()
        keyClick(Qt.Key_C, Qt.ControlModifier)
        porNaPrancheta("LIVRE")
        convite.copiar()
        compare(copiado(), "LIVRE")
        verify(!convite.mostrarCopiar && convite.mostrarColar)
        fechar()
    }

    Component { id: restaurar; Campo { objectName: "codigo"; rotulo: "Senha de um gerente ou código de recuperação"; senha: true; onConfirmado: confirmacoes++; Component.onCompleted: if (podeVer !== undefined) podeVer = true } }
    function test_ver_o_que_digita_data() { return nosModos() }
    function test_ver_o_que_digita(d) {
        Tema.tema = d.tag
        aVista.sourceComponent = restaurar
        const c = aVista.item, e = c.entrada
        verify(c.podeVer === true, "o campo não sabe mostrar a senha")
        const botao = findChild(c, "codigoVer")
        verify(!!botao && botao.visible)
        wait(50)
        // Nasce à vista.
        mouseClick(e, 40, e.height / 2)
        for (const t of ["r", "o", "s", "a"]) keyClick(t)
        compare(e.displayText, "rosa")
        compare(botao.nomeAcessivel, "Esconder o que digito")
        semCopiarNemColar(c, "à vista")
        // Selecionar com o mouse já copiaria, no Linux.
        e.deselect()
        mousePress(e, 14, e.height / 2); mouseMove(e, 60, e.height / 2); mouseRelease(e, 80, e.height / 2)
        compare(e.selectedText, "", "a senha à vista se seleciona com o mouse")
        // Selecionada pelo teclado, ela perde a seleção quando o botão do mouse é solto, que é quando o Linux copia. O
        // clique do teste não conta como mouse para o Qt: aqui vai só o sinal.
        c.texto = "cofre123"
        keyClick(Qt.Key_A, Qt.ControlModifier)
        compare(e.selectedText, "cofre123")
        e.released(null)
        compare(e.selectedText, "", "a senha à vista continua selecionada ao soltar o botão do mouse")
        verify(e.segredoNoDespejo === true, "a senha à vista sairia no despejo da tela")
        // Esconder com o mouse: o texto, o cursor e o foco ficam.
        c.texto = "cofre123"
        e.cursorPosition = 3
        mouseClick(botao)
        compare(e.echoMode, TextInput.Password)
        compare(e.displayText, "••••••••")
        compare(botao.nomeAcessivel, "Ver o que digito")
        compare(c.texto + e.cursorPosition + e.activeFocus, "cofre1233true")
        // E pelo teclado: o Tab chega ao botão, com o foco à vista; cada aperto troca uma vez só.
        keyClick(Qt.Key_Tab)
        verify(botao.activeFocus, "o Tab não chega ao botão")
        verify(botao.border.width === 2 && razao(botao.border.color, e.background.color) >= 3, "foco sem anel")
        for (const [tecla, modo] of [[Qt.Key_Space, TextInput.Normal], [Qt.Key_Return, TextInput.Password], [Qt.Key_Enter, TextInput.Normal]]) {
            keyClick(tecla)
            compare(e.echoMode, modo)
        }
        compare(c.texto, "cofre123")
        compare(confirmacoes, 0, "o Enter no botão não restaura nada")
        // O texto comprido não passa por baixo do botão.
        verify(e.width - e.rightPadding <= botao.x, "o texto passa por baixo do botão")
        fechar(d)
    }
  }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(bancada.rodar(raiz, CENA, casos=["Campos024::" + c for c in sys.argv[2:]]))
