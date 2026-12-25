import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Etiquetas de preço com código de barras, em folha A4 de etiquetas
// adesivas. Dá para começar numa folha já usada (escolhendo a primeira
// etiqueta livre).
FocusScope {
    id: tela
    property string parte: "pecas"
    readonly property var janela: ApplicationWindow.window
    // Vindo da peça ou da compra.
    property string produtoId: ""
    property string compraId: ""
    // [{ etiqueta: {...}, quantidade: n, edicao: "texto" }]. `edicao` só existe enquanto o que está escrito no campo
    // não é uma quantidade que dê para imprimir (vazio, "2.50", acima do limite): fica guardado como a pessoa deixou.
    property var itens: []
    // Caso 4 da navegação contextual (0.9.18): as peças que a pessoa quis e
    // que não saem agora (código a definir ou que leva a outra peça), com a
    // quantidade pedida. Ficam à parte, com a causa e onde resolver; nunca
    // são impressas. Ao voltar para esta tela, o núcleo confere de novo: a
    // que foi resolvida volta para a lista (a impressão continua no clique).
    property var bloqueadas: []
    // Como esta tela aparece no "voltar" da tela que ela abriu.
    readonly property string nomeNaNavegacao: "Etiquetas"
    property var opcoes: null
    property string modelo: "33"
    property int inicio: 1
    property bool comBarras: true
    property bool comLoja: false
    property bool mostrarAjuste: false

    readonly property var m: opcoes ? (opcoes.modelos.find(x => x.id === modelo) || opcoes.modelos[1]) : null
    readonly property int porFolha: m ? m.colunas * m.linhas : 33
    // A quantidade digitada muda o item no lugar (mudarQuantidade) e soma 1
    // aqui, para o total refazer a conta sem trocar a lista.
    property int versaoDasQuantidades: 0
    // O limite de cada impressão, somando as peças (o mesmo de `montar`, em nucleo/src/catalogo/etiquetas.rs).
    readonly property int maximoPorImpressao: 5000
    readonly property double soma: {
        versaoDasQuantidades
        return itens.reduce((s, i) => s + i.quantidade, 0)
    }
    // O que falta acertar antes de imprimir: primeiro a quantidade pela metade, depois o que passa do limite.
    readonly property var pelaMetade: {
        versaoDasQuantidades
        return itens.find(i => i.edicao !== undefined && lerQuantidade(i.edicao) === null)
    }
    readonly property bool passouDoLimite: {
        versaoDasQuantidades
        return !pelaMetade && (soma > maximoPorImpressao || itens.some(i => i.edicao !== undefined))
    }
    readonly property string acerto: pelaMetade
        ? "Complete a quantidade de " + pelaMetade.etiqueta.nome + ", como 12 ou 2.500. Se não for imprimir, digite 0."
        : passouDoLimite ? "Cada impressão leva até " + milhar(maximoPorImpressao)
                           + " etiquetas. Diminua a quantidade agora e imprima o restante depois." : ""
    // As etiquetas que saem agora: o topo, o botão, a folha em miniatura e o pedido usam este mesmo número.
    readonly property int total: acerto === "" ? soma : 0
    readonly property int folhas: total > 0 ? Math.ceil((inicio - 1 + total) / porFolha) : 0

    // 016 T081 F1 (dono, 09/12, "nada se perde"): a lista montada fica guardada nos Rascunhos. O ponto de partida é
    // a lista como a tela abriu (vinda da peça ou da compra): só o que a pessoa juntou depois disso vira rascunho.
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""
    readonly property bool rascunhoFalhou: rascunho.falhou
    RascunhoDaTela.ComparacaoDaFicha { id: partida }
    property bool _pronta: false
    readonly property bool alterado: {
        versaoDasQuantidades
        return _pronta && partida.mudou(dadosDaLista())
    }
    function dadosDaLista() {
        return Object.assign(retratoDaLista(), {
            ajusteX: decimos(ajusteX.texto), ajusteY: decimos(ajusteY.texto)
        })
    }
    function retratoDaLista() {
        const todas = itens.concat(bloqueadas)
        return {
            itens: todas.map(i => Object.assign({ produtoId: i.etiqueta.produtoId, quantidade: i.quantidade },
                                                i.edicao === undefined ? {} : { edicao: i.edicao })),
            modelo: modelo, inicio: inicio, barras: comBarras, loja: comLoja,
            ajusteX: ajusteX.texto, ajusteY: ajusteY.texto
        }
    }
    function guardarRascunhoAgora(anotar) {
        return rascunho.guardar(anotar)
    }
    RascunhoDaTela {
        id: rascunho
        janela: tela.janela
        tipo: "etiquetas"
        ondeDescarta: "etiquetas"
        desativadoId: tela.trabalhoDesativadoId
        titulo: function () {
            const n = tela.itens.length + tela.bloqueadas.length
            return n === 0 ? "Etiquetas" : (n === 1 ? "Etiquetas de " + (tela.itens.concat(tela.bloqueadas))[0].etiqueta.nome
                                                   : "Etiquetas de " + n + " peças")
        }
        retrato: function () {
            return Object.assign(tela.retratoDaLista(), {baseEtiquetas: partida.base})
        }
        temOQueGuardar: function () { return tela.alterado }
    }
    onItensChanged: if (_pronta) rascunho.mudou()
    onBloqueadasChanged: if (_pronta) rascunho.mudou()
    onVersaoDasQuantidadesChanged: if (_pronta) rascunho.mudou()
    onModeloChanged: if (_pronta) rascunho.mudou()
    onInicioChanged: if (_pronta) rascunho.mudou()
    onComBarrasChanged: if (_pronta) rascunho.mudou()
    onComLojaChanged: if (_pronta) rascunho.mudou()

    // A lista anotada volta: cada peça é conferida de novo (a que não sai agora fica à parte, com a causa de agora;
    // a que não existe mais sai).
    function retomar(est) {
        if (est.baseEtiquetas && typeof est.baseEtiquetas === "object")
            partida.fixar(est.baseEtiquetas)
        if (est.ajusteX !== undefined)
            ajusteX.texto = String(est.ajusteX)
        if (est.ajusteY !== undefined)
            ajusteY.texto = String(est.ajusteY)
        if (typeof est.modelo === "string" && opcoes && opcoes.modelos.some(x => x.id === est.modelo))
            modelo = est.modelo
        if (typeof est.inicio === "number" && est.inicio >= 1)
            inicio = est.inicio
        if (typeof est.barras === "boolean")
            comBarras = est.barras
        if (typeof est.loja === "boolean")
            comLoja = est.loja
        const lista = []
        const fora = []
        for (const i of (Array.isArray(est.itens) ? est.itens : [])) {
            const r = Api.chamar("etiqueta_previa", { id: String(i.produtoId || "") })
            if (!r.ok)
                continue
            // A quantidade volta inteira. Se não der para ler, o campo volta vazio, para a pessoa completar.
            const certa = Number.isSafeInteger(i.quantidade) && i.quantidade >= 0
            const item = { etiqueta: r.dados, quantidade: certa ? i.quantidade : 0 }
            if (typeof i.edicao === "string" || !certa)
                item.edicao = String(i.edicao ?? "")
            if (r.dados.bloqueio)
                fora.push(item)
            else
                lista.push(item)
        }
        itens = lista
        bloqueadas = fora
    }

    function carregar() {
        const r = Api.chamar("etiquetas_opcoes")
        if (r.ok) {
            opcoes = r.dados
            modelo = r.dados.modelo
            comBarras = r.dados.barras
            comLoja = r.dados.loja
            ajusteX.texto = r.dados.ajusteX ? String(r.dados.ajusteX / 10).replace(".", ",") : ""
            ajusteY.texto = r.dados.ajusteY ? String(r.dados.ajusteY / 10).replace(".", ",") : ""
        }
        if (produtoId !== "") {
            adicionar(produtoId, 1)
            produtoId = ""
        }
        if (compraId !== "") {
            const c = Api.chamar("etiquetas_da_compra", { id: compraId })
            compraId = ""
            if (c.ok) {
                // Peça com código a definir ou repetido: não entra (o leitor
                // pegaria a peça errada); fica à parte, com a causa.
                itens = c.dados.filter(x => !x.etiqueta.bloqueio)
                bloqueadas = c.dados.filter(x => !!x.etiqueta.bloqueio)
            }
        }
        partida.fixar(dadosDaLista())
        if (rascunhoRecuperado && rascunhoRecuperado.estado) {
            const rec = rascunhoRecuperado
            rascunhoRecuperado = null
            rascunho.rascunhoId = rec.resumo ? (rec.resumo.id || "") : ""
            retomar(rec.estado)
            rascunho.status = rec.resumo && rec.resumo.atualizadoTexto
                              ? "Rascunho retomado (" + rec.resumo.atualizadoTexto + ")" : "Rascunho retomado"
        }
        _pronta = true
        // Revisão 11, 2.2.B: o gerente conferindo a lista de um usuário desativado parte do retrato aberto.
        if (trabalhoDesativadoId !== "")
            rascunho.fixarInicioDesativado()
    }

    // A linha onde somar. A que está com a quantidade por acertar fica como a pessoa deixou: a soma vai para outra linha.
    function linhaDaPeca(lista, id) {
        return lista.findIndex(x => x.etiqueta.produtoId === id && x.edicao === undefined)
    }

    function adicionar(id, quantidade) {
        const lista = itens.slice()
        const i = linhaDaPeca(lista, id)
        if (i >= 0) {
            lista[i] = { etiqueta: lista[i].etiqueta, quantidade: lista[i].quantidade + quantidade }
        } else {
            const r = Api.chamar("etiqueta_previa", { id: id })
            if (!r.ok) {
                janela.avisar(r.erro, "erro")
                return
            }
            if (r.dados.bloqueio) {
                janela.avisar(r.dados.nome + ": " + r.dados.bloqueio, "erro")
                bloquear(r.dados, quantidade)
                return
            }
            lista.push({ etiqueta: r.dados, quantidade: quantidade })
        }
        itens = lista
    }

    // Guarda à parte a peça que não sai agora (somando, se já estava).
    function bloquear(etiqueta, quantidade) {
        const lista = bloqueadas.slice()
        const i = linhaDaPeca(lista, etiqueta.produtoId)
        if (i >= 0)
            lista[i] = { etiqueta: etiqueta, quantidade: lista[i].quantidade + quantidade }
        else
            lista.push({ etiqueta: etiqueta, quantidade: quantidade })
        bloqueadas = lista
    }

    function tirarBloqueada(indice) {
        const lista = bloqueadas.slice()
        lista.splice(indice, 1)
        bloqueadas = lista
    }

    // De volta de Duplicatas ou da peça: o núcleo confere cada uma de novo.
    // A que já pode sair volta para a lista com a quantidade pedida; a que
    // continua bloqueada fica (com a causa de agora). Nada é impresso aqui.
    function reconferirBloqueadas() {
        if (bloqueadas.length === 0)
            return
        const ficam = []
        const voltaram = []
        let lista = itens.slice()
        for (const b of bloqueadas) {
            const r = Api.chamar("etiqueta_previa", { id: b.etiqueta.produtoId })
            if (!r.ok)
                continue        // a peça não existe mais: sai da lista
            if (r.dados.bloqueio) {
                ficam.push(Object.assign({}, b, { etiqueta: r.dados }))
                continue
            }
            const i = b.edicao === undefined ? linhaDaPeca(lista, r.dados.produtoId) : -1
            if (i >= 0)
                lista[i] = { etiqueta: r.dados, quantidade: lista[i].quantidade + b.quantidade }
            else
                lista.push(Object.assign({}, b, { etiqueta: r.dados }))
            voltaram.push(r.dados.nome)
        }
        itens = lista
        bloqueadas = ficam
        if (voltaram.length > 0)
            janela.avisar((voltaram.length === 1 ? voltaram[0] + " já pode sair: voltou" : voltaram.join(", ") + " já podem sair: voltaram")
                          + " para a lista. Imprima quando quiser.", "ok")
    }

    // Onde resolver: a causa (Simultaneidade › Duplicatas › Códigos das
    // peças) ou o cadastro da peça. Esta tela fica na pilha, com a lista.
    // B-1 da revisão (C8): com o código da etiqueta bloqueada, a linha dele vem destacada em Duplicatas.
    function verDuplicatas(codigo, barras) {
        const alvo = codigo || barras ? "codigo:|" + (codigo || "") + "|" + (barras || "") : ""
        janela.abrir("TelaConfiguracoes", { secao: "duplicatas", alvo: alvo })
    }
    function abrirPeca(id) {
        janela.abrir("TelaPeca", { produtoId: id })
    }

    // B8B1-09 (auditoria, 0.9.18): trocar `itens` a cada tecla recriava as
    // linhas da lista e o campo que estava sendo digitado perdia o foco
    // (digitar "12" ficava "1"). Agora a quantidade muda no próprio item.
    function mudarQuantidade(indice, texto) {
        if (indice < 0 || indice >= itens.length)
            return
        const item = itens[indice]
        const n = lerQuantidade(texto)
        if (n !== null && n <= maximoPorImpressao) {
            item.quantidade = n
            // Uma chave só, sempre a mesma: este `delete` aguenta (qml_chaves_que_saem.py).
            delete item.edicao
        } else {
            item.edicao = texto
        }
        versaoDasQuantidades++
    }
    // "2.500" vale 2.500 (o ponto separa os milhares). Vazio, letra ou número pela metade não é quantidade: null.
    function lerQuantidade(texto) {
        const t = texto.trim()
        return /^(\d+|[1-9]\d{0,2}(\.\d{3})+)$/.test(t) ? Number(t.replace(/\./g, "")) : null
    }
    function milhar(n) {
        return String(n).replace(/\B(?=(\d{3})+$)/g, ".")
    }
    // Na peça que não sai agora: a quantidade como a pessoa pediu, mesmo acima do limite de uma impressão.
    function quantidadeDaPresa(i) {
        if (i.edicao === undefined)
            return milhar(i.quantidade) + (i.quantidade === 1 ? " etiqueta" : " etiquetas")
        return lerQuantidade(i.edicao) === null ? "quantidade por completar" : i.edicao.trim() + " etiquetas"
    }

    function tirar(indice) {
        const lista = itens.slice()
        lista.splice(indice, 1)
        itens = lista
    }

    // Leitor de código de barras: soma 1; senão abre a busca.
    function confirmarBusca() {
        const t = busca.texto.trim()
        if (t === "") {
            escolher.abrirCom("", "")
            return
        }
        const r = Api.chamar("produto_por_codigo", { texto: t })
        if (r.ok && r.dados.id) {
            adicionar(r.dados.id, 1)
            busca.texto = ""
        } else {
            escolher.abrirCom("", t)
            busca.texto = ""
        }
    }

    function decimos(t) {
        const v = parseFloat(String(t || "").replace(",", "."))
        return isNaN(v) ? 0 : Math.round(v * 10)
    }

    function imprimir() {
        if (total === 0)
            return
        const pedido = {
            itens: itens.filter(i => i.quantidade > 0).map(i => ({ produtoId: i.etiqueta.produtoId, quantidade: i.quantidade })),
            modelo: modelo, inicio: inicio, barras: comBarras, loja: comLoja,
            ajusteX: decimos(ajusteX.texto), ajusteY: decimos(ajusteY.texto)
        }
        const r = JSON.parse(Sistema.imprimir("etiquetas", JSON.stringify(pedido)))
        if (!r.ok)
            janela.avisar(r.erro, "erro")
        else if (r.dados.impresso)
            janela.avisar("Enviado para a impressora." + depoisDeImprimir(), "ok")
    }
    // T081 F1: impressa, a lista sai dos Rascunhos (o que mudar daqui em diante volta a ser guardado). As que não saem
    // agora não foram impressas: continuam na tela e nos Rascunhos, e a saída ainda pergunta por elas. As enviadas saem
    // da lista, para não irem de novo com a que for resolvida, e o aviso conta isso.
    function depoisDeImprimir() {
        if (bloqueadas.length === 0) {
            rascunho.concluir()
            partida.fixar(dadosDaLista())
            return ""
        }
        // O trabalho de um usuário desativado não é regravado: continua inteiro nos Rascunhos, como estava.
        if (rascunho.desativadoId !== "")
            return " A lista continua nos Rascunhos, por causa das peças que não saem agora."
        partida.fixar(Object.assign(dadosDaLista(), { itens: [] }))
        itens = itens.filter(i => i.quantidade === 0)
        const guardou = rascunho.guardar()
        // Sem conseguir guardar agora, tenta de novo logo depois: o rascunho velho ainda tem as que já foram impressas.
        if (!guardou)
            rascunho.mudou()
        return " As peças enviadas saíram da lista. As que não saem agora continuam "
               + (guardou ? "guardadas." : "nesta tela, ainda fora dos Rascunhos.")
    }

    function aoEsc() {
        rascunho.sair("Descartar as etiquetas?", itens.length === 0 && bloqueadas.length > 0
                                                 ? "As peças que não saem agora ainda não foram impressas."
                                                 : "A lista de etiquetas ainda não foi impressa.")
    }
    function focarBusca() {
        busca.focar()
    }

    Shortcut {
        sequence: "F2"
        // B8B1-09 (auditoria, 0.9.18): como o botão "Imprimir", só com
        // etiqueta para imprimir.
        enabled: tela.StackView.status === StackView.Active && tela.total > 0
        onActivated: tela.imprimir()
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.margem
        // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
        anchors.bottomMargin: 0
        anchors.topMargin: Tema.margem - 12
        spacing: 14

        Cabecalho {
            titulo: "Etiquetas"
            subtitulo: "Preço e código de barras em folha A4 de etiquetas adesivas"
            Layout.fillWidth: true
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.alterado && rascunho.status !== ""
                text: rascunho.status
                color: rascunho.falhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: 6
            }
            Rotulo {
                readonly property bool estadoDoTopo: true
                id: resumoDoTopo
                objectName: "totalDeEtiquetas"
                visible: text !== ""
                // A frase inteira fica no fim da lista, que pode estar fora da vista: aqui vai o resumo dela.
                text: tela.acerto !== "" ? (tela.passouDoLimite ? "Até " + tela.milhar(tela.maximoPorImpressao) + " por vez" : "Complete a quantidade")
                      : tela.total === 0 ? ""
                      : tela.milhar(tela.total) + (tela.total === 1 ? " etiqueta" : " etiquetas") + " · " + tela.folhas + (tela.folhas === 1 ? " folha" : " folhas")
                // O lugar da frase mais comprida, sempre: enquanto a pessoa digita a quantidade, nada na tela sai do lugar.
                Layout.preferredWidth: Tema.fino ? -1 : Math.max(implicitWidth, Math.ceil(maiorResumo.advanceWidth))
                horizontalAlignment: Text.AlignRight
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: 6
                TextMetrics {
                    id: maiorResumo
                    font: resumoDoTopo.font
                    text: tela.milhar(tela.maximoPorImpressao) + " etiquetas · "
                          + tela.milhar(Math.ceil(tela.maximoPorImpressao / tela.porFolha) + 1) + " folhas"
                }
            }
            Botao {
                objectName: "imprimirEtiquetas"
                text: tela.total > 0 ? "Imprimir (" + tela.milhar(tela.total) + ")" : "Imprimir"
                icone: "impressora"
                atalho: "F2"
                enabled: tela.total > 0
                onClicked: tela.imprimir()
            }
        }

        // Celular: peças e folha em pílulas (uma parte de cada vez).
        Pilulas {
            nome: "O que mostrar"
            visible: Tema.estreito
            modelo: [{ id: "pecas", nome: "Peças (" + tela.itens.length + ")" }, { id: "folha", nome: "Folha e ajuste" }]
            atual: tela.parte
            onEscolhido: id => tela.parte = id
        }

        RowLayout {
            spacing: 18
            Layout.fillWidth: true
            Layout.fillHeight: true

            // ---------- Peças ----------
            ColumnLayout {
                visible: !Tema.estreito || tela.parte === "pecas"
                spacing: 10
                Layout.fillWidth: true
                Layout.fillHeight: true
                Campo {
                    id: busca
                    icone: "busca"
                    camera: true
                    altura: 50
                    tamanhoFonte: 17
                    dica: Tema.estreito ? "Código ou nome da peça" : "Passe o leitor na peça ou digite o nome e Enter"
                    Layout.fillWidth: true
                    onConfirmado: tela.confirmarBusca()
                }
                ListView {
                    ArrastoLista {}
                    id: lista
                    objectName: "listaDeEtiquetas"
                    // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
                    // O que falta acertar vem logo depois da última peça: a linha em que a pessoa digita não sai do lugar.
                    footer: Column {
                        width: lista.width
                        Rotulo {
                            objectName: "acertoDaQuantidade"
                            visible: text !== ""
                            text: tela.acerto
                            font.pixelSize: 14
                            font.letterSpacing: 0
                            font.capitalization: Font.MixedCase
                            elide: Text.ElideNone
                            wrapMode: Text.WordWrap
                            width: parent.width
                            topPadding: 10
                            leftPadding: Tema.estreito ? 12 : 18
                            rightPadding: leftPadding
                        }
                        FolgaDoFim { objectName: "fimDeListaDeEtiquetas" }
                    }
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 6
                    model: tela.itens
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar {}
                    delegate: Rectangle {
                        id: linha
                        required property var modelData
                        required property int index
                        readonly property var e: modelData.etiqueta
                        // `modelData` é uma cópia de quando a lista foi montada e não acompanha o que a pessoa digita. Ao
                        // rolar, a linha sai da vista e é feita de novo: a quantidade vem do item de verdade.
                        readonly property var item: tela.itens[index] ?? modelData
                        width: lista.width
                        implicitHeight: 62
                        radius: Tema.raio
                        // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                        readonly property bool par: (index + 1) % 2 === 0
                        color: Tema.faixa(linha.par)
                        palette.window: Tema.superficie(color)
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Tema.estreito ? 12 : 18
                            anchors.rightMargin: 10
                            spacing: Tema.estreito ? 8 : 12
                            ColumnLayout {
                                spacing: 0
                                Layout.fillWidth: true
                                Text {
                                    text: linha.e.nome
                                    textFormat: Text.PlainText
                                    color: Tema.tintaDaFaixa(linha.par)
                                    font.family: Tema.titulo
                                    font.weight: Font.Bold
                                    font.pixelSize: 19
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: ["cód. " + linha.e.codigo, linha.e.textoBarras !== linha.e.codigo ? "barras " + linha.e.textoBarras : ""].filter(x => !!x).join("  ·  ")
                                    textFormat: Text.PlainText
                                    color: Tema.tintaSuaveDaFaixa(linha.par)
                                    font.family: Tema.serifa
                                    font.italic: true
                                    font.pixelSize: 13
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                            }
                            Chip {
                                texto: linha.e.semPreco ? "sem preço" : ""
                                color: Tema.rosa
                                corTexto: Tema.vermelho
                            }
                            Text {
                                text: linha.e.semPreco ? "" : "R$ " + linha.e.preco
                                textFormat: Text.PlainText
                                color: Tema.tintaDaFaixa(linha.par)
                                font.family: Tema.texto
                                font.weight: Font.Bold
                                font.pixelSize: 16
                                Layout.preferredWidth: Tema.estreito ? -1 : 100
                                horizontalAlignment: Text.AlignRight
                            }
                            Campo {
                                objectName: "campoQuantidadeEtiqueta"
                                numerico: true
                                // Na janela estreita, o nome da peça fica com o espaço de sempre e "2.500" cabe inteiro:
                                // o campo não cresce, e o "etiq." sai (o topo já diz quantas etiquetas são).
                                sufixo: Tema.estreito ? "" : "etiq."
                                texto: linha.item.edicao ?? String(linha.item.quantidade)
                                Layout.preferredWidth: Tema.estreito ? 84 : 120
                                Layout.alignment: Qt.AlignVCenter
                                onEditado: tela.mudarQuantidade(linha.index, texto)
                            }
                            Botao {
                                tipo: "discreto"
                                icone: "lixeira"
                                text: ""
                                altura: 36
                                onClicked: tela.tirar(linha.index)
                            }
                        }
                    }
                    ColumnLayout {
                        anchors.centerIn: parent
                        width: Math.min(parent.width - 40, 560)
                        visible: lista.count === 0
                        spacing: 8
                        Titulo {
                            text: "Quais peças?"
                            font.pixelSize: 30
                            horizontalAlignment: Text.AlignHCenter
                            Layout.fillWidth: true
                        }
                        Nota {
                            text: (Tema.celular ? "Digite o código ou o nome da peça, ou use a câmera (cada leitura é mais uma etiqueta). " : "Passe o leitor no código de barras da peça (cada passada é mais uma etiqueta) ou digite o nome e Enter. ")
                                  + "Na compra lançada e no cadastro da peça também tem o botão Etiquetas."
                            horizontalAlignment: Text.AlignHCenter
                            Layout.fillWidth: true
                        }
                    }
                }

                // Caso 4 (0.9.18): as que não saem agora, com a causa e onde
                // resolver (opções; nada é liberado daqui).
                Faixa {
                    visible: tela.bloqueadas.length > 0
                    id: faixaBloqueadas
                    readonly property bool ehAviso: true
                    ProtecaoAviso { parent: faixaBloqueadas.notaDoSubtitulo }
                    // A faixa fica fixa. Só o título encaminha o arrasto
                    // à lista de peças, sem cobrir a contagem nem os motivos.
                    PointHandler {
                        parent: faixaBloqueadas.rotuloDoTitulo
                        enabled: lista.interactive && lista.contentHeight > lista.height
                        property real inicio
                        property bool rolando
                        onActiveChanged: {
                            if (active) {
                                rolando = false
                                lista.cancelFlick()
                                inicio = lista.contentY
                            }
                        }
                        onPointChanged: {
                            if (!active) return
                            const dy = point.scenePressPosition.y - point.scenePosition.y
                            const dx = point.scenePosition.x - point.scenePressPosition.x
                            if (!rolando && Math.abs(dy) <= Math.max(dragThreshold, Math.abs(dx)))
                                return
                            rolando = true
                            const fim = lista.originY + lista.contentHeight - lista.height
                            lista.contentY = Math.max(lista.originY, Math.min(fim, inicio + dy))
                        }
                    }
                    titulo: "Não saem agora"
                    subtitulo: tela.bloqueadas.length === 1 ? "1 peça" : tela.bloqueadas.length + " peças"
                    color: Tema.cartaoDestaque
                    corTitulo: Tema.vermelho
                    espacamento: 10
                    Layout.fillWidth: true
                    Layout.maximumHeight: Math.max(160, tela.height * 0.45)
                    recortarConteudo: true
                    Repeater {
                        model: tela.bloqueadas
                        // Linhas alternadas (V-6), como a lista de etiquetas acima.
                        delegate: Rectangle {
                            id: travada
                            required property var modelData
                            required property int index
                            readonly property bool par: (index + 1) % 2 === 0
                            color: Tema.faixa(travada.par)
                            palette.window: Tema.superficie(color)
                            radius: Tema.raio
                            Layout.fillWidth: true
                            implicitHeight: conteudoTravada.implicitHeight + 16
                            ColumnLayout {
                            id: conteudoTravada
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 4
                            Text {
                                text: travada.modelData.etiqueta.nome + " · " + tela.quantidadeDaPresa(travada.modelData)
                                textFormat: Text.PlainText
                                color: Tema.tintaDaFaixa(travada.par)
                                font.family: Tema.texto
                                font.weight: Font.DemiBold
                                font.pixelSize: 15
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Text {
                                readonly property bool ehAviso: true
                                ProtecaoAviso {}
                                text: travada.modelData.etiqueta.bloqueio
                                textFormat: Text.PlainText
                                color: Tema.tintaSuaveDaFaixa(travada.par)
                                font.family: Tema.texto
                                font.pixelSize: 13
                                wrapMode: Text.WordWrap
                                Layout.fillWidth: true
                            }
                            Flow {
                                spacing: 8
                                Layout.fillWidth: true
                                Botao {
                                    text: "Ver duplicatas"
                                    tipo: "secundario"
                                    altura: 36
                                    onClicked: tela.verDuplicatas(travada.modelData.etiqueta.codigo, travada.modelData.etiqueta.textoBarras)
                                }
                                Botao {
                                    text: "Abrir a peça"
                                    tipo: "secundario"
                                    altura: 36
                                    onClicked: tela.abrirPeca(travada.modelData.etiqueta.produtoId)
                                }
                                Botao {
                                    text: "Tirar"
                                    tipo: "discreto"
                                    altura: 36
                                    onClicked: tela.tirarBloqueada(travada.index)
                                }
                            }
                            }
                        }
                    }
                }
            }

            // ---------- Folha ----------
            Flickable {
                ArrastoLista {}
                id: rolagemDaFolha
                objectName: "rolagemDaFolha"
                // A área que rola corta o que passa dela: vai até onde chega a sombra dos cartões, dos dois lados.
                readonly property real folga: Math.min(Tema.margem, Tema.sombraCartao.desfoque)
                Layout.leftMargin: -folga
                Layout.rightMargin: -folga
                z: -1
                visible: !Tema.estreito || tela.parte === "folha"
                Layout.fillWidth: Tema.estreito
                Layout.preferredWidth: Tema.estreito ? -1 : 420 + 2 * folga
                Layout.fillHeight: true
                // 016 T011 (D20, caso D): a folga do fim depois do conteúdo.
                contentHeight: lado.implicitHeight + Tema.margem
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                FolgaDoFim { objectName: "fimDeRolagemDaFolha"; y: lado.implicitHeight }

                ColumnLayout {
                    id: lado
                    x: rolagemDaFolha.folga
                    width: rolagemDaFolha.width - 2 * rolagemDaFolha.folga
                    spacing: 14

                    Faixa {
                        titulo: "Folha de etiquetas"
                        Layout.fillWidth: true
                        Pilulas {
                            nome: "Modelo da folha"
                            pequenas: true
                            modelo: tela.opcoes ? tela.opcoes.modelos.map(x => ({ id: x.id, nome: x.nome })) : []
                            atual: tela.modelo
                            onEscolhido: id => {
                                tela.modelo = id
                                tela.inicio = 1
                            }
                        }
                        Nota {
                            text: tela.m ? tela.m.detalhe : ""
                            font.pixelSize: 13
                            Layout.fillWidth: true
                        }
                    }

                    Faixa {
                        titulo: "Começar na etiqueta " + tela.inicio
                        Layout.fillWidth: true
                        // A folha em miniatura.
                        Item {
                            Layout.fillWidth: true
                            implicitHeight: folha.height
                            Rectangle {
                                id: folha
                                readonly property real escala: Math.min(parent.width, 230) / 210
                                anchors.horizontalCenter: parent.horizontalCenter
                                width: 210 * escala
                                height: 297 * escala
                                radius: 4
                                color: Tema.papel
                                Repeater {
                                    model: tela.m ? tela.porFolha : 0
                                    delegate: Rectangle {
                                        required property int index
                                        readonly property int col: index % tela.m.colunas
                                        readonly property int lin: Math.floor(index / tela.m.colunas)
                                        readonly property bool usada: index + 1 < tela.inicio
                                        readonly property bool vai: index + 1 >= tela.inicio && index + 1 < tela.inicio + tela.total
                                        x: (tela.m.esquerda + col * (tela.m.largura + tela.m.espacoH)) * folha.escala
                                        y: (tela.m.topo + lin * (tela.m.altura + tela.m.espacoV)) * folha.escala
                                        width: tela.m.largura * folha.escala - 1
                                        height: tela.m.altura * folha.escala - 1
                                        radius: Math.min(width, height) * 0.18
                                        color: index + 1 === tela.inicio ? Tema.verdeEscuro
                                               : vai ? Qt.rgba(Tema.verdeEscuro.r, Tema.verdeEscuro.g, Tema.verdeEscuro.b, 0.35)
                                               : usada ? Tema.sombra(0.08) : Qt.rgba(Tema.dourado.r, Tema.dourado.g, Tema.dourado.b, 0.28)
                                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                                        PressaoLinha { id: pressaoLinha1 }
                                        TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) tela.inicio = index + 1 } }
                                    }
                                }
                            }
                        }
                        Nota {
                            text: "Folha já usada? Clique na primeira etiqueta livre."
                            font.pixelSize: 13
                            Layout.fillWidth: true
                        }
                    }

                    Faixa {
                        titulo: "Na etiqueta"
                        corTitulo: Tema.verdeEscuro
                        Layout.fillWidth: true
                        Marcar { text: "Código de barras"; checked: tela.comBarras; onToggled: tela.comBarras = checked }
                        Marcar { text: "Nome da loja"; checked: tela.comLoja; onToggled: tela.comLoja = checked }
                        // Prévia da primeira etiqueta.
                        Rectangle {
                            visible: tela.itens.length > 0 && !!tela.m
                            id: previa
                            readonly property var e: tela.itens.length > 0 ? tela.itens[0].etiqueta : null
                            readonly property var mm: tela.m || { largura: 63.5, altura: 25.4 }
                            readonly property real escala: Math.min(320 / mm.largura, 140 / mm.altura)
                            Layout.alignment: Qt.AlignHCenter
                            implicitWidth: mm.largura * escala
                            implicitHeight: mm.altura * escala
                            radius: 8
                            color: "white"
                            ColumnLayout {
                                anchors.fill: parent
                                anchors.margins: 1.6 * previa.escala
                                spacing: 0
                                Text {
                                    visible: tela.comLoja
                                    text: tela.janela ? (tela.janela.estado.loja || "").toUpperCase() : ""
                                    textFormat: Text.PlainText
                                    color: "#5C534A"
                                    font.family: Tema.texto
                                    font.weight: Font.DemiBold
                                    font.pixelSize: Math.max(6, 2.0 * previa.escala)
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: previa.e ? previa.e.nome : ""
                                    textFormat: Text.PlainText
                                    color: "#2A2622"
                                    font.family: Tema.texto
                                    font.weight: Font.DemiBold
                                    font.pixelSize: Math.max(7, (previa.mm.altura < 23 ? 2.3 : 2.7) * previa.escala)
                                    wrapMode: Text.WordWrap
                                    maximumLineCount: previa.mm.altura < 23 && tela.comBarras ? 1 : 2
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Item { Layout.fillHeight: true }
                                RowLayout {
                                    Layout.fillWidth: true
                                    Text {
                                        text: previa.e && !previa.e.semPreco ? "R$ " + previa.e.preco : ""
                                        textFormat: Text.PlainText
                                        color: "#2A2622"
                                        font.family: Tema.texto
                                        font.weight: Font.Bold
                                        font.pixelSize: (previa.mm.altura < 23 ? 3.9 : previa.mm.altura > 30 ? 6 : 4.6) * previa.escala * (tela.comBarras ? 1 : 1.25)
                                        Layout.fillWidth: true
                                    }
                                    Text {
                                        text: previa.e ? "cód. " + previa.e.codigo : ""
                                        textFormat: Text.PlainText
                                        color: "#5C534A"
                                        font.family: Tema.texto
                                        font.pixelSize: Math.max(6, 2.0 * previa.escala)
                                        Layout.alignment: Qt.AlignBottom
                                    }
                                }
                                // Barras
                                Item {
                                    visible: tela.comBarras
                                    Layout.fillWidth: true
                                    implicitHeight: (previa.mm.altura < 23 ? 5 : previa.mm.altura > 30 ? 11 : 6.6) * previa.escala
                                    Row {
                                        readonly property real modulo: previa.e ? Math.min(0.33 * previa.escala, parent.width / (previa.e.barras.length + 12)) : 1
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        height: parent.height
                                        Repeater {
                                            model: previa.e && tela.comBarras ? previa.e.barras.split("") : []
                                            delegate: Rectangle {
                                                required property var modelData
                                                width: parent.modulo
                                                height: parent.height
                                                color: modelData === "1" ? "#2A2622" : "transparent"
                                            }
                                        }
                                    }
                                }
                                Text {
                                    visible: tela.comBarras
                                    text: previa.e ? previa.e.textoBarras : ""
                                    textFormat: Text.PlainText
                                    // H22 (7.2): a prévia é sempre branca (o papel): cor fixa
                                    // escura, como as outras linhas dela (no AMOLED, Tema.tinta
                                    // é clara e o número sumia).
                                    color: "#2A2622"
                                    font.family: Tema.texto
                                    font.pixelSize: Math.max(6, 1.8 * previa.escala)
                                    Layout.alignment: Qt.AlignHCenter
                                }
                            }
                        }
                    }

                    Botao {
                        text: tela.mostrarAjuste ? "Esconder o ajuste fino" : "Saiu torto? Ajuste fino"
                        icone: tela.mostrarAjuste ? "cima" : "baixo"
                        tipo: "discreto"
                        Layout.leftMargin: -10
                        onClicked: tela.mostrarAjuste = !tela.mostrarAjuste
                    }
                    Faixa {
                        visible: tela.mostrarAjuste
                        titulo: "Ajuste fino da impressora"
                        Layout.fillWidth: true
                        RowLayout {
                            spacing: 12
                            Layout.fillWidth: true
                            Campo { id: ajusteX; onEditado: if (tela._pronta) rascunho.mudou(); rotulo: "Para a direita"; sufixo: "mm"; numerico: true; maximo: 5; dica: "0"; Layout.fillWidth: true }
                            Campo { id: ajusteY; onEditado: if (tela._pronta) rascunho.mudou(); rotulo: "Para baixo"; sufixo: "mm"; numerico: true; maximo: 5; dica: "0"; Layout.fillWidth: true }
                        }
                        Nota {
                            text: "Imprima numa folha comum, ponha por cima da folha de etiquetas contra a luz e veja quanto precisa mover. Use menos (−) para o outro lado."
                            font.pixelSize: 13
                            Layout.fillWidth: true
                        }
                    }
                }
            }
        }
    }

    EscolherPeca {
        id: escolher
        onEscolhida: id => tela.adicionar(id, 1)
    }

    StackView.onActivated: {
        if (janela && janela.retornandoDeF11)
            return
        // De volta de onde se resolve o código (caso 4): confere de novo.
        reconferirBloqueadas()
        busca.focar()
    }
    Component.onCompleted: carregar()
}
