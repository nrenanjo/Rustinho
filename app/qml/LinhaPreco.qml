import QtQuick
import QtQuick.Layouts
import rustinho

// Uma tabela de preço: percentual de lucro sobre o custo e preço de venda.
// Mexer no percentual calcula o preço; mexer no preço calcula o percentual.
GridLayout {
    id: linha
    property int tabela: 1
    property string nome: ""
    property string lucroInicial: ""
    property string precoInicial: ""
    property string custo: ""
    property bool destaque: false
    // D-09: o % de lucro só para quem vê os custos (o caixa vê só o preço).
    property bool verLucro: true
    // 0.9.20 ("Acompanhar tabela principal"): o que a pessoa digitou nesta linha ("preco", "lucro" ou "" = nada).
    // Escrever o mesmo valor de novo também conta como digitar; quem desfaz é o interruptor. O que ela digitou não muda
    // sozinho: se o custo muda, o preço digitado fica, e o lucro digitado refaz só o preço. A linha em que ninguém mexeu
    // sai sempre do valor da tabela (o gravado; na peça nova, o sugerido), e nunca do que a tela calculou no meio da
    // digitação. `custoDaTabela`: o custo com que ele foi formado. `gravada`: a peça já está no cadastro.
    property string digitado: ""
    property string lucroDaTabela: ""
    property string precoDaTabela: ""
    property string custoDaTabela: ""
    property bool gravada: false
    // O que foi digitado antes de a pessoa voltar a acompanhar a tabela (desligar devolve).
    property var guardado: null
    property alias campoLucro: lucro
    property alias campoPreco: preco
    readonly property string lucroTexto: lucro.texto
    readonly property string precoTexto: preco.texto

    signal editado()

    // O preço que não cabe inteiro ao lado do lucro vai para baixo dele: ao lado, só apareceria o fim ("69,00" de
    // "2.469,00"). No cartão mais estreito (a menor janela, o celular em pé), o principal fica sempre embaixo.
    // São os mesmos editores na principal e na tabela. O cálculo nunca depende da vista.
    property Item lugarDoLucro: null
    property Item lugarDoPreco: null
    property real larguraValor: 0
    readonly property bool resumo: lugarDoPreco !== null
    readonly property real precoPede: preco.entrada.contentWidth + preco.entrada.leftPadding + preco.entrada.rightPadding + Tema.e1
    readonly property bool emBloco: Tema.estreito || larguraValor < precoPede
    columns: emBloco ? 1 : 3
    columnSpacing: Tema.medida.vaoLinha
    rowSpacing: Tema.e2

    function mostrar(textoLucro, textoPreco) {
        if (lucro.texto !== textoLucro)
            lucro.texto = textoLucro
        if (preco.texto !== textoPreco)
            preco.texto = textoPreco
    }

    // Escreveu de novo o preço (ou o lucro) gravado, com o custo gravado: o par gravado fica como está. O lucro tem duas
    // casas, e refazer a conta mudaria em centavos um preço escrito à mão.
    function repetiu(campo, valorCusto) {
        if (!gravada || !igual("dinheiro", valorCusto, custoDaTabela))
            return false
        return campo === "preco" ? igual("dinheiro", preco.texto, precoDaTabela)
             : precoDaTabela !== "" && lucroDaTabela !== "" && igual("percentual", lucro.texto, lucroDaTabela)
    }
    // O que vai para o núcleo: o lucro repetido mantém o preço, e é o preço que a pessoa confirmou.
    function digitadoAoSalvar() {
        return digitado === "lucro" && repetiu("lucro", custo) ? "preco" : digitado
    }

    // A pessoa digitou o lucro ("lucro") ou o preço ("preco"): o outro sai dele.
    function recalcular(de, custoAtual) {
        const valorCusto = custoAtual !== undefined ? custoAtual : linha.custo
        if (repetiu(de, valorCusto)) {
            mostrar(de === "lucro" ? lucro.texto : lucroDaTabela, de === "preco" ? preco.texto : precoDaTabela)
            return
        }
        // Sem preço nesta tabela, também não há lucro.
        if (de === "preco" && preco.texto.trim() === "") {
            mostrar("", preco.texto)
            return
        }
        const r = Api.chamar("preco_calcular", { custo: valorCusto, lucro: lucro.texto, preco: preco.texto, de: de })
        if (r.ok)
            mostrar(de === "lucro" ? lucro.texto : r.dados.lucro, de === "preco" ? preco.texto : r.dados.preco)
    }

    function igual(tipo, a, b) {
        const numero = v => {
            const r = Api.chamar("numero_formatar", { tipo: tipo, texto: v })
            return r.ok ? r.dados.texto : v
        }
        return a.trim() === b.trim() || numero(a) === numero(b)
    }
    // O valor desta linha enquanto ninguém mexe nela. Com o custo gravado, é o gravado (nada é refeito).
    function valorDaTabela(custoAtual) {
        const tabela = { lucro: lucroDaTabela, preco: precoDaTabela }
        if (igual("dinheiro", custoAtual, custoDaTabela))
            return tabela
        const r = Api.chamar("preco_calcular", Object.assign({ custo: custoAtual, de: "custo" }, tabela))
        return r.ok ? r.dados : tabela
    }

    // O custo mudou. `custoAtual`: quem mexeu passa o valor na hora, porque a ligação `custo` só é atualizada depois do
    // sinal de edição.
    function seguirCusto(custoAtual) {
        if (digitado !== "") {
            recalcular(digitado, custoAtual)
            return
        }
        const v = valorDaTabela(custoAtual)
        mostrar(v.lucro, v.preco)
    }

    // Voltar a acompanhar a tabela numa ficha que ainda não foi salva, e desistir disso. Quem chama refaz pelo custo.
    function acompanharTabela() {
        if (digitado === "")
            return
        guardado = { lucro: lucro.texto, preco: preco.texto, digitado: digitado }
        digitado = ""
    }
    function devolverDigitado() {
        if (!guardado)
            return
        mostrar(guardado.lucro, guardado.preco)
        digitado = guardado.digitado
        guardado = null
    }
    function digitou(campo) {
        guardado = null
        digitado = campo
        recalcular(campo)
        editado()
    }

    function formatar(campo, tipo) {
        const r = Api.chamar("numero_formatar", { tipo: tipo, texto: campo.texto })
        if (r.ok && r.dados.texto !== campo.texto)
            campo.texto = r.dados.texto
    }

    Text {
        visible: !linha.resumo
        text: linha.nome + (linha.digitado !== "" ? "  ✎" : "")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font: linha.destaque ? Tema.letra.rotulo : Tema.letra.corpo
        color: Tema.tinta
        Layout.fillWidth: true
    }
    Campo {
        id: lucro
        enabled: linha.enabled
        parent: linha.lugarDoLucro || linha
        // OLHO-1: com o olho fechado, o % de lucro some com o título; o preço fica.
        visible: linha.verLucro && !Tema.ocultarGrupo("custos_ficha")
        sensivel: true
        grupoPrivado: "custos_ficha"
        rotulo: linha.resumo || linha.emBloco ? "Lucro" : ""
        entrada.Accessible.name: "Lucro · " + linha.nome
        tituloInteiro: true
        alturaDoTitulo: linha.resumo ? preco.tituloPede : 0
        sufixo: "%"
        numerico: true
        maximo: 12
        texto: linha.lucroInicial
        Layout.fillWidth: linha.resumo || linha.emBloco
        Layout.preferredWidth: Layout.fillWidth ? 0 : linha.larguraValor
        entrada.horizontalAlignment: linha.resumo ? Text.AlignLeft : Text.AlignRight
        onEditado: linha.digitou("lucro")
        onSaiu: linha.formatar(lucro, "percentual")
    }

    Campo {
        id: preco
        enabled: linha.enabled
        parent: linha.lugarDoPreco || linha
        // M1 da revisão (OLHO-1): com o olho fechado, o % de lucro (que leva o nome da tabela) some; o preço
        // passa a levar o nome da tabela, para não ficarem quatro campos só "Preço".
        // 016 T080 (D-T080-revenda, pedido do dono): com o olho fechado, o título do preço principal ("Preço de
        // revenda") some; o valor continua à vista e pode ser mudado.
        // Quem só tem acesso ao preço não precisa revelar custos para ver o nome da tabela.
        readonly property bool tituloCoberto: linha.verLucro ? Tema.ocultarGrupo("custos_ficha") : Tema.oculto
        rotulo: linha.resumo ? (tituloCoberto ? "" : linha.nome) : linha.emBloco ? "Preço" : ""
        entrada.Accessible.name: "Preço · " + linha.nome
        tituloInteiro: true
        alturaDoTitulo: linha.resumo && lucro.visible ? lucro.tituloPede : 0
        prefixo: "R$"
        numerico: true
        maximo: 18
        texto: linha.precoInicial
        Layout.fillWidth: linha.resumo || linha.emBloco
        Layout.preferredWidth: Layout.fillWidth ? 0 : linha.larguraValor
        entrada.horizontalAlignment: linha.resumo ? Text.AlignLeft : Text.AlignRight
        onEditado: linha.digitou("preco")
        onSaiu: linha.formatar(preco, "dinheiro")
    }
}
