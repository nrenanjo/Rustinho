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
    readonly property bool compacta: height <= Tema.medida.janelinha + Tema.e6
    readonly property var daLoja: ServicosDaTela.estado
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
    property int inicioEscolhido: 1
    property bool comBarras: true
    property bool comLoja: false
    property int versaoDosPrecos: 0
    // O ajuste fica à vista junto da folha, também no computador.
    property bool mostrarAjuste: parte === "folha"
    onMostrarAjusteChanged: if (mostrarAjuste) parte = "folha"
    onParteChanged: {
        if (_pronta && alterado) rascunho.mudou()
        Qt.callLater(focarParte)
    }
    function focarParte() {
        if (!visible || ServicosDaTela.temJanelinhaAberta) return
        if (parte === "folha") folha.forceActiveFocus(Qt.TabFocusReason)
        else busca.focar()
    }
    function mudarModelo(id) {
        if (id === modelo) return
        modelo = id
        inicio = 1
        folha.cursor = 1
    }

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
                           + " etiquetas. Diminua a quantidade agora e imprima o restante depois."
        : decimos(ajusteX.texto) === null || decimos(ajusteY.texto) === null
            ? "Confira o ajuste em mm. Digite um número, como 1,5 ou -1,5." : ""
    // As etiquetas que saem agora: o topo, o botão, a folha em miniatura e o pedido usam este mesmo número.
    readonly property int total: acerto === "" ? soma : 0
    readonly property int folhas: total > 0 ? Math.ceil((inicio - 1 + total) / porFolha) : 0
    // Como no PDF, cabem dez espaços de cada lado das barras.
    function larguraDaBarra(n) {
        return Math.min(0.33, m.largura / (n + 20))
    }
    readonly property bool barrasFinas: {
        versaoDasQuantidades
        return comBarras && total > 0 && !!m
            && itens.some(i => i.quantidade > 0 && i.etiqueta.barras && larguraDaBarra(i.etiqueta.barras.length) < 0.15)
    }

    // 016 T081 F1 (dono, 09/12, "nada se perde"): a lista montada fica guardada nos Rascunhos. O ponto de partida é
    // a lista como a tela abriu (vinda da peça ou da compra): só o que a pessoa juntou depois disso vira rascunho.
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""
    readonly property bool rascunhoFalhou: rascunho.falhou || folhaSemPecas.falhou
    function temPecas() {
        return itens.length > 0 || bloqueadas.length > 0
    }
    RascunhoDaTela.ComparacaoDaFicha { id: partida }
    property bool _pronta: false
    readonly property bool alterado: {
        versaoDasQuantidades
        versaoDosPrecos
        return _pronta && temPecas() && partida.mudou(dadosDaLista())
    }
    function dadosDaLista() {
        return Object.assign(retratoDaLista(), {
            ajusteX: decimos(ajusteX.texto), ajusteY: decimos(ajusteY.texto)
        })
    }
    function dadosDaFolha() {
        return {
            modelo: modelo, inicio: inicio, barras: comBarras, loja: comLoja,
            ajusteX: ajusteX.texto, ajusteY: ajusteY.texto
        }
    }
    function retratoDaLista() {
        const todas = itens.concat(bloqueadas)
        return Object.assign({
            itens: todas.map(i => Object.assign({ produtoId: i.etiqueta.produtoId, quantidade: i.quantidade },
                                                ofertaDaLinha(i) ? { oferta: i.etiqueta.oferta } : {},
                                                i.edicao === undefined ? {} : { edicao: i.edicao }))
        }, dadosDaFolha())
    }

    // Sem peças, só as escolhas da folha voltam. A lembrança é da pessoa e não entra nos Rascunhos.
    LembrancaDaTela {
        id: folhaSemPecas
        avisarFalha: false
        exigirConfirmacao: true
        nomeDaTela: "TelaEtiquetas"
        property var padrao: null
        property var escolhas: null
        retrato: () => escolhas
        aplicar: e => {
            if (tela.rascunhoRecuperado) {
                escolhas = e
            } else {
                tela.aplicarFolha(e)
                escolhas = tela.dadosDaFolha()
            }
        }
    }
    function guardarRascunhoAgora(anotar) {
        if (!temPecas() && rascunho.desativadoId === "") {
            rascunho.espera.stop()
            const folhaAtual = dadosDaFolha()
            folhaSemPecas.escolhas = partida.iguais(folhaAtual, folhaSemPecas.padrao, "") ? null : folhaAtual
            if (!folhaSemPecas.agora())
                return false
        } else if (folhaSemPecas.falhou) {
            // A limpeza da folha não impede que a lista seja guardada.
            folhaSemPecas.agora()
        }
        return rascunho.guardar(anotar)
    }
    AvisoDaEdicao { id: avisoDaEdicao; trabalho: rascunho }
    RascunhoDaTela {
        id: rascunho
        tipo: "etiquetas"
        ondeDescarta: "etiquetas"
        desativadoId: tela.trabalhoDesativadoId
        titulo: function () {
            const n = tela.itens.length + tela.bloqueadas.length
            return n === 0 ? "Etiquetas" : (n === 1 ? "Etiquetas de " + (tela.itens.concat(tela.bloqueadas))[0].etiqueta.nome
                                                   : "Etiquetas de " + n + " peças")
        }
        retrato: function () {
            const dados = tela.retratoDaLista()
            if (desativadoId !== "")
                dados.inicio = tela.inicioEscolhido
            return Object.assign(dados, {baseEtiquetas: partida.base, parte: tela.parte},
                                 tela.imprimindo ? {impressaoPendente: true} : {})
        }
        temOQueGuardar: function () { return tela.temPecas() && tela.alterado }
    }
    function mudouLista() {
        if (!_pronta)
            return
        if (temPecas())
            rascunho.mudou()
        else
            guardarRascunhoAgora()
    }
    onItensChanged: mudouLista()
    onBloqueadasChanged: mudouLista()
    onVersaoDasQuantidadesChanged: mudouLista()
    onVersaoDosPrecosChanged: mudouLista()
    onModeloChanged: mudouLista()
    onInicioChanged: {
        inicioEscolhido = inicio
        mudouLista()
    }
    onComBarrasChanged: mudouLista()
    onComLojaChanged: mudouLista()

    function aplicarFolha(est) {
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
    }

    function semPrevia(etiqueta) {
        return Object.assign({}, etiqueta, { semPrevia: true, bloqueio: "Não deu para conferir esta peça." })
    }

    // A lista anotada volta com a própria folha e cada peça é conferida de novo.
    function retomar(est) {
        const lista = []
        const fora = []
        for (const i of (Array.isArray(est.itens) ? est.itens : [])) {
            const id = String(i.produtoId || "")
            const r = Api.chamar("etiqueta_previa", { id: id })
            const etiqueta = r.ok ? r.dados : semPrevia({
                produtoId: id, nome: "Peça da linha " + (lista.length + fora.length + 1)
            })
            // A quantidade volta inteira. Se não der para ler, o campo volta vazio, para a pessoa completar.
            const certa = Number.isSafeInteger(i.quantidade) && i.quantidade >= 0
            const item = { etiqueta: etiqueta, quantidade: certa ? i.quantidade : 0 }
            if (mesmaOferta(i.oferta, etiqueta.oferta))
                item.promocional = true
            if (typeof i.edicao === "string" || !certa)
                item.edicao = String(i.edicao ?? "")
            if (etiqueta.bloqueio)
                fora.push(item)
            else
                lista.push(item)
        }
        if (lista.length === 0 && fora.length > 0 && fora.every(i => i.etiqueta.semPrevia))
            return false
        if (est.baseEtiquetas && typeof est.baseEtiquetas === "object")
            partida.fixar(est.baseEtiquetas)
        aplicarFolha(est)
        parte = est.parte === "folha" ? "folha" : "pecas"
        itens = lista
        bloqueadas = fora
        return true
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
        if (trabalhoDesativadoId === "") {
            folhaSemPecas.padrao = dadosDaFolha()
            folhaSemPecas.ler()
        }
        partida.fixar(dadosDaLista())
        if (rascunhoRecuperado && rascunhoRecuperado.estado) {
            const rec = rascunhoRecuperado
            rascunhoRecuperado = null
            if (!retomar(rec.estado)) {
                // Sem uma única prévia, a tela começa livre, sem vínculo com o trabalho que não abriu.
                trabalhoDesativadoId = ""
                folhaSemPecas.padrao = dadosDaFolha()
                folhaSemPecas.ler()
                partida.fixar(dadosDaLista())
                ServicosDaTela.avisar("Não deu para conferir todas as peças. A lista original continua nos Rascunhos.", "erro")
            } else {
                rascunho.rascunhoId = rec.resumo ? (rec.resumo.id || "") : ""
                versaoConferida = rec.resumo?.resumoSha256 || ""
                if (rec.estado.impressaoPendente)
                    ServicosDaTela.avisar("Ao anotar esta lista, a impressão ainda estava em andamento. Antes de repetir, confira a fila da impressora.", "acao")
                rascunho.status = rec.resumo && rec.resumo.atualizadoTexto
                                  ? "Rascunho retomado (" + rec.resumo.atualizadoTexto + ")" : "Rascunho retomado"
            }
        }
        _pronta = true
        if (bloqueadas.length)
            ServicosDaTela.avisar("Confira as peças que não saem agora antes de imprimir.", "acao")
        // Revisão 11, 2.2.B: o gerente conferindo a lista de um usuário desativado parte do retrato aberto.
        if (trabalhoDesativadoId !== "") {
            rascunho.fixarInicioDesativado()
            lerEnvio()
        }
    }

    // A linha onde somar. A que está com a quantidade por acertar fica como a pessoa deixou: a soma vai para outra linha.
    function linhaDaPeca(lista, id) {
        return lista.findIndex(x => x.etiqueta.produtoId === id && x.edicao === undefined)
    }

    function adicionar(id, quantidade) {
        const transferir = !temPecas() && folhaSemPecas.falhou
        incluirPeca(id, quantidade)
        if (transferir && temPecas()) {
            folhaSemPecas.escolhas = folhaSemPecas.cancelarGravacao()
            rascunho.guardar()
        }
    }

    function incluirPeca(id, quantidade) {
        const lista = itens.slice()
        const i = linhaDaPeca(lista, id)
        if (i >= 0) {
            lista[i] = Object.assign({}, lista[i], { quantidade: lista[i].quantidade + quantidade })
        } else {
            const r = Api.chamar("etiqueta_previa", { id: id })
            if (!r.ok) {
                ServicosDaTela.avisar(r.erro, "erro")
                return
            }
            if (r.dados.bloqueio) {
                ServicosDaTela.avisar(r.dados.nome + ": " + r.dados.bloqueio, "erro")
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
            if (!r.ok) {
                ficam.push(Object.assign({}, b, { etiqueta: semPrevia(b.etiqueta) }))
                continue
            }
            const atualizada = Object.assign({}, b, { etiqueta: r.dados,
                promocional: mesmaOferta(ofertaDaLinha(b), r.dados.oferta) })
            if (r.dados.bloqueio) {
                ficam.push(atualizada)
                continue
            }
            // Duas linhas da mesma peça podem ter preços escolhidos diferentes.
            const i = b.edicao === undefined ? lista.findIndex(x =>
                x.edicao === undefined && x.etiqueta.produtoId === r.dados.produtoId
                && (atualizada.promocional ? mesmaOferta(ofertaDaLinha(x), r.dados.oferta)
                                          : !ofertaDaLinha(x) && x.etiqueta.preco === r.dados.preco)) : -1
            if (i >= 0)
                lista[i] = Object.assign({}, atualizada, { quantidade: lista[i].quantidade + b.quantidade })
            else
                lista.push(atualizada)
            voltaram.push(r.dados.nome)
        }
        itens = lista
        bloqueadas = ficam
        if (voltaram.length > 0)
            ServicosDaTela.avisar((voltaram.length === 1 ? voltaram[0] + " já pode sair: voltou" : voltaram.join(", ") + " já podem sair: voltaram")
                          + " para a lista. Imprima quando quiser.", "ok")
    }

    // Onde resolver: a causa (Assistente de XML › Duplicatas › Códigos das
    // peças) ou o cadastro da peça. Esta tela fica na pilha, com a lista.
    // B-1 da revisão (C8): com o código da etiqueta bloqueada, a linha dele vem destacada em Duplicatas.
    function verDuplicatas(codigo, barras) {
        const alvo = codigo || barras ? "codigo:|" + (codigo || "") + "|" + (barras || "") : ""
        ServicosDaTela.abrir("TelaDuplicatas", { alvo: alvo })
    }
    function abrirPeca(id) {
        ServicosDaTela.abrir("TelaPeca", { produtoId: id })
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
        const valor = String(t || "").trim().replace(",", ".")
        if (!valor) return 0
        if (!/^-?(?:[0-9]+(?:[.][0-9]*)?|[.][0-9]+)$/.test(valor)) return null
        return Math.round(Number(valor) * 10)
    }

    function mesmaOferta(antes, agora) {
        return !!antes && !!agora && antes.preco === agora.preco && antes.validade === agora.validade
    }
    function ofertaDaLinha(i) {
        versaoDosPrecos
        return i && i.promocional ? i.etiqueta.oferta : null
    }
    function escolherPreco(i, escolha) {
        i.promocional = escolha === "oferta" && !!i.etiqueta.oferta
        versaoDosPrecos++
    }
    function precoDaLinha(i) {
        const oferta = ofertaDaLinha(i)
        return oferta ? "R$ " + oferta.preco : !i || i.etiqueta.semPreco ? "" : "R$ " + i.etiqueta.preco
    }
    function pedidoImpressao() {
        return {
            itens: itens.filter(i => i.quantidade > 0).map(i => ({
                produtoId: i.etiqueta.produtoId, quantidade: i.quantidade, precoNormal: i.etiqueta.preco, oferta: ofertaDaLinha(i)
            })),
            modelo: modelo, inicio: inicio, barras: comBarras, loja: comLoja,
            ajusteX: decimos(ajusteX.texto), ajusteY: decimos(ajusteY.texto)
        }
    }
    property bool imprimindo: false
    property string versaoConferida: ""
    property var envioLido: null
    property string impressaoDoDesativado: ""
    readonly property bool faltaConcluir: trabalhoDesativadoId !== "" && impressaoDoDesativado !== ""
        && bloqueadas.length === 0 && impressaoDoDesativado === retratoDaImpressao()
    function retratoDaImpressao() {
        versaoDasQuantidades
        versaoDosPrecos
        // Só para comparar pedidos. Nenhuma linha zerada sai na impressora.
        // A conclusão continua exigindo autorização e a versão do rascunho no núcleo.
        return Qt.md5(JSON.stringify([trabalhoDesativadoId, versaoConferida, pedidoImpressao()]))
    }
    function chaveDoEnvio() {
        return "envioEtiquetas/" + trabalhoDesativadoId
    }
    function lerEnvio() {
        const r = Api.chamar("lembranca_ler", {tela:chaveDoEnvio()})
        const dono = daLoja.usuario?.id
        if (!dono || !r?.ok || r.dados?.de !== dono)
            return false
        envioLido = r.dados.estado
        if (envioLido && envioLido.enviado === retratoDaImpressao())
            impressaoDoDesativado = envioLido.enviado
        return true
    }
    function lembrarEnvio(enviado) {
        const dono = daLoja.usuario?.id
        if (!dono)
            return false
        // O trabalho que o gerente abriu fica intacto.
        envioLido = {enviado:enviado}
        const r = Api.chamar("lembranca_guardar", {tela:chaveDoEnvio(),de:dono,estado:envioLido})
        return !!(r?.ok && r.dados?.guardado)
    }
    property bool confirmandoConclusao: false
    function imprimir() {
        if (total === 0 || imprimindo || confirmandoConclusao)
            return
        if (trabalhoDesativadoId !== "" && !faltaConcluir && !lerEnvio()) {
            ServicosDaTela.avisar("Não consegui confirmar o envio desta lista. Confira a fila da impressora antes de tentar de novo.", "erro")
            return
        }
        if (faltaConcluir) {
            concluirListaDoDesativado()
            return
        }
        const anterior = folhaSemPecas.lida ? folhaSemPecas.estadoAtual() : null
        if (anterior === undefined) {
            ServicosDaTela.avisar("Não deu para conferir a posição da folha. Tente imprimir de novo.", "erro")
            return
        }
        const pedido = pedidoImpressao()
        const guardarSeAtual = ServicosDaTela.iniciarImpressaoDeEtiquetas()
        const lista = JSON.stringify([dadosDaLista(), pedido])
        const conferindo = trabalhoDesativadoId !== "" && bloqueadas.length === 0 ? retratoDaImpressao() : ""
        imprimindo = true
        Api.imprimir("etiquetas", JSON.stringify(pedido), r => {
            if (!tela)
                return
            tela.imprimindo = false
            if (!r)
                return
            const mesmoPedido = conferindo !== "" && tela.bloqueadas.length === 0 && tela.total > 0
                    && conferindo === tela.retratoDaImpressao()
            if (!mesmoPedido && lista !== JSON.stringify([tela.dadosDaLista(), tela.pedidoImpressao()])) {
                if (!r.ok)
                    ServicosDaTela.avisar(r.erro, "erro")
                else if (r.dados.impresso)
                    ServicosDaTela.avisar("Enviei a lista anterior para a impressora. Mantive suas alterações.", "ok")
                return
            }
            tela.receberImpressao(pedido, r, anterior, guardarSeAtual)
        })
    }
    function receberImpressao(pedido, r, anterior, guardarSeAtual) {
        if (!r.ok) {
            if (r.campo === "oferta" || r.campo === "precoNormal") {
                itens = itens.map(i => {
                    if (!!ofertaDaLinha(i) !== (r.campo === "oferta")) return i
                    const nova = Api.chamar("etiqueta_previa", {id: i.etiqueta.produtoId})
                    if (!nova.ok || nova.dados.bloqueio) return i
                    const antes = ofertaDaLinha(i)
                    const agora = nova.dados.oferta
                    if (mesmaOferta(antes, agora)) return i
                    return Object.assign({}, i, {etiqueta: nova.dados, promocional: false})
                })
            }
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        const salvo = guardarSeAtual(() => Api.chamar("etiquetas_guardar_opcoes", {
            modelo: pedido.modelo, barras: pedido.barras, loja: pedido.loja,
            ajusteX: pedido.ajusteX, ajusteY: pedido.ajusteY
        }).ok)
        if (!salvo)
            ServicosDaTela.avisar("O PDF foi criado, mas não consegui guardar as opções da folha.", "info")
        if (r.dados.impresso) {
            const mensagem = depoisDeImprimir(anterior)
            if (mensagem !== null)
                ServicosDaTela.avisar("Enviado para a impressora." + mensagem, "ok")
        }
    }
    function concluirListaDoDesativado() {
        const origem = trabalhoDesativadoId
        rascunho.espera.stop()
        confirmandoConclusao = true
        const pedido = {id:origem, motivo:"Concluído pelo gerente"}
        if (versaoConferida)
            pedido.resumoEsperado = versaoConferida
        ServicosDaTela.chamarGerente("trabalho_gerente_concluir", pedido, r => {
            if (!tela) return
            tela.confirmandoConclusao = false
            if (tela.trabalhoDesativadoId !== origem) return
            if (!r || !r.ok) {
                if (r?.campo === "resumoEsperado") {
                    ServicosDaTela.avisar("A lista foi impressa, mas o rascunho mudou. Confira a nova versão em Rascunhos.", "acao")
                    return
                }
                ServicosDaTela.avisar("Enviado para a impressora. A lista continua nos Rascunhos. Use “Concluir rascunho” para tentar de novo sem imprimir.", "acao")
                return
            }
            if (tela.envioLido && tela.daLoja.usuario?.id)
                Api.chamar("lembranca_guardar", {tela:tela.chaveDoEnvio(),de:tela.daLoja.usuario.id,
                                                 estado:null,estadoEsperado:tela.envioLido})
            tela.envioLido = null
            tela.impressaoDoDesativado = ""
            tela.trabalhoDesativadoId = ""
            rascunho.zerar()
            buscas.iniciar()
            buscas.mostrar(busca, "etiquetas", "pecas", true)
            // Não aplique a folha antiga do gerente sobre a que acabou de sair.
            folhaSemPecas.padrao = tela.dadosDaFolha()
            folhaSemPecas.trouxe = true
            folhaSemPecas.ler()
            partida.fixar(tela.dadosDaLista())
            ServicosDaTela.avisar("Enviado para a impressora.", "ok")
        })
    }
    // T081 F1: impressa, a lista sai dos Rascunhos (o que mudar daqui em diante volta a ser guardado). As que não saem
    // agora não foram impressas: continuam na tela e nos Rascunhos, e a saída ainda pergunta por elas. As enviadas saem
    // da lista, para não irem de novo com a que for resolvida, e o aviso conta isso.
    function depoisDeImprimir(anterior) {
        // A impressão já gravou as opções. A próxima folha volta a começar em 1.
        const escolhido = inicioEscolhido
        const enviado = trabalhoDesativadoId !== "" ? retratoDaImpressao() : ""
        inicio = 1
        // Compare a escolha do gerente com a original, mesmo se o reinício voltou ao mesmo número.
        if (rascunho.desativadoId !== "")
            inicioEscolhido = escolhido
        if (folhaSemPecas.lida) {
            folhaSemPecas.padrao = dadosDaFolha()
            folhaSemPecas.escolhas = null
            folhaSemPecas.limparSeIgual(anterior)
        }
        if (bloqueadas.length === 0) {
            if (trabalhoDesativadoId !== "") {
                impressaoDoDesativado = retratoDaImpressao()
                if (!lembrarEnvio(enviado))
                    ServicosDaTela.avisar("A lista foi enviada. Não consegui guardar essa informação. Se reabrir a lista, confira a impressora antes de repetir.", "acao")
                concluirListaDoDesativado()
                return null
            }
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
        const vazia = !temPecas()
        if (vazia)
            guardarRascunhoAgora()
        else if (folhaSemPecas.falhou)
            folhaSemPecas.agora()
        if (daLoja.modoSeguro && rascunho.desativadoId === "" && (rascunhoFalhou || alterado)) {
            ServicosDaTela.confirmar("Voltar sem guardar?",
                "No modo seguro, você perde as mudanças desta tela ao voltar. Confira a posição da folha ao abrir de novo.",
                "Voltar sem guardar", () => ServicosDaTela.voltar(), "perigo", false)
            return
        }
        if (vazia) {
            if (!rascunhoFalhou)
                ServicosDaTela.voltar()
            else if (rascunho.desativadoId !== "")
                rascunho.sair()
            else if (!folhaSemPecas.falhou)
                ServicosDaTela.confirmar("Manter o rascunho e voltar?",
                    "Não deu para retirar o rascunho anterior. Ele continuará nos Rascunhos como estava.",
                    "Manter e voltar", () => ServicosDaTela.voltar(), "principal", false)
            return
        }
        if (folhaSemPecas.falhou)
            return
        const mensagem = imprimindo
                ? "A impressão ainda pode sair. Antes de imprimir de novo, confira a fila da impressora."
                : itens.length === 0 && bloqueadas.length > 0
                    ? "As peças que não saem agora ainda não foram impressas."
                    : "A lista de etiquetas ainda não foi impressa."
        rascunho.sair("Descartar as etiquetas?", mensagem)
    }
    function focarBusca() {
        parte = "pecas"
        busca.focar()
    }

    Shortcut {
        sequence: "F2"
        // B8B1-09 (auditoria, 0.9.18): como o botão "Imprimir", só com
        // etiqueta para imprimir.
        enabled: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta && tela.total > 0 && !tela.imprimindo && !tela.confirmandoConclusao
        onActivated: tela.imprimir()
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.medida.margem
        // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
        anchors.bottomMargin: 0
        anchors.topMargin: Tema.fino ? Tema.e2 : Tema.medida.topo
        spacing: tela.compacta ? Tema.e2 : Tema.e4

        Cabecalho {
            titulo: "Etiquetas"
            subtitulo: "Preço e código de barras em folha A4"
            Layout.fillWidth: true
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.alterado && rascunho.status !== "" && rascunho.status !== avisoDaEdicao.dito
                text: rascunho.status
                color: rascunho.falhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: Tema.e2
            }
            Botao {
                objectName: "imprimirEtiquetas"
                text: tela.faltaConcluir ? "Concluir rascunho"
                      : tela.total > 0 ? "Imprimir (" + tela.milhar(tela.total) + ")" : "Imprimir"
                icone: tela.faltaConcluir ? "" : "impressora"
                atalho: "F2"
                enabled: tela.total > 0 && !tela.imprimindo && !tela.confirmandoConclusao
                onClicked: tela.imprimir()
            }
        }

        TextoErro {
            text: !folhaSemPecas.falhou ? ""
                  : daLoja.modoSeguro ? "No modo seguro, as mudanças só valem nesta tela."
                  : folhaSemPecas.escolhas === null ? "Não deu para atualizar a folha. Use Esc ou a seta para tentar de novo."
                  : "Não deu para guardar a folha. Use Esc ou a seta para tentar de novo. Você também pode desfazer a alteração."
        }

        Rotulo {
            Layout.fillWidth: true
            visible: tela.barrasFinas
            wrapMode: Text.WordWrap
            text: tela.modelo === "65"
                ? "Nesta folha as barras ficam muito finas. Para o leitor, prefira a folha de 33 etiquetas."
                : "Nesta folha as barras ficam muito finas. Teste uma etiqueta com o leitor antes de imprimir as outras."
        }

        Pilulas {
            nome: "O que mostrar"
            objectName: "abasEtiquetas"
            modelo: [{ id: "pecas", nome: "Peças (" + tela.itens.length + ")" }, { id: "folha", nome: "Folha e ajuste" }]
            atual: tela.parte
            onEscolhido: id => tela.parte = id
        }


        Flickable {
            ArrastoLista {}
            id: partePecas
            objectName: "rolagemDasPecas"
            visible: tela.parte === "pecas"
            Layout.fillWidth: true
            Layout.fillHeight: true
            // O anel da busca e a sombra acima do cartão cabem antes do recorte.
            Layout.topMargin: -Tema.e2
            Layout.leftMargin: -Tema.medida.margem
            Layout.rightMargin: -Tema.medida.margem
            clip: true
            contentHeight: colunas.y + colunas.implicitHeight + Tema.e6
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            SeguirFoco { rolagem: partePecas }

            GridLayout {
                id: colunas
                y: Tema.e2
                x: Tema.medida.margem
                width: partePecas.width - 2 * x
                columns: Tema.estreito ? 1 : 2
                columnSpacing: Tema.medida.entreCartoes
                rowSpacing: Tema.medida.entreCartoes
                ColumnLayout {
                    id: fila
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop
                    spacing: Tema.e3
                    Campo {
                        id: busca
                        objectName: "buscaEtiquetas"
                        icone: "busca"
                        camera: true
                        dica: "Buscar peça para incluir"
                        Layout.fillWidth: true
                        onConfirmado: tela.confirmarBusca()
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        CabecalhoLista {
                            id: titulos
                            visible: lista.count > 0 && !Tema.estreito
                            Layout.fillWidth: true
                            colunasDaLista: [{titulo:"Peça"}, {titulo:"Preço R$", largura:lista.larguraPreco, direita:true},
                                {titulo:"Etiquetas", largura:lista.larguraQuantidade, direita:true}, {titulo:"", largura:Tema.medida.alvo}]
                        }
                        ListaBase {
                            id: lista
                            objectName: "listaDeEtiquetas"
                            Layout.fillWidth: true
                            readonly property real larguraPreco: Tema.medida.linhaDupla * 2
                            readonly property real larguraQuantidade: Tema.medida.linhaDupla + Tema.e3
                            readonly property real espaco: partePecas.height - colunas.y - busca.height - resumo.height
                                - (titulos.visible ? titulos.height : 0) - fila.spacing * 2 - Tema.e3
                            readonly property real minimo: faixaBloqueadas.visible ? Tema.medida.linhaDupla + Tema.e6 : Tema.medida.linhaDupla * 2
                            readonly property real disponivel: espaco - (faixaBloqueadas.visible ? faixaBloqueadas.height + fila.spacing : 0)
                            // A lista tem rolagem própria. Embaixo dela continuam o resumo e as pendências.
                            Layout.preferredHeight: !count ? vazio.implicitHeight + Tema.e5
                                : Math.min(contentHeight, Math.max(minimo, disponivel))
                            model: tela.itens
                            seguirMouse: !activeFocus || !(ServicosDaTela.activeFocusItem instanceof TextInput)
                            // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
                            // O que falta acertar vem logo depois da última peça: a linha em que a pessoa digita não sai do lugar.
                            footer: Column {
                                width: lista.width
                                Rotulo {
                                    objectName: "acertoDaQuantidade"
                                    visible: text !== ""
                                    text: tela.acerto
                                    font: Tema.letra.apoio
                                    elide: Text.ElideNone
                                    wrapMode: Text.WordWrap
                                    width: parent.width
                                    topPadding: Tema.e2
                                    leftPadding: Tema.estreito ? Tema.e3 : Tema.medida.vaoLinha
                                    rightPadding: leftPadding
                                }
                                FolgaDoFim {
                                    objectName: "fimDeListaDeEtiquetas"
                                    // Uma fila curta já tem a folga acima do resumo.
                                    height: lista.count * Tema.medida.linhaDupla + Tema.margem <= lista.disponivel ? 0 : Tema.margem
                                }
                            }

                            delegate: LinhaBase {
                                id: linha
                                required property var modelData
                                required property int index
                                readonly property var e: modelData.etiqueta
                                // modelData é uma cópia. Ao rolar, a quantidade volta do item em edição.
                                readonly property var item: tela.itens[index] ?? modelData
                                ordemDaLinha: index
                                duasLinhas: true
                                nomeDaLinha: e.nome + " · " + e.codigo
                                onAbriuLinha: quantidade.focarSempre()
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: Tema.e1
                                    GridLayout {
                                        Layout.fillWidth: true
                                        columns: Tema.estreito ? 3 : 4
                                        rowSpacing: Tema.e1
                                        columnSpacing: Tema.estreito ? Tema.e2 : Tema.medida.vaoLinha
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            Layout.preferredWidth: 0
                                            Layout.columnSpan: Tema.estreito ? 3 : 1
                                            spacing: 0
                                            Text {
                                                text: linha.e.nome
                                                textFormat: Text.PlainText
                                                color: linha.corDoNome
                                                font: Qt.font({family:Tema.texto, weight:Tema.letra.rotulo.weight, pixelSize:Tema.letra.lista.pixelSize})
                                                wrapMode: Text.Wrap
                                                Layout.fillWidth: true
                                            }
                                            Text {
                                                text: ["cód. " + linha.e.codigo, linha.e.textoBarras && linha.e.textoBarras !== linha.e.codigo ?
                                                    "barras " + linha.e.textoBarras : ""].filter(x => !!x).join("  ·  ")
                                                textFormat: Text.PlainText
                                                color: linha.corDoApoio
                                                font: Tema.letra.apoio
                                                wrapMode: Text.Wrap
                                                Layout.fillWidth: true
                                            }
                                        }
                                        RowLayout {
                                            Layout.preferredWidth: Tema.estreito ? 0 : lista.larguraPreco
                                            Layout.fillWidth: Tema.estreito
                                            Chip {
                                                texto: linha.e.semPreco && !tela.ofertaDaLinha(linha.item) ? "sem preço" : ""
                                                color: Tema.rosa
                                                corTexto: Tema.vermelho
                                            }
                                            Text {
                                                visible: text !== ""
                                                text: tela.precoDaLinha(linha.item)
                                                textFormat: Text.PlainText
                                                color: linha.corDoTexto
                                                font: Tema.letra.lista
                                                horizontalAlignment: Text.AlignRight
                                                wrapMode: Text.Wrap
                                                Layout.fillWidth: true
                                            }
                                        }
                                        Campo {
                                            id: quantidade
                                            objectName: "campoQuantidadeEtiqueta"
                                            entrada.Accessible.name: "Etiquetas de " + linha.e.nome
                                            entrada.activeFocusOnTab: linha.entraNoTab
                                            numerico: true
                                            texto: linha.item.edicao ?? String(linha.item.quantidade)
                                            Layout.preferredWidth: lista.larguraQuantidade
                                            Layout.alignment: Qt.AlignVCenter
                                            onEditado: tela.mudarQuantidade(linha.index, texto)
                                        }
                                        Botao {
                                            tipo: "discreto"
                                            icone: "lixeira"
                                            Accessible.name: "Tirar " + linha.e.nome
                                            pequeno: true
                                            Layout.preferredWidth: Tema.medida.alvo
                                            leftPadding: 0
                                            rightPadding: 0
                                            activeFocusOnTab: linha.entraNoTab
                                            onClicked: tela.tirar(linha.index)
                                        }
                                    }
                                    Pilulas {
                                        id: escolhaDoPreco
                                        objectName: linha.e.oferta ? "precoDaEtiqueta" : ""
                                        visible: !!linha.e.oferta
                                        Layout.fillWidth: true
                                        nome: "Preço na etiqueta de " + linha.e.nome
                                        pequenas: true
                                        atual: tela.ofertaDaLinha(linha.item) ? "oferta" : "normal"
                                        modelo: !linha.e.oferta ? [] : [
                                            {id:"normal", nome: linha.e.semPreco ? "Sem preço" : "Normal  R$ " + linha.e.preco},
                                            {id:"oferta", nome: "Oferta  R$ " + linha.e.oferta.preco + " · " + linha.e.oferta.validade}
                                        ]
                                        onEscolhido: id => tela.escolherPreco(linha.item, id)
                                    }

                                }
                            }
                            EstadoVazio {
                                id: vazio
                                objectName: "vazioDeEtiquetas"
                                width: lista.width
                                anchors.centerIn: parent
                                visible: !lista.count
                                titulo: "Quais peças?"
                                texto: (Tema.celular ? "Digite o código ou o nome da peça, ou use a câmera (cada leitura é mais uma etiqueta). "
                                    : "Passe o leitor no código de barras da peça (cada passada é mais uma etiqueta) ou digite o nome e Enter. ")
                                    + "Na compra lançada e no cadastro da peça também tem o botão Etiquetas."
                            }
                        }
                    }
                    GridLayout {
                        id: resumo
                        objectName: "resumoDeEtiquetas"
                        Layout.fillWidth: true
                        columns: Tema.fino ? 1 : 2
                        rowSpacing: Tema.e1
                        Nota {
                            objectName: "totalDeEtiquetas"
                            visible: text !== ""
                            // O motivo completo permanece no pé da lista, sem mover a linha em edição.
                            text: tela.pelaMetade ? "Complete a quantidade"
                                : tela.passouDoLimite ? "Até " + tela.milhar(tela.maximoPorImpressao) + " por vez"
                                : tela.acerto !== "" ? "Confira o ajuste em mm"
                                : tela.total > 0 ? tela.resumoDaFila : ""
                            font: Tema.letra.corpo
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                        LinkAcao {
                            text: "Folha e ajuste"
                            Layout.alignment: Qt.AlignRight
                            onClicked: tela.parte = "folha"
                        }
                    }
                    Faixa {
                        visible: tela.bloqueadas.length > 0
                        id: faixaBloqueadas
                        readonly property bool ehAviso: true
                        ProtecaoAviso { parent: faixaBloqueadas.notaDoSubtitulo }
                        // A faixa fica fixa. Só o título encaminha o arrasto
                        // à lista de peças, sem cobrir a contagem nem os motivos.
                        PointHandler {
                            id: arrasteTitulo
                            parent: faixaBloqueadas.rotuloDoTitulo
                            readonly property TravaRolagem externa: TravaRolagem {
                                origem: arrasteTitulo.active ? partePecas : null
                            }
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
                        espacamento: Tema.e2
                        preenchimento: Tema.e3
                        Layout.fillWidth: true
                        // Mais pendências que espaço precisam de rolagem, inclusive até a última ação.
                        Flickable {
                            ArrastoLista {}
                            id: pendencias
                            objectName: "pendenciasDasEtiquetas"
                            Layout.fillWidth: true
                            readonly property real espaco: Math.min(tela.height * 0.45, lista.espaco - fila.spacing - lista.minimo)
                            Layout.preferredHeight: Math.min(contentHeight, Math.max(Tema.medida.linhaDupla,
                                espaco - 2 * faixaBloqueadas.preenchimento - faixaBloqueadas.rotuloDoTitulo.height - faixaBloqueadas.espacamento))
                            contentHeight: presas.implicitHeight
                            boundsBehavior: Flickable.StopAtBounds
                            clip: true
                            ScrollBar.vertical: ScrollBar {}
                            SeguirFoco { rolagem: pendencias }
                            Column {
                                id: presas
                                width: pendencias.width
                                Repeater {
                                    model: tela.bloqueadas
                                    // Linhas alternadas (V-6), como a lista de etiquetas acima.
                                    delegate: Rectangle {
                                        id: travada
                                        required property var modelData
                                        required property int index
                                        readonly property bool par: (index + 1) % 2 === 0
                                        color: travada.par ? Tema.zebra : Tema.cartao
                                        palette.window: Tema.superficie(color)
                                        radius: 0
                                        width: parent.width
                                        implicitHeight: conteudoTravada.implicitHeight + Tema.e4
                                        ColumnLayout {
                                        id: conteudoTravada
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.verticalCenter: parent.verticalCenter
                                        anchors.leftMargin: Tema.e3
                                        anchors.rightMargin: Tema.e3
                                        spacing: Tema.e1
                                        Text {
                                            text: travada.modelData.etiqueta.nome + " · " + tela.quantidadeDaPresa(travada.modelData)
                                            textFormat: Text.PlainText
                                            color: Tema.tintaNo(travada.color)
                                            font: Tema.letra.rotulo
                                            wrapMode: Text.Wrap
                                            Layout.fillWidth: true
                                        }
                                        Text {
                                            readonly property bool ehAviso: true
                                            ProtecaoAviso {}
                                            text: travada.modelData.etiqueta.bloqueio
                                            textFormat: Text.PlainText
                                            color: Tema.tintaSuaveNo(travada.color)
                                            font: Tema.letra.apoio
                                            wrapMode: Text.WordWrap
                                            Layout.fillWidth: true
                                        }
                                        Flow {
                                            spacing: Tema.e2
                                            Layout.fillWidth: true
                                            Botao {
                                                text: travada.modelData.etiqueta.semPrevia ? "Tentar de novo" : "Ver duplicatas"
                                                tipo: "secundario"
                                                pequeno: true
                                                onClicked: {
                                                    const e = travada.modelData.etiqueta
                                                    if (e.semPrevia)
                                                        tela.reconferirBloqueadas()
                                                    else
                                                        tela.verDuplicatas(e.codigo, e.textoBarras)
                                                }
                                            }
                                            Botao {
                                                visible: !travada.modelData.etiqueta.semPrevia
                                                text: "Abrir a peça"
                                                tipo: "secundario"
                                                pequeno: true
                                                onClicked: tela.abrirPeca(travada.modelData.etiqueta.produtoId)
                                            }
                                            Botao {
                                                text: "Tirar"
                                                tipo: "discreto"
                                                pequeno: true
                                                onClicked: tela.tirarBloqueada(travada.index)
                                            }
                                        }
                                        }
                                    }
                                }
                            }
                        }
                    }

                }
                Faixa {
                    id: amostra
                    objectName: "naEtiqueta"
                    titulo: "Na etiqueta"
                    emDestaque: true
                    Layout.alignment: Qt.AlignTop
                    Layout.fillWidth: true
                    Layout.preferredWidth: Tema.estreito ? 0 : (colunas.width - colunas.columnSpacing) * 0.37
                    Layout.maximumWidth: Tema.estreito ? Number.POSITIVE_INFINITY : Layout.preferredWidth
                    Layout.minimumWidth: Tema.estreito ? 0 : Layout.preferredWidth
                    Marcar { text: "Código de barras"; checked: tela.comBarras; onToggled: tela.comBarras = checked }
                    Marcar { text: "Nome da loja"; checked: tela.comLoja; onToggled: tela.comLoja = checked }
                    // Prévia da primeira etiqueta.
                    Rectangle {
                        visible: tela.itens.length > 0 && !!tela.m
                        id: previa
                        readonly property var oferta: tela.ofertaDaLinha(tela.itens[0])
                        readonly property var e: tela.itens.length > 0 ? tela.itens[0].etiqueta : null
                        readonly property var mm: tela.m || { largura: 63.5, altura: 25.4 }
                        readonly property real escala: Math.max(0, amostra.width - 2 * amostra.preenchimento) / mm.largura
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: mm.largura * escala
                        implicitHeight: mm.altura * escala
                        radius: Tema.e2
                        color: Tema.tintaDoAbismo
                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 1.6 * previa.escala
                            spacing: 0
                            Text {
                                visible: tela.comLoja
                                text: (tela.daLoja.loja || "").toUpperCase()
                                textFormat: Text.PlainText
                                color: Tema.abismo
                                font.family: Tema.texto
                                font.weight: Tema.letra.rotulo.weight
                                font.pixelSize: Math.max(Tema.e1, 2.0 * previa.escala)
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Text {
                                text: previa.e ? previa.e.nome : ""
                                textFormat: Text.PlainText
                                color: Tema.abismo
                                font.family: Tema.texto
                                font.weight: Tema.letra.rotulo.weight
                                font.pixelSize: Math.max(Tema.e1, (previa.mm.altura < 23 ? 2.3 : 2.7) * previa.escala)
                                wrapMode: Text.WordWrap
                                maximumLineCount: previa.mm.altura < 23 && tela.comBarras ? 1 : 2
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Item { Layout.fillHeight: true }
                            RowLayout {
                                Layout.fillWidth: true
                                Text {
                                    objectName: "precoNaPrevia"
                                    text: tela.precoDaLinha(tela.itens[0])
                                    fontSizeMode: Text.HorizontalFit
                                    minimumPixelSize: Tema.e1
                                    textFormat: Text.PlainText
                                    color: Tema.abismo
                                    font.family: Tema.texto
                                    font.weight: Tema.letra.numero.weight
                                    font.pixelSize: (previa.mm.altura < 23 ? 3.9 : previa.mm.altura > 30 ? 6 : 4.6) * previa.escala * (tela.comBarras ? 1 : 1.25)
                                    Layout.fillWidth: true
                                }
                                Column {
                                    Layout.alignment: Qt.AlignBottom
                                    Layout.maximumWidth: previa.width * 0.46
                                    Text {
                                        objectName: "validadeNaPrevia"
                                        visible: !!previa.oferta
                                        text: previa.oferta ? previa.oferta.validade : ""
                                        textFormat: Text.PlainText
                                        color: Tema.abismo
                                        font.family: Tema.texto
                                        font.weight: Tema.letra.numero.weight
                                        font.pixelSize: Math.max(Tema.e1, 1.9 * previa.escala)
                                        anchors.right: parent.right
                                    }
                                    Text {
                                        text: previa.e ? "cód. " + previa.e.codigo : ""
                                        textFormat: Text.PlainText
                                        color: Tema.abismo
                                        font.family: Tema.texto
                                        font.pixelSize: Math.max(Tema.e1, 2.0 * previa.escala)
                                        width: Math.min(implicitWidth, previa.width * 0.46)
                                        elide: Text.ElideRight
                                        anchors.right: parent.right
                                    }
                                }
                            }
                            // Barras
                            Item {
                                visible: tela.comBarras
                                Layout.fillWidth: true
                                implicitHeight: (previa.mm.altura < 23 ? 5 : previa.mm.altura > 30 ? 11 : 6.6) * previa.escala
                                Row {
                                    readonly property real modulo: previa.e?.barras && tela.m ? tela.larguraDaBarra(previa.e.barras.length) * previa.escala : 1
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    height: parent.height
                                    Repeater {
                                        model: previa.e?.barras && tela.comBarras ? previa.e.barras.split("") : []
                                        delegate: Rectangle {
                                            required property var modelData
                                            width: parent.modulo
                                            height: parent.height
                                            color: Tema.abismo
                                            opacity: modelData === "1" ? 1 : 0
                                        }
                                    }
                                }
                            }
                            Text {
                                visible: tela.comBarras
                                text: previa.e?.textoBarras || ""
                                textFormat: Text.PlainText
                                // H22 (7.2): a prévia é sempre branca (o papel): cor fixa
                                // escura, como as outras linhas dela (no AMOLED, Tema.tinta
                                // é clara e o número sumia).
                                color: Tema.abismo
                                font.family: Tema.texto
                                font.pixelSize: Math.max(Tema.e1, 1.8 * previa.escala)
                                Layout.alignment: Qt.AlignHCenter
                            }
                        }
                    }

                }
            }
        }

        Flickable {
            ArrastoLista {}
            id: rolagemDaFolha
            objectName: "rolagemDaFolha"
            visible: tela.parte === "folha"
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.topMargin: -Tema.e2
            Layout.leftMargin: -Tema.medida.margem
            Layout.rightMargin: -Tema.medida.margem
            contentHeight: lado.y + lado.implicitHeight + Tema.margem
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            SeguirFoco { rolagem: rolagemDaFolha }
            FolgaDoFim { objectName: "fimDeRolagemDaFolha"; y: lado.y + lado.implicitHeight }

            GridLayout {
                id: lado
                y: Tema.e2
                x: Tema.medida.margem
                width: rolagemDaFolha.width - 2 * x
                columns: Tema.estreito ? 1 : 2
                columnSpacing: Tema.medida.entreCartoes
                rowSpacing: Tema.medida.entreCartoes
                Faixa {
                    id: papel
                    objectName: "folhaEtiquetas"
                    preenchimento: tela.compacta ? Tema.e3 : Tema.e4
                    espacamento: Tema.e2
                    Layout.alignment: Qt.AlignTop
                    Layout.fillWidth: true
                    Layout.preferredWidth: Tema.estreito ? 0 : (lado.width - lado.columnSpacing) * 0.41
                    Layout.maximumWidth: Tema.estreito ? Number.POSITIVE_INFINITY : Layout.preferredWidth
                    Layout.minimumWidth: Tema.estreito ? 0 : Layout.preferredWidth
                    GridLayout {
                        Layout.fillWidth: true
                        columns: tituloFolha.implicitWidth + inicioFolha.implicitWidth + columnSpacing <= width ? 2 : 1
                        columnSpacing: Tema.e2
                        rowSpacing: Tema.e1
                        Rotulo {
                            id: tituloFolha
                            text: "Folha de etiquetas"
                            font: Tema.letra.tituloCartao
                            color: papel.corTitulo
                            Layout.fillWidth: true
                        }
                        Chip {
                            id: inicioFolha
                            texto: "Começar na etiqueta " + tela.inicio
                            color: Tema.zebra
                            corTexto: Tema.acao
                        }
                    }
                    Rectangle {
                        id: folha
                        objectName: "papelA4"
                        Layout.alignment: Qt.AlignHCenter
                        // A4 e as medidas do modelo são milímetros, como na impressão.
                        readonly property real escala: Math.max(0, Math.min((papel.width - 2 * papel.preenchimento) / 210,
                            Math.max(Tema.medida.linhaDupla * 4, rolagemDaFolha.height - lado.y - Tema.medida.linhaDupla * 2) / 297))
                        implicitWidth: 210 * escala
                        implicitHeight: 297 * escala
                        radius: Tema.e1
                        color: Tema.tintaDoAbismo
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Table
                        Accessible.name: "Primeira etiqueta livre"
                        Accessible.description: "Etiqueta " + cursor + ". Mova com as setas e confirme com Enter."
                        property int cursor: 1
                        onActiveFocusChanged: if (activeFocus) cursor = tela.inicio
                        Keys.onPressed: e => {
                            if (!tela.m) return
                            const passo = {[Qt.Key_Right]:1, [Qt.Key_Left]:-1, [Qt.Key_Down]:tela.m.colunas, [Qt.Key_Up]:-tela.m.colunas}[e.key]
                            if (passo !== undefined)
                                cursor = Math.max(1, Math.min(tela.porFolha, cursor + passo))
                            else if ([Qt.Key_Space, Qt.Key_Enter, Qt.Key_Return].includes(e.key))
                                tela.inicio = cursor
                            else return
                            e.accepted = true
                        }
                        Repeater {
                            model: tela.m ? tela.porFolha : 0
                            delegate: Rectangle {
                                id: celula
                                required property int index
                                readonly property int col: index % tela.m.colunas
                                readonly property int lin: Math.floor(index / tela.m.colunas)
                                readonly property bool usada: index + 1 < tela.inicio
                                readonly property bool vai: index + 1 >= tela.inicio && index + 1 < tela.inicio + tela.total
                                objectName: "celulaEtiqueta"
                                x: (tela.m.esquerda + col * (tela.m.largura + tela.m.espacoH)) * folha.escala
                                y: (tela.m.topo + lin * (tela.m.altura + tela.m.espacoV)) * folha.escala
                                width: Math.max(0, tela.m.largura * folha.escala - Tema.e1 / 2)
                                height: Math.max(0, tela.m.altura * folha.escala - Tema.e1 / 2)
                                radius: Tema.e1
                                color: usada ? Tema.tintaSuave : vai ? Tema.acao : Tema.zebra
                                border.width: folha.activeFocus && folha.cursor === index + 1 ? Tema.medida.trave / 2 : 0
                                border.color: Tema.tintaNo(color)
                                Text {
                                    anchors.centerIn: parent
                                    textFormat: Text.PlainText
                                    text: index + 1
                                    color: Tema.tintaNo(parent.color)
                                    font: Tema.letra.selo
                                }
                                HoverHandler { cursorShape: Qt.PointingHandCursor }
                                PressaoLinha { id: pressaoLinha1 }
                                TapHandler {
                                    onTapped: p => {
                                        if (!pressaoLinha1.clique(p)) return
                                        folha.forceActiveFocus(Qt.MouseFocusReason)
                                        folha.cursor = celula.index + 1
                                        tela.inicio = folha.cursor
                                    }
                                }
                            }
                        }
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: Tema.e3
                        Repeater {
                            model: [{texto:"Usadas",cor:Tema.tintaSuave}, {texto:"Vão sair",cor:Tema.acao}, {texto:"Livres",cor:Tema.zebra}]
                            delegate: Row {
                                required property var modelData
                                spacing: Tema.e1
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: Tema.e3
                                    height: width
                                    radius: Tema.e1
                                    color: modelData.cor
                                }
                                Nota { text: modelData.texto; font: Tema.letra.apoio }
                            }
                        }
                    }
                    Nota {
                        visible: tela.folhas > 1
                        text: "Continua em mais " + (tela.folhas - 1) + (tela.folhas === 2 ? " folha." : " folhas.")
                        Layout.fillWidth: true
                    }
                }
                ColumnLayout {
                    Layout.alignment: Qt.AlignTop
                    Layout.fillWidth: true
                    spacing: Tema.medida.entreCartoes
                    Faixa {
                        objectName: "formatoFolha"
                        titulo: "Formato"
                        preenchimento: papel.preenchimento
                        espacamento: papel.espacamento
                        Layout.fillWidth: true
                        Selecao {
                            id: modeloFolha
                            objectName: "modeloFolha"
                            rotulo: "Modelo da folha"
                            Layout.fillWidth: true
                            modelo: tela.opcoes ? tela.opcoes.modelos.map(x => x.nome) : []
                            indice: tela.opcoes ? tela.opcoes.modelos.findIndex(x => x.id === tela.modelo) : -1
                            onEscolhido: if (indice >= 0) tela.mudarModelo(tela.opcoes.modelos[indice].id)
                        }
                        Nota {
                            text: tela.m ? tela.m.detalhe : ""
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                        }
                        Nota {
                            text: "Se a folha já foi usada, clique na primeira etiqueta livre."
                            font: Tema.letra.corpo
                            Layout.fillWidth: true
                        }
                    }
                    Faixa {
                        objectName: "ajusteFino"
                        titulo: "Ajuste fino da impressora"
                        preenchimento: papel.preenchimento
                        espacamento: papel.espacamento
                        Layout.fillWidth: true
                        GridLayout {
                            columns: Tema.fino ? 1 : 2
                            columnSpacing: Tema.e3
                            rowSpacing: Tema.e3
                            uniformCellWidths: true
                            Layout.fillWidth: true
                            Campo { id: ajusteX; onEditado: tela.mudouLista(); rotulo: "Para a direita"; sufixo: "mm"; numerico: true; maximo: 5; dica: "0"; Layout.fillWidth: true }
                            Campo { id: ajusteY; onEditado: tela.mudouLista(); rotulo: "Para baixo"; sufixo: "mm"; numerico: true; maximo: 5; dica: "0"; Layout.fillWidth: true }
                        }
                        Nota {
                            text: "Imprima numa folha comum, ponha por cima da folha de etiquetas contra a luz e veja quanto precisa mover. Use menos (−) para o outro lado."
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                        }
                    }

                    Nota {
                        text: tela.acerto !== "" ? tela.acerto : tela.total === 0 ? "Nenhuma etiqueta na fila."
                              : tela.resumoDaFila + " · começa na " + tela.inicio
                        font: Tema.letra.corpo
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                    }
                }
            }
        }
    }

    readonly property string resumoDaFila: milhar(total) + (total === 1 ? " etiqueta na fila" : " etiquetas na fila")
                                         + " · " + folhas + (folhas === 1 ? " folha" : " folhas")

    EscolherPeca {
        id: escolher
        onEscolhida: id => tela.adicionar(id, 1)
    }

    StackView.onActivated: {
        if (ServicosDaTela.retornandoDeF11)
            return
        // De volta de onde se resolve o código (caso 4): confere de novo.
        reconferirBloqueadas()
        Qt.callLater(focarParte)
    }
    BuscasDaTela { id: buscas; nomeDaTela: "busca/TelaEtiquetas" }
    StackView.onRemoved: buscas.sair()
    Component.onCompleted: {
        const comDestino = produtoId !== "" || compraId !== ""
        carregar()
        if (trabalhoDesativadoId === "") {
            buscas.iniciar()
            buscas.mostrar(busca, "etiquetas", "pecas", comDestino)
        }
    }
}
