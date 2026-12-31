import QtCore
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import rustinho

// Trazer clientes, fornecedores, peças e compras dos XMLs das notas: as da loja (exportadas do sistema antigo) e as dos
// fornecedores. Três passos, um por vez (024 T118, 02b §7): escolher os arquivos, ler e a prévia, com o que vai ser feito
// pelas mesmas regras do cadastro (T-1). Só o "Cadastrar" grava.
// PEND-38/H02 (DP-52 (b)): quem não é gerente nem tem a ação liberada pela loja digita a senha do gerente ao abrir, antes de
// qualquer conteúdo; ela vale até fechar esta janelinha e nunca é guardada. A outra aba, a das pendências de identificação
// (024 T119), é da PendenciasDaImportacao: aqui ficam a troca de aba, o rascunho das duas e o caminho para o assistente.
Painel {
    id: painel
    objectName: "importarCadastros"
    titulo: "Importar cadastros por XML"
    width: Math.min(Tema.medida.janelinhaMaxima, Tema.largura - 24)
    // Olhando as pendências, sem nada escrito nem escolhido, não há pergunta nenhuma.
    soInforma: aba === "pendencias" && !temTrabalho
    // De onde ela foi aberta: "pecas", "clientes" ou "fornecedores". O rascunho volta a essa tela.
    property string origem: "pecas"
    signal importou()

    // "cadastros" (os três passos) ou "pendencias".
    property string aba: "cadastros"

    // ---- O que a pessoa escolheu (é o que vai para o rascunho) ----
    property var arquivos: []
    // Os que sumiram continuam anotados: o pen drive pode voltar.
    property var sumidos: []
    // O que ela deixou de fora: { qCompras: true }. Fica assim até ela mudar, também depois de ler de novo.
    property var fora: ({})
    property bool incluirOutroDestinatario: false
    // 1 escolher, 2 ler, 3 prévia.
    property int passo: 1
    // A chave desta importação: repetida, o núcleo não cadastra duas vezes.
    property string chave: ""
    readonly property bool temArquivos: arquivos.length + sumidos.length > 0
    readonly property bool temTrabalho: temArquivos || pendencias.temOQueGuardar
    // De volta de um rascunho direto nas pendências: os arquivos são conferidos quando a pessoa for a eles.
    property bool faltaConferir: false

    // ---- O que o núcleo respondeu ----
    // A leitura com tudo dentro, e a prévia com o que ficou de fora. É pela primeira que se sabe o que cada linha tem.
    property var leitura: null
    property var previa: null
    // As linhas à vista no quadro: [{ chave: "qClientes" }, …].
    property var linhas: []
    // As peças já cadastradas que cada origem muda: { qPecasLoja: { quantas: 2, exemplos: […] }, … }. É o da última prévia em
    // que ela entrava: a linha que ficou de fora continua no quadro, para poder voltar.
    property var mudancas: ({})
    // Os itens novos para identificar que cada uma traz, do mesmo jeito.
    property var identificar: ({})
    // As que, sozinhas, não trazem nada agora, mas estão de fora por escolha da pessoa: continuam no quadro.
    property var seguras: ({})
    // "", "lendo", "conferindo" ou "cadastrando".
    property string trabalho: ""
    property var andamento: null
    property string erro: ""
    property string avisoArquivos: ""

    // ---- A senha do gerente ----
    property string chaveTela: ""
    property bool liberada: false
    // A navegação guiada fecha e reabre a janelinha: não encerra a liberação nem o que foi escolhido.
    property bool naGuia: false

    // ---- Um pedido de cada vez ----
    // Só a resposta do último pedido vale: a seta e uma escolha nova deixam a anterior para trás.
    property int _vez: 0
    property bool _noNucleo: false
    // De que pedido é a leitura que está no núcleo: o número de uma que ficou para trás não aparece.
    property int _vezNoNucleo: 0
    property var _fila: []
    property string _opcoesDaPrevia: ""
    property var _troca: ({ chave: "", quando: 0, altura: 0 })
    property string _aoSair: ""
    property string _guardado: ""
    property bool rascunhoFalhou: false
    // A última leitura não deu. Quem só voltou um passo não errou nada: para ela o botão diz "Ver prévia".
    property bool naoDeu: false

    readonly property string lidos: andamento ? andamento.lidos + " de " + texto(andamento.total, "arquivo", "arquivos") : ""
    readonly property bool temAlgoAEscolher: linhas.some(l => ficaNoQuadro(l.chave))
    readonly property bool nadaEscolhido: !linhas.some(l => entra(l.chave))

    function texto(n, um, varios) {
        return n + " " + (n === 1 ? um : varios)
    }
    function nomes(lista) {
        return lista.map(a => a.split(/[\\/]/).pop()).join(", ")
    }

    // O núcleo faz uma coisa de cada vez e, ocupado, recusa o resto com "Aguarde". Aqui a pessoa não vê isso: o pedido
    // espera a vez dele.
    function quandoLivre(f) {
        if (_fila.length === 0 && !Sistema.ocupado())
            f()
        else
            esperarAVez(f)
    }
    function esperarAVez(f) {
        _fila = _fila.concat([f])
    }
    Timer {
        interval: 60
        repeat: true
        running: painel.opened || painel._fila.length > 0 || painel._noNucleo
        onTriggered: {
            if (painel._noNucleo)
                painel.verAndamento()
            while (painel._fila.length > 0 && !Sistema.ocupado()) {
                const f = painel._fila[0]
                painel._fila = painel._fila.slice(1)
                f()
            }
        }
    }
    // Quantos arquivos já foram lidos. Sem o total, não se diz número nenhum.
    function verAndamento() {
        if (_vezNoNucleo !== _vez)
            return
        let a = null
        try {
            a = JSON.parse(Sistema.leitura_dos_xmls() || "null")
        } catch (e) {}
        andamento = a && a.total > 0 ? a : null
    }

    // PEND-38/H02: antes de escolher arquivos, a senha do gerente (se precisar).
    function exigirSenhaDaTela(depois, desistiu) {
        if (liberada) {
            depois()
            return
        }
        quandoLivre(() => {
            const p = Api.chamar("permissao", { acao: "configuracoes" })
            if (p.ok && p.dados.pode) {
                painel.liberada = true
                depois()
                return
            }
            painel.chaveTela = Api.novaChave()
            pedirSenhaTela.paraTela("importar_cadastros", painel.chaveTela, "Importar cadastros", () => {
                painel.liberada = true
                depois()
            }, desistiu)
        })
    }
    function encerrarSenha() {
        if (chaveTela !== "")
            Api.chamar("gerente_encerrar", { tela: "importar_cadastros", chave: chaveTela })
        chaveTela = ""
        liberada = false
    }
    // A senha venceu no meio (muito tempo parada): pede outra vez e continua de onde estava. Sem ela, a importação espera
    // nos Rascunhos.
    function pedirSenhaDeNovo(depois) {
        liberada = false
        exigirSenhaDaTela(depois, desistiuDaSenha)
    }
    function desistiuDaSenha() {
        const guardou = temTrabalho && guardarAgora()
        close()
        if (guardou)
            ServicosDaTela.avisar("A importação continua guardada nos Rascunhos.", "info")
    }

    // ---- O rascunho (02b §10): a aba, os arquivos, o passo, o que ficou de fora e as pendências. A senha nunca. ----
    RascunhoDaTela {
        id: rascunho
        tipo: "importacao"
        ondeDescarta: "importar cadastros"
        titulo: function () {
            return painel.temArquivos
                   ? "Importar cadastros: " + painel.texto(painel.arquivos.length + painel.sumidos.length, "arquivo", "arquivos")
                   : "Pendências de identificação, na importação"
        }
        retrato: function () {
            return { origem: painel.origem, aba: painel.aba, passo: painel.passo,
                     arquivos: painel.arquivos.concat(painel.sumidos), fora: Object.keys(painel.fora).sort(),
                     chave: painel.chave, pendencias: pendencias.retrato() }
        }
        temOQueGuardar: function () { return painel.temTrabalho }
        chaveOperacao: function () { return painel.chave }
        onNaoGuardou: motivo => ServicosDaTela.avisar("Não foi possível guardar a importação nos Rascunhos. "
                                                      + (motivo || "Ela continua nesta janelinha."), "erro", { assunto: "nao_guardou" })
    }
    // O que se escreve nas pendências é guardado quando a pessoa para um instante.
    Timer {
        id: esperaParaGuardar
        interval: 600
        onTriggered: painel.guardarAgora()
    }
    // Guarda na hora. Com o núcleo ocupado, espera a vez; `rascunhoFalhou` diz se alguma escolha ainda não está guardada.
    function guardarAgora(anotar) {
        esperaParaGuardar.stop()
        // O que ela desfez por inteiro sai dos Rascunhos.
        if (!temTrabalho && rascunho.rascunhoId === "") {
            rascunhoFalhou = false
            return true
        }
        const agora = JSON.stringify(rascunho.retrato())
        if (anotar !== true && agora === _guardado && !rascunhoFalhou)
            return true
        if (Sistema.ocupado()) {
            rascunhoFalhou = escolhas(agora) !== escolhas(_guardado)
            esperarAVez(() => painel.guardarAgora(anotar))
            return !rascunhoFalhou
        }
        // Do trabalho de um usuário desativado, o que o gerente só olhou não é mudança.
        if (rascunho.desativadoId !== "" && escolhas(agora) === escolhas(_guardado)) {
            rascunhoFalhou = false
            return true
        }
        rascunho.guardar(anotar === true)
        rascunhoFalhou = rascunho.falhou
        if (!rascunhoFalhou)
            _guardado = agora
        return !rascunhoFalhou
    }
    // Cadastrado: o rascunho acaba. O de um usuário desativado, quem conclui é o gerente.
    function concluirRascunho() {
        if (rascunho.desativadoId !== "") {
            ServicosDaTela.chamarGerente("trabalho_gerente_concluir", { id: rascunho.desativadoId, motivo: "Concluído pelo gerente" }, () => {})
            rascunho.desativadoId = ""
        }
        rascunho.concluir()
    }
    // O passo volta sozinho; o que não pode se perder são os arquivos, o que ficou de fora e o que ela escreveu.
    function escolhas(retrato) {
        const r = retrato === "" ? {} : JSON.parse(retrato)
        return JSON.stringify([r.arquivos || [], r.fora || [], r.pendencias ? r.pendencias.digitados : []])
    }

    // ---- Abrir, continuar e fechar ----
    // Cada abertura autorizada tem a própria busca, separada dos arquivos e das decisões.
    property var buscaDaVisita: null
    Component {
        id: memoriaDaImportacao
        BuscasDaTela {
            nomeDaTela: "busca/ImportarCadastros"
            onBuscaReposta: if (painel.liberada && pendencias.passo === "lista") pendencias.ler()
        }
    }
    function iniciarBusca() {
        if (rascunho.desativadoId !== "" || !liberada || buscaDaVisita)
            return
        buscaDaVisita = memoriaDaImportacao.createObject(pendencias)
        buscaDaVisita.iniciar()
        buscaDaVisita.mostrar(pendencias.campoDeBusca, "pendencias", origem)
    }
    function limpar() {
        if (buscaDaVisita) {
            buscaDaVisita.sair()
            buscaDaVisita.destroy()
            buscaDaVisita = null
        }
        _vez++
        esperaParaGuardar.stop()
        aba = "cadastros"
        pendencias.limpar()
        esquecerArquivos()
        trabalho = ""
        erro = ""
        naGuia = false
        naoDeu = false
        _aoSair = ""
        _guardado = ""
        rascunhoFalhou = false
        rascunho.desativadoId = ""
        rascunho.zerar()
    }
    // Os arquivos já não são desta importação: a próxima é outra operação.
    function esquecerArquivos() {
        arquivos = []
        sumidos = []
        fora = {}
        esquecerLeitura()
        passo = 1
        avisoArquivos = ""
        faltaConferir = false
        chave = Api.novaChave()
    }
    property var fornecedoresEscolhidos: ({})
    EscolherFornecedorNota { id: escolhaFornecedor }
    function esquecerLeitura() {
        fornecedoresEscolhidos = {}
        incluirOutroDestinatario = false
        leitura = null
        previa = null
        linhas = []
        mudancas = {}
        identificar = {}
        seguras = {}
        _opcoesDaPrevia = ""
    }
    function abrirCom() {
        quandoLivre(() => {
            // Quem foi à navegação guiada e não voltou deixou a senha dada: ela não vale para outra vez.
            encerrarSenha()
            limpar()
            open()
            // Sem a senha, nada da importação aparece e, desistindo, ela fecha sem ler nada.
            Qt.callLater(() => painel.exigirSenhaDaTela(() => {
                painel.iniciarBusca()
                pendencias.ler()
                painel.focarNoPasso()
            }, () => painel.close()))
        })
    }
    // O "Continuar" dos Rascunhos: pede a senha outra vez, confere os arquivos e lê de novo.
    function continuar(aberto, desativadoId) {
        quandoLivre(() => {
            encerrarSenha()
            limpar()
            const e = aberto.estado || {}
            const lista = v => Array.isArray(v) ? v.filter(x => typeof x === "string" && x !== "") : []
            arquivos = lista(e.arquivos)
            lista(e.fora).forEach(k => painel.fora[k] = true)
            chave = typeof e.chave === "string" && e.chave !== "" ? e.chave : chave
            passo = e.passo === 1 || arquivos.length === 0 ? 1 : 2
            aba = e.aba === "pendencias" ? "pendencias" : "cadastros"
            pendencias.voltarAoRetrato(e.pendencias)
            rascunho.rascunhoId = aberto.resumo && !desativadoId ? aberto.resumo.id || "" : ""
            rascunho.desativadoId = desativadoId || ""
            _guardado = JSON.stringify(rascunho.retrato())
            rascunho.fixarInicioDesativado()
            open()
            Qt.callLater(() => painel.exigirSenhaDaTela(() => {
                painel.iniciarBusca()
                const nela = painel.aba === "pendencias"
                painel.faltaConferir = nela && painel.temArquivos
                pendencias.ler(() => { if (nela) pendencias.focarSeNaoEscreve() })
                if (!nela && painel.temArquivos)
                    painel.conferirArquivos(painel.passo !== 1)
                else
                    painel.focarNoPasso()
            }, () => painel.desistiuDaSenha()))
        })
    }
    onClosed: {
        if (naGuia)
            return
        // Com a leitura ainda rodando, o Rustinho continua ocupado: quem mostra a espera agora é a janela.
        largarAPrevia()
        _vez++
        trabalho = ""
        if (_noNucleo)
            Api.esperarNaJanela("importar_previa", "Terminando de ler os arquivos…")
        quandoLivre(() => painel.encerrar())
    }
    function encerrar() {
        if (_aoSair === "anotar" && !guardarAgora(true)) {
            _aoSair = ""
            open()
            ServicosDaTela.avisar("Não foi possível anotar. O que você escolheu continua aqui.", "erro")
            return
        }
        if (_aoSair === "descartar")
            rascunho.descartar()
        else if (_aoSair === "largar" && rascunho.desativadoId === "")
            rascunho.concluir()
        encerrarSenha()
        limpar()
    }
    Component.onDestruction: {
        if (esperaParaGuardar.running)
            guardarAgora()
        if (chaveTela !== "")
            encerrarSenha()
    }

    // A seta e o Esc: um passo para trás; no primeiro, fecha. Nada escolhido se perde sem perguntar.
    voltarUmPasso: function () {
        if (trabalho === "cadastrando")
            return true
        if (!liberada)
            return false
        if (aba === "pendencias") {
            if (pendencias.voltarUmPasso())
                return true
            if (temArquivos) {
                irParaAba("cadastros")
                return true
            }
        } else if (passo > 1) {
            // O resultado da leitura que ainda vier é ignorado: nada foi gravado.
            if (trabalho === "lendo")
                pararDeLer()
            erro = ""
            irPara(passo - 1)
            return true
        }
        if (!temArquivos && !pendencias.temTexto) {
            // Só a busca das pendências: quem sai por aqui já não a quer.
            if (_aoSair === "")
                _aoSair = "largar"
            return false
        }
        perguntarAntesDeSair()
        return true
    }
    // A prévia que está vindo já não serve. O núcleo para no arquivo em que está e, livre, guarda logo o que a pessoa mudou.
    // Um cadastro ele nunca para.
    function largarAPrevia() {
        if (_noNucleo)
            Sistema.largar_previa_dos_xmls()
    }
    function pararDeLer() {
        largarAPrevia()
        _vez++
        trabalho = ""
        andamento = null
    }
    function perguntarAntesDeSair() {
        if (rascunho.desativadoId !== "") {
            guardarAgora()
            ServicosDaTela.confirmarSaidaTrabalhoDesativado(rascunho.titulo(), () => painel.close(), rascunhoFalhou)
            return
        }
        const n = arquivos.length + sumidos.length
        const oQue = [n === 0 ? "" : (n === 1 ? "O arquivo que você escolheu ainda não entrou"
                                              : "Os " + n + " arquivos que você escolheu ainda não entraram") + " no cadastro.",
                      pendencias.temTexto ? "O que você escreveu nas pendências ainda não foi gravado." : ""].filter(x => x !== "")
        ServicosDaTela.confirmarDescarteOuAnotarNaJanelinha(
            "Sair da importação?", oQue.join(" ") + " Anotar guarda nos Rascunhos para terminar depois.", painel,
            () => { painel._aoSair = "descartar" },
            () => {
                // Com o Rustinho ainda lendo, a anotação espera a vez dela (encerrar). As escolhas já estão guardadas.
                painel._aoSair = Sistema.ocupado() ? "anotar" : ""
                return painel._aoSair === "anotar" || painel.guardarAgora(true)
            })
    }
    // Trocar de aba não muda nada da outra: a leitura continua, e o que foi escrito fica.
    function irParaAba(qual, semMexerNoCursor) {
        if (qual === aba || trabalho === "cadastrando" || !liberada)
            return
        aba = qual
        guardarAgora()
        if (qual === "pendencias") {
            pendencias.ler(() => { if (semMexerNoCursor !== true) pendencias.focarSeNaoEscreve() })
        } else if (faltaConferir) {
            faltaConferir = false
            conferirArquivos(passo !== 1)
        } else if (semMexerNoCursor !== true) {
            Qt.callLater(focarNoPasso)
        }
    }
    function irPara(n) {
        passo = n
        guardarAgora()
        Qt.callLater(focarNoPasso)
    }
    // Quem está nas pendências não perde o cursor porque a leitura dos arquivos acabou.
    function focarNoPasso() {
        if (!opened || !liberada || aba !== "cadastros")
            return
        if (passo === 3 && temAlgoAEscolher && trabalho !== "cadastrando")
            lista.forceActiveFocus()
        else if (trabalho === "lendo" || trabalho === "cadastrando")
            contentItem.forceActiveFocus()
        else if (passo > 1)
            (verPrevia.visible ? verPrevia : escolherOutros).forceActiveFocus()
        else
            (seguir.visible ? seguir : escolherArquivos).forceActiveFocus()
    }

    // O que abriu fica à vista: do começo dele até onde couber.
    function rolarAte(item) {
        miolo.contentY = Math.max(0, Math.min(item.mapToItem(miolo.contentItem, 0, 0).y, miolo.contentHeight - miolo.height))
    }

    // ---- Escolher e ler ----
    function ler(enderecos) {
        const novos = enderecos.map(u => Api.caminho(u.toString())).filter(a => a !== "")
        if (novos.length === 0 || trabalho === "cadastrando")
            return
        // Com outra leitura no meio, o núcleo para nela e já começa esta.
        largarAPrevia()
        aba = "cadastros"
        faltaConferir = false
        arquivos = novos
        sumidos = []
        avisoArquivos = ""
        lerArquivos()
    }
    // Confere se os arquivos continuam no lugar; os que sumiram são ditos pelo nome. `leDepois`: e lê os outros.
    function conferirArquivos(leDepois) {
        const vez = ++_vez
        avisoArquivos = ""
        erro = ""
        naoDeu = false
        // Com a leitura de antes ainda terminando, a conferência espera a vez dela já no passo da leitura.
        if (leDepois) {
            trabalho = "lendo"
            andamento = null
            irPara(2)
        }
        quandoLivre(() => {
            if (vez !== _vez)
                return
            trabalho = ""
            const c = Api.chamar("arquivos_conferir", { arquivos: arquivos.concat(sumidos) })
            if (c.ok) {
                const mudou = c.dados.existem.length !== arquivos.length
                arquivos = c.dados.existem
                sumidos = c.dados.faltam
                if (mudou)
                    esquecerLeitura()
            }
            if (arquivos.length === 0) {
                erro = "Os arquivos escolhidos não estão mais no lugar (" + nomes(sumidos) + "). Escolha de novo."
                naoDeu = true
                irPara(1)
                return
            }
            if (sumidos.length > 0)
                avisoArquivos = "Não estão mais no lugar e ficaram de fora: " + nomes(sumidos) + ". Os outros continuam escolhidos."
            if (leDepois)
                lerArquivos()
            else
                irPara(1)
        })
    }
    // Lê (ou lê de novo) os arquivos escolhidos: só mostra a prévia, não cadastra nada. O que já foi escolhido fica guardado
    // antes: a queda no meio da leitura não leva nada.
    function lerArquivos() {
        erro = ""
        naoDeu = false
        esquecerLeitura()
        irPara(2)
        pedirPrevia("lendo", true)
    }
    // `completa`: com tudo dentro (P-5). Sem isso, com o que ficou de fora: o que vai para identificar e as peças que mudam
    // dependem disso.
    function pedirPrevia(oQue, completa) {
        const vez = ++_vez
        trabalho = oQue
        andamento = null
        quandoLivre(() => {
            if (vez !== _vez)
                return
            const opcoes = completa ? null : opcoesDaPrevia()
            _noNucleo = true
            _vezNoNucleo = vez
            Api.chamarDemorado("importar_previa", dadosDaPrevia(opcoes), oQue === "lendo" ? "Lendo os arquivos…" : "Conferindo…",
                               r => {
                painel._noNucleo = false
                if (vez === painel._vez)
                    painel.chegouAPrevia(r, oQue, opcoes)
            }, true)
        })
    }
    function chegouAPrevia(r, oQue, opcoes) {
        trabalho = ""
        andamento = null
        if (!r.ok) {
            previaRecusada(r, oQue, opcoes)
            return
        }
        if (r.dados.fornecedoresConferir?.length) {
            // O painel da prévia vai sair de cena enquanto se escolhe a
            // ficha. Não devolver o foco a uma linha que ficou escondida.
            contentItem.forceActiveFocus()
            previa = null
            const vez = _vez
            escolhaFornecedor.conferir(r.dados.fornecedoresConferir, fornecedoresEscolhidos, fichas => {
                if (vez !== painel._vez || !painel.opened || !painel.liberada)
                    return
                if (!fichas) {
                    painel.irPara(1)
                    return
                }
                painel.fornecedoresEscolhidos = fichas
                painel.pedirPrevia(oQue, opcoes === null)
            })
            return
        }
        // O cadastro pode ter mudado desde a primeira leitura: vale sempre a resposta nova. O que muda e o que vai para
        // identificar, ela só diz das origens que entraram: das outras fica o que se sabia.
        leitura = r.dados
        previa = r.dados
        const sobram = r.dados.vaoParaPendencias > (r.dados.pendenciasPorMotivo || []).reduce((n, m) => n + (m.jaAbertas || 0), 0)
        // Se algum ainda não esperava, é novidade: sem trazê-lo, sumiria sem aviso. De que origem, o núcleo não diz: a que já
        // tinha algum continua com ele enquanto os itens dela forem para identificar.
        const novosDe = (chave, quantos) => ({ [chave]: sobram || (opcoes !== null && identificar[chave] > 0) ? quantos : 0 })
        const daLoja = !opcoes || opcoes.pecasLoja, doFornecedor = !opcoes || opcoes.pecasFornecedor
        mudancas = Object.assign({}, mudancas, daLoja ? { qPecasLoja: r.dados.mudamPelaLoja } : {},
                                 doFornecedor ? { qPecasFornecedor: r.dados.mudamPeloFornecedor } : {})
        identificar = Object.assign({}, identificar, daLoja ? novosDe("qPecasLoja", cat("loja.pendencia")) : {},
                                    doFornecedor ? novosDe("qPecasFornecedor", cat("forn.pendencia")) : {})
        _opcoesDaPrevia = JSON.stringify(opcoes || { clientes: true, fornecedores: true, pecasLoja: true, pecasFornecedor: true,
                                                     compras: true, incluirOutroDestinatario: false })
        atualizarLinhas()
        if (passo === 2 && oQue === "lendo") {
            // Sem nada a dizer, a prévia abre sozinha.
            if (r.dados.notas > 0 && r.dados.avisos.length === 0 && r.dados.ignorados === 0)
                irPara(3)
            else
                Qt.callLater(focarNoPasso)
        }
        if (_opcoesDaPrevia !== JSON.stringify(opcoesDaPrevia()))
            pedirPrevia("conferindo", false)
    }
    function previaRecusada(r, oQue, opcoes) {
        const vez = _vez, deNovo = () => { if (vez === painel._vez) painel.pedirPrevia(oQue, opcoes === null) }
        // Outra tarefa entrou na frente: espera a vez.
        if (r.campo === "ocupado") {
            trabalho = oQue
            esperarAVez(deNovo)
            return
        }
        if (r.campo === "gerente") {
            pedirSenhaDeNovo(deNovo)
            return
        }
        naoDeu = true
        // Falta um requisito (ex.: o CNPJ da loja): a navegação guiada leva ao lugar de resolver. O que foi escolhido fica
        // aqui; a janelinha volta igual quando a pessoa voltar (a senha da tela fica), lê de novo e diz o que há: a guia se cala.
        if (ServicosDaTela.guiar(r.campo, "", ok => painel.voltouDaGuia(ok), "", () => false)) {
            passo = 1
            naGuia = true
            close()
            return
        }
        // Os arquivos continuam escolhidos: dá para tentar de novo sem escolher outra vez.
        esquecerLeitura()
        erro = r.erro
        irPara(1)
    }
    // Volta da navegação guiada: reabre como estava. Com o requisito satisfeito, confere os arquivos e lê de novo (a pessoa
    // decide se cadastra).
    function voltouDaGuia(satisfeito) {
        // Quem abriu outra importação no meio não volta à de antes.
        if (!naGuia)
            return
        naGuia = false
        open()
        if (satisfeito)
            conferirArquivos(true)
        else
            Qt.callLater(focarNoPasso)
    }

    // ---- O que entra e o que fica de fora ----
    readonly property var cadastros: ["qClientes", "qFornecedores", "qPecasLoja", "qPecasFornecedor", "qCompras"]
    // A quantidade de um grupo, com tudo dentro.
    function cat(codigo) {
        const c = (leitura.categorias || []).find(x => x.codigo === codigo)
        return c ? c.quantidade : 0
    }
    // Os que já existem e mudam.
    function mudam(chave) {
        return chave === "qClientes" ? leitura.clientesViram : chave === "qFornecedores" ? leitura.fornecedoresViram
             : mudancas[chave] ? mudancas[chave].quantas : 0
    }
    function novos(chave) {
        return { qClientes: leitura.clientesNovos, qFornecedores: leitura.fornecedoresNovos, qPecasLoja: leitura.pecasLojaNovas,
                 qPecasFornecedor: leitura.pecasFornecedorNovas, qCompras: leitura.comprasNovas }[chave]
    }
    function temOQueTrazer(chave) {
        return !!leitura && (novos(chave) > 0 || mudam(chave) > 0 || identificar[chave] > 0)
    }
    // O mesmo código novo nas duas origens: a prévia o conta só na loja, e a linha do fornecedor ficaria sem nada. De fora por
    // escolha da pessoa, ela não some do quadro: sem ela à vista, ninguém saberia que ficou de fora nem a traria de volta.
    function deForaESemNada(chave) {
        return fora[chave] === true && !temOQueTrazer(chave)
               && (linhas.some(l => l.chave === chave && ficaNoQuadro(chave))
                   || (chave === "qPecasFornecedor" && fora.qPecasLoja === true && mudam("qPecasLoja") > 0))
    }
    function ficaNoQuadro(chave) {
        return temOQueTrazer(chave) || seguras[chave] === true
    }
    // FI-1 (a) e A3 da T108: as peças e as compras de um fornecedor entram ligadas a ele. Enquanto elas entrarem, ele entra.
    readonly property string presoPor: entra("qPecasFornecedor") ? "qPecasFornecedor" : entra("qCompras") ? "qCompras" : ""
    function entra(chave) {
        return ficaNoQuadro(chave) && (fora[chave] !== true || (chave === "qFornecedores" && presoPor !== ""))
    }
    // O que se pede ao núcleo: tudo, menos o que a pessoa deixou de fora.
    function opcoesDaPrevia() {
        const vai = chave => painel.fora[chave] !== true
        const fornecedores = vai("qFornecedores") || presoPor !== ""
        return { clientes: vai("qClientes"), fornecedores: fornecedores, pecasLoja: vai("qPecasLoja"),
                 pecasFornecedor: vai("qPecasFornecedor") && fornecedores, compras: vai("qCompras") && fornecedores,
                 incluirOutroDestinatario: painel.incluirOutroDestinatario }
    }
    // Os arquivos, a chave da tela e, com o que ficou de fora, as opções.
    function dadosDaPrevia(opcoes) {
        const d = Object.assign({ arquivos: painel.arquivos, chaveTela: painel.chaveTela }, opcoes || {})
        if (Object.keys(fornecedoresEscolhidos).length)
            d.fornecedoresEscolhidos = fornecedoresEscolhidos
        return d
    }
    // A linha sem novidade nem mudança não aparece. As notas que não servem para Compras aparecem: não somem sem aviso.
    function atualizarLinhas() {
        const novas = {}
        cadastros.filter(c => deForaESemNada(c)).forEach(c => novas[c] = true)
        seguras = novas
        const agora = cadastros.filter(c => ficaNoQuadro(c) || (c === "qCompras" && leitura.comprasNaoServe > 0))
        if (agora.join() === linhas.map(l => l.chave).join())
            return
        lista.refazerNoLugar(() => { painel.linhas = agora.map(c => ({ chave: c })) })
    }
    // Toque, clique ou Espaço numa linha.
    function trocar(chave, pelaTecla) {
        if (trabalho === "cadastrando" || !ficaNoQuadro(chave) || (chave === "qFornecedores" && presoPor !== ""))
            return
        // O duplo clique chega como dois: a linha não vai e volta. Se as linhas andaram com a primeira troca, o segundo cairia
        // numa que a pessoa não escolheu.
        const agora = Date.now()
        if (pelaTecla !== true && agora - _troca.quando < 400 && (_troca.chave === chave || _troca.altura !== lista.contentHeight))
            return
        _troca = { chave: chave, quando: agora, altura: lista.contentHeight }
        const novas = {}
        for (const k of Object.keys(fora))
            if (k !== chave)
                novas[k] = true
        if (fora[chave] !== true)
            novas[chave] = true
        fora = novas
        erro = ""
        largarAPrevia()
        guardarAgora()
        pedirPrevia("conferindo", false)
    }

    // Tudo o que uma linha do quadro diz.
    function daLinha(chave) {
        const d = { titulo: "", novos: 0, ja: -1, temAlgo: false, entra: false, detalhes: [], contagem: "", nome: "" }
        if (!leitura || !previa)
            return d
        d.titulo = { qClientes: "Clientes", qFornecedores: "Fornecedores", qPecasLoja: "Peças das notas da loja",
                     qPecasFornecedor: "Peças de fornecedores", qCompras: "Compras" }[chave]
        d.novos = novos(chave)
        d.temAlgo = ficaNoQuadro(chave)
        d.entra = entra(chave)
        const n = mudam(chave), compras = chave === "qCompras"
        const dizer = (quando, frase, icone) => { if (quando) d.detalhes.push({ texto: frase, icone: icone || "" }) }
        if (chave === "qClientes" || chave === "qFornecedores") {
            const clientes = chave === "qClientes"
            const exemplos = clientes ? leitura.exemplosClientes : leitura.exemplosFornecedores
            d.ja = clientes ? leitura.clientesJa : leitura.fornecedoresJa
            dizer(exemplos.length > 0, exemplos.join(", ") + (d.novos > exemplos.length ? "…" : ""))
            // FI-2 e FI-3 (R17): quem já está cadastrado de um jeito passa a ser também do outro.
            dizer(d.entra && n > 0, texto(n, "cadastro já existente passa", "cadastros já existentes passam") + " a ser "
                                    + (clientes ? "cliente" : "fornecedor"))
            dizer(!clientes && d.entra && presoPor !== "",
                  presoPor === "qPecasFornecedor" ? "Entra junto com \"Peças de fornecedores\": cada peça fica ligada a quem a vendeu."
                                                  : "Entra junto com \"Compras\": cada compra é de um fornecedor.", "cadeado")
        } else if (!compras) {
            // A03b: nas peças que já existem só entram o GTIN e o código do fornecedor. Cada origem diz quais são as dela.
            const quais = n > 0 ? mudancas[chave].exemplos : []
            dizer(d.entra && n > 0, texto(n, "já cadastrada ganha", "já cadastradas ganham")
                                    + (chave === "qPecasLoja" ? " GTIN: " : " GTIN ou código do fornecedor: ")
                                    + quais.join(", ") + (n > quais.length ? "…" : ""))
            dizer(d.entra && d.novos === 0 && n === 0 && identificar[chave] > 0, "Itens para identificar depois de cadastrar.")
            dizer(chave === "qPecasFornecedor" && d.entra && d.novos > 0 && entra("qPecasLoja") && leitura.pecasLojaNovas > 0,
                  "Peça sem código de barras pode ficar repetida: uma com o código da loja, outra com o do fornecedor. "
                  + "Se for migrar de outro sistema, prefira só as notas da loja.")
        } else {
            d.ja = leitura.comprasJa
            dizer(d.entra, "Entram em rascunho: o estoque e o A pagar só mudam quando cada uma for lançada em Compras. "
                           + "Já lançou no sistema antigo? Deixe de fora.")
            // A8 da revisão da T108: as que não servem para Compras não somem sem aviso.
            dizer(leitura.comprasNaoServe > 0, texto(leitura.comprasNaoServe, "nota não serve", "notas não servem")
                                               + " para Compras: só os cadastros")
        }
        d.contagem = [compras || chave.startsWith("qPecas") ? texto(d.novos, "nova", "novas") : texto(d.novos, "novo", "novos"),
                      d.ja > 0 ? texto(d.ja, "já existe", "já existem") : ""].filter(x => x !== "").join(", ")
        d.nome = [d.titulo + ": " + d.contagem, d.temAlgo && !d.entra ? "fica de fora" : ""]
                 .concat(d.detalhes.map(x => x.texto)).filter(x => x !== "").join(". ")
        return d
    }

    // ---- Cadastrar ----
    readonly property bool podeCadastrar: passo === 3 && trabalho === "" && !!previa && !nadaEscolhido
    function cadastrar() {
        if (!podeCadastrar)
            return
        trabalho = "cadastrando"
        erro = ""
        andamento = null
        guardarAgora()
        quandoLivre(() => {
            // DP-52 (b): a senha dada ao abrir vale para o cadastro (chave da tela); P-4: o carimbo da prévia que a pessoa viu.
            const d = dadosDaPrevia(opcoesDaPrevia())
            d.carimbo = previa.carimbo
            _noNucleo = true
            _vezNoNucleo = _vez
            Api.gravarDemorado("importar_cadastros", d, "Cadastrando…", r => {
                painel._noNucleo = false
                painel.depoisDeImportar(r)
            }, painel.chave, true)
        })
    }
    function depoisDeImportar(r) {
        Qt.callLater(() => {
            painel.trabalho = ""
            painel.andamento = null
            if (!r.ok) {
                if (r.campo === "gerente") {
                    painel.pedirSenhaDeNovo(() => painel.cadastrar())
                    return
                }
                if (r.campo === "ocupado") {
                    painel.esperarAVez(() => painel.cadastrar())
                    return
                }
                painel.erro = r.erro
                // P-4: os arquivos ou os cadastros mudaram: lê tudo de novo e continua na prévia, com o porquê à vista.
                if (r.campo === "fornecedorEscolhido") {
                    painel.contentItem.forceActiveFocus()
                    painel.pedirPrevia("conferindo", true)
                    return
                }
                if (r.erro.indexOf("mudaram desde a prévia") >= 0)
                    painel.pedirPrevia("conferindo", true)
                Qt.callLater(() => botaoCadastrar.enabled ? botaoCadastrar.forceActiveFocus() : painel.focarNoPasso())
                return
            }
            const d = r.dados
            const partes = []
            if (d.clientes > 0) partes.push(d.clientes + (d.clientes === 1 ? " cliente" : " clientes"))
            if (d.fornecedores > 0) partes.push(d.fornecedores + (d.fornecedores === 1 ? " fornecedor" : " fornecedores"))
            if (d.pecas > 0) partes.push(d.pecas + (d.pecas === 1 ? " peça" : " peças"))
            // N5 / T110-P3: só com notas para Compras, sem "Nada novo para cadastrar" e sem espaço inicial.
            let msg = partes.length > 0 ? "Cadastrados: " + partes.join(", ") + "." : ""
            const sobraram = painel.previa ? painel.previa.vaoParaPendencias : 0
            if (!msg && !d.compras && !d.codigosLigados) {
                if (painel.previa?.pecasQueMudam > 0 || (painel.leitura &&
                    (painel.cat("cliente.ja_sem_papel") || painel.cat("fornecedor.ja_sem_papel"))))
                    msg = "Cadastros atualizados."
                else if (sobraram > 0)
                    msg = "Falta identificar " + texto(sobraram, "item", "itens") + "."
                else
                    msg = "Nada novo para cadastrar."
            }
            if (d.codigosLigados > 0)
                msg = (msg ? msg + " " : "") + d.codigosLigados + (d.codigosLigados === 1 ? " código de fornecedor ligado às peças." : " códigos de fornecedor ligados às peças.")
            // T108: as notas de compra que foram para Compras. Falta conferir e lançar: o aviso fica, com o botão que leva lá.
            if (d.compras > 0)
                msg = (msg ? msg + " " : "") + (d.compras === 1 ? "1 nota de compra foi para Compras, em rascunho."
                                                                : d.compras + " notas de compra foram para Compras, em rascunho.")
            // T-05 da 2ª re-revisão: a resposta é tratada depois (Qt.callLater), quando a marca da repetição (I6) já
            // caiu; aqui ela vem da própria resposta. Quem junta "Já estava feito." é o avisar, e só no "ok".
            if (r.repetida === true && d.compras > 0)
                msg = "Já estava feito. " + msg
            else if (r.repetida === true)
                Api.repetidaAgora = true
            ServicosDaTela.avisar(msg, d.compras > 0 ? "acao" : "ok", d.compras > 0
                ? { botao: "Abrir Compras", destino: { funcao: "TelaCompras" }, assunto: "cadastros_importados" }
                : { assunto: "cadastros_importados" })
            painel.feitoNela = true
            painel.esquecerArquivos()
            // O que ela escreveu nas pendências antes de cadastrar continua, e continua guardado.
            if (!pendencias.temTexto || rascunho.desativadoId !== "")
                painel.concluirRascunho()
            painel._guardado = ""
            if (sobraram > 0 || pendencias.temTexto) {
                pendencias.receber(msg)
                painel.irParaAba("pendencias")
            } else {
                painel.close()
            }
            painel.importou()
        })
    }

    darLugar: () => {
        const ficou = temTrabalho
        if (trabalho === "cadastrando" || (!guardarAgora() && ficou))
            return false
        if (ficou)
            ServicosDaTela.avisar("A importação continua guardada nos Rascunhos.", "info")
        return true
    }

    // Os lotes, os iguais e o "Desfazer" são do assistente (TelaPendenciasXml). O que ficou aqui espera nos Rascunhos.
    function abrirAssistente(parametros) {
        const ficou = temTrabalho
        if (!guardarAgora() && ficou) {
            ServicosDaTela.avisar("Não foi possível guardar o que você fez aqui. Continue por aqui ou tente de novo.", "erro")
            return
        }
        close()
        ServicosDaTela.abrir("TelaPendenciasXml", parametros)
        if (ficou)
            ServicosDaTela.avisar("A importação continua guardada nos Rascunhos.", "info")
    }
    FileDialog {
        id: seletorArquivos
        title: "Escolha os XMLs das notas (ou um .zip / .rar)"
        fileMode: FileDialog.OpenFiles
        currentFolder: StandardPaths.standardLocations(StandardPaths.DownloadLocation)[0]
        nameFilters: ["XML, ZIP ou RAR (*.xml *.XML *.zip *.ZIP *.rar *.RAR)", "Todos os arquivos (*)"]
        onAccepted: painel.ler(selectedFiles)
    }
    FolderDialog {
        id: seletorPasta
        title: "Escolha a pasta com os XMLs"
        currentFolder: StandardPaths.standardLocations(StandardPaths.DownloadLocation)[0]
        onAccepted: painel.ler([selectedFolder])
    }

    conteudoMinimo: aba === "pendencias" ? abas.espaco + pendencias.menorAltura : 0
    contentItem: Item {
        implicitWidth: externa.implicitWidth
        implicitHeight: abas.espaco + (painel.aba === "cadastros" ? externa.implicitHeight : pendencias.implicitHeight)

        // Soltar vale na janelinha toda, também na folga em volta do conteúdo.
        DropArea {
            id: soltar
            objectName: "soltarArquivos"
            anchors.fill: parent
            anchors.margins: -painel.padding
            anchors.topMargin: -painel.topPadding
            enabled: painel.liberada && painel.trabalho !== "cadastrando"
            keys: ["text/uri-list"]
            onDropped: evento => {
                if (evento.hasUrls)
                    painel.ler(evento.urls)
            }
        }

        // As abas (P44 a P49). Na janela pequena, o passo de uma pendência usa a altura toda: a seta leva de volta à lista.
        Pilulas {
            id: abas
            objectName: "abasDaImportacao"
            readonly property real espaco: visible ? implicitHeight + (painel.aba === "pendencias" && pendencias.baixa ? 8 : 14) : 0
            readonly property string quantas: pendencias.lida && pendencias.total > 0 ? " · " + pendencias.total : ""
            visible: painel.liberada && !(pendencias.apertada && painel.aba === "pendencias" && pendencias.passo !== "lista")
            enabled: painel.trabalho !== "cadastrando"
            pequenas: Tema.fino
            width: parent.width
            nome: "Importação"
            modelo: [{ id: "cadastros", nome: Tema.fino ? "Cadastros" : "Trazer cadastros" },
                     { id: "pendencias", nome: (Tema.fino ? "Pendências" : "Pendências de identificação") + quantas }]
            atual: painel.aba
            onEscolhido: id => painel.irParaAba(id, activeFocus)
        }

        PendenciasDaImportacao {
            id: pendencias
            objectName: "pendenciasDaImportacao"
            buscaRecuperada: !!painel.buscaDaVisita?.textoReposto
            anchors.fill: parent
            anchors.topMargin: abas.espaco
            lugar: painel.alturaLivre - 2 * painel.folgaDeFora - painel.faixaDaSeta - painel.topPadding - painel.bottomPadding
                   - abas.implicitHeight - 14
            visible: painel.liberada && painel.aba === "pendencias"
            quandoLivre: painel.quandoLivre
            esperando: painel.trabalho === "lendo" ? "O Rustinho está lendo os arquivos e já abre." : ""
            daPrevia: {
                const n = painel.previa ? painel.previa.vaoParaPendencias : 0
                return n === 0 ? "" : painel.texto(n, "item destas notas precisa de identificação. Ele chega",
                                                   "itens destas notas precisam de identificação. Eles chegam") + " aqui depois de cadastrar.\n"
                    + painel.previa.pendenciasPorMotivo.map(m => m.texto + ": " + m.quantidade + (m.jaAbertas > 0
                          ? " (" + painel.texto(m.jaAbertas, "já esperava", "já esperavam") + ")" : "")).join("\n")
            }
            onMudou: esperaParaGuardar.restart()
            onResolveu: {
                painel.feitoNela = true
                painel.importou()
            }
            onPediuAssistente: parametros => painel.abrirAssistente(parametros)
        }

        ColumnLayout {
            id: externa
            anchors.fill: parent
            anchors.topMargin: abas.espaco
            visible: painel.aba === "cadastros"
            spacing: 14

            // T060 (bug 21, BUG-20261121-K7QX): com muitas notas, só o miolo rola; os botões ficam sempre à vista.
            MioloDaJanelinha {
                id: miolo
                objectName: "rolagemDoImportar"

                // ---- Passo 1: escolher (P44) ----
                ColumnLayout {
                    visible: painel.liberada && painel.passo === 1
                    spacing: 14
                    Layout.fillWidth: true
                    Text {
                        text: "Escolha os XMLs de vendas ou compras da loja. O Rustinho mostra uma prévia antes de cadastrar."
                        textFormat: Text.PlainText
                        color: Tema.tintaNo(palette.window)
                        font: Tema.letra.corpo
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    SuperficieCartao {
                        id: area
                        objectName: "areaDeSoltar"
                        // Na janela pequena, com os arquivos já escolhidos, o lugar é deles e do recado.
                        visible: !(Tema.fino && Tema.baixo && painel.temArquivos)
                        emDestaque: true
                        focoDoCartao: soltar.containsDrag
                        implicitHeight: Math.max(92, conviteDeSoltar.implicitHeight + 32)
                        Layout.fillWidth: true
                        RowLayout {
                            id: conviteDeSoltar
                            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 20 }
                            spacing: 16
                            IconeCirculo { nome: "pasta"; tamanho: 48 }
                            ColumnLayout {
                                spacing: 2
                                Layout.fillWidth: true
                                Text {
                                    text: soltar.containsDrag ? "Pode soltar aqui" : "XML, ZIP ou RAR"
                                    color: Tema.tintaNo(area.color)
                                    font.family: Tema.texto
                                    font.pixelSize: 17
                                    font.weight: Font.DemiBold
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: "Você também pode selecionar uma pasta inteira."
                                    color: Tema.tintaSuaveNo(area.color)
                                    font: Tema.letra.apoio
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                            }
                        }
                    }
                    // Continuam escolhidos quando a leitura não deu.
                    Text {
                        objectName: "arquivosEscolhidos"
                        visible: painel.arquivos.length > 0
                        text: painel.texto(painel.arquivos.length, "arquivo escolhido", "arquivos escolhidos") + ": " + painel.nomes(painel.arquivos)
                        textFormat: Text.PlainText
                        color: Tema.tintaNo(palette.window)
                        font: Tema.letra.corpo
                        wrapMode: Text.Wrap
                        elide: Text.ElideRight
                        maximumLineCount: 2
                        Layout.fillWidth: true
                    }
                    LinkAcao {
                        id: comoFunciona
                        property bool aberto: false
                        text: "Como funciona"
                        descricao: aberto ? "Como funciona, à vista. Aperte para esconder." : "Como funciona. Aperte para ler."
                        Layout.leftMargin: -leftPadding
                        onClicked: aberto = !aberto
                        onVisibleChanged: aberto = false
                        // Na janela pequena, a explicação abre fora da vista: o miolo rola até ela.
                        Connections {
                            target: miolo
                            enabled: comoFunciona.aberto
                            function onContentHeightChanged() { painel.rolarAte(comoFunciona) }
                        }
                    }
                    Nota {
                        objectName: "explicacaoDaImportacao"
                        visible: comoFunciona.aberto
                        text: "Use os XMLs das notas emitidas pela loja (exportados do sistema antigo) para trazer clientes e peças com o código e o preço da loja, "
                              + "e os das notas de fornecedores para trazer fornecedores e peças com o custo. Nas peças já cadastradas, só entram GTIN e código do fornecedor, e a prévia diz em quantas e em quais (os nomes das primeiras). "
                              + "As notas dos fornecedores (as de compra) também podem ir para Compras, em rascunho: o estoque e o financeiro só mudam quando cada uma for lançada lá."
                        font.pixelSize: 14
                        Layout.fillWidth: true
                    }
                }

                // ---- Passo 2: ler (P45) ----
                Progresso {
                    id: progressoDaLeitura
                    objectName: "progressoDaLeitura"
                    visible: painel.liberada && painel.passo === 2 && painel.trabalho === "lendo"
                    texto: painel.lidos !== "" ? "Lendo as notas…" : "Abrindo os arquivos…"
                    medida: painel.lidos
                    valor: painel.andamento ? painel.andamento.lidos / painel.andamento.total : -1
                    Layout.fillWidth: true
                    Layout.bottomMargin: 10
                }
                ColumnLayout {
                    visible: painel.liberada && painel.passo === 2 && painel.trabalho !== "lendo" && !!painel.previa
                    spacing: 8
                    Layout.fillWidth: true
                    Text {
                        objectName: "notasLidas"
                        text: !painel.previa ? "" : painel.previa.notas === 0 ? "Não encontrei nenhuma nota nestes arquivos."
                              : painel.texto(painel.previa.notas, "nota lida", "notas lidas")
                        textFormat: Text.PlainText
                        color: Tema.tintaNo(palette.window)
                        font: Tema.letra.tituloCartao
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    Text {
                        objectName: "resumoDaLeitura"
                        visible: text !== ""
                        text: {
                            const p = painel.previa
                            const partes = []
                            if (p && p.notas > 0)
                                partes.push(p.notasLoja + " da loja", p.notasFornecedor + " de fornecedores")
                            if (p && p.ignorados > 0)
                                partes.push(painel.texto(p.ignorados, "arquivo ignorado", "arquivos ignorados"))
                            return partes.join("  ·  ")
                        }
                        textFormat: Text.PlainText
                        color: Tema.tintaSuaveNo(palette.window)
                        font: Tema.letra.corpo
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    Repeater {
                        model: painel.previa ? painel.previa.avisos : []
                        delegate: Text {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            required property var modelData
                            text: modelData
                            textFormat: Text.PlainText
                            color: Tema.tintaSuaveNo(palette.window)
                            font: Tema.letra.apoio
                            // T060: o aviso inteiro, em mais linhas (cortado no meio, não dava para ler o motivo).
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                    }
                }

                // ---- Passo 3: a prévia (P46) ----
                ColumnLayout {
                    visible: painel.liberada && painel.passo === 3 && !!painel.previa
                    spacing: 12
                    Layout.fillWidth: true
                    Marcar {
                        objectName: "incluirOutroDestinatario"
                        readonly property int quantas: painel.previa?.notasOutroDestinatario || 0
                        visible: quantas > 0
                        Layout.fillWidth: true
                        checked: painel.incluirOutroDestinatario
                        enabled: painel.trabalho === ""
                        text: quantas === 1 ? "Incluir cadastros e custos de 1 nota de outra empresa ou sem destinatário"
                                           : "Incluir cadastros e custos de " + quantas + " notas de outras empresas ou sem destinatário"
                        onToggled: {
                            painel.incluirOutroDestinatario = checked
                            painel.erro = ""
                            painel.pedirPrevia("conferindo", false)
                        }
                    }
                    RowLayout {
                        spacing: 12
                        Layout.fillWidth: true
                        Text {
                            objectName: "instrucaoDaPrevia"
                            text: !painel.temAlgoAEscolher && !painel.incluirOutroDestinatario && painel.previa?.notasOutroDestinatario
                                  ? "Os cadastros de notas para outra empresa ou sem destinatário ficaram de fora."
                                  : !painel.temAlgoAEscolher ? "Tudo o que está nestas notas já está no Rustinho."
                                  : painel.nadaEscolhido ? "Tudo ficou de fora. Toque numa linha para trazê-la de volta."
                                  : "Toque numa linha para deixá-la de fora."
                            color: Tema.tintaNo(palette.window)
                            font: Tema.letra.corpo
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                        Rotulo {
                            objectName: "situacaoDaPrevia"
                            text: painel.trabalho === "conferindo" ? "Conferindo…" + (painel.lidos && !Tema.fino ? " " + painel.lidos : "")
                                  : !painel.previa || painel.trabalho === "cadastrando" ? ""
                                  : painel.texto(painel.previa.notas, "nota lida", "notas lidas")
                        }
                    }
                    SuperficieCartao {
                        id: quadro
                        objectName: "quadroDaPrevia"
                        visible: painel.linhas.length > 0
                        radius: 14
                        implicitHeight: lista.y + lista.contentHeight + 10
                        Layout.fillWidth: true
                        CabecalhoLista {
                            id: cabecalho
                            width: parent.width
                            raioDoQuadro: quadro.radius
                            colunasDaLista: [{ titulo: "Cadastro" }, { titulo: "Novos", largura: 110, direita: true },
                                             { titulo: "Já existem", largura: 90, direita: true }]
                        }
                        ListaBase {
                            id: lista
                            objectName: "listaDaPrevia"
                            y: cabecalho.visible ? cabecalho.height : 10
                            width: parent.width
                            height: contentHeight
                            // São no máximo cinco: todas prontas, e quem rola é o miolo.
                            interactive: false
                            cacheBuffer: 2000
                            footer: null
                            model: painel.linhas
                            delegate: LinhaImportar {
                                required property int index
                                required property var modelData
                                ordemDaLinha: index
                                cadastroDaLinha: painel.daLinha(modelData.chave)
                                onAbriuLinha: painel.trocar(modelData.chave, abriuPelaTecla)
                            }
                        }
                    }
                    // O-3: o que fica para identificar depois. "Conferir" leva à aba, com os motivos.
                    RowLayout {
                        readonly property int quantas: painel.previa ? painel.previa.vaoParaPendencias : 0
                        visible: quantas > 0
                        spacing: 8
                        Layout.fillWidth: true
                        Icone {
                            nome: "luaFina"
                            tamanho: 18
                            cor: Tema.tintaNo(palette.window)
                            Accessible.ignored: true
                        }
                        Text {
                            objectName: "fraseDasPendencias"
                            text: painel.texto(parent.quantas, "item precisa", "itens precisam") + " de identificação."
                            textFormat: Text.PlainText
                            color: Tema.tintaNo(palette.window)
                            font: Tema.letra.corpo
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                        Botao {
                            objectName: "conferirPendencias"
                            pequeno: true
                            tipo: "secundario"
                            text: "Conferir"
                            enabled: painel.trabalho !== "cadastrando"
                            Accessible.name: "Conferir os itens que precisam de identificação"
                            onClicked: painel.irParaAba("pendencias")
                        }
                    }
                }
            }

            // T077 (AUD-X-1): o erro e o aviso dos arquivos ficam fora da rolagem, logo acima dos botões: quem rolou até o fim e
            // apertou o Cadastrar vê a recusa (ex.: a prévia vencida).
            TextoErro {
                objectName: "erroDaImportacao"
                text: painel.erro
                Layout.fillWidth: true
            }
            Nota {
                objectName: "arquivosSumidos"
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                visible: painel.liberada && painel.avisoArquivos !== ""
                text: painel.avisoArquivos
                color: Tema.vermelhoNo(palette.window)
                font.pixelSize: 14
                Layout.fillWidth: true
            }
            Progresso {
                objectName: "progressoDoCadastro"
                visible: painel.trabalho === "cadastrando"
                texto: "Cadastrando…"
                medida: painel.lidos
                valor: painel.andamento ? painel.andamento.lidos / painel.andamento.total : -1
                Layout.fillWidth: true
            }
            Linha {
                visible: painel.liberada && painel.trabalho !== "lendo"
                // Na janela pequena, dois por linha e com o nome curto: empilhados, tomavam o lugar do que se lê.
                colunasEstreito: 2
                spacing: 10
                Layout.fillWidth: true
                Layout.topMargin: 6
                Item { Layout.fillWidth: true }
                Botao {
                    objectName: "escolherPasta"
                    visible: painel.passo === 1 && !Tema.celular
                    text: Tema.fino ? "Uma pasta" : "Escolher uma pasta"
                    icone: "pasta"
                    tipo: "secundario"
                    onClicked: seletorPasta.open()
                }
                Botao {
                    id: escolherArquivos
                    objectName: "escolherArquivos"
                    visible: painel.passo === 1
                    text: Tema.fino ? "Arquivos" : "Escolher arquivos"
                    icone: "importar"
                    tipo: seguir.visible ? "secundario" : "principal"
                    onClicked: seletorArquivos.open()
                }
                // Com os arquivos escolhidos: a prévia que já está pronta, ou a leitura outra vez.
                Botao {
                    id: seguir
                    objectName: "seguirComOsArquivos"
                    visible: painel.passo === 1 && painel.temArquivos
                    text: painel.naoDeu && !painel.previa ? "Tentar de novo" : "Ver prévia"
                    onClicked: painel.previa ? painel.irPara(painel.previa.notas > 0 ? 3 : 2) : painel.conferirArquivos(true)
                }
                Botao {
                    id: escolherOutros
                    objectName: "escolherOutros"
                    visible: !!painel.previa && (painel.passo === 2 ? painel.previa.notas === 0 : painel.passo === 3 && !painel.temAlgoAEscolher)
                    text: "Escolher outros arquivos"
                    onClicked: painel.irPara(1)
                }
                Botao {
                    id: verPrevia
                    objectName: "verPrevia"
                    visible: painel.passo === 2 && !!painel.previa && painel.previa.notas > 0
                    text: "Ver prévia"
                    onClicked: painel.irPara(3)
                }
                Botao {
                    id: botaoCadastrar
                    objectName: "cadastrarImportacao"
                    visible: painel.passo === 3
                    text: "Cadastrar"
                    icone: "check"
                    enabled: painel.podeCadastrar
                    motivoDesabilitado: painel.trabalho !== "" ? "O Rustinho ainda está conferindo." : !painel.temAlgoAEscolher
                                        ? "Não há nada novo para cadastrar." : "Tudo ficou de fora. Escolha uma linha."
                    onClicked: painel.cadastrar()
                }
            }
        }

        // PEND-38/H02: o pedido da senha da tela, por cima do painel aberto.
        PedirGerente { id: pedirSenhaTela }
    }
}
