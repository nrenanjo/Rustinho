import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// 016 T038 (R1.1–R1.31; contrato_telas.md §1 a §8 e §11): o assistente das pendências de identificação do XML.
// Uma tela só, com cinco páginas: a triagem (três montes), Peças novas (a tabela), Escolhas (uma de cada vez), o Fim e
// "Ver o que foi feito" (os lotes, com o Desfazer). O núcleo decide os montes (`xml_triagem`) e grava cada lote
// (`xml_lote_aplicar`); a tela só mostra, junta as decisões e guarda o trabalho no motor de recuperação (D6).
//
// M-43: a tabela de Peças novas tem no máximo 400 linhas no modelo. As linhas vêm em páginas de 200
// (`xml_pendencias_pagina`) para uma lista em memória (só ids e textos curtos); o modelo é uma janela que desliza.
// As marcas e os nomes ficam em dicionários por id, fora do modelo: "Cadastrar" manda o filtro inteiro com as
// desmarcadas e os nomes (M-27d), e não os ids da página visível.
FocusScope {
    id: tela
    objectName: "telaPendenciasXml"
    readonly property var daLoja: ServicosDaTela.estado
    readonly property string nomeNaNavegacao: "Assistente de XML"
    focus: true

    // Quem abre: a nota (o selo e a compra), um lote para ver (os avisos do Início) e o trabalho
    // guardado (o "Continuar" do Início).
    property string chaveNfe: ""
    property string verLote: ""
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""

    // "triagem" | "novas" | "escolhas" | "fim" | "lote"
    property string pagina: "triagem"
    // "carregando" | "pronto" | "vazio" | "velha" | "falha" | "gravando"
    property string estado: "carregando"
    property string textoGravando: ""
    property var refazer: null
    property bool abertoNoLote: false

    property var tri: null
    property var dic: ({})
    property var nomesFornecedor: ({})
    property string filtroFornecedor: ""
    property var certezasLote: null
    property string avisoRestaurado: ""

    // A sessão (o Fim e a barra "M de N resolvidas").
    property int totalInicial: -1
    // Quanto leva cada decisão das Escolhas. Este número só existe aqui (02f §8.2).
    readonly property int segundosPorDecisao: 20

    property var fornecedoresIniciais: ({})
    function atualizarTotais(leitura) {
        const totais = Object.assign({}, fornecedoresIniciais)
        for (const doc of Object.keys(leitura.porFornecedor)) {
            const c = leitura.porFornecedor[doc]
            const n = c.novas + c.escolhas + c.gerente + c.certezas
            totais[doc] = Math.max(totais[doc] || 0, n)
        }
        fornecedoresIniciais = totais
        if (totalInicial < 0)
            totalInicial = leitura.itens.length
    }
    function fornecedores() {
        const atuais = tri ? tri.porFornecedor : {}
        return Object.keys(Object.assign({}, fornecedoresIniciais, atuais)).map(doc => {
            const c = atuais[doc]
            const saldo = c ? c.novas + c.escolhas + c.gerente : 0
            return {id: doc, saldo, n: Math.max(fornecedoresIniciais[doc] || 0, saldo)}
        }).sort((a,b) => b.n - a.n || nomeDoFornecedor(a.id).localeCompare(nomeDoFornecedor(b.id)))
    }
    readonly property int totalBarra: {
        const doc = chaveDoc(filtroFornecedor)
        let total = 0
        for (const k of Object.keys(fornecedoresIniciais))
            if (!doc || chaveDoc(k) === doc)
                total += fornecedoresIniciais[k]
        return Math.max(restantes(), total)
    }
    function limitar(n) { return Math.max(0, Math.min(totalBarra, n)) }
    readonly property int feitas: limitar(totalBarra - restantes())
    readonly property int novasTri: limitar(contagem().novas)
    readonly property int terceiro: limitar(contagem().escolhas + contagem().gerente)
    // A largura de cada trecho da barra: na proporção, e nunca menor que 6. O zerado some.
    function trechosDaBarra(largura, vao) {
        const ns = [feitas, novasTri, terceiro], total = Math.max(1, feitas + novasTri + terceiro)
        const util = Math.max(0, largura - vao * (ns.filter(n => n > 0).length - 1))
        const pequenos = ns.filter(n => n > 0 && util * n / total < 6)
        const resto = util - 6 * pequenos.length, soma = Math.max(1, total - pequenos.reduce((a, b) => a + b, 0))
        return ns.map(n => n === 0 ? 0 : Math.max(6, util * n / total < 6 ? 6 : resto * n / soma))
    }
    readonly property var textosDoMotivo: ({
        possivel_duplicata_descricao: ["Já existe peça com a mesma descrição", "é a mesma ou é nova?"],
        fornecedor_ambiguo: ["O código do fornecedor está ligado a mais de uma peça", "qual delas?"],
        conflito_gtin_fornecedor: ["O código de barras aponta para uma peça e o código do fornecedor para outra", "qual vale?"],
        peca_desativada: ["A peça achada está desativada", "reativar ou escolher outra"],
        peca_juntada: ["A ligação da peça precisa de confirmação", "confira qual peça usar"],
        codigo_fraco_sem_gtin: ["Código do fornecedor curto demais e sem código de barras", "conferir antes"],
        gtin_ambiguo: ["O código de barras está em mais de uma peça", "qual delas?"],
        codigo_ambiguo: ["O código do fornecedor é o código original de mais de uma peça", "qual delas?"],
        codigo_original: ["O código do fornecedor é o código original de uma peça", "é ela?"],
        descricao_repetida_na_nota: ["Outra linha da nota tem a mesma descrição e outro código", "é a mesma peça?"],
        codigo_repetido: ["O fornecedor usou o mesmo código em peças diferentes", "qual é esta?"],
        codigo_de_outra_peca: ["O código já é de outra peça da loja", "é a mesma?"],
        peca_pelo_gtin: ["O código de barras achou uma peça", "é ela?"],
        certeza_desfeita: ["A associação automática foi desfeita", "qual é a peça?"],
        outro: ["Precisa da sua escolha", "qual é a peça?"]
    })
    function grupoDoMotivo(m) { return m === "codigo_so_de_simbolos" ? "codigo_fraco_sem_gtin" : textosDoMotivo[m] ? m : "outro" }
    // Em que linha de "As escolhas, por motivo" a escolha está. No motivo da peça desativada, a triagem também manda a que
    // foi juntada a outra: aí a peça não está desativada, e a pergunta é outra.
    function motivoDe(x) {
        if (x.motivo !== "peca_desativada")
            return grupoDoMotivo(x.motivo)
        const f = ficha(idDe((x.candidatos || [])[0]))
        return f && f.ativo === false && !f.juntadaCom && !f.apagada ? "peca_desativada" : "peca_juntada"
    }
    // Quantas de cada motivo: a conta é a do núcleo. Só a da peça desativada se abre em duas, olhando cada item dela.
    function motivos() {
        const n = {}
        for (const m of Object.keys(tri ? tri.porMotivo : {})) {
            if (m !== "peca_desativada")
                n[grupoDoMotivo(m)] = (n[grupoDoMotivo(m)] || 0) + tri.porMotivo[m]
            else
                for (const x of escolhas().filter(e => e.motivo === m))
                    n[motivoDe(x)] = (n[motivoDe(x)] || 0) + 1
        }
        return Object.keys(n).map(k => ({id: k, nome: textosDoMotivo[k][0], dica: textosDoMotivo[k][1], n: n[k]}))
                             .sort((a,b) => b.n - a.n || a.nome.localeCompare(b.nome))
    }
    // As escolhas iguais se resolvem juntas ("Fazer o mesmo nos outros"): são uma decisão só, e é ela que toma tempo.
    function tempoDasEscolhas() {
        const lista = escolhas()
        const decisoes = new Set(lista.map(chaveDaDecisao)).size
        if (decisoes === 0)
            return ""
        const minutos = Math.ceil(decisoes * segundosPorDecisao / 60)
        return pl(minutos, "Perto de 1 minuto", "Perto de " + minutos + " minutos")
               + (decisoes < lista.length ? ", com as escolhas repetidas agrupadas" : "")
    }

    component Letra: Text {
        textFormat: Text.PlainText
        font: Tema.letra.corpo
        wrapMode: Text.Wrap
        color: Tema.tintaNo(palette.window)
        Layout.fillWidth: true
        Layout.minimumWidth: 0
    }
    // Um dos três montes. Os botões entram pela propriedade padrão e ficam na base do cartão.
    component Monte: SuperficieCartao {
        id: monte
        required property int n
        required property color tom
        required property color fundo
        required property string desenho
        required property string chamada
        required property string nome
        required property string explicacao
        property string detalhe: ""
        default property alias botoes: base.data
        readonly property int folga: Tema.estreito ? 18 : 22
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.minimumWidth: 0
        Layout.preferredWidth: 1
        implicitHeight: coluna.implicitHeight + 2 * folga
        ColumnLayout {
            id: coluna
            x: monte.folga
            y: monte.folga
            width: monte.width - 2 * monte.folga
            height: monte.height - 2 * monte.folga
            spacing: 0
            RowLayout {
                Layout.fillWidth: true
                spacing: Tema.e3
                IconeCirculo {
                    objectName: "chip" + monte.objectName
                    nome: monte.desenho
                    tamanho: 36
                    cor: monte.tom
                    corDoCirculo: monte.fundo
                }
                Letra {
                    objectName: "tag" + monte.objectName
                    text: monte.chamada
                    font: Tema.letra.rotulo
                    color: !monte.n ? Tema.apagadoNo(monte.color) : monte.emDestaque ? Tema.azulEscuroNo(monte.color) : monte.tom
                }
            }
            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: Tema.e2
                spacing: Tema.e3
                Text {
                    objectName: "num" + monte.objectName
                    text: String(monte.n)
                    textFormat: Text.PlainText
                    font: Tema.letra.titulo
                    color: monte.n ? monte.tom : Tema.apagadoNo(monte.color)
                    Layout.alignment: Qt.AlignBaseline
                }
                Letra {
                    objectName: "nome" + monte.objectName
                    text: monte.nome
                    font: Qt.font({family: Tema.texto, weight: Font.DemiBold, pixelSize: 18})
                    Layout.alignment: Qt.AlignBaseline
                }
            }
            Letra {
                objectName: "nota" + monte.objectName
                Layout.topMargin: Tema.e2
                text: monte.n ? monte.explicacao : "Nada aqui por enquanto."
            }
            Item { Layout.fillHeight: true }
            Letra {
                objectName: "apoio" + monte.objectName
                visible: monte.n > 0 && text !== ""
                Layout.topMargin: Tema.e4
                text: monte.detalhe
                font: Tema.letra.rotulo
                color: Tema.tintaSuaveNo(monte.color)
            }
            Flow {
                id: base
                visible: monte.n > 0
                Layout.fillWidth: true
                Layout.topMargin: Tema.e3
                spacing: Tema.e2
            }
        }
    }
    // Um cartão com o título e uma lista embaixo, de um lado ao outro dele.
    component QuadroDeLista: SuperficieCartao {
        id: quadro
        property string titulo: ""
        property string nomeDoTitulo: ""
        property string desenho: ""
        property string apoio: ""
        default property alias conteudo: pilha.data
        implicitHeight: pilha.implicitHeight + radius
        ColumnLayout {
            id: pilha
            width: quadro.width
            spacing: 0
            GridLayout {
                Layout.fillWidth: true
                Layout.margins: Tema.estreito ? 14 : Tema.medida.folgaLinha
                Layout.bottomMargin: Tema.e3
                columns: Tema.estreito ? 1 : 2
                columnSpacing: Tema.e3
                rowSpacing: 2
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Tema.e2
                    Icone { nome: quadro.desenho; tamanho: 22; cor: Tema.azulEscuroNo(quadro.color) }
                    Letra { objectName: quadro.nomeDoTitulo; text: quadro.titulo; font: Tema.letra.tituloCartao }
                }
                Letra {
                    visible: text !== ""
                    text: quadro.apoio
                    font: Tema.letra.apoio
                    color: Tema.tintaSuaveNo(quadro.color)
                    Layout.fillWidth: Tema.estreito
                }
            }
        }
    }
    // A lista inteira, sem rolagem própria: quem rola é a página, e o SeguirFoco dela mostra a linha do cursor.
    component ListaInteira: ListaBase {
        // A função que lê as linhas. A lista só se refaz quando a triagem muda, e no mesmo lugar: com o modelo ligado aos
        // nomes, o olho aberto ou fechado refaria tudo e tiraria o cursor dela.
        required property var ler
        // Da maior conta: os números ficam numa coluna só, e o que vem antes deles também. A primeira linha é a que tem mais.
        readonly property real larguraDaConta: Math.ceil(medidaDaConta.advanceWidth)
        readonly property font letraDaConta: Qt.font({family: Tema.texto, weight: Font.DemiBold, pixelSize: 17})
        TextMetrics { id: medidaDaConta; font: letraDaConta; text: count > 0 ? String(model[0].n) : "" }
        Layout.fillWidth: true
        Layout.preferredHeight: contentHeight
        interactive: false
        footer: null
        // Ao receber o modelo, o Qt escolhe a primeira linha; aqui, nenhuma está escolhida até a pessoa andar na lista.
        Component.onCompleted: { model = ler(); currentIndex = -1; pronta = true }
        property bool pronta: false
        readonly property var triagem: tela.tri
        onTriagemChanged: if (pronta) refazerNoLugar(() => { model = ler() })
    }
    // A barra de ações de Peças novas e de Escolhas (02f §8.1): a explicação à esquerda e os botões à direita; na janela
    // estreita, um embaixo do outro.
    component BarraDeAcoes: Item {
        id: barraDeAcoes
        default property alias explicacao: ladoDoTexto.data
        property alias acoes: ladoDosBotoes.data
        property alias nomeDoCartao: cartaoDaBarra.objectName
        Layout.fillWidth: true
        implicitHeight: cartaoDaBarra.y + cartaoDaBarra.height + (Tema.baixo ? 8 : Tema.margem)
        SuperficieCartao {
            id: cartaoDaBarra
            x: Tema.margem
            y: Tema.baixo ? 0 : 8
            width: barraDeAcoes.width - 2 * x
            height: Math.max(Tema.baixo ? 0 : 86, conteudoDaBarra.implicitHeight + 2 * conteudoDaBarra.y)
            GridLayout {
                id: conteudoDaBarra
                x: Tema.estreito ? 14 : Tema.medida.folgaLinha
                y: Tema.baixo ? 6 : 14
                width: parent.width - 2 * x
                height: parent.height - 2 * y
                columns: Tema.estreito ? 1 : 2
                columnSpacing: Tema.medida.vaoLinha
                rowSpacing: 6
                ColumnLayout {
                    id: ladoDoTexto
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    spacing: 6
                }
                Flow {
                    id: ladoDosBotoes
                    // O Flow não diz a largura de que precisa: é a soma dos botões à vista.
                    readonly property real soma: Array.from(children).reduce((t, b) => b.visible ? t + b.implicitWidth + spacing : t, -spacing)
                    Layout.fillWidth: Tema.estreito
                    Layout.preferredWidth: Tema.estreito ? -1 : Math.max(0, soma)
                    Layout.alignment: Qt.AlignVCenter
                    spacing: 8
                    layoutDirection: Qt.RightToLeft
                }
            }
        }
    }
    property int associadas: 0
    property int cadastradas: 0
    property int escolhidas: 0
    property int descartadas: 0
    property int destravadas: 0
    property int destravadasProntas: 0
    property int precoAberto: 0
    property var pecasCriadas: []
    property var lotesDaSessao: ({})
    property var pulados: ({})

    // Peças novas: a lista inteira (ids) e os textos de cada linha; as decisões por id.
    property var ordemNovas: []
    property var infoNovas: ({})
    property bool soOlhar: false
    // Quantas linhas cada filtro já mostrou ("Mostrar mais", de 100 em 100) e a linha em que o cursor esteve.
    readonly property int porVez: 100
    property var quantas: ({})
    property string linhaNovas: ""
    property string campoNovas: "caixa"
    // As que já apareceram: as 100 com que a lista abre, cada "Mostrar mais" e, depois de um pulo para longe, só as que
    // passaram pela tela. "Cadastrar" pergunta antes de levar uma que ainda não apareceu.
    property var vistas: ({})
    // As de cada fornecedor, sem o filtro: com um deles escolhido, os outros continuam à vista.
    property var novasPorFornecedor: ({})
    readonly property string chaveDoFiltro: (soOlhar ? "olhar|" : "|") + filtroFornecedor
    readonly property var linhasDoFiltro: soOlhar ? ordemNovas.filter(id => infoNovas[id] && infoNovas[id].valeConferir) : ordemNovas
    readonly property int mostradas: Math.min(linhasDoFiltro.length, quantas[chaveDoFiltro] || porVez)
    property var desmarcadas: ({})
    property var nomes: ({})
    property var descartes: ({})
    property var ligacoes: ({})
    property var problemasServidor: ({})
    property var paresServidor: []
    property var problemasLocais: ({})
    property int versao: 0
    property int inicioJanela: 0
    readonly property int tamanhoJanela: 400
    property string chaveNovas: Api.novaChave()

    // Escolhas.
    property int indiceEscolha: 0
    property int opcaoMarcada: -1
    property var buscada: null
    property string erroEscolha: ""
    property bool fazerNosIguais: false
    // O que a pessoa marcou e ainda não gravou, em cada escolha (pelo id do item): a opção, a peça da busca e o "Fazer o
    // mesmo". Volta com ela ao trocar de página, na seta, no Esc, no F11 e depois de uma queda.
    property var emAndamento: ({})
    // O id do item da escolha que está (ou esteve) na tela, e o motivo por que ela começou.
    property string escolhaAtual: ""
    property string motivoPrimeiro: ""
    property var fichas: ({})
    property string chaveEscolhas: Api.novaChave()

    // Ver o que foi feito.
    property var lotes: []
    property string loteAberto: ""
    property var itensDoLote: []
    property var textoDoLote: ({})


    property bool verPrecoAberto: false
    property var listaPrecoAberto: []

    // O despejo dos testes lê esta linha (`MODELO:`). É função, chamada só pelo despejo: como propriedade, a ligação
    // seria refeita a cada quadro da rolagem (a delegadosParaTeste lê o contentY), com as contagens da lista inteira
    // (T039, parecer 2, I1).
    function modeloParaTeste() {
        const c = contagemNovas()
        return pagina + ":" + modeloNovas.count + "|" + vistaNovas().length + "|" + c.marcadas + "|" + c.mudados + "|"
               + c.desmarcadas + "|" + versao + "|" + delegadosParaTeste()
    }
    // E-01e (T039 I2): os delegados vivos da lista das novas e os que estão à vista ("vivos|à vista").
    function delegadosParaTeste() {
        const l = listaNovas
        if (!l || !l.contentItem)
            return "0|0"
        void l.contentY
        void l.height
        const filhos = l.contentItem.children
        let vivos = 0, vista = 0
        for (let i = 0; i < filhos.length; i++) {
            const d = filhos[i]
            if (!d || !d.visible || d.height <= 0)
                continue
            vivos++
            if (d.y + d.height > l.contentY && d.y < l.contentY + l.height)
                vista++
        }
        return vivos + "|" + vista
    }

    // ------------------------------------------------------------------ textos e contas pequenas

    function pl(n, um, varios) { return n === 1 ? um : varios }
    function dinheiro(v) {
        if (v === undefined || v === null || String(v) === "")
            return ""
        const texto = String(v)
        return Tema.oculto ? "R$ •••" : "R$ " + (texto.includes(",") ? texto : texto.replace(".", ","))
    }
    function temCusto(v) {
        // O núcleo já escreve em reais, inclusive com o ponto dos milhares.
        const texto = String(v || "")
        return Number(texto.includes(",") ? texto.replace(/\./g, "").replace(",", ".") : texto) > 0
    }
    function compacto(t) { return String(t || "").toLowerCase().replace(/[^0-9a-zà-ú]/g, "") }
    function filtro() {
        const f = {}
        if (chaveNfe !== "")
            f.chaveNfe = chaveNfe
        if (filtroFornecedor !== "")
            f.fornecedorDocumento = filtroFornecedor
        return f
    }
    // "a nota 1234", ou "esta nota" quando o número não veio.
    function nomeDaNota() {
        const k = Object.keys(dic).find(i => dic[i].chaveNfe === chaveNfe && dic[i].numeroNfe)
        return k ? "a nota " + dic[k].numeroNfe : "esta nota"
    }
    // `mapa` deixa explícito, em quem desenha, que o texto depende dos nomes (o vínculo refaz quando eles chegam).
    // ESCP (T024c da Beta): a janelinha "Qual é a peça?" mostra "Na nota: <descrição>  ·  cód. <código do fornecedor>".
    function referenciaDe(id) {
        const p = dic[id] || {}
        const d = p.descricao || (infoNovas[id] ? infoNovas[id].noXml : "") || ""
        const cod = p.codigoFornecedor || ""
        return d + (cod !== "" ? "  ·  cód. " + cod : "")
    }
    function lembrarNomes(lista) {
        const nf = Object.assign({}, nomesFornecedor)
        for (const p of lista) {
            const k = chaveDoc(p.fornecedorDocumento)
            if (k && p.fornecedorNome && fornecedoresIniciais[k] && chaveDoc(p.fornecedorNome) !== k)
                nf[k] = p.fornecedorNome
        }
        nomesFornecedor = nf
    }
    function nomeDoFornecedor(doc, mapa) {
        const nome = (mapa || nomesFornecedor)[chaveDoc(doc)]
        return nome && chaveDoc(nome) !== chaveDoc(doc) ? nome : Tema.sigilo(doc)
    }
    // A lista das pendências traz o documento escrito ("11.222.333/0001-81") e a triagem, só os caracteres
    // ("11222333000181"): a chave dos nomes fica só com letras e números (o CNPJ pode ter letras).
    function chaveDoc(doc) { return String(doc || "").replace(/[^0-9A-Za-z]/g, "").toUpperCase() }
    function horaDe(q) {
        const d = new Date(q)
        return isNaN(d.getTime()) ? String(q || "") : Qt.formatDateTime(d, "dd/MM") + " às " + Qt.formatDateTime(d, "HH:mm")
    }
    function falhaDoSistema(r) {
        const e = String(r.erro || "")
        return e === "" || e.indexOf("Não deu certo agora") === 0 || e.indexOf("suporte") >= 0
    }
    // Um lote já entrou e só faltou ler de novo: aí não se diz que nada foi gravado.
    property bool acabouDeGravar: false
    function mostrarFalha(r, depois) {
        console.warn("Rustinho: pendências de identificação: " + (r && r.erro ? r.erro : "sem resposta"))
        refazer = depois
        estado = "falha"
        if (conferindoDeLonge)
            ServicosDaTela.avisar("Não deu para conferir os cadastros agora. Volte às pendências e tente de novo.", "erro")
        conferindoDeLonge = false
        Qt.callLater(focarInicio)
    }
    // Trabalho parado (04 §3.5): a frase com o botão fica na tela até conferir de novo, e o aviso diz o mesmo.
    readonly property string fraseVelha: "Os cadastros mudaram desde a conferência."
    // Conferido, por onde for, o aviso perde o sentido. A tela que fecha também o leva: a próxima já abre conferida.
    readonly property bool velha: estado === "velha"
    onVelhaChanged: if (!velha) ServicosDaTela.retirarAviso("cadastros_mudaram")
    function mudaramOsCadastros() {
        estado = "velha"
        ServicosDaTela.avisar(fraseVelha, "acao", {botao: "Conferir de novo", acao: () => conferirDeNovo(),
                                                   assunto: "cadastros_mudaram", parado: true})
        Qt.callLater(focarInicio)
    }
    // O botão do aviso pode ser apertado com outra tela em cima desta: aí é outro aviso que diz que deu certo.
    property bool conferindoDeLonge: false
    function conferirDeNovo() {
        if (telaSaiu || !velha)
            return
        conferindoDeLonge = !visible
        carregar(pagina)
    }
    function contagem() { return tri ? tri.contagem : { certezas: 0, novas: 0, escolhas: 0, gerente: 0 } }
    function restantes() { const c = contagem(); return c.novas + c.escolhas + c.gerente }
    function resolvidas() { return Math.max(0, totalInicial - restantes()) }
    function quantasDeOutros() {
        const meu = chaveDoc(filtroFornecedor)
        return Object.keys(dic).filter(id => chaveDoc(dic[id].fornecedorDocumento) !== meu).length
    }

    // ------------------------------------------------------------------ o trabalho guardado (D6)

    RascunhoDaTela {
        id: rascunho
        tipo: "pendencias_xml"
        ondeDescarta: "pendências de identificação"
        desativadoId: tela.trabalhoDesativadoId
        alvo: function () { return "assistente" }
        titulo: function () { return "Pendências de identificação" }
        retrato: function () {
            return {
                pagina: tela.pagina === "lote" ? "triagem" : tela.pagina,
                // O fornecedor filtrado que já acabou não volta como filtro: na volta, o trabalho é o dos outros.
                filtroFornecedor: tela.tri && tela.restantes() === 0 ? "" : tela.filtroFornecedor,
                chaveNfe: tela.chaveNfe,
                soOlhar: tela.soOlhar, quantas: tela.quantas, linhaNovas: tela.linhaNovas, campoNovas: tela.campoNovas,
                vistas: Object.keys(tela.vistas), marcasDeAntes: tela.marcasDeAntes,
                desmarcadas: tela.desmarcadas, nomes: tela.nomes, descartes: tela.descartes,
                ligacoes: tela.ligacoes, pulados: tela.pulados, indiceEscolha: tela.indiceEscolha,
                emAndamento: tela.emAndamento, escolhaAtual: tela.escolhaAtual, motivoPrimeiro: tela.motivoPrimeiro,
                fornecedoresIniciais: tela.fornecedoresIniciais, nomesFornecedor: tela.nomesFornecedor,
                totalInicial: tela.totalInicial, associadas: tela.associadas, cadastradas: tela.cadastradas,
                escolhidas: tela.escolhidas, descartadas: tela.descartadas, destravadas: tela.destravadas,
                destravadasProntas: tela.destravadasProntas, precoAberto: tela.precoAberto,
                pecasCriadas: tela.pecasCriadas, lotesDaSessao: tela.lotesDaSessao
            }
        }
        temOQueGuardar: function () {
            // Tudo resolvido: não há o que retomar. Sem isto, o "Guardado às" aparecia por cima do Fim.
            if (tela.tri && tela.trabalhoAcabou())
                return false
            return Object.keys(tela.desmarcadas).length + Object.keys(tela.nomes).filter(tela.nomeMudado).length
                   + Object.keys(tela.descartes).length + Object.keys(tela.ligacoes).length + Object.keys(tela.marcasDeAntes).length
                   + Object.keys(tela.pulados).length + Object.keys(tela.emAndamento).length + tela.associadas + tela.cadastradas + tela.escolhidas
                   + tela.descartadas + tela.lugarNasNovas() > 0
        }
        chaveOperacao: function () { return "" }
        Component.onCompleted: espera.interval = 2000
    }
    AvisoDaEdicao { id: avisoDaEdicao; trabalho: rascunho }
    // Quem confere nome por nome, sem mudar nenhum, também trabalhou: o lugar em que parou volta com ele.
    function lugarNasNovas() {
        return (soOlhar ? 1 : 0) + Object.keys(quantas).length + Math.max(0, linhasDoFiltro.indexOf(linhaNovas))
    }
    function mudou() {
        versao++
        avisoRestaurado = ""
        rascunho.mudou()
    }
    // Com o filtro de um fornecedor, a triagem só conta as linhas dele: as decisões guardadas das linhas de outro
    // fornecedor (ainda pendentes, no `dic`) seguram o trabalho guardado até elas acabarem (T039, parecer 2, I4).
    function decisoesForaDoFiltro() {
        if (filtroFornecedor === "")
            return false
        for (const dicio of [desmarcadas, nomes, descartes, ligacoes, emAndamento])
            for (const k of Object.keys(dicio))
                if (!infoNovas[k] && dic[k])
                    return true
        return false
    }
    function trabalhoAcabou() { return restantes() === 0 && !decisoesForaDoFiltro() }
    readonly property bool rascunhoFalhou: rascunho.falhou
    function guardarRascunhoAgora() {
        guardarAgora()
        return !rascunhoFalhou
    }
    function guardarAgora() {
        if (tri && trabalhoAcabou()) {
            rascunho.espera.stop()
            rascunho.falhou = false
            rascunho.status = ""
            return
        }
        rascunho.guardar(false)
    }
    function restaurar(rec) {
        const e = rec.estado || {}
        if (rec.resumo && rec.resumo.id)
            rascunho.rascunhoId = rec.resumo.id
        filtroFornecedor = e.filtroFornecedor || filtroFornecedor
        if (e.chaveNfe)
            chaveNfe = e.chaveNfe
        soOlhar = !!e.soOlhar
        quantas = e.quantas || {}
        linhaNovas = e.linhaNovas || ""
        campoNovas = e.campoNovas || "caixa"
        vistas = (e.vistas || []).reduce((n, id) => { n[id] = true; return n }, {})
        marcasDeAntes = e.marcasDeAntes || {}
        desmarcadas = e.desmarcadas || {}
        nomes = e.nomes || {}
        descartes = e.descartes || {}
        ligacoes = e.ligacoes || {}
        pulados = e.pulados || {}
        indiceEscolha = e.indiceEscolha || 0
        emAndamento = e.emAndamento || {}
        escolhaAtual = e.escolhaAtual || ""
        motivoPrimeiro = e.motivoPrimeiro || ""
        fornecedoresIniciais = e.fornecedoresIniciais || {}
        nomesFornecedor = e.nomesFornecedor || {}
        totalInicial = e.totalInicial !== undefined ? e.totalInicial : -1
        associadas = e.associadas || 0
        cadastradas = e.cadastradas || 0
        escolhidas = e.escolhidas || 0
        descartadas = e.descartadas || 0
        destravadas = e.destravadas || 0
        destravadasProntas = e.destravadasProntas || 0
        precoAberto = e.precoAberto || 0
        pecasCriadas = e.pecasCriadas || []
        lotesDaSessao = e.lotesDaSessao || {}
        const hora = String((rec.resumo && rec.resumo.atualizadoTexto) || "").match(/(\d{1,2}:\d{2})(?!.*\d{1,2}:\d{2})/)
        avisoRestaurado = "Você tinha um trabalho em andamento aqui" + (hora ? ", guardado às " + hora[1] : "")
                          + ". Ele continua de onde parou."
        if (ServicosDaTela.abismoServe)
            ServicosDaTela.avisar(avisoRestaurado, "info")
        return e.pagina || "triagem"
    }

    // ------------------------------------------------------------------ carregar

    function carregar(paginaDepois) {
        estado = "carregando"
        Qt.callLater(() => carregarAgora(paginaDepois || pagina))
    }
    function carregarAgora(paginaDepois) {
        let r = Api.chamar("xml_triagem", filtro())
        if (!r.ok)
            return mostrarFalha(r, () => carregar(paginaDepois))
        // As certezas: o Rustinho associa sozinho, num lote que pode ser desfeito (R1.3). Só com certezas.
        if (r.dados.contagem.certezas > 0) {
            const t0 = r.dados

            const antes = Api.chamar("xml_pendencias_listar")
            if (!antes.ok)
                return mostrarFalha(antes, () => carregar(paginaDepois))
            atualizarTotais(t0)
            lembrarNomes(antes.dados)
            let feito = null
            ServicosDaTela.chamarGerente("xml_lote_aplicar", { tipo: "certezas", filtro: filtro(), desmarcadas: [],
                                                      impressao: t0.impressao }, rc => { feito = rc }, Api.novaChave())
            if (feito && feito.ok) {
                associadas += feito.dados.ligadas + feito.dados.irmas
                somarDestravadas(feito.dados)
                anotarLote(feito.dados, { associadas: feito.dados.ligadas + feito.dados.irmas })
            } else if (feito && !feito.ok && !falhaDoSistema(feito)) {
                console.warn("Rustinho: certezas: " + feito.erro)
            }
            r = Api.chamar("xml_triagem", filtro())
            if (!r.ok)
                return mostrarFalha(r, () => carregar(paginaDepois))
        }
        // Os nomes dos fornecedores vêm antes da triagem: os botões "Por fornecedor" e o filtro
        // nascem quando a triagem chega e precisam achar o nome já pronto (não o CNPJ).
        const l = Api.chamar("xml_pendencias_listar")
        if (!l.ok)
            return mostrarFalha(l, () => carregar(paginaDepois))
        const d = {}

        for (const p of l.dados)
            d[p.id] = p
        dic = d
        // Só o que ainda espera: a escolha que outra pessoa já resolveu não segura o trabalho guardado.
        emAndamento = Object.keys(emAndamento).filter(k => d[k]).reduce((n, k) => { n[k] = emAndamento[k]; return n }, {})
        // Os totais e os nomes antes da triagem: as listas da Visão geral se refazem quando ela chega.
        atualizarTotais(r.dados)
        lembrarNomes(l.dados)
        tri = r.dados
        lerNovasPorFornecedor(r.dados.porFornecedor)
        totalInicial = Math.max(totalInicial, restantes())

        if (!carregarNovas(l.dados))
            return
        carregarCertezas()

        acabouDeGravar = false
        estado = tri.itens.length === 0 && !certezasLote ? "vazio" : "pronto"
        if (trabalhoAcabou() && rascunho.rascunhoId !== "")
            rascunho.concluir()
        if (paginaDepois === "novas" && contagem().novas === 0)
            paginaDepois = restantes() === 0 && resolvidas() > 0 ? "fim" : "triagem"
        if (paginaDepois === "escolhas" && escolhas().length === 0)
            paginaDepois = restantes() === 0 && resolvidas() > 0 ? "fim" : "triagem"
        // A mesma escolha, e não a mesma posição: outra pessoa pode ter resolvido uma de antes dela.
        const onde = escolhas().findIndex(x => x.pendenciaId === escolhaAtual)
        if (onde >= 0)
            indiceEscolha = onde
        if (paginaDepois === "escolhas" && indiceEscolha >= escolhas().length)
            indiceEscolha = Math.max(0, escolhas().length - 1)
        irPara(paginaDepois, true)
        recalcularProblemas()
        versao++
        if (conferindoDeLonge)
            ServicosDaTela.avisar("Cadastros conferidos. Volte às pendências para continuar.", "ok")
        conferindoDeLonge = false
    }
    // Com um fornecedor escolhido, a triagem só traz ele: os outros ficam como na última leitura de todos. Quem já abre com um
    // escolhido pede os outros uma vez.
    function lerNovasPorFornecedor(lidos) {
        let todos = {}
        if (filtroFornecedor !== "") {
            todos = Object.assign({}, novasPorFornecedor)
            if (Object.keys(todos).length === 0) {
                const r = Api.chamar("xml_triagem", chaveNfe !== "" ? { chaveNfe: chaveNfe } : {})
                todos = r.ok ? r.dados.porFornecedor : {}
            }
            todos[filtroFornecedor] = { novas: 0 }
        }
        novasPorFornecedor = Object.assign(todos, lidos)
    }
    // T040. Ao restringir a lista a um fornecedor, a triagem e a lista já foram
    // relidas. A lista e as páginas seguem criado_em DESC, id ASC. Só os dados
    // derivados da descrição idêntica podem voltar sem pedir as páginas de novo.
    function propostasJaLidas(lista) {
        if (!lista || !filtroFornecedor || !ordemNovas.length || !tri?.contagem?.novas)
            return null
        const novas = new Set(tri.itens.filter(it => it.destino === "nova").map(it => it.pendenciaId))
        const anteriores = infoNovas, ordem = [], info = {}
        for (const p of lista) {
            if (!novas.has(p.id))
                continue
            const it = anteriores[p.id]
            if (!it || it.noXml !== p.descricao)
                return null
            ordem.push(p.id)
            info[p.id] = {pendenciaId: p.id, noXml: p.descricao, nomeProposto: it.nomeProposto,
                          codigoOriginal: it.codigoOriginal, valeConferir: it.valeConferir}
        }
        return ordem.length === tri.contagem.novas ? {ordem, info} : null
    }
    function lerPaginasNovas() {
        const ordem = []
        const info = {}
        let depois = null
        for (let volta = 0; volta < 1000; volta++) {
            const pedido = Object.assign({}, filtro(), { destino: "nova", depoisDe: depois, quantidade: 200 })
            const r = Api.chamar("xml_pendencias_pagina", pedido)
            if (!r.ok) {
                mostrarFalha(r, () => carregar())
                return false
            }
            for (const it of r.dados.itens) {
                ordem.push(it.pendenciaId)
                info[it.pendenciaId] = it
            }
            depois = r.dados.depoisDe
            if (!depois)
                break
        }
        return {ordem, info}
    }
    // 025: a peça do cadastro que o Laya acha igual ao item (null: nenhuma). Pergunta-se só das linhas que aparecem, uma por
    // vez, e a última a aparecer passa na frente.
    property var doLaya: ({})
    property var filaDoLaya: []
    property string perguntaDoLaya: ""
    LayaNaBusca { id: laya }
    function esquecerDoLaya() {
        laya.largar()
        doLaya = {}
        filaDoLaya = []
        perguntaDoLaya = ""
    }
    function pedirAoLaya(id) {
        if (id === "" || id === perguntaDoLaya || doLaya[id] !== undefined || !infoNovas[id])
            return
        filaDoLaya = filaDoLaya.filter(x => x !== id).slice(-40).concat(id)
        perguntarAoLaya()
    }
    function perguntarAoLaya() {
        if (perguntaDoLaya !== "" || filaDoLaya.length === 0)
            return
        const id = filaDoLaya[filaDoLaya.length - 1]
        filaDoLaya = filaDoLaya.slice(0, -1)
        perguntaDoLaya = id
        laya.sugerir(id, r => {
            perguntaDoLaya = ""
            const achada = {}
            achada[id] = r.sugestoes[0] || null
            doLaya = Object.assign({}, doLaya, achada)
            perguntarAoLaya()
        })
    }
    function carregarNovas(lista) {
        const resultado = propostasJaLidas(lista) || lerPaginasNovas()
        if (!resultado)
            return false
        const info = resultado.info
        ordemNovas = resultado.ordem
        esquecerDoLaya()
        infoNovas = info
        // A sobra de uma linha que já não existe (outra pessoa resolveu) sai das decisões. Uma linha só fora do
        // filtro de fornecedor continua pendente (está no `dic`): a decisão dela fica guardada para quando o
        // filtro voltar (T039 C1).
        const fica = k => !!info[k] || !!dic[k]
        desmarcadas = soAsQue(desmarcadas, fica)
        nomes = soAsQue(nomes, fica)
        descartes = soAsQue(descartes, fica)
        ligacoes = soAsQue(ligacoes, fica)
        vistas = soAsQue(vistas, fica)
        const antes = {}
        for (const k of Object.keys(marcasDeAntes)) {
            const ficaram = marcasDeAntes[k].filter(fica)
            if (ficaram.length > 0)
                antes[k] = ficaram
        }
        marcasDeAntes = antes
        // Fora do filtro, a linha só volta à triagem quando o filtro muda.
        // Nessa hora conferir a impressão D4 antes de reaproveitar o aviso.
        if (paresServidor.length || Object.keys(problemasServidor).length) {
            const impressoes = new Map(tri.itens.map(it => [it.pendenciaId, it.impressao]))
            const igual = (id, imp) => fica(id) && (!impressoes.has(id) || impressoes.get(id) === imp)
            problemasServidor = soAsQue(problemasServidor, id => igual(id, problemasServidor[id].impressao))
            paresServidor = paresServidor.filter(par => par.ids.every((id, i) => igual(id, par.impressoes[i])))
        }
        soOlhar = soOlhar && valeConferir() > 0
        montarJanela(linhasDoFiltro.indexOf(linhaNovas) - tamanhoJanela / 2)
        return true
    }
    function carregarCertezas() {
        certezasLote = null
        const r = Api.chamar("xml_lote_listar")
        if (!r.ok)
            return
        lotes = r.dados
        const l = r.dados.find(x => x.tipo === "certezas" && x.estado === "feito")
        if (!l)
            return
        const it = Api.chamar("xml_lote_itens", { lote: l.id })
        if (!it.ok)
            return
        let g = 0, c = 0
        for (const x of it.dados) {
            if (x.caminho === "gtin") g++
            else if (x.caminho === "codigo_fornecedor") c++
        }
        certezasLote = { id: l.id, total: it.dados.length, gtin: g, codigo: c }
    }
    function somarDestravadas(d) {
        destravadas += d.destravadas || 0
        destravadasProntas += d.destravadasProntas || 0
    }
    // 016 T039 (M4, D-T039-fim): o que cada lote desta sessão somou nos números do Fim, para o "Desfazer" descontar.
    // Sem isso, o Fim afirmava "7 cadastradas" quando 5 tinham sido desfeitas na mesma sessão.
    function anotarLote(d, conta) {
        acabouDeGravar = true
        if (!d || !d.loteId)
            return
        const l = Object.assign({ associadas: 0, cadastradas: 0, escolhidas: 0, descartadas: 0 }, conta)
        l.precoAberto = d.precoAberto || 0
        l.destravadas = d.destravadas || 0
        l.destravadasProntas = d.destravadasProntas || 0
        l.pecas = d.pecasCriadas || []
        const n = Object.assign({}, lotesDaSessao)
        n[d.loteId] = l
        lotesDaSessao = n
    }
    function descontarLote(id) {
        acabouDeGravar = true
        const l = lotesDaSessao[id]
        if (!l)
            return
        const menos = (a, b) => Math.max(0, a - (b || 0))
        associadas = menos(associadas, l.associadas)
        cadastradas = menos(cadastradas, l.cadastradas)
        escolhidas = menos(escolhidas, l.escolhidas)
        descartadas = menos(descartadas, l.descartadas)
        precoAberto = menos(precoAberto, l.precoAberto)
        destravadas = menos(destravadas, l.destravadas)
        destravadasProntas = menos(destravadasProntas, l.destravadasProntas)
        pecasCriadas = pecasCriadas.filter(p => l.pecas.indexOf(p) < 0)
        lotesDaSessao = sem(lotesDaSessao, id)
    }

    // ------------------------------------------------------------------ navegação

    function irPara(p, semGuardar) {
        if (p === "escolhas") {
            prepararEscolha()
            retomarEscolha()
        }
        if (p === "lote")
            abrirLotes()
        pagina = p
        if (!semGuardar)
            guardarAgora()
        Qt.callLater(() => focarInicio())
    }
    // O pedido do cursor fica para a volta seguinte, e pode chegar depois de a tela sair, já sem as funções.
    property bool telaSaiu: false
    function focarInicio() {
        if (telaSaiu)
            return
        const inicial = estado === "velha" || estado === "falha" ? botaoEstado
                      : pagina === "triagem" && estado === "pronto" && paginas.item ? paginas.item.inicial : null
        if (inicial) {
            // Na janela estreita o botão fica mais embaixo: quem abre vê primeiro a frase e os montes, e a página só
            // rola quando a pessoa andar.
            const pag = paginas.item, y = pag && pag.contentY !== undefined ? pag.contentY : 0
            inicial.forceActiveFocus()
            if (inicial !== botaoEstado && pag)
                pag.contentY = y
        } else if (pagina === "novas" && modeloNovas.count > 0)
            voltarALinha()
        else if (pagina === "triagem")
            chao.forceActiveFocus()
        else
            tela.forceActiveFocus()
    }
    // Onde o cursor fica quando a Visão geral não tem botão para ele. A própria tela o devolveria à lista em que ele esteve.
    Item { id: chao }
    function verFeito() {
        loteAberto = ""
        abertoNoLote = false
        irPara("lote")
    }
    // Da Visão geral: um fornecedor (ou todos) e as escolhas. O segundo clique de um duplo clique já acha a tela
    // carregando, ou em outra página, e não faz nada.
    function naTriagem() { return pagina === "triagem" && estado !== "carregando" && estado !== "gravando" }
    function trabalharSoNele(doc) {
        if (!naTriagem())
            return
        filtroFornecedor = doc
        carregar("triagem")
    }
    function verTodos() {
        if (!naTriagem())
            return
        chaveNfe = ""
        trabalharSoNele("")
    }
    // Sem motivo ("Começar"), volta à escolha que ficou pela metade; sem nenhuma, à primeira. Com ele, começa por ele.
    function comecarEscolhas(motivo) {
        if (!naTriagem())
            return
        const parada = motivo === undefined && emAndamento[escolhaAtual] !== undefined
        if (!parada) {
            motivoPrimeiro = motivo || ""
            indiceEscolha = 0
        } else {
            indiceEscolha = Math.max(0, escolhas().findIndex(x => x.pendenciaId === escolhaAtual))
        }
        irPara("escolhas")
    }
    function sairDoAssistente() {
        guardarAgora()
        if (rascunho.falhou)
            ServicosDaTela.confirmar("Alterações não guardadas",
                "Se sair agora, as últimas alterações serão perdidas.",
                "Sair sem guardar", () => ServicosDaTela.voltar(), "perigo")
        else
            ServicosDaTela.voltar()
    }
    function aoEsc(daSeta) {
        if (painelAcoes.opened || painelGrupo.opened || escolherPeca.opened)
            return true
        if (pagina === "lote" && loteAberto !== "") {
            // T039 M6: aberto pelo "Ver a lista" do Início, a seta e o Esc voltam ao Início de uma vez.
            if (abertoNoLote) {
                sairDoAssistente()
                return true
            }
            loteAberto = ""
            return true
        }
        if (pagina !== "triagem" && !(pagina === "lote" && abertoNoLote)) {
            if (pagina === "fim" && restantes() === 0) {
                sairDoAssistente()
                return true
            }
            irPara("triagem")
            return true
        }
        sairDoAssistente()
        return true
    }
    // As escolhas pelo teclado: 1 a 9 marcam; o Enter avança. Pelo Keys da tela (e não por Shortcut), para o
    // Enter num botão focado continuar sendo o clique dele e o número digitado na busca não marcar opção.
    Keys.onPressed: event => {
        if (pagina !== "escolhas" || estado !== "pronto" || event.modifiers & (Qt.ControlModifier | Qt.AltModifier))
            return
        if (event.key >= Qt.Key_1 && event.key <= Qt.Key_9) {
            marcarOpcao(event.key - Qt.Key_1)
            event.accepted = true
        } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            proxima()
            event.accepted = true
        }
    }

    Component.onCompleted: {
        let inicio = "triagem"
        if (verLote !== "") {
            abertoNoLote = true
            inicio = "lote"
        }
        let rec = rascunhoRecuperado
        rascunhoRecuperado = null
        if (!rec && trabalhoDesativadoId === "" && verLote === "") {
            const a = Api.chamar("trabalho_abrir", { tipo: "pendencias_xml", alvoId: "assistente" })
            if (a.ok && a.dados && a.dados.estado)
                rec = a.dados
        }
        if (rec && rec.estado && trabalhoDesativadoId === "") {
            const p = restaurar(rec)
            if (verLote === "")
                inicio = p
        }
        if (verLote !== "")
            loteAberto = verLote
        carregar(inicio)
    }
    Component.onDestruction: {
        telaSaiu = true
        if (velha)
            ServicosDaTela.retirarAviso("cadastros_mudaram")
        if (rascunho.espera.running)
            rascunho.guardar(false)
    }

    // ------------------------------------------------------------------ Peças novas: a janela e as decisões

    ListModel { id: modeloNovas }

    function vistaNovas() { return linhasDoFiltro }
    // As 100 que a pessoa pediu para ver, ao abrir a lista ou no "Mostrar mais".
    function apareceram(de) {
        for (const id of linhasDoFiltro.slice(de, Math.min(mostradas, de + porVez)))
            vistas[id] = true
    }
    // As que estão na frente da pessoa agora: um pulo passa por cima de centenas, e essas só contam quando passam por aqui.
    function marcarAVista() {
        const l = listaNovas
        if (telaSaiu || !l || !l.noLugar)
            return
        for (let i = Math.max(0, l.indexAt(1, l.contentY + 1)); i < l.count; i++) {
            const linha = l.itemAtIndex(i)
            if (!linha || linha.y + 40 > l.contentY + l.height)
                break
            if (linha.y + 10 >= l.contentY)
                vistas[linhasDoFiltro[inicioJanela + i]] = true
        }
    }
    function linhasDaJanela(de, ate) { return linhasDoFiltro.slice(de, ate).map(id => ({ chave: id })) }
    // Sempre um começo par: a cor alternada de cada linha não muda quando a janela anda.
    function inicioQueCabe(inicio) { return 2 * Math.floor(Math.max(0, Math.min(inicio, mostradas - tamanhoJanela + 1)) / 2) }
    function mudarParado(mudar) {
        if (listaNovas)
            listaNovas.semRolar(mudar)
        else
            mudar()
    }
    function montarJanela(inicio) {
        mudarParado(() => {
            if (listaNovas)
                listaNovas.currentIndex = -1
            modeloNovas.clear()
            inicioJanela = inicioQueCabe(inicio)
            modeloNovas.append(linhasDaJanela(inicioJanela, Math.min(mostradas, inicioJanela + tamanhoJanela)))
        })
    }
    // Só entram e saem linhas longe da vista: o que a pessoa está vendo fica parado no lugar.
    function moverJanela(inicio) {
        const l = listaNovas, novo = inicioQueCabe(inicio), passo = novo - inicioJanela
        if (!l || passo === 0)
            return
        const alto = Math.max(0, l.indexAt(1, l.contentY + 1)), linha = l.itemAtIndex(alto)
        const lugar = linha ? linha.y - l.contentY : 0, posicao = inicioJanela + alto
        const cursor = l.currentIndex < 0 ? -1 : inicioJanela + l.currentIndex
        mudarParado(() => {
            if (cursor < novo || cursor >= novo + tamanhoJanela)
                l.currentIndex = -1
            const fica = tamanhoJanela - Math.abs(passo)
            if (fica <= 0)
                modeloNovas.clear()
            else if (passo > 0)
                modeloNovas.remove(0, Math.min(passo, modeloNovas.count))
            else if (modeloNovas.count > fica)
                modeloNovas.remove(fica, modeloNovas.count - fica)
            inicioJanela = novo
            if (passo < 0)
                modeloNovas.insert(0, linhasDaJanela(novo, Math.min(novo - passo, novo + tamanhoJanela)))
            modeloNovas.append(linhasDaJanela(novo + modeloNovas.count, Math.min(mostradas, novo + tamanhoJanela)))
        })
        if (posicao >= novo && posicao < novo + modeloNovas.count) {
            l.positionViewAtIndex(posicao - novo, ListView.Beginning)
            const depois = l.itemAtIndex(posicao - novo)
            if (depois)
                l.contentY = depois.y - lugar
        }
    }
    // Pedido para a volta seguinte: a página pode já ter fechado.
    function deslizar(paraFrente) {
        if (telaSaiu || !listaNovas)
            return
        if (paraFrente ? listaNovas.atYEnd && inicioJanela + modeloNovas.count < mostradas : listaNovas.atYBeginning && inicioJanela > 0)
            moverJanela(inicioJanela + (paraFrente ? 200 : -200))
    }
    // O filtro das Peças novas, pelas pílulas ou pela lista de escolha (D-T039-filtros).
    function escolherFiltroNovas(id, pulo) {
        const doc = id === "olhar" ? filtroFornecedor : id.slice(2)
        soOlhar = id === "olhar"
        linhaNovas = ""
        rascunho.mudou()
        if (doc !== filtroFornecedor) {
            filtroFornecedor = doc
            carregar("novas")
            return
        }
        if (!pulo)
            apareceram(0)
        montarJanela(0)
        if (listaNovas)
            listaNovas.positionViewAtBeginning()
    }
    // "Mostrar mais": o que falta aparece de 100 em 100. A `posicao` é a de uma linha que precisa aparecer.
    function mostrarAte(posicao) {
        if (posicao < mostradas || posicao >= linhasDoFiltro.length)
            return
        const n = Object.assign({}, quantas)
        n[chaveDoFiltro] = Math.ceil((posicao + 1) / porVez) * porVez
        quantas = n
        modeloNovas.append(linhasDaJanela(inicioJanela + modeloNovas.count, Math.min(mostradas, inicioJanela + tamanhoJanela)))
        rascunho.mudou()
    }
    property double mostrouEm: 0
    function mostrarMais() {
        const primeira = mostradas
        if (primeira >= linhasDoFiltro.length)
            return
        mostrarAte(primeira)
        apareceram(primeira)
        mostrouEm = Date.now()
        focarLinha(primeira, campoNovas)
    }
    function focarLinha(posicao, onde) {
        const l = listaNovas
        if (telaSaiu || !l)
            return
        if (posicao < 0 || mostradas === 0) {
            l.marcarTodas.forceActiveFocus(Qt.BacktabFocusReason)
            return
        }
        if (posicao >= mostradas) {
            const fim = [l.mostrarMais, botaoCadastrar, botaoDepois].find(b => b && b.visible && b.enabled)
            // Quem vem de longe: só com as últimas linhas criadas se sabe onde o "Mostrar mais" fica.
            if (fim === l.mostrarMais) {
                l.positionViewAtIndex(l.count - 1, ListView.End)
                l.forceLayout()
            }
            if (fim)
                fim.forceActiveFocus(Qt.TabFocusReason)
            return
        }
        if (posicao < inicioJanela || posicao >= inicioJanela + modeloNovas.count)
            moverJanela(posicao - tamanhoJanela / 2)
        const i = posicao - inicioJanela
        // Na primeira, o alto da lista aparece junto, se couber.
        if (posicao === 0 && l.headerItem.height + 80 < l.height)
            l.positionViewAtBeginning()
        else if (!l.itemAtIndex(i))
            l.positionViewAtIndex(i, ListView.Center)
        l.irParaLinha(i, true)
        if (l.currentItem)
            l.currentItem.receberCursor(onde)
        l.noLugar = true
        Qt.callLater(marcarAVista)
    }
    // Uma linha pelo id dela, mesmo fora do que o filtro mostra agora.
    function irALinha(id, onde) {
        if (telaSaiu)
            return
        if (soOlhar && linhasDoFiltro.indexOf(id) < 0 && infoNovas[id])
            escolherFiltroNovas(filtroFornecedor === "" ? "" : "f:" + filtroFornecedor, true)
        const i = linhasDoFiltro.indexOf(id)
        mostrarAte(i)
        if (i >= 0)
            focarLinha(i, onde)
    }
    // Quem volta à página volta à linha em que estava; na primeira vez, à primeira. Só quem abre a lista pelo começo vê as
    // 100 de cima: as mais novas chegam no alto, e quem volta a uma linha (mesmo entre as 100 primeiras) não as viu.
    function voltarALinha() {
        const i = linhasDoFiltro.indexOf(linhaNovas)
        mostrarAte(i)
        if (i < 0)
            apareceram(0)
        focarLinha(Math.max(0, i), i < 0 ? "caixa" : campoNovas)
    }
    function anotarLinha(id, onde) {
        vistas[id] = true
        if (linhaNovas === id && campoNovas === onde)
            return
        linhaNovas = id
        campoNovas = onde
        rascunho.mudou()
    }
    // O Enter: o próximo nome, sem parar nas já decididas.
    function proximoNome(posicao) {
        let i = posicao + 1
        while (i < mostradas && decidida(linhasDoFiltro[i]))
            i++
        focarLinha(i, "nome")
    }

    function nomeDe(id) {
        void versao
        if (nomes[id] !== undefined)
            return nomes[id]
        return infoNovas[id] ? infoNovas[id].nomeProposto : ""
    }
    function marcada(id) { void versao; return !desmarcadas[id] }
    function decidida(id) { void versao; return !!descartes[id] || !!ligacoes[id] }
    function estaDescartada(id) { void versao; return !!descartes[id] }
    function ligacaoDe(id) { void versao; return ligacoes[id] || null }
    function textoLote(id) { void versao; return textoDoLote[id] || "" }
    // Só as decisões que ficam, numa cópia. Tirar chaves de um objeto com `delete` muitas vezes não é seguro: algumas
    // continuam nele (nos dois Qt) e, no Qt 6.8.3, o programa cai.
    function soAsQue(decisoes, fica) {
        const novo = {}
        for (const id of Object.keys(decisoes))
            if (fica(id))
                novo[id] = decisoes[id]
        return novo
    }
    function sem(decisoes, id) { return decisoes[id] === undefined ? decisoes : soAsQue(decisoes, k => k !== id) }
    function alternar(id) {
        if (desmarcadas[id])
            desmarcadas = sem(desmarcadas, id)
        else
            desmarcadas[id] = true
        marcasDeAntes = sem(marcasDeAntes, chaveDoFiltro)
        recalcularProblemas()
        mudou()
    }
    // Todas as deste filtro, também as que ainda não apareceram: umas marcadas → todas → nenhuma → as de antes. O que foi
    // desmarcado uma por uma não se perde num clique.
    property var marcasDeAntes: ({})
    function marcarTodas() {
        const l = linhasDoFiltro, deste = new Set(l), fora = l.filter(id => desmarcadas[id])
        const outras = soAsQue(desmarcadas, id => !deste.has(id)), chave = chaveDoFiltro
        const antes = (marcasDeAntes[chave] || []).filter(id => deste.has(id))
        const nenhuma = fora.length === l.length
        for (const id of fora.length === 0 ? l : nenhuma && antes.length < l.length ? antes : [])
            outras[id] = true
        if (nenhuma)
            marcasDeAntes = sem(marcasDeAntes, chave)
        else if (fora.length > 0)
            marcasDeAntes = Object.assign({}, marcasDeAntes, { [chave]: fora })
        desmarcadas = outras
        recalcularProblemas()
        mudou()
    }
    // Espaço nas pontas não é nome mudado: não conta, não guarda rascunho e não vai no lote.
    function nomeMudado(id) {
        return nomes[id] !== undefined && (!infoNovas[id] || nomes[id].trim() !== infoNovas[id].nomeProposto.trim())
    }
    // O texto fica como a pessoa digitou: o campo mostra `nomeDe`, e tirar daqui o espaço do fim apagaria a tecla
    // ("FILTRO A" virava "FILTROA").
    function mudarNome(id, texto) {
        if (infoNovas[id] && texto === infoNovas[id].nomeProposto)
            nomes = sem(nomes, id)
        else
            nomes[id] = texto
        problemasServidor = sem(problemasServidor, id)
        recalcularProblemas()
        mudou()
    }
    function descartar(id) {
        ligacoes = sem(ligacoes, id)
        descartes[id] = true
        recalcularProblemas()
        mudou()
    }
    function ligar(id, produtoId) {
        const r = Api.chamar("produto_abrir", { id: produtoId })
        if (!r.ok && !falhaDoSistema(r))
            return ServicosDaTela.avisar("Essa peça não existe mais. Escolha outra.", "erro")
        descartes = sem(descartes, id)
        ligacoes[id] = { produtoId: produtoId, codigo: r.ok ? r.dados.codigo : "", nome: r.ok ? r.dados.nome : "" }
        problemasServidor = sem(problemasServidor, id)
        recalcularProblemas()
        mudou()
    }
    function voltarAtras(id) {
        descartes = sem(descartes, id)
        ligacoes = sem(ligacoes, id)
        recalcularProblemas()
        mudou()
    }
    // D29: o nome vazio e duas marcadas com o mesmo nome, antes de gravar (o núcleo confere de novo).
    // O nome proposto de cada uma, já sem espaços e sinais: a cada letra digitada, só o nome mudado é refeito. As listas ficam
    // em variáveis daqui, porque ler uma propriedade da tela milhares de vezes por letra atrasava quem digita.
    property var nomesCompactos: ({})
    onInfoNovasChanged: nomesCompactos = {}
    function recalcularProblemas() {
        const p = {}, porNome = {}
        const fora = desmarcadas, desc = descartes, lig = ligacoes, meus = nomes, info = infoNovas, prontos = nomesCompactos
        for (const id of ordemNovas) {
            if (fora[id] || desc[id] || lig[id])
                continue
            const meu = meus[id], n = String(meu !== undefined ? meu : info[id] ? info[id].nomeProposto : "").trim()
            if (n === "") {
                p[id] = "Escreva um nome para esta peça."
                continue
            }
            const k = meu !== undefined ? compacto(n) : prontos[id] || (prontos[id] = compacto(n))
            const outro = porNome[k]
            if (outro !== undefined)
                p[id] = p[outro] = avisoDoPar(n)
            else
                porNome[k] = id
        }
        // D29. Mesmo com nomes novos, as duas origens podem ser iguais.
        // Guardar os ids para que desmarcar qualquer lado libere o outro.
        for (const par of paresServidor) {
            const a = par.ids[0], b = par.ids[1]
            if (!info[a] || !info[b] || fora[a] || fora[b] || desc[a] || desc[b] || lig[a] || lig[b])
                continue
            if (!p[a])
                p[a] = avisoDoPar(nomeDe(b))
            if (!p[b])
                p[b] = avisoDoPar(nomeDe(a))
        }
        problemasLocais = p
    }
    function avisoDoPar(nome) {
        return "Esta linha e a de " + nome.trim() + " parecem a mesma peça. Desmarque uma ou escolha 'Já existe'."
    }
    function problemaDe(id) {
        void versao
        if (desmarcadas[id] || descartes[id])
            return ""
        return problemasServidor[id]?.texto || problemasLocais[id] || ""
    }
    function contagemNovas() {
        void versao
        const ids = ordemNovas, fora = desmarcadas, meus = nomes, descartar = descartes, ligar = ligacoes, doNucleo = problemasServidor, daqui = problemasLocais
        let marcadas = 0, mudados = 0, desm = 0, desc = 0, lig = 0, problemas = 0, primeiro = -1
        for (let i = 0; i < ids.length; i++) {
            const id = ids[i]
            if (fora[id]) {
                desm++
                continue
            }
            marcadas++
            if (meus[id] !== undefined && nomeMudado(id))
                mudados++
            if (descartar[id])
                desc++
            else if (ligar[id])
                lig++
            if (!descartar[id] && (doNucleo[id] || daqui[id])) {
                problemas++
                if (primeiro < 0)
                    primeiro = i
            }
        }
        return { marcadas: marcadas, mudados: mudados, desmarcadas: desm, descartes: desc, ligadas: lig,
                 criar: marcadas - desc - lig, problemas: problemas, primeiro: primeiro }
    }
    function valeConferir() {
        let n = 0
        for (const id of ordemNovas)
            if (infoNovas[id] && infoNovas[id].valeConferir)
                n++
        return n
    }
    function irAoPrimeiroProblema() {
        const c = contagemNovas()
        if (c.primeiro >= 0)
            irALinha(ordemNovas[c.primeiro], "nome")
    }

    // Vale para todas as marcadas, mostradas ou não. Mas nenhuma entra sem a pessoa ter visto ou ter dito que sim.
    function cadastrar() {
        if (estado === "gravando" || pagina !== "novas")
            return
        const c = contagemNovas()
        if (c.problemas > 0)
            return irAoPrimeiroProblema()
        if (c.marcadas === 0)
            return
        marcarAVista()
        const fora = ordemNovas.filter(id => !vistas[id] && !desmarcadas[id] && !decidida(id) && !nomeMudado(id))
        if (fora.length === 0)
            return gravarNovas([])
        const vao = c.marcadas - fora.length
        ServicosDaTela.confirmarComOutro("Cadastrar também o que não apareceu?",
            pl(fora.length, "1 peça marcada ainda não apareceu na lista. Ela vai com o nome que veio no XML.",
               fora.length + " peças marcadas ainda não apareceram na lista. Elas vão com o nome que veio no XML.")
            + " O que ficar de fora continua nas pendências.",
            c.criar === 1 ? "Cadastrar a peça" : "Cadastrar as " + c.criar + " peças", () => gravarNovas([]),
            vao > 0 ? pl(vao, "Só a que apareceu", "Só as " + vao + " que apareceram") : "Ver antes",
            () => vao > 0 ? gravarNovas(fora) : irALinha(fora[0], "nome"))
    }
    // `fora`: as que ainda não apareceram e que a pessoa preferiu deixar. Elas continuam marcadas, à espera.
    function gravarNovas(fora) {
        const c = contagemNovas(), ficam = new Set(fora)
        // Só as decisões das linhas deste filtro vão no lote; as de outro fornecedor ficam guardadas (T039 C1).
        const doFiltro = k => !!infoNovas[k]
        // Linha desmarcada não vai: o descarte dela pediria a senha do gerente sem descartar nada (T039 M7).
        const vai = k => doFiltro(k) && !desmarcadas[k]
        const lig = {}
        for (const k of Object.keys(ligacoes).filter(vai))
            lig[k] = ligacoes[k].produtoId
        const nm = {}
        for (const k of Object.keys(nomes).filter(k => doFiltro(k) && nomeMudado(k)))
            nm[k] = nomes[k]
        // T039 parecer 2, M9: a linha desmarcada não foi cadastrada e continua pendente; a marca dela fica, para
        // que não volte marcada e o próximo Cadastrar não grave o que a pessoa decidiu deixar de fora.
        const enviadas = Object.keys(infoNovas).filter(k => !desmarcadas[k] && !ficam.has(k))
        const pedido = {
            tipo: "novas", filtro: filtro(), desmarcadas: Object.keys(desmarcadas).filter(doFiltro).concat(fora), nomes: nm,
            descartes: Object.keys(descartes).filter(vai), ligacoes: lig, novas: [], reativar: [], impressao: tri.impressao
        }
        const n = c.criar - fora.length
        estado = "gravando"
        textoGravando = n === 0 ? "Gravando as decisões…" : pl(n, "Cadastrando 1 peça…", "Cadastrando " + n + " peças…")
        const chave = chaveNovas
        ServicosDaTela.chamarGerenteDemorado("xml_lote_aplicar", pedido, textoGravando, r => {
            // T039 M1: na falha do sistema a chave fica, e o "Tentar de novo" é reconhecido como o mesmo pedido (I-3).
            if (r.ok || !falhaDoSistema(r))
                chaveNovas = Api.novaChave()
            estado = "pronto"
            if (!r.ok)
                return tratarErroDoLote(r, () => gravarNovas(fora))
            cadastradas += r.dados.criadas
            escolhidas += r.dados.ligadas
            descartadas += r.dados.descartadas
            precoAberto += r.dados.precoAberto
            pecasCriadas = pecasCriadas.concat(r.dados.pecasCriadas || [])
            somarDestravadas(r.dados)
            anotarLote(r.dados, { cadastradas: r.dados.criadas, escolhidas: r.dados.ligadas,
                                  descartadas: r.dados.descartadas })
            const gravadas = new Set(enviadas), fica = k => !gravadas.has(k)
            desmarcadas = soAsQue(desmarcadas, fica)
            nomes = soAsQue(nomes, fica)
            descartes = soAsQue(descartes, fica)
            ligacoes = soAsQue(ligacoes, fica)
            quantas = {}
            linhaNovas = ""
            carregar("novas")
        }, chave)
    }
    function tratarErroDoLote(r, repetir) {
        const campo = String(r.campo || "")
        if (campo.indexOf("linhas:") === 0) {
            if (pagina !== "novas") {
                erroEscolha = r.erro
                return
            }
            const par = JSON.parse(campo.slice(7))
            if (!infoNovas[par[0]] || !infoNovas[par[1]])
                return mudaramOsCadastros()
            const impressoes = par.map(id => tri.itens.find(it => it.pendenciaId === id)?.impressao)
            paresServidor.push({ids: par, impressoes: impressoes})
            recalcularProblemas()
            versao++
            irALinha(par[0], "nome")
            return
        }
        if (campo.indexOf("linha:") === 0) {
            const id = campo.slice(6)
            if (pagina === "novas") {
                problemasServidor[id] = {texto: r.erro, impressao: tri.itens.find(it => it.pendenciaId === id)?.impressao}
                versao++
                irALinha(id, "nome")
            } else {
                erroEscolha = r.erro
            }
            return
        }
        if (campo === "impressao")
            return mudaramOsCadastros()
        if (campo === "gerente")
            return  // a pessoa fechou o pedido da senha: nada foi gravado, o trabalho continua na tela
        if (falhaDoSistema(r))
            return mostrarFalha(r, repetir)
        if (pagina === "escolhas")
            erroEscolha = r.erro
        else
            ServicosDaTela.avisar(r.erro, "erro")
    }

    // ------------------------------------------------------------------ Escolhas

    function escolhas() {
        void versao
        if (!tri)
            return []
        const lista = tri.itens.filter(x => x.destino === "escolha")
        // Quem começou por um motivo vê os dele primeiro; os outros vêm depois.
        return motivoPrimeiro === "" ? lista : lista.filter(x => motivoDe(x) === motivoPrimeiro)
                                                    .concat(lista.filter(x => motivoDe(x) !== motivoPrimeiro))
    }
    function itemEscolha() {
        const e = escolhas()
        return e.length > 0 && indiceEscolha < e.length ? e[indiceEscolha] : null
    }
    function ficha(id) {
        if (!id)
            return null
        if (fichas[id] === undefined) {
            const r = Api.chamar("produto_abrir", { id: id })
            fichas[id] = r.ok ? r.dados : null
        }
        return fichas[id]
    }
    // A triagem manda as candidatas como os ids das peças (texto); o código e o nome vêm da ficha de cada uma.
    function idDe(c) {
        return typeof c === "string" ? c : (c && c.id ? c.id : "")
    }
    function candidatas(it) {
        return ((it && it.candidatos) || []).map(c => {
            const id = idDe(c)
            const f = ficha(id)
            return { id: id, codigo: f ? f.codigo : "", nome: f ? f.nome : "" }
        })
    }
    // Os códigos de barras do XML chegam da lista de pendências como { gtin, tipo, origem } (a GtinFicha do núcleo,
    // `importar::gtins_para_ficha`); `codigo` fica de reserva para o formato do XML cru (GtinXml).
    function codigosDeBarras(gtins) {
        return (gtins || []).map(g => (g && typeof g === "object") ? (g.gtin || g.codigo || "") : String(g))
                            .filter(x => x !== "")
    }
    function prepararEscolha() {
        const it = itemEscolha()
        if (it && it.motivo === "peca_desativada" && it.candidatos && it.candidatos.length > 0)
            ficha(idDe(it.candidatos[0]))
    }
    // A peça que a busca achou, ou null quando ela não existe mais. Se só não deu para ler agora, vale o que ela mostrava.
    function pecaBuscada(id, antes) {
        const r = Api.chamar("produto_abrir", { id: id })
        if (r.ok ? r.dados.apagada : !falhaDoSistema(r))
            return null
        const f = r.ok ? r.dados : antes || ({})
        return { produtoId: id, codigo: f.codigo || "", nome: f.nome || "" }
    }
    // Sem passar por mudou(): ele refaria os cartões das opções, e o cursor sairia deles.
    function anotarEscolha() {
        const it = itemEscolha()
        if (!it)
            return
        const op = opcoesDe(it)[opcaoMarcada]
        const n = Object.assign({}, sem(emAndamento, it.pendenciaId))
        if (op || fazerNosIguais)
            n[it.pendenciaId] = { opcao: opcaoMarcada, acao: op ? op.acao : "", produtoId: op ? op.produtoId || "" : "",
                                  buscada: buscada ? buscada.produtoId : "", codigo: buscada ? buscada.codigo : "",
                                  nome: buscada ? buscada.nome : "", iguais: fazerNosIguais }
        emAndamento = n
        avisoRestaurado = ""
        rascunho.mudou()
    }
    // A opção volta pelo que ela faz, e não pela posição: as candidatas podem ter mudado.
    function retomarEscolha() {
        const it = itemEscolha()
        const a = it ? emAndamento[it.pendenciaId] : undefined
        const ops = a ? opcoesDe(it) : []
        const serve = o => !!o && o.acao === a.acao && (o.produtoId || "") === a.produtoId
        escolhaAtual = it ? it.pendenciaId : ""
        opcaoMarcada = !a ? -1 : serve(ops[a.opcao]) ? a.opcao : ops.findIndex(serve)
        buscada = a && a.buscada !== "" ? pecaBuscada(a.buscada, a) : null
        fazerNosIguais = !!a && a.iguais
        erroEscolha = a && a.acao !== "" && opcaoMarcada < 0 ? "Os cadastros mudaram, e a opção marcada não vale mais. Escolha de novo."
                    : a && a.buscada !== "" && !buscada ? pecaQueSumiu : ""
    }
    readonly property string pecaQueSumiu: "A peça que você escolheu não existe mais. Escolha de novo."
    function pergunta(motivo, juntada) {
        switch (motivo) {
        case "possivel_duplicata_descricao": return "Essa descrição já aparece no cadastro. Qual é a peça?"
        case "gtin_ambiguo": return "O código de barras se repete. Qual é a peça?"
        case "fornecedor_ambiguo": return "O código do fornecedor está ligado a mais de uma peça. Qual delas?"
        case "codigo_ambiguo": return "O código do fornecedor bate com o código original de mais de uma peça. Qual é?"
        case "codigo_original": return "O código do fornecedor bate com o código original desta peça. É ela?"
        case "conflito_gtin_fornecedor": return "O código de barras aponta para uma peça e o código do fornecedor para outra. Qual vale?"
        case "peca_desativada":
            return juntada ? "A peça achada foi juntada com outra. Ligar à peça que ficou?"
                           : "A peça achada está desativada. O que fazer?"
        case "codigo_repetido": return "O fornecedor usou o mesmo código em peças com descrições diferentes. Qual é esta?"
        case "codigo_de_outra_peca": return "Este código já é de outra peça da loja, com outra descrição. É a mesma?"
        case "codigo_so_de_simbolos":
        case "codigo_fraco_sem_gtin": return "Código do fornecedor curto demais e sem código de barras. Confira antes."
        case "peca_pelo_gtin": return "O código de barras achou esta peça. É ela?"
        default: return "Este item precisa da sua escolha. Qual é a peça?"
        }
    }
    readonly property string textoDescarte: "Este item não vira peça e não volta a aparecer aqui. Na nota de compra ele continua: para ela poder entrar no estoque, marque o item como 'Não lançar' em Compras."
    readonly property string textoBusca: "Abre a busca. A seta de voltar traz você de volta para esta escolha."
    readonly property string textoE5: "Este item não tem código do fornecedor. Se ele vier de novo numa nota, o Rustinho vai perguntar outra vez."

    // As opções do contrato (§4), cada uma com a consequência e o que vai no lote.
    function opcoesDe(it) {
        if (!it)
            return []
        const p = dic[it.pendenciaId] || {}
        const cf = p.codigoFornecedor || ""
        const cand = candidatas(it)
        const c0 = cand.length > 0 ? cand[0] : null
        const e5 = cf === "" ? " " + textoE5 : ""
        const ligarEm = (c, texto) => ({ titulo: "", consequencia: texto + e5, acao: "ligar", produtoId: c.id })
        const busca = (titulo, texto) => ({ titulo: titulo, consequencia: (texto || textoBusca) + e5, acao: "buscar" })
        const nova = (titulo, texto) => ({ titulo: titulo, consequencia: texto, acao: "nova" })
        const fora = { titulo: "Não é peça de revenda", consequencia: textoDescarte, acao: "descartar" }
        const umaPorCandidata = texto => cand.map(c => Object.assign(ligarEm(c, texto(c)), { titulo: c.codigo + " · " + c.nome }))
        switch (it.motivo) {
        case "possivel_duplicata_descricao":
            if (cand.length > 1)
                return umaPorCandidata(c => "Ligar este item à peça " + c.codigo + ".")
                       .concat([nova("É outra peça", "Cadastra uma peça nova com os dados do XML."), fora])
            return [c0 ? Object.assign(ligarEm(c0, "O código " + cf + " deste fornecedor passa a apontar para a peça " + c0.codigo + ". Nada é duplicado."), { titulo: "É a mesma peça" })
                       : busca("É a mesma peça"),
                    nova("É outra peça", "Cadastra uma peça nova com os dados do XML. Use um nome diferente, para as duas não se confundirem na busca."),
                    fora]
        case "gtin_ambiguo":
            if (!c0)
                return [busca("Escolher a peça", "Liga este item à peça sem guardar o código de barras repetido."),
                        nova("Cadastrar como nova", "Cadastra sem o código de barras repetido."), fora]
            return umaPorCandidata(c => "Este item passa a apontar para a peça " + c.codigo + ".")
                   .concat([nova("Nenhuma: é peça nova", "Cadastra com os dados do XML. O código de barras não é ligado, porque já está em outras peças.")])
        case "fornecedor_ambiguo":
            return umaPorCandidata(c => "Este item passa a apontar para a peça " + c.codigo + ".")
                   .concat([nova("Nenhuma: é peça nova", "Cadastra com os dados do XML. O código " + cf + " não é ligado. Se vier de novo, o Rustinho pergunta outra vez.")])
        case "codigo_ambiguo":
            return umaPorCandidata(c => "Este item passa a apontar para a peça " + c.codigo + ". O código " + cf + " não é ligado, porque bate com mais de uma peça. Se vier de novo, o Rustinho pergunta outra vez.")
                   .concat([nova("Nenhuma: é peça nova", "Cadastra com os dados do XML, sem ligar o código. Se vier de novo, o Rustinho pergunta outra vez.")])
        case "codigo_original":
            return [c0 ? Object.assign(ligarEm(c0, "O código " + cf + " deste fornecedor passa a apontar para ela."), { titulo: "É esta peça" }) : busca("É esta peça"),
                    busca("Escolher outra peça"),
                    nova("Cadastrar como nova", "Cadastra com os dados do XML.")]
        case "conflito_gtin_fornecedor": {
            const a = cand.length > 0 ? cand[0] : null
            const b = cand.length > 1 ? cand[1] : null
            const r = []
            if (a)
                r.push(Object.assign(ligarEm(a, "O código " + cf + " da " + nomeDoFornecedor(p.fornecedorDocumento) + " sai da peça "
                                              + (b ? b.codigo : "") + " e passa para a " + a.codigo + "."), { titulo: "Vale o código de barras" }))
            if (b)
                r.push(Object.assign(ligarEm(b, "O código de barras fica onde está. Se isso se repetir, o Rustinho pergunta de novo."), { titulo: "Vale o código do fornecedor" }))
            r.push(nova("Nenhuma: é peça nova", "Cadastra com os dados do XML, sem ligar nenhum dos dois códigos. Se vier de novo, o Rustinho pergunta outra vez."))
            return r
        }
        case "peca_desativada": {
            const f = c0 ? ficha(c0.id) : null
            if (f && f.juntadaCom) {
                const raiz = ficha(f.juntadaCom)
                const cod = raiz ? raiz.codigo : ""
                return [{ titulo: "Ligar à peça que ficou", consequencia: "Este item passa a apontar para a peça " + cod + ", que recebeu a juntada." + e5,
                          acao: "ligar", produtoId: f.juntadaCom },
                        busca("Escolher outra peça"),
                        nova("Cadastrar como nova", "Cadastra com os dados do XML.")]
            }
            const r = []
            if (c0)
                r.push({ titulo: "Reativar a peça", consequencia: "Ela volta para a busca e para a venda, com todo o histórico dela." + e5,
                         acao: "reativar", produtoId: c0.id })
            r.push(busca("Escolher outra peça"))
            r.push(nova("Cadastrar como nova", "A desativada continua desativada. Vale conferir se não vira duplicata."))
            return r
        }
        case "codigo_repetido":
            return [busca("Escolher a peça", "Abre a busca. Este item passa a apontar para a peça escolhida; o código, por ser repetido, não é ligado."),
                    nova("Cadastrar como nova", "Cadastra com os dados do XML. O código não é ligado, porque o fornecedor o usa em mais de uma peça. Se vier de novo, o Rustinho pergunta outra vez."),
                    fora]
        case "codigo_de_outra_peca":
            return [c0 ? Object.assign(ligarEm(c0, "Este item passa a apontar para a peça " + c0.codigo + "."), { titulo: "É a mesma peça" }) : busca("É a mesma peça"),
                    nova("É outra peça", "Cadastra uma peça nova. O código " + cf + " continua na peça " + (c0 ? c0.codigo : "") + ". Se vier de novo, o Rustinho pergunta outra vez."),
                    fora]
        case "codigo_so_de_simbolos":
        case "codigo_fraco_sem_gtin":
            return [busca("Escolher a peça", "Liga este item à peça escolhida."),
                    nova("Cadastrar como nova", "Cadastra com os dados do XML."),
                    fora]
        case "peca_pelo_gtin":
            return [c0 ? Object.assign(ligarEm(c0, "O código " + cf + " deste fornecedor passa a apontar para ela."), { titulo: "É esta peça" }) : busca("É esta peça"),
                    busca("Escolher outra peça"),
                    nova("Cadastrar como nova", "Cadastra com os dados do XML.")]
        default:
            return [busca("Escolher a peça", "Liga este item à peça escolhida."),
                    nova("Cadastrar como nova", "Cadastra com os dados do XML."),
                    fora]
        }
    }
    function teclas(n) {
        if (n === 3)
            return "Teclas 1, 2 e 3 escolhem."
        if (n < 2)
            return "Clique na opção."
        return n > 9 ? "Use as teclas de 1 a 9 ou clique na opção." : "Use as teclas de 1 a " + n + "."
    }
    function marcarOpcao(i) {
        const ops = opcoesDe(itemEscolha())
        if (i < 0 || i >= ops.length)
            return
        opcaoMarcada = i
        erroEscolha = ""
        anotarEscolha()
        if (ops[i].acao === "buscar") {
            const it = itemEscolha()
            const p = dic[it.pendenciaId] || {}
            escolherPeca.paraEscolha = true
            escolherPeca.pid = it.pendenciaId
            escolherPeca.abrirPorDescricao(referenciaDe(it.pendenciaId), p.descricao, it.pendenciaId)
        }
    }
    // Os iguais: o mesmo motivo, o mesmo fornecedor e as mesmas candidatas, na mesma ordem (as opções saem daí), ainda sem
    // decisão (R1.9, D13). Sem o fornecedor na chave, "Fazer nos N" ligava o código de outro fornecedor sem ele ser visto
    // (T039 I1). A Visão geral conta as decisões por esta mesma chave.
    function fornecedorDe(x) { return chaveDoc((dic[x.pendenciaId] || {}).fornecedorDocumento || "") }
    function chaveDaDecisao(x) { return JSON.stringify([x.motivo, fornecedorDe(x), (x.candidatos || []).map(c => idDe(c))]) }
    function iguais() {
        const it = itemEscolha()
        if (!it)
            return []
        const chave = chaveDaDecisao(it)
        return escolhas().filter(x => x.pendenciaId !== it.pendenciaId && chaveDaDecisao(x) === chave && !pulados[x.pendenciaId])
    }
    function proxima() {
        const it = itemEscolha()
        if (!it)
            return
        if (opcaoMarcada < 0) {
            const n = opcoesDe(it).length
            erroEscolha = n === 3 ? "Escolha uma opção (1, 2 ou 3)" : "Escolha uma opção. " + teclas(n)
            return
        }
        const op = opcoesDe(it)[opcaoMarcada]
        if (op.acao === "buscar" && !buscada) {
            marcarOpcao(opcaoMarcada)
            return
        }
        const outros = iguais()
        if (fazerNosIguais && outros.length > 0) {
            painelGrupo.outros = outros
            painelGrupo.open()
            return
        }
        gravarEscolha([it.pendenciaId])
    }
    function gravarEscolha(ids) {
        const op = opcoesDe(itemEscolha())[opcaoMarcada]
        const pedido = { tipo: "escolhas", filtro: filtro(), desmarcadas: [], nomes: {}, descartes: [], ligacoes: {},
                         novas: [], reativar: [], impressao: tri.impressao }
        for (const id of ids) {
            if (op.acao === "descartar")
                pedido.descartes.push(id)
            else if (op.acao === "nova")
                pedido.novas.push(id)
            else
                pedido.ligacoes[id] = op.acao === "buscar" ? buscada.produtoId : op.produtoId
            if (op.acao === "reativar")
                pedido.reativar.push(id)
        }
        estado = "gravando"
        const chave = chaveEscolhas
        ServicosDaTela.chamarGerente("xml_lote_aplicar", pedido, r => {
            if (r.ok || !falhaDoSistema(r))
                chaveEscolhas = Api.novaChave()
            estado = "pronto"
            if (!r.ok)
                return tratarErroDoLote(r, () => gravarEscolha(ids))
            for (const id of ids)
                emAndamento = sem(emAndamento, id)
            escolhidas += r.dados.ligadas + r.dados.criadas + r.dados.irmas
            descartadas += r.dados.descartadas
            precoAberto += r.dados.precoAberto
            pecasCriadas = pecasCriadas.concat(r.dados.pecasCriadas || [])
            somarDestravadas(r.dados)
            anotarLote(r.dados, { escolhidas: r.dados.ligadas + r.dados.criadas + r.dados.irmas,
                                  descartadas: r.dados.descartadas })
            pulados = soAsQue(pulados, k => !ids.includes(k))
            const ultima = indiceEscolha >= escolhas().length - 1
            carregar("escolhas")
            Qt.callLater(() => {
                if (estado !== "pronto")
                    return
                if (ultima || escolhas().length === 0 || indiceEscolha >= escolhas().length)
                    irPara("fim")
                else
                    irPara("escolhas")
            })
        }, chave)
    }
    function pular() {
        const it = itemEscolha()
        if (!it)
            return
        pulados[it.pendenciaId] = true
        mudou()
        if (indiceEscolha >= escolhas().length - 1)
            return irPara("fim")
        indiceEscolha++
        irPara("escolhas")
    }
    function anterior() {
        if (indiceEscolha <= 0)
            return
        indiceEscolha--
        irPara("escolhas")
    }
    function compara(a, b) {
        const x = String(a || "").trim()
        const y = String(b || "").trim()
        if (x === "" || y === "")
            return "não informado"
        return compacto(x) === compacto(y) ? "igual" : "diferente"
    }
    // Um item do XML pode trazer mais de um código de barras: basta um deles bater com o da ficha (T039 I5).
    function comparaCodigos(lista, b) {
        const y = String(b || "").trim()
        if ((lista || []).length === 0 || y === "")
            return "não informado"
        return lista.some(x => compacto(x) === compacto(y)) ? "igual" : "diferente"
    }

    // ------------------------------------------------------------------ Ver o que foi feito e Desfazer

    function nomeDoTipo(t) {
        return t === "certezas" ? "Associação automática" : t === "novas" ? "Peças novas" : "Escolhas"
    }
    function abrirLotes() {
        const r = Api.chamar("xml_lote_listar")
        if (r.ok)
            lotes = r.dados
        if (loteAberto !== "")
            abrirItens(loteAberto)
    }
    function abrirItens(id) {
        const r = Api.chamar("xml_lote_itens", { lote: id })
        itensDoLote = r.ok ? r.dados : []
        loteAberto = id
    }
    function caminhoTexto(c) {
        return c === "gtin" ? "pelo código de barras" : c === "codigo_fornecedor" ? "pelo código do fornecedor"
             : c === "escolhida" ? "escolhida por você" : c === "nova" ? "peça nova" : c === "descartada" ? "descartada" : ""
    }
    function excecaoTexto(r) {
        if (r === "sem_codigo")
            return textoE5
        if (r === "codigo_nao_ligado")
            return "O código não foi ligado. Se vier de novo, o Rustinho pergunta outra vez."
        if (r === "codigo_de_outra_peca")
            return "O código continua na outra peça. Se vier de novo, o Rustinho pergunta outra vez."
        return ""
    }
    DesfazerLoteXml { id: confirmacaoDoLote }
    function desfazer(id) {
        // O núcleo só consegue conferir o uso da peça nas escolhas que chegaram ao disco.
        if ((Object.keys(ligacoes).length > 0 || Object.keys(emAndamento).length > 0)
                && !guardarRascunhoAgora()) {
            ServicosDaTela.avisar("Não foi possível guardar suas escolhas. Tente de novo antes de desfazer o lote.", "erro")
            return
        }
        confirmacaoDoLote.pedir(id, d => {
            if (!d.ok) {
                if (d.campo === "gerente")
                    return
                if (falhaDoSistema(d))
                    return mostrarFalha(d, () => desfazer(id))
                textoDoLote[id] = d.erro
                versao++
                return
            }
            // Desfeito agora ou já por outra pessoa, o lote não conta mais no Fim desta sessão (M4).
            descontarLote(id)
            if (d.dados.jaDesfeito) {
                textoDoLote[id] = "Desfeito por " + d.dados.desfeitoPor + " em " + horaDe(d.dados.desfeitoEm) + "."
                versao++
                abrirLotes()
                return
            }
            ServicosDaTela.avisar("Lote desfeito. Os itens voltaram para as pendências.", "ok")
            textoDoLote[id] = ""
            abrirLotes()
            carregar(pagina)
        })
    }

    function abrirPrecoAberto() {
        const l = []
        for (const id of pecasCriadas) {
            // T039 M3: a ficha é lida de novo a cada vez; a peça pode ter ganhado preço na ficha dela. A chave fica, sem
            // valor (é assim que `ficha` sabe que tem de ler): com `delete`, a ficha velha às vezes continuava.
            fichas[id] = undefined
            const f = ficha(id)
            // A marca da própria peça: o núcleo a liga na peça nova que ficou sem preço (sem lucro sugerido na tabela, ou
            // sem custo na nota), e ela sai quando a loja dá o preço.
            if (f && f.precoAberto)
                l.push({ id: id, codigo: f.codigo, nome: f.nome })
        }
        listaPrecoAberto = l
        verPrecoAberto = true
    }

    // ------------------------------------------------------------------ atalhos

    readonly property bool ativa: tela.StackView.status === StackView.Active
    readonly property bool _comAtalhos: ativa && estado === "pronto" && !ServicosDaTela.temJanelinhaAberta
    // T039 M3: de volta da ficha de uma peça, a lista do preço aberto é refeita.
    onAtivaChanged: if (ativa && verPrecoAberto) abrirPrecoAberto()
    Shortcut {
        sequences: ["Ctrl+Return", "Ctrl+Enter"]
        enabled: tela._comAtalhos && tela.pagina === "novas"
        onActivated: tela.cadastrar()
    }
    // T039 M2: durante a gravação, os atalhos não mexem na página.
    Shortcut { sequence: "Alt+Left"; enabled: tela._comAtalhos && tela.pagina === "escolhas"; onActivated: tela.anterior() }
    Shortcut { sequence: "Alt+P"; enabled: tela._comAtalhos && tela.pagina === "escolhas"; onActivated: tela.pular() }

    // ------------------------------------------------------------------ o desenho

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        Cabecalho {
            id: cabecalho
            Layout.fillWidth: true
            sensivel: true

            Layout.leftMargin: Tema.medida.margem
            Layout.rightMargin: Tema.medida.margem
            nomeDoSobretitulo: "rotuloDaPagina"
            sobretitulo: tela.pagina === "triagem" ? "Assistente de XML"
                : tela.pagina === "escolhas" ? "Pendências de identificação · escolha " + (tela.indiceEscolha + 1) + " de " + tela.escolhas().length
                : "Pendências de identificação"
            titulo: tela.pagina === "novas" ? tela.pl(tela.contagem().novas, "1 peça nova", tela.contagem().novas + " peças novas")
                  : tela.pagina === "lote" ? "O que foi feito neste computador"
                  : "Pendências de identificação"
            // Na janela estreita ou baixa, a frase vai no alto da lista e rola com ela: o lugar é das linhas.
            subtitulo: tela.pagina === "novas" && !Tema.estreito && !Tema.baixo ? tela.fraseDasNovas : ""
            // A seta vai pelo caminho do Cabecalho (ServicosDaTela.retornar(true) → tela.aoEsc(true)), o mesmo do Esc. Um
            // onVoltar aqui somaria ao dele: a seta voltava duas páginas (D-T038-seta).
            Botao {
                objectName: "abrirDuplicatasXml"
                text: "Duplicatas"
                tipo: "secundario"
                onClicked: ServicosDaTela.abrir("TelaDuplicatas", {orientar:true})
            }
            Rotulo {
                readonly property bool estadoDoTopo: true
                objectName: "guardadoAs"
                visible: rascunho.status !== "" && rascunho.status !== avisoDaEdicao.dito
                text: rascunho.status
                color: rascunho.falhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: 6
            }
        }

        // O trabalho guardado volta na página em que parou (a triagem, as novas ou as escolhas). Quem o diz é o abismo (023);
        // sem ele, a frase fica acima das páginas, para aparecer em qualquer uma, até a pessoa mexer de novo (mudou()).
        Nota {
            objectName: "avisoRestaurado"
            readonly property bool ehAviso: true
            ProtecaoAviso {}
            visible: tela.avisoRestaurado !== "" && !ServicosDaTela.abismoServe
            Layout.leftMargin: Tema.medida.margem
            Layout.rightMargin: Tema.medida.margem
            Layout.topMargin: 6
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: tela.avisoRestaurado
        }

        // Estados que valem para a tela toda (§7): a frase e o botão, e o que já estava na tela continua embaixo.
        GridLayout {
            objectName: "faixaEstado"
            Layout.fillWidth: true
            Layout.leftMargin: Tema.medida.margem
            Layout.rightMargin: Tema.medida.margem
            Layout.topMargin: Tema.e2
            Layout.bottomMargin: Tema.e2
            visible: tela.estado === "velha" || tela.estado === "falha"
            columns: Tema.estreito ? 1 : 2
            columnSpacing: Tema.e4
            rowSpacing: Tema.e2
            Letra {
                objectName: "textoEstado"
                Layout.fillWidth: Tema.estreito
                text: tela.estado === "velha" ? tela.fraseVelha
                    : tela.acabouDeGravar ? "Não deu para terminar agora. O que já foi feito está salvo."
                    : "Não deu para terminar agora. Nada foi gravado."
            }
            Botao {
                id: botaoEstado
                objectName: "botaoEstado"
                text: tela.estado === "velha" ? "Conferir de novo" : "Tentar de novo"
                onClicked: {
                    if (tela.velha) {
                        tela.conferirDeNovo()
                    } else {
                        const f = tela.refazer
                        tela.estado = "pronto"
                        if (f) f()
                        else tela.carregar(tela.pagina)
                    }
                }
            }
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            // Carregando (a triagem e o gravar): a seta continua viva.
            Progresso {
                objectName: "textoCarregando"
                anchors.centerIn: parent
                width: Math.min(420, parent.width - 2 * Tema.medida.margem)
                visible: tela.estado === "carregando" || tela.estado === "gravando"
                texto: tela.estado === "gravando" && tela.textoGravando !== "" ? tela.textoGravando : "Separando os itens…"
            }

            // Vazio: no meio da área toda. Sem botão de texto para voltar (D-V1 e V-5: só a seta volta).
            ColumnLayout {
                objectName: "estadoVazio"
                anchors.centerIn: parent
                width: Math.min(parent.width - 2 * Tema.medida.margem, 520)
                visible: tela.estado === "vazio" && tela.pagina === "triagem"
                spacing: Tema.e2
                EstadoVazio {
                    Layout.fillWidth: true
                    icone: "vistoCirculo"
                    titulo: tela.chaveNfe !== "" ? "Nenhum item desta nota esperando."
                          : tela.filtroFornecedor !== "" ? "Nenhum item deste fornecedor esperando."
                          : "Nenhum item de XML esperando. Tudo organizado."
                    acao: tela.chaveNfe !== "" || tela.filtroFornecedor !== "" ? "Ver todos" : ""
                    onAcionado: tela.verTodos()
                }
                LinkAcao {
                    Layout.alignment: Qt.AlignHCenter
                    visible: tela.lotes.length > 0
                    text: "Ver o que foi feito"
                    onClicked: tela.verFeito()
                }
            }

            Loader {
                id: paginas
                anchors.fill: parent
                // A Visão geral cuida da margem dela. As outras páginas ainda têm a de antes: o que falta entra aqui, para
                // tudo começar na mesma linha da seta.
                readonly property real recuo: tela.pagina === "triagem" ? 0 : Tema.medida.margem - Tema.margem
                anchors.leftMargin: recuo
                anchors.rightMargin: recuo
                // Sem a triagem lida, a Visão geral não tem o que contar: um zero ali seria mentira.
                active: tela.estado !== "carregando" && !(tela.pagina === "triagem" && (tela.estado === "vazio" || !tela.tri))
                visible: active && tela.estado !== "gravando"
                sourceComponent: tela.pagina === "novas" ? paginaNovas
                               : tela.pagina === "escolhas" ? paginaEscolhas
                               : tela.pagina === "fim" ? paginaFim
                               : tela.pagina === "lote" ? paginaLote
                               : paginaTriagem
            }
        }
    }

    // ================================================================== Triagem

    Component {
        id: paginaTriagem
        Flickable {
            ArrastoLista {}
            id: rolagemTri
            objectName: "rolagemTriagem"
            // Onde o cursor fica ao abrir: o botão do monte que ainda tem trabalho.
            readonly property Item inicial: botaoNovas.visible ? botaoNovas : botaoComecar.visible ? botaoComecar
                                          : botaoLista.visible ? botaoLista : null
            // Três montes lado a lado só quando os textos cabem; senão, um embaixo do outro.
            readonly property bool ladoALado: !Tema.estreito && colTri.width >= 900
            readonly property int vao: Tema.medida.entreCartoes
            // O Tab e as setas chegam a um botão ou a uma linha fora da vista: a página rola até lá.
            SeguirFoco { rolagem: rolagemTri }
            // 016 T038 (D20, caso D): depois do conteúdo, só a folga do fim (antes sobrava margem e meia).
            contentHeight: colTri.y + colTri.implicitHeight + Tema.margem
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            FolgaDoFim { objectName: "fimDeRolagemTriagem"; y: colTri.y + colTri.implicitHeight }
            ColumnLayout {
                id: colTri
                x: Tema.medida.margem
                y: Tema.e2
                width: parent.width - 2 * x
                spacing: rolagemTri.vao

                Nota {
                    objectName: "fraseTriagem"
                    Layout.fillWidth: true
                    font: Tema.letra.subtitulo
                    wrapMode: Text.Wrap
                    readonly property int n: tela.restantes()
                    readonly property string quais: tela.chaveNfe !== "" ? "desta nota" : tela.filtroFornecedor !== "" ? "deste fornecedor" : "de XML"
                    text: n === 0 ? "Nenhum item " + quais + " esperando. Tudo organizado."
                        : tela.pl(n, "1 item ", n + " itens ") + quais + " para conferir. O Rustinho já separou tudo em três montes."
                }

                // Aberta por uma nota, ou com um fornecedor escolhido: o que está filtrado e como ver o resto.
                GridLayout {
                    visible: tela.filtroFornecedor !== "" || tela.chaveNfe !== ""
                    Layout.fillWidth: true
                    columns: Tema.estreito ? 1 : 3
                    columnSpacing: Tema.e3
                    rowSpacing: Tema.e2
                    Rectangle {
                        objectName: "filtroFornecedorAtivo"
                        Layout.fillWidth: Tema.estreito
                        Layout.maximumWidth: colTri.width - (Tema.estreito ? 0 : botaoTodos.implicitWidth + Tema.e3)
                        implicitWidth: textoDoFiltro.implicitWidth + 2 * textoDoFiltro.x
                        implicitHeight: Math.max(Tema.medida.alvo, textoDoFiltro.implicitHeight + 16)
                        radius: Math.min(20, height / 2)
                        color: Tema.circulo
                        palette.window: color
                        Letra {
                            id: textoDoFiltro
                            objectName: "textoDoFiltro"
                            x: Tema.e4
                            width: parent.width - 2 * x
                            anchors.verticalCenter: parent.verticalCenter
                            font: Tema.letra.rotulo
                            color: Tema.azulEscuroNo(parent.color)
                            text: {
                                const forn = tela.filtroFornecedor !== "" ? tela.nomeDoFornecedor(tela.filtroFornecedor, tela.nomesFornecedor) : ""
                                const nota = tela.chaveNfe === "" ? "" : tela.nomeDaNota()
                                return "Só " + (forn !== "" && nota !== "" ? forn + ", n" + nota : forn || nota)
                            }
                        }
                    }
                    Botao {
                        id: botaoTodos
                        objectName: "botaoVerTodos"
                        tipo: "secundario"
                        text: "Ver todos"
                        onClicked: tela.verTodos()
                    }
                    Item { visible: !Tema.estreito; Layout.fillWidth: true }
                }

                GridLayout {
                    Layout.fillWidth: true
                    columns: Tema.estreito ? 1 : 2
                    columnSpacing: Tema.e5
                    rowSpacing: Tema.e1
                    Row {
                        id: barra
                        objectName: "barraXml"
                        Layout.fillWidth: true
                        Layout.preferredWidth: 0
                        Layout.minimumWidth: 0
                        spacing: 4
                        readonly property var trechos: tela.trechosDaBarra(width, spacing)
                        Accessible.role: Accessible.StaticText
                        Accessible.name: tela.pl(tela.feitas, "1 já resolvida", tela.feitas + " já resolvidas") + ", "
                                         + tela.pl(tela.novasTri, "1 peça nova", tela.novasTri + " peças novas") + " e "
                                         + tela.pl(tela.terceiro, "1 escolha", tela.terceiro + " escolhas")
                                         + ", de " + tela.pl(tela.totalBarra, "1 item", tela.totalBarra + " itens")
                        Rectangle { objectName: "barraFeitas"; visible: tela.feitas > 0; width: barra.trechos[0]; height: 11; radius: 5.5; color: Tema.barraFeito }
                        Rectangle { objectName: "barraNovas"; visible: tela.novasTri > 0; width: barra.trechos[1]; height: 11; radius: 5.5; color: Tema.barraNovas }
                        Rectangle { objectName: "barraEscolhas"; visible: tela.terceiro > 0; width: barra.trechos[2]; height: 11; radius: 5.5; color: Tema.barraEscolhas }
                    }
                    Letra {
                        objectName: "barraResolvidas"
                        Layout.fillWidth: Tema.estreito
                        text: tela.feitas + " de " + tela.totalBarra + " resolvidas"
                        font: Qt.font({family: Tema.texto, weight: Font.DemiBold, pixelSize: 16})
                        color: Tema.tintaNo(Tema.fundo)
                    }
                }

                GridLayout {
                    objectName: "cartoes"
                    Layout.fillWidth: true
                    columns: rolagemTri.ladoALado ? 3 : 1
                    columnSpacing: rolagemTri.vao
                    rowSpacing: rolagemTri.vao
                    Monte {
                        objectName: "cartaoCertezas"
                        n: tela.certezasLote ? tela.certezasLote.total : 0
                        desenho: "vistoCirculo"
                        fundo: Tema.chipFeito
                        tom: Tema.verdeEscuroNo(color)
                        chamada: "Feito pelo Rustinho"
                        nome: n === 1 ? "já associada" : "já associadas"
                        explicacao: "O código de barras ou o código do fornecedor batia com uma peça só. Não havia outra escolha, então o Rustinho associou."
                        detalhe: {
                            const c = tela.certezasLote
                            if (!c) return ""
                            const p = []
                            if (c.gtin > 0) p.push(c.gtin + " pelo código de barras")
                            if (c.codigo > 0) p.push(c.codigo + " pelo código do fornecedor")
                            return p.join(" · ")
                        }
                        Botao {
                            id: botaoLista
                            objectName: "botaoVerCertezas"
                            tipo: "secundario"
                            icone: "lista"
                            text: "Ver a lista"
                            onClicked: { tela.loteAberto = tela.certezasLote.id; tela.abertoNoLote = false; tela.irPara("lote") }
                        }
                        Botao {
                            objectName: "botaoDesfazerCertezas"
                            tipo: "discreto"
                            icone: "desfazer"
                            text: "Desfazer"
                            onClicked: tela.desfazer(tela.certezasLote.id)
                        }
                    }
                    Monte {
                        objectName: "cartaoNovas"
                        n: tela.novasTri
                        desenho: "tabela"
                        fundo: Tema.chipNovas
                        tom: Tema.azulEscuroNo(color)
                        emDestaque: n > 0
                        chamada: n ? "Seu próximo passo" : "Peças novas"
                        nome: n === 1 ? "peça nova" : "peças novas"
                        explicacao: "Não existem no cadastro. NCM, CEST, origem e custo já vêm do XML. Você só confere os nomes numa tabela e cadastra todas de uma vez."
                        detalhe: {
                            void tela.versao
                            const v = tela.valeConferir()
                            const ok = tela.ordemNovas.length - v
                            const p = []
                            if (v > 0) p.push(tela.pl(v, "1 nome merece um olhar", v + " nomes merecem um olhar"))
                            if (ok > 0) p.push(tela.pl(ok, "1 parece pronto", ok + " parecem prontos"))
                            return p.join(" · ")
                        }
                        Botao {
                            id: botaoNovas
                            objectName: "botaoRevisarNovas"
                            iconeNoFim: "seguir"
                            text: "Revisar e cadastrar"
                            onClicked: tela.irPara("novas")
                        }
                    }
                    Monte {
                        objectName: "cartaoEscolhas"
                        n: tela.terceiro
                        desenho: "cruzar"
                        fundo: Tema.chipEscolhas
                        tom: Tema.douradoNo(color)
                        emDestaque: tela.contagem().escolhas > 0 && tela.novasTri === 0
                        chamada: !n ? "Escolhas" : emDestaque ? "Seu próximo passo" : "Depois"
                        nome: n && !tela.contagem().escolhas ? "em Duplicatas"
                              : tela.pl(n, "precisa da sua escolha", "precisam da sua escolha")
                        explicacao: tela.contagem().escolhas > 0
                            ? "Aqui há mais de um caminho. O Rustinho não decide por você. Mostra as opções lado a lado e diz o que acontece em cada uma."
                            : "Dois caixas ligaram o mesmo código a peças diferentes. Confira em Duplicatas."
                        detalhe: tela.tempoDasEscolhas()
                        Botao {
                            id: botaoComecar
                            objectName: "botaoComecarEscolhas"
                            visible: tela.contagem().escolhas > 0
                            tipo: tela.novasTri ? "secundario" : "principal"
                            iconeNoFim: "seguir"
                            text: "Começar"
                            onClicked: tela.comecarEscolhas()
                        }
                    }
                }

                // Lado a lado: os fornecedores e o pé à esquerda, os motivos à direita. Um embaixo do outro: o pé no fim.
                Item {
                    id: baseXml
                    Layout.fillWidth: true
                    readonly property bool dupla: rolagemTri.ladoALado && forn.visible && mot.visible
                    readonly property real esquerda: dupla ? Math.round((width - rolagemTri.vao) * 0.4) : width
                    readonly property real fimForn: forn.visible ? forn.height + rolagemTri.vao : 0
                    implicitHeight: Math.max(pe.y + pe.height, mot.visible ? mot.y + mot.height : 0)
                    QuadroDeLista {
                        id: forn
                        objectName: "porFornecedor"
                        width: baseXml.esquerda
                        visible: tela.filtroFornecedor === "" && listaForn.count > 1
                        desenho: "loja"
                        titulo: "Por fornecedor"
                        nomeDoTitulo: "tituloFornecedor"
                        apoio: "Clique para trabalhar só nele"
                        ListaInteira {
                            id: listaForn
                            objectName: "listaFornecedores"
                            ler: () => tela.fornecedores()
                            delegate: LinhaBase {
                                id: f
                                required property int index
                                required property var modelData
                                readonly property string quem: tela.nomeDoFornecedor(modelData.id, tela.nomesFornecedor)
                                objectName: "linhaFornecedor" + index
                                ordemDaLinha: index
                                // O fornecedor que já não tem nada esperando fica na conta, mas não abre.
                                recebeTrave: modelData.saldo > 0
                                nomeDaLinha: quem + ", " + tela.pl(modelData.n, "1 item", modelData.n + " itens")
                                             + (modelData.saldo > 0 ? "" : ", tudo resolvido")
                                onAbriuLinha: tela.trabalharSoNele(modelData.id)
                                Letra {
                                    objectName: "nomeFornecedor" + f.index
                                    text: f.quem
                                    font: f.letraDoNome
                                    color: f.corDoNome
                                }
                                Rectangle {
                                    objectName: "trilho" + f.index
                                    color: Tema.trilho
                                    implicitWidth: Math.round(f.width / 4)
                                    implicitHeight: 8
                                    radius: 4
                                    Rectangle {
                                        objectName: "regua" + f.index
                                        width: Math.max(8, parent.width * f.modelData.n / Math.max(1, listaForn.model[0].n))
                                        height: parent.height
                                        radius: 4
                                        color: Tema.barraNovas
                                    }
                                }
                                Letra {
                                    objectName: "totalFornecedor" + f.index
                                    Layout.fillWidth: false
                                    Layout.preferredWidth: listaForn.larguraDaConta
                                    horizontalAlignment: Text.AlignRight
                                    text: String(f.modelData.n)
                                    font: listaForn.letraDaConta
                                    color: f.corDoNome
                                }
                            }
                        }
                    }
                    SuperficieCartao {
                        id: pe
                        objectName: "podeParar"
                        width: baseXml.esquerda
                        y: !baseXml.dupla && mot.visible ? mot.y + mot.height + rolagemTri.vao : baseXml.fimForn
                        height: colPe.implicitHeight + 2 * colPe.y
                        GridLayout {
                            id: colPe
                            x: Tema.estreito ? 14 : Tema.medida.folgaLinha
                            y: Tema.e4
                            width: parent.width - 2 * x
                            columns: 2
                            columnSpacing: Tema.e3
                            rowSpacing: 0
                            IconeCirculo { nome: "disquete" }
                            Nota {
                                objectName: "rodapeTriagem"
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                                text: "Pode parar quando quiser. O que já foi feito fica salvo. Nada aqui mexe em estoque, preço de peça que já existe ou nota de compra já lançada."
                            }
                            LinkAcao {
                                objectName: "botaoVerFeito"
                                visible: tela.lotes.length > 0
                                Layout.column: 1
                                Layout.row: 1
                                Layout.leftMargin: -leftPadding
                                text: "Ver o que foi feito"
                                onClicked: tela.verFeito()
                            }
                        }
                    }
                    QuadroDeLista {
                        id: mot
                        objectName: "porMotivo"
                        visible: tela.terceiro > 0
                        x: baseXml.dupla ? baseXml.esquerda + rolagemTri.vao : 0
                        y: baseXml.dupla ? 0 : baseXml.fimForn
                        width: baseXml.width - x
                        desenho: "cruzar"
                        nomeDoTitulo: "tituloMotivo"
                        titulo: !tela.contagem().escolhas ? "Em Duplicatas"
                              : tela.terceiro === 1 ? "1 escolha, por motivo" : "As " + tela.terceiro + " escolhas, por motivo"
                        ListaInteira {
                            id: listaMot
                            objectName: "listaMotivos"
                            visible: count > 0
                            ler: () => tela.motivos()
                            delegate: LinhaBase {
                                id: m
                                required property int index
                                required property var modelData
                                objectName: "motivo" + index
                                ordemDaLinha: index
                                nomeDaLinha: modelData.nome + ", " + modelData.dica + ", " + modelData.n
                                onAbriuLinha: tela.comecarEscolhas(modelData.id)
                                GridLayout {
                                    columns: Tema.estreito ? 1 : 2
                                    columnSpacing: Tema.medida.vaoLinha
                                    rowSpacing: 0
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                    Letra {
                                        objectName: "nomeMotivo" + m.index
                                        text: m.modelData.nome
                                        font: m.letraDoNome
                                        color: m.corDoNome
                                    }
                                    Letra {
                                        objectName: "dicaMotivo" + m.index
                                        Layout.fillWidth: Tema.estreito
                                        text: m.modelData.dica
                                        font: Tema.letra.apoio
                                        color: m.corDoApoio
                                    }
                                }
                                Letra {
                                    objectName: "totalMotivo" + m.index
                                    Layout.fillWidth: false
                                    Layout.preferredWidth: listaMot.larguraDaConta
                                    horizontalAlignment: Text.AlignRight
                                    text: String(m.modelData.n)
                                    font: listaMot.letraDaConta
                                    color: Tema.azulEscuroNo(m.corDoFundo)
                                }
                            }
                        }
                        // Dois caixas ligaram o mesmo código a peças diferentes.
                        Item {
                            id: linhaGerente
                            objectName: "linhaGerente"
                            readonly property bool ehAviso: true
                            readonly property int n: tela.contagem().gerente
                            ProtecaoAviso {}
                            visible: n > 0
                            Layout.fillWidth: true
                            Layout.leftMargin: Tema.estreito ? 14 : Tema.medida.folgaLinha
                            Layout.rightMargin: Layout.leftMargin
                            Layout.topMargin: Tema.e4
                            implicitHeight: colGerente.implicitHeight
                            GridLayout {
                                id: colGerente
                                width: parent.width
                                columns: Tema.estreito ? 1 : 2
                                columnSpacing: Tema.e3
                                rowSpacing: Tema.e2
                                Letra {
                                    objectName: "textoGerente"
                                    text: tela.pl(linhaGerente.n, "1 item para conferir em Duplicatas.",
                                                  linhaGerente.n + " itens para conferir em Duplicatas.")
                                }
                                Botao {
                                    objectName: "botaoDiferencas"
                                    tipo: "secundario"
                                    text: "Abrir Diferenças entre caixas"
                                    Layout.maximumWidth: linhaGerente.width
                                    onClicked: ServicosDaTela.guiar("requisito:pecas.disputa", "", () => tela.carregar("triagem"))
                                }
                            }
                        }
                    }
                }
            }
        }
    }


    component DadoXml: Rotulo {
        elide: Text.ElideNone
        wrapMode: Text.Wrap
        Layout.minimumWidth: 0
    }
    component TituloXml: Titulo {
        elide: Text.ElideNone
        wrapMode: Text.Wrap
        Layout.minimumWidth: 0
    }

    // ================================================================== Peças novas

    property Item listaNovas: null
    property Item botaoCadastrar: null
    property Item botaoDepois: null
    readonly property string fraseDasNovas: "Confira só os nomes. NCM, CEST, origem e custo já vêm do XML. Enter pula para o próximo nome."

    // Um dado que vem do XML, na linha de uma peça.
    component DadoDaPeca: Text {
        textFormat: Text.PlainText
        font: Tema.letra.apoio
        wrapMode: Text.WrapAtWordBoundaryOrAnywhere
        verticalAlignment: Text.AlignVCenter
    }
    // Não couberam as colunas: um embaixo do outro, na largura da linha.
    component DadoEmbaixo: DadoDaPeca {
        width: Math.min(implicitWidth, parent.width)
        rightPadding: 12
    }
    // "Só os 17 que merecem um olhar": liga e desliga. As pílulas ao lado escolhem o fornecedor.
    component PilulaDoOlhar: AbstractButton {
        id: olhar
        readonly property bool ligada: tela.soOlhar
        readonly property color superficie: palette.window
        readonly property color corDaLetra: Tema.tintaNo(background.color, ligada ? Tema.selo.atencao.fundo : Tema.selo.atencao.texto)
        implicitHeight: Math.max(Tema.medida.aba, Tema.toqueMinimo)
        implicitWidth: miolo.implicitWidth + 36
        focusPolicy: Qt.StrongFocus
        Accessible.role: Accessible.CheckBox
        Accessible.name: text
        Accessible.checkable: true
        Accessible.checked: ligada
        Keys.onReturnPressed: click()
        Keys.onEnterPressed: click()
        contentItem: Item {
            Row {
                id: miolo
                anchors.centerIn: parent
                spacing: Tema.e2
                Icone { anchors.verticalCenter: parent.verticalCenter; nome: olhar.ligada ? "check" : "filtro"; tamanho: 17; cor: olhar.corDaLetra }
                Text { text: olhar.text; textFormat: Text.PlainText; font: Tema.letra.rotulo; color: olhar.corDaLetra }
            }
        }
        background: Rectangle {
            radius: height / 2
            color: Tema.selo.atencao[olhar.ligada ? "texto" : "fundo"]
            Sombra { jeito: Tema.sombraLeve }
            Rectangle {
                anchors.fill: parent
                anchors.margins: -3
                radius: height / 2
                color: "transparent"
                visible: olhar.visualFocus
                border.width: 2
                border.color: Tema.paletas.contraste(Tema.foco, olhar.superficie) >= 3 ? Tema.foco : Tema.tintaNo(olhar.superficie)
            }
        }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
    }
    // Vale para todas as deste filtro, também as que ainda não apareceram.
    component MarcarTodas: Marcar {
        id: marcarTodas
        readonly property int fora: { void tela.versao; const fora = tela.desmarcadas; return tela.linhasDoFiltro.filter(id => fora[id]).length }
        readonly property bool algumas: fora > 0 && fora < tela.linhasDoFiltro.length
        checked: fora === 0
        Accessible.name: "Marcar todas as peças desta lista"
        Accessible.description: algumas ? "Algumas estão marcadas" : ""
        onToggled: {
            tela.marcarTodas()
            checked = Qt.binding(() => fora === 0)
        }
        Keys.onTabPressed: tela.voltarALinha()
        Keys.onDownPressed: tela.voltarALinha()
        Rectangle {
            parent: marcarTodas.indicator
            anchors.centerIn: parent
            visible: marcarTodas.algumas
            width: 11
            height: 2.5
            radius: 1
            color: Tema.tintaNo(Tema.campo)
        }
    }

    Component {
        id: paginaNovas
        ColumnLayout {
            id: colNovas
            spacing: 0
            readonly property bool gerente: tela.daLoja.usuario?.gerente === true
            // O nome precisa de 340 para se ler inteiro: sem isso, os outros dados vão para baixo dele.
            readonly property var larguras: [130, 200, 130, 44, 96]
            readonly property bool compacta: Tema.estreito
                || quadro.width - 16 - 2 * Tema.medida.folgaLinha - Tema.medida.alvo - 6 * Tema.medida.vaoLinha - larguras.reduce((a, b) => a + b, 0) < 340
            readonly property var c: tela.contagemNovas()
            readonly property string explicacao: c.desmarcadas > 0
                ? tela.pl(c.desmarcadas, "1 desmarcada continua nas pendências.", c.desmarcadas + " desmarcadas continuam nas pendências.")
                : "Cada peça nasce com o código do fornecedor ligado a ela. Na próxima nota, o Rustinho já reconhece sozinho."
            readonly property string oQueMudou: {
                const p = []
                if (c.ligadas > 0)
                    p.push(tela.pl(c.ligadas, "1 ligada a uma peça", c.ligadas + " ligadas a uma peça"))
                if (c.descartes > 0)
                    p.push(tela.pl(c.descartes, "1 descartada", c.descartes + " descartadas"))
                p.push(tela.pl(c.mudados, "1 nome mudado por você", c.mudados + " nomes mudados por você"))
                return p.join(" · ")
            }
            readonly property var opcoes: {
                const l = []
                let total = 0
                for (const d of Object.keys(tela.novasPorFornecedor)) {
                    const n = tela.novasPorFornecedor[d].novas
                    total += n
                    if (n > 0)
                        l.push({ id: "f:" + d, nome: tela.nomeDoFornecedor(d, tela.nomesFornecedor) + " · " + n })
                }
                return [{ id: "", nome: "Todos · " + total }].concat(l)
            }
            readonly property int paraOlhar: tela.valeConferir()
            readonly property string fraseDoOlhar: paraOlhar === 0 ? "" : tela.pl(paraOlhar, "Só o que merece um olhar", "Só os " + paraOlhar + " que merecem um olhar")
            readonly property string filtroAtual: tela.filtroFornecedor !== "" ? "f:" + tela.filtroFornecedor : tela.soOlhar ? "olhar" : ""
            Component.onCompleted: {
                tela.listaNovas = lista
                tela.botaoCadastrar = cadastrarBotao
                tela.botaoDepois = Qt.binding(() => Tema.estreito ? depoisEstreito : depoisLargo)
            }
            Component.onDestruction: tela.listaNovas = null

            // Os fornecedores numa linha só ou, se não couberem, numa lista de escolha (I4, D-T039-filtros). Na janela estreita,
            // "que merecem um olhar" é mais uma opção dela.
            RowLayout {
                id: linhaDosFiltros
                readonly property bool cabe: !Tema.estreito && pilulas._soma + (olho.visible ? olho.implicitWidth + spacing : 0) <= colNovas.width - 2 * Tema.margem
                Layout.topMargin: Tema.baixo ? 6 : 10
                Layout.leftMargin: Tema.margem
                Layout.rightMargin: Tema.margem
                spacing: Tema.e4
                Pilulas {
                    id: pilulas
                    objectName: "filtrosNovas"
                    visible: linhaDosFiltros.cabe
                    nome: "Quais peças mostrar"
                    modelo: colNovas.opcoes
                    atual: colNovas.filtroAtual
                    onEscolhido: id => tela.escolherFiltroNovas(id)
                }
                Selecao {
                    id: seletorFiltro
                    objectName: "seletorFiltrosNovas"
                    readonly property var todas: Tema.estreito && colNovas.fraseDoOlhar !== "" ? colNovas.opcoes.concat([{ id: "olhar", nome: colNovas.fraseDoOlhar }]) : colNovas.opcoes
                    visible: !linhaDosFiltros.cabe
                    tituloDaEscolha: "Mostrar quais peças"
                    Layout.fillWidth: true
                    modelo: todas.map(o => o.nome)
                    indice: doAtual()
                    function doAtual() { return Math.max(0, todas.findIndex(o => o.id === colNovas.filtroAtual)) }
                    onEscolhido: {
                        const o = todas[indice]
                        // A escolha do ComboBox desfaz a ligação do índice; ela volta a seguir o filtro da tela.
                        indice = Qt.binding(() => seletorFiltro.doAtual())
                        if (o && o.id !== colNovas.filtroAtual)
                            tela.escolherFiltroNovas(o.id)
                    }
                    combo.contentItem: Text {
                        text: seletorFiltro.combo.displayText
                        textFormat: Text.PlainText
                        font: seletorFiltro.combo.font
                        color: Tema.tinta
                        leftPadding: 12
                        rightPadding: 34
                        verticalAlignment: Text.AlignVCenter
                        wrapMode: Text.Wrap
                    }
                    combo.implicitHeight: Math.max(40, Tema.toqueMinimo, combo.contentItem.implicitHeight + 12)
                    combo.topInset: 0
                }
                PilulaDoOlhar {
                    id: olho
                    objectName: "soOlhar"
                    visible: !Tema.estreito && colNovas.fraseDoOlhar !== ""
                    text: colNovas.fraseDoOlhar
                    onClicked: tela.escolherFiltroNovas(!tela.soOlhar ? "olhar" : tela.filtroFornecedor === "" ? "" : "f:" + tela.filtroFornecedor)
                }
            }

            SuperficieCartao {
                id: quadro
                Layout.topMargin: Tema.baixo ? 8 : 12
                Layout.leftMargin: Tema.margem
                Layout.rightMargin: Tema.margem
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumHeight: 0

                CabecalhoLista {
                    id: titulos
                    visible: !colNovas.compacta
                    x: 8
                    y: 8
                    width: quadro.width - 16
                    raioDoQuadro: 16
                    colunasDaLista: [{ largura: Tema.medida.alvo }, { titulo: "Nome da peça" }].concat(
                        ["Código original", "Fornecedor · código dele", "NCM · CEST", "Un.", "Custo"].map((t, i) => ({ titulo: t, largura: colNovas.larguras[i], direita: i === 4 })))
                    MarcarTodas {
                        id: todasLarga
                        objectName: titulos.visible ? "marcarTodas" : ""
                        x: Tema.medida.folgaLinha
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
                ListaBase {
                    id: lista
                    objectName: "listaNovas"
                    // T040. Cada PageDown troca quase todas as linhas visíveis.
                    // Os nomes e as escolhas pertencem ao id da pendência, fora da linha.
                    reuseItems: true
                    // De onde se sai pelo começo e pelo fim da lista.
                    readonly property Item marcarTodas: !colNovas.compacta ? todasLarga : headerItem ? headerItem.marcar : null
                    readonly property Item mostrarMais: footerItem ? footerItem.botao : null
                    readonly property bool noComeco: tela.inicioJanela === 0
                    // Pela janela, e não pelo `count`: quando ela anda, saem e entram as mesmas 200 linhas, e o Qt não avisa.
                    readonly property bool noFim: tela.inicioJanela + tela.tamanhoJanela >= tela.mostradas
                    readonly property int faltam: tela.linhasDoFiltro.length - tela.mostradas
                    x: 8
                    y: titulos.visible ? titulos.y + titulos.height : 8
                    width: quadro.width - 16
                    height: Math.max(0, quadro.height - 8 - y)
                    seguirMouse: false
                    onAtYEndChanged: if (atYEnd && !noFim) Qt.callLater(tela.deslizar, true)
                    onAtYBeginningChanged: if (atYBeginning && !noComeco) Qt.callLater(tela.deslizar, false)
                    // Falso até a lista ir à linha em que a pessoa estava: antes disso, o alto dela não chega a ser visto.
                    property bool noLugar: false
                    onContentYChanged: Qt.callLater(tela.marcarAVista)
                    onHeightChanged: Qt.callLater(tela.marcarAVista)
                    Keys.forwardTo: [trazDeVolta, naLinhaQueVoltou]

                    // ---- A linha aberta ----
                    // O cursor saiu da linha pelo mouse, ou foi para uma janelinha: ela continua aberta, para nada fugir de
                    // baixo do ponteiro. Fecha quando se anda pelo teclado ou quando o ponteiro sai da lista.
                    function continuaAberta() {
                        const dono = ServicosDaTela.activeFocusItem
                        return !tela.activeFocus || dono.focusReason === Qt.MouseFocusReason
                    }
                    function fecharAsOutras() {
                        if (tela.activeFocus)
                            for (const l of contentItem.children)
                                if (l.aberta === true && !l.cursorNoNome)
                                    l.aberta = false
                    }
                    HoverHandler {
                        id: ponteiro
                        onHoveredChanged: if (!hovered) lista.fecharAsOutras()
                    }
                    // Com o dedo não há ponteiro para sair da lista: as outras fecham logo depois do toque.
                    Timer {
                        id: depoisDoToque
                        interval: 400
                        onTriggered: if (!ponteiro.hovered) lista.fecharAsOutras()
                    }

                    header: Column {
                        property alias marcar: todasEstreita
                        readonly property bool aberto: colNovas.compacta && lista.noComeco
                        width: lista.width
                        visible: aberto
                        height: aberto ? implicitHeight : 0
                        // A frase ganha linhas quando a página recebe a largura dela: quem está no alto continua no alto.
                        property real eraDe: 0
                        onHeightChanged: {
                            if (Math.abs(lista.contentY + eraDe) < 1)
                                lista.contentY = -height
                            eraDe = height
                        }
                        Text {
                            visible: Tema.estreito || Tema.baixo
                            x: 14
                            width: parent.width - 28
                            topPadding: 6
                            text: tela.fraseDasNovas
                            textFormat: Text.PlainText
                            font: Tema.letra.apoio
                            wrapMode: Text.Wrap
                            color: Tema.tintaSuaveNo(quadro.color)
                        }
                        MarcarTodas {
                            id: todasEstreita
                            objectName: titulos.visible ? "" : "marcarTodas"
                            x: 14
                            width: parent.width - 28
                            text: "Marcar todas"
                        }
                    }
                    footer: Column {
                        property alias botao: maisBotao
                        width: lista.width
                        topPadding: maisBotao.visible ? 6 : 0
                        Botao {
                            id: maisBotao
                            objectName: "botaoMostrarMais"
                            visible: lista.noFim && lista.faltam > 0
                            x: 8
                            tipo: "discreto"
                            iconeNoFim: "baixo"
                            text: "Mostrar mais (faltam " + lista.faltam + ")"
                            onClicked: tela.mostrarMais()
                            Keys.onTabPressed: (cadastrarBotao.enabled ? cadastrarBotao : tela.botaoDepois).forceActiveFocus(Qt.TabFocusReason)
                            Keys.onBacktabPressed: tela.focarLinha(tela.mostradas - 1, "nome")
                            Keys.onUpPressed: tela.focarLinha(tela.mostradas - 1, tela.campoNovas)
                        }
                        Text {
                            visible: Tema.estreito && lista.noFim
                            x: 14
                            width: parent.width - 28
                            topPadding: 8
                            text: colNovas.oQueMudou + ". " + colNovas.explicacao
                            textFormat: Text.PlainText
                            font: Tema.letra.apoio
                            wrapMode: Text.Wrap
                            color: Tema.tintaSuaveNo(quadro.color)
                        }
                        // A última linha termina a uma margem da barra, contando a beirada do quadro.
                        FolgaDoFim { objectName: "fimDeListaNovas"; height: Tema.margem - 8 }
                    }

                    model: modeloNovas
                    delegate: LinhaBase {
                        id: linha
                        required property int index
                        required property string chave
                        // Quem confere se o clique caiu na linha que subiu lê o registro daqui.
                        readonly property var modelData: ({ chave: chave })
                        readonly property string pid: chave
                        readonly property int posicao: tela.inicioJanela + index
                        readonly property var info: tela.infoNovas[pid] || ({})
                        readonly property var p: tela.dic[pid] || ({})
                        readonly property bool marcadaAqui: tela.marcada(pid)
                        readonly property bool descartada: tela.estaDescartada(pid)
                        readonly property var ligada: tela.ligacaoDe(pid)
                        readonly property bool decidida: descartada || !!ligada
                        readonly property var sugerida: decidida ? null : tela.doLaya[pid] || null
                        onInfoChanged: tela.pedirAoLaya(pid)
                        readonly property string problema: tela.problemaDe(pid)
                        readonly property string nome: tela.nomeDe(pid)
                        readonly property bool outroNoXml: !!info.noXml && info.noXml !== nome
                        readonly property string deQuem: tela.nomeDoFornecedor(p.fornecedorDocumento, tela.nomesFornecedor) + " · " + (p.codigoFornecedor || "—")
                        readonly property bool semCusto: !tela.temCusto(p.valorUnitario)
                        readonly property string custo: semCusto ? "preço na hora" : tela.dinheiro(p.valorUnitario)
                        property alias caixa: caixa
                        property alias campoNome: campoNome
                        ordemDaLinha: index
                        nomeDaLinha: "Peça " + nome + ", de " + deQuem + ", " + custo
                                     + (sugerida ? ", sugestão do Laya, " + sugerida.nome : "")
                        MarcaLaya {
                            linhaDaMarca: linha
                            visible: !!linha.sugerida && !linha.emEspera
                        }
                        onAbriuLinha: receberCursor("nome")

                        // Cresce com o cursor no nome ou nos botões dela; com o mouse por cima, nunca.
                        readonly property bool cursorNoNome: campoNome.activeFocus || acoes.activeFocus
                        property bool aberta: false
                        property double abriuPeloMouse: 0
                        property bool emEspera: false
                        ListView.onPooled: {
                            emEspera = true
                            aberta = false
                            // Ao fechar, o alvo já pode ser zero e a altura ainda estar
                            // animada. Reiniciar o valor sem animar a troca de peça.
                            extra = 0
                            abriuPeloMouse = 0
                            campoNome.clear()
                        }
                        ListView.onReused: {
                            extra = Qt.binding(() => linha.crescida ? 44 : 0)
                            emEspera = false
                            campoNome.cursorPosition = 0
                            ajustarAltura()
                        }
                        onCursorNoNomeChanged: {
                            depoisDoToque.restart()
                            if (!cursorNoNome) {
                                aberta = aberta && lista.continuaAberta()
                                return
                            }
                            const dono = ServicosDaTela.activeFocusItem
                            if (!dono || dono.focusReason !== Qt.MouseFocusReason)
                                lista.fecharAsOutras()
                            else if (!aberta)
                                abriuPeloMouse = Date.now()
                            aberta = true
                        }
                        readonly property bool crescida: aberta && !decidida && !Tema.estreito
                        property real extra: crescida ? 44 : 0
                        Behavior on extra {
                            enabled: !linha.emEspera && !Tema.movimentoReduzido
                            NumberAnimation { duration: Tema.duracaoPosicao(160); easing.type: Easing.OutCubic }
                        }
                        // Perto da borda de baixo, a lista acompanha: os botões aparecem inteiros.
                        onExtraChanged: {
                            const falta = y + base + extra - lista.contentY - lista.height
                            if (cursorNoNome && crescida && falta > 0)
                                lista.contentY += Math.min(falta, Math.max(0, y - lista.contentY))
                        }
                        // Uma peça sem nada para dizer embaixo do nome: ele fica no meio da linha, ao lado dos outros dados. Vale o que
                        // veio do XML, e não o que se digita: o campo não sai do lugar no meio de uma letra.
                        readonly property real folga: decidida || colNovas.compacta || info.valeConferir || info.noXml !== info.nomeProposto ? 0 : 14
                        readonly property real base: Math.max(decidida ? 56 : 72, coluna.height + 10 + folga, dados.item ? dados.item.alto + 10 : 0)
                        implicitHeight: base + extra

                        function receberCursor(onde) {
                            const c = onde === "nome" && !decidida ? campoNome : caixa
                            if (c === campoNome && c.cursorPosition === 0)
                                c.cursorPosition = c.length
                            c.forceActiveFocus(Qt.TabFocusReason)
                            // O cursor que sai da lista e volta no mesmo instante cai na linha: a segunda vez o põe no lugar pedido.
                            if (!c.activeFocus)
                                c.forceActiveFocus(Qt.TabFocusReason)
                        }
                        // A linha já nasce com a altura dela. Se só crescesse no quadro seguinte, quem pula para longe perderia de vista o
                        // lugar pedido.
                        Component.onCompleted: {
                            ajustarAltura()
                            tela.pedirAoLaya(pid)
                        }
                        function ajustarAltura() {
                            embaixoDoNome.forceLayout()
                            if (dadosEmbaixo.item)
                                dadosEmbaixo.item.forceLayout()
                            coluna.forceLayout()
                        }
                        // O Tab: a caixa, o nome, os botões da linha e a linha seguinte.
                        function depoisDoNome() {
                            const b = acoes.item ? acoes.item.primeiro : mais.item || decisao.item
                            if (b)
                                b.forceActiveFocus(Qt.TabFocusReason)
                            else
                                tela.focarLinha(posicao + 1, "caixa")
                        }
                        function andar(passo, onde) {
                            const i = posicao + passo
                            if (i >= 0 && (i < tela.mostradas || lista.faltam > 0))
                                tela.focarLinha(Math.min(i, tela.mostradas), onde)
                        }
                        Keys.onPressed: e => {
                            const tudo = tela.mostradas + 1
                            const passo = {[Qt.Key_Down]: 1, [Qt.Key_Up]: -1, [Qt.Key_PageDown]: 8, [Qt.Key_PageUp]: -8,
                                           [Qt.Key_End]: tudo, [Qt.Key_Home]: -tudo}[e.key]
                            if (passo === undefined || e.modifiers & ~Qt.KeypadModifier || campoNome.activeFocus)
                                return
                            e.accepted = true
                            if (Math.abs(passo) === 1)
                                andar(passo, caixa.activeFocus || cursorNaLinha ? "caixa" : "nome")
                            else
                                tela.focarLinha(Math.max(0, Math.min(tela.mostradas - 1, posicao + passo)), "caixa")
                        }

                        Item {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Marcar {
                                id: caixa
                                objectName: "caixaLinha" + linha.posicao
                                y: linha.decidida ? (linha.base - height) / 2 : 2 + linha.folga
                                width: Math.max(Tema.medida.alvo, Tema.toqueMinimo)
                                checked: linha.marcadaAqui
                                activeFocusOnTab: linha.entraNoTab
                                Accessible.name: "Cadastrar " + linha.nome
                                onToggled: {
                                    // O segundo clique de um duplo clique em "Mostrar mais" cai na linha que apareceu ali.
                                    if (Date.now() - tela.mostrouEm > 400)
                                        tela.alternar(linha.pid)
                                    checked = Qt.binding(() => linha.marcadaAqui)
                                }
                                onActiveFocusChanged: if (activeFocus) {
                                    lista.irParaLinha(linha.index, true)
                                    tela.anotarLinha(linha.pid, "caixa")
                                }
                                Keys.onTabPressed: linha.decidida ? linha.depoisDoNome() : linha.receberCursor("nome")
                                Keys.onBacktabPressed: tela.focarLinha(linha.posicao - 1, "nome")
                                Keys.onReturnPressed: e => linha.enter(e)
                                Keys.onEnterPressed: e => linha.enter(e)
                            }
                            Column {
                                id: coluna
                                x: caixa.width + (Tema.estreito ? 4 : Tema.medida.vaoLinha)
                                y: 5 + linha.folga
                                width: parent.width - x - (dados.item ? dados.width + Tema.medida.vaoLinha : 0) - (mais.item ? mais.width + 4 : 0)
                                       - (decisao.item ? decisao.width + 8 : 0)
                                spacing: 2
                                TextArea {
                                    id: campoNome
                                    objectName: "nomeLinha" + linha.posicao
                                    visible: !linha.decidida
                                    width: parent.width
                                    leftPadding: 11
                                    rightPadding: 11
                                    topPadding: 6
                                    bottomPadding: 6
                                    textFormat: TextEdit.PlainText
                                    wrapMode: TextEdit.Wrap
                                    font: Tema.letra.corpo
                                    color: Tema.tinta
                                    selectByMouse: true
                                    activeFocusOnTab: linha.entraNoTab
                                    text: linha.emEspera ? "" : linha.nome
                                    Accessible.name: "Nome da peça"
                                    Accessible.description: linha.problema
                                    background: MolduraCampo {
                                        superficie: linha.corDoFundo
                                        estado: linha.problema !== "" ? "invalido" : campoNome.activeFocus ? "focado" : "normal"
                                    }
                                    // Pelo menu do botão direito o campo muda sem foco (como em AreaTexto.qml).
                                    onTextChanged: if (!linha.emEspera && (activeFocus || canUndo || canRedo) && text !== tela.nomeDe(linha.pid))
                                        tela.mudarNome(linha.pid, text)
                                    onActiveFocusChanged: if (activeFocus) {
                                        lista.irParaLinha(linha.index, true)
                                        tela.anotarLinha(linha.pid, "nome")
                                    }
                                    Keys.priority: Keys.BeforeItem
                                    Keys.onTabPressed: linha.depoisDoNome()
                                    Keys.onBacktabPressed: linha.receberCursor("caixa")
                                    Keys.onReturnPressed: e => linha.enter(e)
                                    Keys.onEnterPressed: e => linha.enter(e)
                                    // Dentro de um nome de duas linhas, as setas andam no texto; na borda dele, vão à outra peça.
                                    Keys.onPressed: e => {
                                        const desce = e.key === Qt.Key_Down
                                        if ((!desce && e.key !== Qt.Key_Up) || e.modifiers & ~Qt.KeypadModifier
                                                || positionToRectangle(desce ? length : 0).y !== cursorRectangle.y)
                                            return
                                        e.accepted = true
                                        linha.andar(desce ? 1 : -1, "nome")
                                    }
                                }
                                Flow {
                                    id: embaixoDoNome
                                    visible: !linha.decidida && (!!linha.info.valeConferir || linha.outroNoXml)
                                    width: parent.width
                                    spacing: 8
                                    Chip {
                                        objectName: "abreviadoLinha" + linha.posicao
                                        texto: linha.info.valeConferir ? "nome abreviado: vale conferir" : ""
                                        funcao: "atencao"
                                    }
                                    DadoEmbaixo {
                                        objectName: "noXmlLinha" + linha.posicao
                                        visible: linha.outroNoXml
                                        text: "no XML: " + (linha.info.noXml || "")
                                        color: linha.corDoApoio
                                    }
                                }
                                // Sem lugar no Tab: pelo teclado, a mesma peça é a primeira em "Já existe: escolher a peça".
                                Loader {
                                    active: !!linha.sugerida
                                    visible: active
                                    width: parent.width
                                    sourceComponent: Flow {
                                        spacing: 8
                                        DadoEmbaixo {
                                            objectName: "layaLinha" + linha.posicao
                                            height: Math.max(implicitHeight, eEsta.height)
                                            text: linha.sugerida ? "Parece a peça " + linha.sugerida.codigo + " · " + linha.sugerida.nome : ""
                                            color: linha.corDoTexto
                                        }
                                        Botao {
                                            id: eEsta
                                            objectName: "eEstaLinha" + linha.posicao
                                            tipo: "secundario"
                                            pequeno: true
                                            text: "É esta"
                                            activeFocusOnTab: false
                                            onClicked: tela.ligar(linha.pid, linha.sugerida.id)
                                        }
                                    }
                                }
                                Loader {
                                    active: linha.problema !== ""
                                    visible: active
                                    width: parent.width
                                    sourceComponent: DadoDaPeca {
                                        readonly property bool ehAviso: true
                                        ProtecaoAviso {}
                                        objectName: "problemaLinha" + linha.posicao
                                        text: linha.problema
                                        color: Tema.vermelhoNo(linha.corDoFundo)
                                    }
                                }
                                // Já decidida: a linha recolhe, e o que vai acontecer com a peça fica escrito.
                                Loader {
                                    active: linha.decidida
                                    visible: active
                                    width: parent.width
                                    sourceComponent: Column {
                                        DadoDaPeca {
                                            objectName: "nomeDecidida" + linha.posicao
                                            width: parent.width
                                            text: linha.nome
                                            font: Tema.letra.corpo
                                            color: linha.corDoTexto
                                        }
                                        DadoDaPeca {
                                            objectName: "decisaoLinha" + linha.posicao
                                            width: parent.width
                                            text: linha.descartada ? "Descartada. Na nota de compra, marque 'Não lançar' em Compras."
                                                : linha.ligada ? "Ligada à peça " + linha.ligada.codigo + " · " + linha.ligada.nome : ""
                                            color: linha.corDoApoio
                                        }
                                    }
                                }
                                Loader {
                                    id: dadosEmbaixo
                                    active: colNovas.compacta && !linha.decidida
                                    visible: active
                                    width: parent.width
                                    sourceComponent: Flow {
                                        DadoEmbaixo { text: "Código original: " + (linha.info.codigoOriginal || "—"); color: linha.corDoTexto }
                                        DadoEmbaixo { objectName: "fornecedorLinha" + linha.posicao; text: linha.deQuem; color: linha.corDoTexto }
                                        DadoEmbaixo { text: "NCM " + (linha.p.ncm || "—") + " · CEST " + (linha.p.cest || "—"); color: linha.corDoTexto }
                                        DadoEmbaixo { text: "Un. " + (linha.p.unidade || "—"); color: linha.corDoTexto }
                                        DadoEmbaixo { objectName: "custoLinha" + linha.posicao; text: linha.semCusto ? linha.custo : "Custo " + linha.custo; color: linha.corDoTexto }
                                    }
                                }
                            }
                            // Os dados do XML, nas colunas do cabeçalho.
                            Loader {
                                id: dados
                                active: !colNovas.compacta && !linha.decidida
                                anchors.right: parent.right
                                height: linha.base
                                sourceComponent: Row {
                                    readonly property real alto: Math.max(original.implicitHeight, quem.implicitHeight, fiscal.implicitHeight, quanto.implicitHeight)
                                    spacing: Tema.medida.vaoLinha
                                    DadoDaPeca { id: original; width: colNovas.larguras[0]; height: parent.height; text: linha.info.codigoOriginal || "—"; color: linha.corDoTexto }
                                    DadoDaPeca { id: quem; objectName: "fornecedorLinha" + linha.posicao; width: colNovas.larguras[1]; height: parent.height; text: linha.deQuem; color: linha.corDoTexto }
                                    DadoDaPeca { id: fiscal; width: colNovas.larguras[2]; height: parent.height; text: (linha.p.ncm || "—") + " · " + (linha.p.cest || "—"); color: linha.corDoTexto }
                                    DadoDaPeca { width: colNovas.larguras[3]; height: parent.height; text: linha.p.unidade || "—"; color: linha.corDoTexto }
                                    DadoDaPeca {
                                        id: quanto
                                        objectName: "custoLinha" + linha.posicao
                                        width: colNovas.larguras[4]
                                        height: parent.height
                                        text: linha.custo
                                        font: linha.semCusto ? Tema.letra.apoio : Tema.letra.rotulo
                                        horizontalAlignment: Text.AlignRight
                                        color: linha.corDoTexto
                                    }
                                }
                            }
                            // Na janela estreita a linha não cresce: os dois botões ficam numa janelinha.
                            Loader {
                                id: mais
                                active: Tema.estreito && !linha.decidida
                                anchors.right: parent.right
                                y: 2
                                sourceComponent: Botao {
                                    objectName: "maisLinha" + linha.posicao
                                    tipo: "discreto"
                                    pequeno: true
                                    text: "…"
                                    Accessible.name: "Não é peça nova?"
                                    activeFocusOnTab: linha.entraNoTab
                                    onClicked: tela.abrirAcoes(linha.pid)
                                    Keys.onTabPressed: tela.focarLinha(linha.posicao + 1, "caixa")
                                    Keys.onBacktabPressed: linha.receberCursor("nome")
                                }
                            }
                            Loader {
                                id: decisao
                                active: linha.decidida
                                anchors.right: parent.right
                                y: (linha.base - height) / 2
                                sourceComponent: Botao {
                                    objectName: "voltarAtrasLinha" + linha.posicao
                                    tipo: "discreto"
                                    pequeno: true
                                    text: "Voltar atrás"
                                    activeFocusOnTab: linha.entraNoTab
                                    onClicked: {
                                        tela.voltarAtras(linha.pid)
                                        linha.receberCursor("nome")
                                    }
                                    Keys.onTabPressed: tela.focarLinha(linha.posicao + 1, "caixa")
                                    Keys.onBacktabPressed: linha.receberCursor("caixa")
                                }
                            }
                            // A linha aberta: o que fazer quando não é peça nova.
                            Loader {
                                id: acoes
                                active: linha.crescida || linha.extra > 0
                                x: coluna.x
                                y: linha.base - 2
                                width: parent.width - x
                                height: linha.extra
                                clip: linha.extra < 44
                                sourceComponent: Row {
                                    readonly property Item primeiro: jaExiste
                                    // O segundo clique de um duplo clique no nome de cima cai aqui, depois de a linha crescer.
                                    function deProposito() { return Date.now() - linha.abriuPeloMouse > 400 }
                                    spacing: Tema.e2
                                    DadoDaPeca { anchors.verticalCenter: parent.verticalCenter; text: "Não é peça nova?"; color: linha.corDoApoio; rightPadding: 4 }
                                    Botao {
                                        id: jaExiste
                                        objectName: "jaExisteLinha" + linha.posicao
                                        tipo: "secundario"
                                        pequeno: true
                                        text: "Já existe: escolher a peça"
                                        activeFocusOnTab: linha.entraNoTab
                                        onClicked: if (parent.deProposito()) tela.escolherExistente(linha.pid)
                                        Keys.onTabPressed: descartarBotao.forceActiveFocus(Qt.TabFocusReason)
                                        Keys.onBacktabPressed: linha.receberCursor("nome")
                                    }
                                    Botao {
                                        id: descartarBotao
                                        objectName: "descartarLinha" + linha.posicao
                                        tipo: "secundario"
                                        pequeno: true
                                        text: "Não é peça de revenda: descartar"
                                        activeFocusOnTab: linha.entraNoTab
                                        onClicked: if (parent.deProposito()) {
                                            linha.receberCursor("caixa")
                                            tela.descartar(linha.pid)
                                        }
                                        Keys.onTabPressed: tela.focarLinha(linha.posicao + 1, "caixa")
                                        Keys.onBacktabPressed: jaExiste.forceActiveFocus(Qt.BacktabFocusReason)
                                    }
                                }
                            }
                        }
                        // Na caixa, o Enter vai ao nome dela; no nome, ao próximo. Tecla presa vale uma vez.
                        function enter(e) {
                            e.accepted = true
                            if (e.isAutoRepeat)
                                return
                            if (caixa.activeFocus && !decidida)
                                receberCursor("nome")
                            else
                                tela.proximoNome(posicao)
                        }
                    }
                }
                // Quem digitava rolou para tão longe que a linha saiu da lista: a tecla traz a linha e o cursor de volta e chega a
                // eles inteira, como se nunca tivessem saído (uma letra, o Apagar, o Tab, colar). O Esc é da página, e as que só
                // acompanham outra tecla não trazem nada.
                Item {
                    id: trazDeVolta
                    readonly property var naoTrazem: [Qt.Key_Escape, Qt.Key_Back, Qt.Key_Shift, Qt.Key_Control, Qt.Key_Alt, Qt.Key_AltGr,
                                                      Qt.Key_Meta, Qt.Key_CapsLock, Qt.Key_NumLock]
                    Keys.onPressed: e => {
                        e.accepted = false
                        naLinhaQueVoltou.aQuem = []
                        if (lista.currentItem || tela.linhaNovas === "" || ServicosDaTela.activeFocusItem !== lista || naoTrazem.includes(e.key))
                            return
                        tela.voltarALinha()
                        if (lista.currentItem) {
                            naLinhaQueVoltou.aQuem = [ServicosDaTela.activeFocusItem, lista.currentItem]
                            Qt.callLater(naLinhaQueVoltou.pronto)
                        }
                    }
                }
                Item {
                    id: naLinhaQueVoltou
                    property var aQuem: []
                    function pronto() { aQuem = [] }
                    Keys.forwardTo: aQuem
                }
            }

            // A barra de baixo, presa.
            BarraDeAcoes {
                id: barra
                objectName: "barraNovas"
                nomeDoCartao: "barraNovasCartao"
                readonly property var c: colNovas.c
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    Text {
                        objectName: "contagemNovas"
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.family: Tema.texto
                        font.pixelSize: Tema.letra.corpo.pixelSize
                        font.weight: Font.DemiBold
                        color: Tema.tintaNo(palette.window)
                        text: {
                            const m = tela.pl(barra.c.marcadas, "1 marcada", barra.c.marcadas + " marcadas")
                            return Tema.estreito ? m : m + " · " + colNovas.oQueMudou
                        }
                    }
                    Botao {
                        id: depoisEstreito
                        visible: Tema.estreito
                        objectName: visible ? "botaoDepois" : ""
                        tipo: "discreto"
                        text: "Deixar para depois"
                        onClicked: tela.irPara("triagem")
                    }
                }
                Nota {
                    visible: !Tema.estreito
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: colNovas.explicacao
                }
                Nota {
                    objectName: "avisoDescarte"
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    visible: barra.c.descartes > 0 && !colNovas.gerente
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: tela.pl(barra.c.descartes, "Para descartar 1 item, um gerente precisa confirmar.",
                                  "Para descartar " + barra.c.descartes + " itens, um gerente precisa confirmar.")
                }
                acoes: [
                    Botao {
                        id: cadastrarBotao
                        objectName: "botaoCadastrar"
                        enabled: barra.c.marcadas > 0
                        motivoDesabilitado: "Marque pelo menos uma peça."
                        icone: barra.c.problemas > 0 ? "" : "check"
                        text: barra.c.problemas > 0 ? tela.pl(barra.c.problemas, "Falta conferir 1 linha", "Falta conferir " + barra.c.problemas + " linhas")
                            : barra.c.marcadas === 0 ? "Cadastrar as peças"
                            : barra.c.criar === 0 ? tela.pl(barra.c.marcadas, "Gravar a decisão", "Gravar as " + barra.c.marcadas + " decisões")
                            : tela.pl(barra.c.criar, "Cadastrar a peça", "Cadastrar as " + barra.c.criar + " peças")
                        onClicked: tela.cadastrar()
                        Keys.onBacktabPressed: tela.focarFimDaLista()
                    },
                    Botao {
                        id: depoisLargo
                        visible: !Tema.estreito
                        objectName: visible ? "botaoDepois" : ""
                        tipo: "discreto"
                        text: "Deixar para depois"
                        onClicked: tela.irPara("triagem")
                    }
                ]
            }
        }
    }

    // De volta da barra: ao "Mostrar mais" ou, sem ele, à última linha.
    function focarFimDaLista() {
        if (mostradas < linhasDoFiltro.length)
            focarLinha(mostradas, "caixa")
        else
            focarLinha(mostradas - 1, "nome")
    }
    function escolherExistente(id) {
        const p = dic[id] || {}
        escolherPeca.paraEscolha = false
        escolherPeca.pid = id
        escolherPeca.abrirPorDescricao(referenciaDe(id), p.descricao || (infoNovas[id] ? infoNovas[id].noXml : ""), id)
    }
    function abrirAcoes(pid) {
        painelAcoes.pid = pid
        painelAcoes.open()
    }
    Painel {
        id: painelAcoes
        property string pid: ""
        titulo: "Não é peça nova?"
        contentItem: ColumnLayout {
            spacing: 10
            Botao {
                objectName: "acaoJaExiste"
                Layout.fillWidth: true
                tipo: "secundario"
                text: "Já existe: escolher a peça"
                onClicked: {
                    painelAcoes.close()
                    tela.escolherExistente(painelAcoes.pid)
                }
            }
            Botao {
                objectName: "acaoDescartar"
                Layout.fillWidth: true
                tipo: "perigo"
                text: "Não é peça de revenda: descartar"
                onClicked: {
                    tela.descartar(painelAcoes.pid)
                    painelAcoes.close()
                    Qt.callLater(tela.irALinha, painelAcoes.pid, "caixa")
                }
            }
        }
    }
    EscolherPeca {
        id: escolherPeca
        property bool paraEscolha: false
        // A pendência da busca. A `referencia` é o texto "Na nota: …" que a janelinha mostra (ESCP, T024c).
        property string pid: ""
        onEscolhida: produtoId => {
            if (paraEscolha) {
                tela.buscada = tela.pecaBuscada(produtoId)
                tela.erroEscolha = tela.buscada ? "" : tela.pecaQueSumiu
                tela.anotarEscolha()
            } else {
                tela.ligar(pid, produtoId)
            }
            close()
            if (!paraEscolha)
                Qt.callLater(tela.irALinha, pid, "caixa")
        }
    }

    // ================================================================== Escolhas

    Component {
        id: paginaEscolhas
        ColumnLayout {
            id: pagEsc
            spacing: 0
            readonly property var it: tela.itemEscolha()
            readonly property var p: it ? (tela.dic[it.pendenciaId] || {}) : ({})
            readonly property var ops: tela.opcoesDe(it)
            readonly property var outros: tela.iguais()

            Flickable {
                ArrastoLista { id: arrastoLista3 }
                Layout.fillWidth: true
                Layout.fillHeight: true
                contentHeight: colEsc.implicitHeight + Tema.margem
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                ColumnLayout {
                    id: colEsc
                    x: Tema.margem
                    width: parent.width - 2 * Tema.margem
                    spacing: 12
                    ProgressBar {
                        Layout.fillWidth: true
                        from: 0
                        to: Math.max(1, tela.escolhas().length)
                        value: tela.indiceEscolha + 1
                    }
                    TituloXml {
                        objectName: "perguntaEscolha"
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: {
                            const i = pagEsc.it
                            if (!i) return ""
                            const c0 = i.candidatos && i.candidatos.length ? tela.ficha(tela.idDe(i.candidatos[0])) : null
                            return tela.pergunta(i.motivo, i.motivo === "peca_desativada" && !!c0 && !!c0.juntadaCom)
                        }
                    }
                    Faixa {
                        objectName: "veioNoXml"
                        Layout.fillWidth: true
                        titulo: "O QUE VEIO NO XML"
                        readonly property var p: pagEsc.p
                        TituloXml { Layout.fillWidth: true; wrapMode: Text.Wrap; text: pagEsc.p.descricao || "" }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 14
                            DadoXml { Layout.fillWidth: true; text: "Fornecedor: " + tela.nomeDoFornecedor(pagEsc.p.fornecedorDocumento) }
                            DadoXml { Layout.fillWidth: true;
                                objectName: "chaveDaNota"
                                readonly property string chave: pagEsc.p.chaveNfe || tela.chaveNfe
                                visible: chave !== ""
                                text: "Chave da nota: " + Tema.sigilo(chave)
                            }
                            DadoXml { Layout.fillWidth: true; text: "Nota: " + (pagEsc.p.numeroNfe || "—") }
                            DadoXml { Layout.fillWidth: true; text: "Código no fornecedor: " + (pagEsc.p.codigoFornecedor || "—") }
                            DadoXml { Layout.fillWidth: true; text: "Código de barras: " + (tela.codigosDeBarras(pagEsc.p.gtins).join(", ") || "—") }
                            DadoXml { Layout.fillWidth: true; text: "NCM · CEST: " + (pagEsc.p.ncm || "—") + " · " + (pagEsc.p.cest || "—") }
                            DadoXml { Layout.fillWidth: true;
                                objectName: "valorEscolha"
                                text: "Quantidade · valor: " + (pagEsc.p.quantidade || "—") + " · " + tela.dinheiro(pagEsc.p.valorUnitario)
                            }
                        }
                    }
                    // As candidatas, com o que compara (sempre em texto junto da cor).
                    Repeater {
                        model: pagEsc.it ? tela.candidatas(pagEsc.it) : []
                        delegate: Faixa {
                            id: cand
                            required property var modelData
                            Layout.fillWidth: true
                            readonly property var f: tela.ficha(modelData.id)
                            titulo: cand.f ? "Sugestão do Rustinho" : ""
                            readonly property var px: tela.dic[tela.itemEscolha() ? tela.itemEscolha().pendenciaId : ""] || ({})
                            DadoXml { Layout.fillWidth: true; text: modelData.codigo !== "" ? modelData.codigo + " · " + modelData.nome : "Peça não encontrada" }
                            Flow {
                                Layout.fillWidth: true
                                spacing: 14
                                Repeater {
                                    model: [
                                        { r: "Código de barras", v: tela.comparaCodigos(tela.codigosDeBarras(cand.px.gtins), cand.f ? cand.f.codigoBarras : "") },
                                        { r: "NCM", v: tela.compara(cand.px.ncm, cand.f ? cand.f.ncm : "") },
                                        { r: "Unidade", v: tela.compara(cand.px.unidade, cand.f ? cand.f.unidade : "") }
                                    ]
                                    delegate: DadoXml {
                                        required property var modelData
                                        text: modelData.r + ": " + modelData.v
                                        color: modelData.v === "igual" ? Tema.verdeEscuroNo(palette.window)
                                             : modelData.v === "diferente" ? Tema.vermelhoNo(palette.window) : Tema.apagadoNo(palette.window)
                                    }
                                }
                            }
                        }
                    }
                    GridLayout {
                        objectName: "opcoesEscolha"
                        Layout.fillWidth: true
                        columns: Tema.estreito ? 1 : Math.max(1, Math.min(3, pagEsc.ops.length))
                        columnSpacing: 10
                        rowSpacing: 10
                        Repeater {
                            model: pagEsc.ops
                            delegate: SuperficieCartao {
                                id: opcao
                                required property var modelData
                                required property int index
                                objectName: "opcao" + (index + 1)
                                readonly property bool marcadaAqui: tela.opcaoMarcada === index
                                Layout.fillWidth: true
                                Layout.alignment: Qt.AlignTop
                                Layout.preferredWidth: 1
                                implicitHeight: colOp.implicitHeight + 24
                                radius: Tema.raio
                                color: marcadaAqui ? Tema.cartaoDestaque : Tema.cartao
                                focoDoCartao: activeFocus
                                activeFocusOnTab: true
                                Keys.onSpacePressed: tela.marcarOpcao(index)
                                MouseArea {
                                    PointHandler { onGrabChanged: (t, p) => arrastoLista3.observar(t, p) }
                                    anchors.fill: parent; onClicked: tela.marcarOpcao(opcao.index)
                                }
                                ColumnLayout {
                                    id: colOp
                                    x: 12
                                    y: 12
                                    width: parent.width - 24
                                    spacing: 6
                                    TituloXml {
                                        Layout.fillWidth: true
                                        wrapMode: Text.Wrap
                                        text: (opcao.index + 1) + "  " + opcao.modelData.titulo + (opcao.marcadaAqui ? "  ✓" : "")
                                    }
                                    Nota {
                                        Layout.fillWidth: true
                                        wrapMode: Text.Wrap
                                        text: opcao.modelData.consequencia
                                    }
                                    DadoXml {
                                        visible: opcao.modelData.acao === "buscar" && opcao.marcadaAqui && !!tela.buscada
                                        Layout.fillWidth: true
                                        wrapMode: Text.Wrap
                                        text: tela.buscada ? "→ " + tela.buscada.codigo + " · " + tela.buscada.nome : ""
                                    }
                                }
                            }
                        }
                    }
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        objectName: "erroEscolha"
                        visible: tela.erroEscolha !== ""
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Tema.vermelhoNo(Tema.fundo)
                        text: tela.erroEscolha
                    }
                }
            }

            BarraDeAcoes {
                objectName: "barraEscolhas"
                nomeDoCartao: "barraEscolhasCartao"
                Nota {
                    visible: pagEsc.outros.length === 0
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: tela.teclas(pagEsc.ops.length) + " Enter vai para a próxima. Nada é gravado antes de você avançar."
                }
                Marcar {
                    objectName: "fazerNosIguais"
                    visible: pagEsc.outros.length > 0
                    readonly property int n: pagEsc.outros.length
                    text: n === 1 ? "Fazer o mesmo no outro igual" : "Fazer o mesmo nos outros " + n + " iguais"
                    checked: tela.fazerNosIguais
                    onToggled: { tela.fazerNosIguais = checked; tela.anotarEscolha() }
                }
                acoes: [
                    Botao {
                        objectName: "botaoProxima"
                        text: tela.indiceEscolha >= tela.escolhas().length - 1 ? "Concluir →" : "Próxima →"
                        onClicked: tela.proxima()
                    },
                    Botao {
                        objectName: "botaoPular"
                        tipo: "secundario"
                        text: "Pular por enquanto"
                        onClicked: tela.pular()
                    },
                    Botao {
                        objectName: "botaoAnterior"
                        visible: tela.indiceEscolha > 0
                        tipo: "discreto"
                        text: "Anterior"
                        onClicked: tela.anterior()
                    }
                ]
            }
        }
    }

    Painel {
        id: painelGrupo
        property var outros: []
        titulo: outros.length === 1 ? "Fazer o mesmo neste?" : "Fazer o mesmo nestes " + outros.length + "?"
        contentItem: ColumnLayout {
            spacing: 10
            MioloDaJanelinha {
                espacoDoMiolo: 10
                Repeater {
                    model: painelGrupo.outros.slice(0, 30)
                    delegate: Nota {
                        required property var modelData
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        readonly property var p: tela.dic[modelData.pendenciaId] || ({})
                        text: (p.descricao || "") + " · " + tela.nomeDoFornecedor(p.fornecedorDocumento) + " · " + (p.codigoFornecedor || "")
                    }
                }
                Nota {
                    visible: painelGrupo.outros.length > 30
                    text: "e mais " + (painelGrupo.outros.length - 30)
                }
            }
            Flow {
                Layout.fillWidth: true
                spacing: 8
                Botao {
                    objectName: "botaoFazerNosN"
                    text: "Fazer nos " + (painelGrupo.outros.length + 1)
                    onClicked: {
                        const ids = [tela.itemEscolha().pendenciaId].concat(painelGrupo.outros.map(x => x.pendenciaId))
                        painelGrupo.close()
                        tela.gravarEscolha(ids)
                    }
                }
                Botao {
                    objectName: "botaoSoNeste"
                    tipo: "secundario"
                    text: "Só neste"
                    onClicked: {
                        painelGrupo.close()
                        tela.gravarEscolha([tela.itemEscolha().pendenciaId])
                    }
                }
            }
        }
    }

    // ================================================================== Fim

    Component {
        id: paginaFim
        Flickable {
            ArrastoLista {}
            id: rolagemFim
            SeguirFoco { rolagem: rolagemFim }
            contentHeight: colFim.implicitHeight + 2 * Tema.margem
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            ColumnLayout {
                id: colFim
                x: Tema.margem
                y: Tema.margem / 2
                width: parent.width - 2 * Tema.margem
                spacing: 14
                // Com um fornecedor escolhido, só o dele acabou: o título conta o dele, e o que falta dos outros aparece embaixo.
                readonly property bool soDeUm: tela.filtroFornecedor !== "" && tela.totalBarra > 0
                readonly property int feitas: soDeUm ? tela.feitas : tela.resolvidas()
                readonly property int total: soDeUm ? tela.totalBarra : tela.totalInicial
                readonly property int deOutros: soDeUm ? tela.quantasDeOutros() : 0
                readonly property string quais: soDeUm ? " deste fornecedor " : " "
                readonly property int gerente: tela.contagem().gerente
                readonly property int puladas: Object.keys(tela.pulados).length

                TituloXml {
                    objectName: "tituloFim"
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: colFim.feitas >= colFim.total
                          ? tela.pl(colFim.total, "Pronto: a pendência" + colFim.quais + "foi resolvida.",
                                    "Pronto: as " + colFim.total + " pendências" + colFim.quais + "foram resolvidas.")
                          : "Pronto: " + colFim.feitas + " das " + colFim.total + " pendências" + colFim.quais + tela.pl(colFim.feitas, "foi resolvida.", "foram resolvidas.")
                }
                RowLayout {
                    visible: colFim.deOutros > 0
                    spacing: Tema.e3
                    Nota {
                        objectName: "faltamDeOutros"
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: tela.pl(colFim.deOutros, "Ainda há 1 de outro fornecedor.", "Ainda há " + colFim.deOutros + " de outros fornecedores.")
                    }
                    Botao {
                        objectName: "botaoVerOutros"
                        tipo: "secundario"
                        text: "Ver todas"
                        onClicked: { tela.filtroFornecedor = ""; tela.carregar("triagem") }
                    }
                }
                Nota {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: {
                        let t = "Nada aqui mexeu em estoque, preço de peça que já existia ou nota de compra."
                        if (colFim.gerente > 0)
                            t += tela.pl(colFim.gerente, " A que falta está em Duplicatas.", " As " + colFim.gerente + " que faltam estão em Duplicatas.")
                        if (colFim.puladas > 0)
                            t += tela.pl(colFim.puladas, " 1 você pulou e continua em Pendências de identificação.",
                                         " " + colFim.puladas + " você pulou e continuam em Pendências de identificação.")
                        return t
                    }
                }
                GridLayout {
                    objectName: "numerosFim"
                    Layout.fillWidth: true
                    columns: Tema.estreito ? 1 : 5
                    columnSpacing: 10
                    rowSpacing: 6
                    Repeater {
                        model: [
                            { n: tela.associadas, um: " associada pelo Rustinho", varios: " associadas pelo Rustinho" },
                            { n: tela.cadastradas, um: " cadastrada em lote", varios: " cadastradas em lote" },
                            { n: tela.escolhidas, um: " escolhida por você", varios: " escolhidas por você" },
                            { n: colFim.gerente, um: " em Duplicatas", varios: " em Duplicatas" },
                            { n: tela.descartadas, um: " descartada", varios: " descartadas" }
                        ].filter(x => x.n > 0)
                        delegate: TituloXml {
                            required property var modelData
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            text: modelData.n + (modelData.n === 1 ? modelData.um : modelData.varios)
                        }
                    }
                }

                Faixa {
                    id: faixaDestravou
                    objectName: "destravou"
                    Layout.fillWidth: true
                    titulo: "O QUE ISSO DESTRAVOU"
                    readonly property int prontas: tela.destravadasProntas
                    readonly property int esperam: Math.max(0, tela.destravadas - tela.destravadasProntas)
                    TituloXml {
                        visible: faixaDestravou.prontas > 0
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: tela.pl(faixaDestravou.prontas, "1 nota de compra já pode entrar no estoque.", faixaDestravou.prontas + " notas de compra já podem entrar no estoque.")
                    }
                    Nota {
                        visible: faixaDestravou.prontas > 0
                        text: tela.pl(faixaDestravou.prontas, "Estava parada esperando estas peças.", "Estavam paradas esperando estas peças.")
                    }
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: faixaDestravou.esperam > 0
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: tela.pl(faixaDestravou.esperam, "1 nota já tem todas as peças, mas espera a conferência da autorização da nota para entrar no estoque.",
                                      faixaDestravou.esperam + " notas já têm todas as peças, mas esperam a conferência da autorização da nota para entrar no estoque.")
                    }
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: tela.descartadas > 0
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: "Os itens descartados continuam na nota de compra. Marque-os como 'Não lançar' em Compras."
                    }
                    Botao {
                        objectName: "botaoAbrirCompras"
                        visible: faixaDestravou.prontas > 0 || tela.descartadas > 0
                        tipo: "secundario"
                        text: "Abrir Compras →"
                        onClicked: { tela.guardarAgora(); ServicosDaTela.abrir("TelaCompras", { filtro: "prontas" }) }
                    }
                    Nota {
                        objectName: "novasSemPreco"
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: tela.precoAberto > 0
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: tela.pl(tela.precoAberto, "1 peça nova ainda não tem preço de revenda.",
                                      tela.precoAberto + " peças novas ainda não têm preço de revenda.")
                              + " O custo veio do XML. O preço é decisão sua: até lá, ele é digitado na hora da venda."
                    }
                    Botao {
                        objectName: "botaoPrecoAberto"
                        visible: tela.precoAberto > 0
                        tipo: "discreto"
                        text: "Ver as peças sem preço →"
                        onClicked: tela.abrirPrecoAberto()
                    }
                    Repeater {
                        model: tela.verPrecoAberto ? tela.listaPrecoAberto : []
                        delegate: Botao {
                            required property var modelData
                            tipo: "discreto"
                            text: modelData.codigo + " · " + modelData.nome
                            Layout.minimumWidth: 0
                            Layout.maximumWidth: parent.width
                            altura: Math.max(42, implicitContentHeight + 16)
                            contentItem: Text {
                                text: parent.text
                                textFormat: Text.PlainText
                                font: parent.font
                                color: parent.corTexto
                                wrapMode: Text.Wrap
                                verticalAlignment: Text.AlignVCenter
                            }
                            onClicked: { tela.guardarAgora(); ServicosDaTela.abrir("TelaPeca", { produtoId: modelData.id }) }
                        }
                    }
                    TituloXml { visible: tela.lotes.length > 0; text: "Mudou de ideia?" }
                    Nota {
                        visible: tela.lotes.length > 0
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: "Cada lote pode ser desfeito neste computador enquanto nenhuma peça dele for vendida, comprada ou alterada."
                    }
                    Botao {
                        objectName: "botaoVerFeitoFim"
                        visible: tela.lotes.length > 0
                        tipo: "secundario"
                        text: "Ver o que foi feito"
                        onClicked: { tela.loteAberto = ""; tela.abertoNoLote = false; tela.irPara("lote") }
                    }
                }
            }
        }
    }

    // ================================================================== Ver o que foi feito

    Component {
        id: paginaLote
        ListView {
            ArrastoLista {}
            objectName: "listaLotes"
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            footer: FolgaDoFim { objectName: "fimDeListaLotes" }
            header: ColumnLayout {
                width: ListView.view.width
                Nota {
                    visible: tela.loteAberto === "" && tela.lotes.length === 0
                    Layout.margins: Tema.margem
                    text: "Nenhum lote feito neste computador."
                }
                RowLayout {
                    id: cabLote
                    visible: tela.loteAberto !== ""
                    Layout.leftMargin: Tema.margem
                    Layout.rightMargin: Tema.margem
                    Layout.fillWidth: true
                    readonly property var l: tela.lotes.find(x => x.id === tela.loteAberto) || null
                    TituloXml {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: cabLote.l ? tela.nomeDoTipo(cabLote.l.tipo) + " · " + tela.pl(cabLote.l.itens, "1 item", cabLote.l.itens + " itens")
                                         + " · " + cabLote.l.usuario + " · " + tela.horaDe(cabLote.l.quando)
                                         // Como na lista: depois do "Desfazer", o cabeçalho diz que o lote foi desfeito.
                                         + (cabLote.l.estado === "desfeito" ? " · desfeito" : "") : ""
                    }
                    Botao {
                        objectName: "botaoDesfazerLote"
                        visible: !!cabLote.l && cabLote.l.estado === "feito"
                        tipo: "perigo"
                        text: "Desfazer"
                        onClicked: tela.desfazer(tela.loteAberto)
                    }
                }
                Nota {
                    objectName: "textoDoLote"
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    visible: tela.loteAberto !== "" && text !== ""
                    Layout.leftMargin: Tema.margem
                    Layout.rightMargin: Tema.margem
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: Tema.vermelhoNo(Tema.fundo)
                    text: tela.textoLote(tela.loteAberto)
                }
            }
            model: tela.loteAberto === "" ? tela.lotes : tela.itensDoLote
            delegate: Rectangle {
                id: linhaLote
                required property var modelData
                required property int index
                width: ListView.view.width
                height: colL.implicitHeight + 16
                // V-6: a faixa do tema.
                color: Tema.faixa(index % 2 === 1)
                palette.window: color
                readonly property bool eLote: tela.loteAberto === ""
                ColumnLayout {
                    id: colL
                    x: Tema.margem
                    y: 8
                    width: parent.width - 2 * Tema.margem
                    RowLayout {
                        visible: linhaLote.eLote
                        Layout.fillWidth: true
                        Botao {
                            objectName: "lote" + linhaLote.index
                            Layout.minimumWidth: 0
                            // A linha calcula a própria largura pelo botão. Usar a coluna já dimensionada.
                            Layout.maximumWidth: colL.width
                            altura: Math.max(42, implicitContentHeight + 16)
                            contentItem: Text {
                                text: parent.text
                                textFormat: Text.PlainText
                                font: parent.font
                                color: parent.corTexto
                                wrapMode: Text.Wrap
                                verticalAlignment: Text.AlignVCenter
                            }
                            Layout.fillWidth: true
                            tipo: "discreto"
                            text: !linhaLote.eLote ? "" : tela.nomeDoTipo(linhaLote.modelData.tipo) + " · "
                                  + tela.pl(linhaLote.modelData.itens, "1 item", linhaLote.modelData.itens + " itens") + " · "
                                  + linhaLote.modelData.usuario + " · " + tela.horaDe(linhaLote.modelData.quando)
                                  + (linhaLote.modelData.estado === "desfeito" ? " · desfeito" : "")
                            onClicked: tela.abrirItens(linhaLote.modelData.id)
                        }
                    }
                    Nota {
                        visible: !linhaLote.eLote
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: {
                            if (linhaLote.eLote)
                                return ""
                            const x = linhaLote.modelData
                            const f = x.produtoId ? tela.ficha(x.produtoId) : null
                            const destino = x.acao === "descartar" ? "" : " → " + (f ? f.codigo + " · " : "") + (x.produtoNome || "")
                            return (x.descricao || "") + " · " + (x.fornecedor || "") + " · " + (x.codigoFornecedor || "") + destino
                                   + " · " + tela.caminhoTexto(x.caminho)
                        }
                    }
                    DadoXml {
                        visible: !linhaLote.eLote && text !== ""
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: linhaLote.eLote ? "" : tela.excecaoTexto(linhaLote.modelData.resultado)
                    }
                }
            }
        }
    }
}
