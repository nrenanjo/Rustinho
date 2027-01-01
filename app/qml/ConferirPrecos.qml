import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// 0.9.20 (decisão do proprietário de 20/12/2026): o lucro sugerido das tabelas vale também para o que já está
// cadastrado, menos o que teve preço mudado à mão. Antes de gravar, a pessoa vê aqui quantos preços mudam, quantos
// ficam como estão e por quê. Quem entrou como gerente confirma sem repetir a senha.
//   mudar(dados, semMudanca, terminou, desistiu): o lucro sugerido mudou nas Configurações (quem grava é o config_salvar);
//   reaplicar(tabelas, terminou): "Reaplicar uma tabela", com o lucro já gravado;
//   acompanhar(produtoId, observacao, terminou): a peça volta a "Acompanhar tabela principal".
// Se os preços mudaram depois da conferência, nada foi gravado: a prévia é refeita e mostrada de novo. Fechar (a seta
// ou o Esc) desiste sem mudar nada, e o que a pessoa digitou na tela continua lá. A prévia mostra lucros: com o olho
// fechado ela não abre, e fechar o olho a fecha.
Painel {
    id: conferir
    objectName: "conferirPrecos"
    titulo: "Confira os preços"
    width: Math.min(620, Tema.largura - 24)

    property var pedido: null
    property string comando: ""
    property var dados: null
    // Onde a prévia conferida vai no pedido da gravação.
    property string campoDaPrevia: ""
    property var terminou: null
    property var semMudanca: null
    // Chamada uma vez, se a pessoa fechar sem confirmar ou se a prévia não puder abrir (o olho fechado): nada foi gravado.
    property var desistiu: null
    // Confirmada: fechar, agora, não é desistir.
    property bool confirmada: false
    property var previa: null
    signal previaDaLojaPronta()
    property string aviso: ""
    property string observacao: ""
    property int _vez: 0
    // "Reaplicar qual tabela?" abre com esta janelinha ainda fechada: o lugar dela é um item da tela (para reaplicar).
    property Item lugarDaEscolha: null

    readonly property bool acompanhando: !!pedido && pedido.acao === "acompanhar"
    readonly property bool coberto: Tema.ocultarGrupo(acompanhando ? "custos_ficha" : "resultados")
    onCobertoChanged: if (coberto && pedido) ocultarPrecos()
    readonly property var lucros: previa ? previa.lucros : []
    readonly property bool soServicos: lucros.length > 0 && lucros.every(l => l.servico)
    readonly property bool soPecas: lucros.every(l => !l.servico)

    function mudar(dadosDaLoja, semMudancaFn, terminouFn, desistiuFn) {
        comecar({ acao: "mudar", tabelas: dadosDaLoja.tabelas }, "config_salvar", dadosDaLoja, "previaPrecos", terminouFn)
        semMudanca = semMudancaFn
        desistiu = desistiuFn || null
        pedirPrevia("")
    }
    // `tabelas`: as gravadas (config_ler). Só as que têm lucro sugerido podem ser reaplicadas.
    function reaplicar(tabelas, terminouFn) {
        const lista = []
        for (const t of tabelas) {
            if (t.lucroPadrao)
                lista.push({ tabela: t.numero, servico: false, texto: t.nome + " · peças · " + t.lucroPadrao + "%" })
            if (t.lucroServico)
                lista.push({ tabela: t.numero, servico: true, texto: t.nome + " · serviços · " + t.lucroServico + "%" })
        }
        const usar = o => {
            const p = { acao: "reaplicar", tabela: o.tabela, servico: o.servico }
            conferir.comecar(p, "precos_aplicar", p, "previa", terminouFn)
            conferir.pedirPrevia("")
        }
        if (lista.length === 1)
            return usar(lista[0])
        escolherTabela.aoUsar = i => usar(lista[i])
        escolherTabela.abrir(lista.map(o => o.texto), -1)
    }
    function acompanhar(produtoId, observacaoTexto, terminouFn) {
        const p = { acao: "acompanhar", produtoId: produtoId }
        comecar(p, "precos_aplicar", p, "previa", terminouFn)
        observacao = observacaoTexto
        pedirPrevia("")
    }

    function comecar(pedidoNovo, comandoNovo, dadosNovos, campo, terminouFn) {
        pedido = pedidoNovo
        comando = comandoNovo
        dados = dadosNovos
        campoDaPrevia = campo
        terminou = terminouFn
        semMudanca = null
        desistiu = null
        observacao = ""
        _vez++
    }
    function desistir() {
        const f = desistiu
        desistiu = null
        if (f)
            f()
    }
    onClosed: {
        if (!confirmada)
            desistir()
    }
    function pedirPrevia(mensagem) {
        // Ao salvar a partir de outra aba, a prévia ainda não é uma tela exibida.
        // Só pedir os preços se o olho permitir. A resposta passa de novo pelo
        // contexto e pela auditoria antes de abrir, inclusive se a senha venceu.
        const daLoja = pedido.acao === "mudar"
        if (daLoja ? Tema.oculto || (Tema.protegidos && Tema.gruposProtegidos.includes("resultados")) : coberto) {
            ServicosDaTela.avisar("Para conferir os preços, toque antes em “Mostrar valores”.", "info")
            desistir()
            return
        }
        const vez = _vez
        Api.chamarDemorado("precos_previa", pedido, "Conferindo os preços…", r => {
            if (vez !== conferir._vez)
                return
            if (!r.ok) {
                conferir.terminou(r)
                return
            }
            if (!r.dados.precisaConfirmar && conferir.semMudanca) {
                conferir.semMudanca()
                return
            }
            if (daLoja)
                conferir.previaDaLojaPronta()
            conferir.previa = r.dados
            conferir.aviso = mensagem
            // O olho pode ter sido fechado durante a espera.
            if (coberto) {
                conferir.desistir()
                return
            }
            conferir.confirmada = false
            conferir.open()
        })
    }
    function confirmar() {
        const c = comando
        const marca = {}
        marca[campoDaPrevia] = previa.previa
        // A senha vale para este pedido exato: o que o gerente autoriza é o que se envia.
        const d = Api.comResumo(c, Api.comChave(Object.assign({}, dados, marca)))
        const gravar = () => {
            // A espera fica na janela, por baixo das janelinhas: esta sai antes.
            conferir.confirmada = true
            conferir.close()
            Api.chamarDemorado(c, d, "Gravando os preços…", r => conferir.respondeu(r))
        }
        const daLoja = ServicosDaTela.estado
        if (daLoja.usuario?.gerente)
            gravar()
        else
            senha.paraChamada(c, d, "Para confirmar, digite a senha de um gerente.", gravar, null)
    }
    function respondeu(r) {
        // A prévia venceu (os preços mudaram depois dela) ou não deu tempo: nada foi gravado, confere de novo.
        if (!r.ok && r.campo === "previaPrecos")
            pedirPrevia(r.erro)
        else
            terminou(r)
    }

    function numero(n) {
        return String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ".")
    }
    function itens(n) {
        return numero(n) + " " + (soServicos ? (n === 1 ? "serviço" : "serviços")
                                  : soPecas ? (n === 1 ? "peça" : "peças")
                                  : n === 1 ? "peça ou serviço" : "peças e serviços")
    }
    function textoDoLucro(l) {
        const escrito = v => v === "" ? "sem sugestão" : v + "%"
        return l.nome + " · " + (l.servico ? "serviços" : "peças") + ": "
               + (l.antes === l.depois ? escrito(l.depois) : escrito(l.antes) + " → " + escrito(l.depois))
    }
    function resumo() {
        if (!previa)
            return ""
        if (acompanhando)
            return previa.precosNovos === 0 ? "Daqui para a frente, os preços seguem as tabelas. Nenhum preço muda agora."
                                            : "Daqui para a frente, os preços seguem as tabelas. O que muda agora:"
        const n = previa.pecasComPrecoNovo
        const iguais = previa.alcancadas - n
        return (n === 0 ? "Nenhum preço já cadastrado muda."
                        : itens(n) + (n === 1 ? " muda de preço." : " mudam de preço."))
               + (iguais > 0 ? "\n" + itens(iguais) + (iguais === 1 ? " já tem este preço." : " já têm este preço.") : "")
    }
    // Quem fica como está, e por quê.
    function deFora() {
        if (!previa)
            return ""
        const f = previa.deFora
        if (acompanhando)
            return f.semCusto > 0 ? "Sem custo cadastrado, os preços continuam os mesmos."
                 : f.precoAberto > 0 ? "Com o preço digitado na hora da venda, os preços daqui continuam os mesmos." : ""
        const linhas = [
            [f.mudadasAMao, "com preço mudado à mão"], [f.precoAberto, "com preço digitado na hora da venda"],
            [f.semCusto, "sem custo cadastrado"], [f.juntadas, "que já fazem parte de outro cadastro"],
            [f.apagadas, "que não estão mais no cadastro"]
        ].filter(x => x[0] > 0).map(x => "•  " + itens(x[0]) + " " + x[1])
        if (f.acimaDoLimite > 0)
            linhas.push("•  " + numero(f.acimaDoLimite) + (f.acimaDoLimite === 1 ? " preço" : " preços")
                        + " fora do limite permitido")
        return linhas.length === 0 ? "" : "Ficam como estão:\n" + linhas.join("\n")
    }

    function ocultarPrecos() {
        escolherTabela.close()
        senha.close()
        conferir.close()
    }
    PedirGerente { id: senha }
    EscolherOpcao {
        id: escolherTabela
        parent: noVao ? folhaDoVao : conferir.lugarDaEscolha
        property var aoUsar: null
        titulo: "Reaplicar qual tabela?"
        onEscolhida: indice => aoUsar(indice)
    }

    contentItem: ColumnLayout {
        spacing: 14
        TextoErro {
            text: conferir.aviso
            Layout.fillWidth: true
        }
        Flickable {
            ArrastoLista {}
            id: rolagem
            objectName: "previaDosPrecos"
            Layout.fillWidth: true
            Layout.fillHeight: true
            // Do tamanho do conteúdo; a lista comprida rola aqui dentro, com o botão à vista.
            Layout.preferredHeight: Math.min(corpo.implicitHeight, 440)
            contentHeight: corpo.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            readonly property bool rola: contentHeight > height + 1
            ScrollBar.vertical: ScrollBar { policy: rolagem.rola ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
            ColumnLayout {
                id: corpo
                width: rolagem.width - (rolagem.rola ? 12 : 0)
                spacing: 10
                Text {
                    visible: !conferir.acompanhando && text !== ""
                    text: conferir.lucros.map(l => conferir.textoDoLucro(l)).join("\n")
                    textFormat: Text.PlainText
                    color: Tema.tintaNo(palette.window)
                    font.family: Tema.texto
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
                Nota {
                    objectName: "resumoDosPrecos"
                    text: conferir.resumo()
                    Layout.fillWidth: true
                }
                Repeater {
                    id: mudancas
                    model: conferir.previa ? conferir.previa.mudancas : []
                    delegate: Rectangle {
                        id: registro
                        required property var modelData
                        required property int index
                        readonly property bool par: (index + 1) % 2 === 0
                        objectName: "mudancaDePreco"
                        implicitHeight: linha.implicitHeight + 12
                        radius: Tema.raioCampo
                        color: Tema.faixa(registro.par, Tema.papel, "transparent")
                        palette.window: Tema.superficie(color)
                        Layout.fillWidth: true
                        GridLayout {
                            id: linha
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            columns: Tema.fino ? 1 : 2
                            columnSpacing: 12
                            rowSpacing: 2
                            Text {
                                text: conferir.acompanhando ? registro.modelData.nomeTabela
                                      : registro.modelData.codigo + " · " + registro.modelData.nome
                                        + (conferir.lucros.length > 1 ? " · " + registro.modelData.nomeTabela : "")
                                textFormat: Text.PlainText
                                color: Tema.tintaDaFaixa(registro.par)
                                font.family: Tema.texto
                                font.pixelSize: 14
                                wrapMode: Text.Wrap
                                Layout.fillWidth: true
                            }
                            Text {
                                text: (registro.modelData.antes === "" ? "sem preço" : "R$ " + registro.modelData.antes)
                                      + " → R$ " + registro.modelData.depois
                                textFormat: Text.PlainText
                                color: Tema.tintaDaFaixa(registro.par)
                                font.family: Tema.texto
                                font.pixelSize: 14
                                font.weight: Font.Bold
                            }
                        }
                    }
                }
                Nota {
                    visible: !!conferir.previa && conferir.previa.precosNovos > conferir.previa.mudancas.length
                    text: !conferir.previa ? "" : "A lista mostra " + conferir.numero(conferir.previa.mudancas.length)
                          + " dos " + conferir.numero(conferir.previa.precosNovos) + " preços que mudam."
                    font.pixelSize: 13
                    Layout.fillWidth: true
                }
                Nota {
                    objectName: "ficamComoEstao"
                    visible: text !== ""
                    text: conferir.deFora()
                    font.pixelSize: 14
                    Layout.fillWidth: true
                }
                Nota {
                    objectName: "observacaoDosPrecos"
                    visible: text !== ""
                    text: conferir.observacao
                    font.pixelSize: 14
                    Layout.fillWidth: true
                }
            }
        }
        Botao {
            objectName: "confirmarPrecos"
            visible: !!conferir.previa && conferir.previa.precisaConfirmar
            text: "Confirmar"
            icone: "check"
            Layout.alignment: Qt.AlignRight
            onClicked: conferir.confirmar()
        }
    }
}
