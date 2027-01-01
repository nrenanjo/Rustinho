import QtQuick
import rustinho

// Os avisos do Início no abismo (0.9.20, 023 e 024 T085). O núcleo diz o que está pendente, com a frase, os botões e os
// 45 minutos (nucleo/src/servico/avisos.rs); aqui cada aviso vira uma pílula na fila, e o que a pessoa faz volta ao núcleo:
//
// - o clique na pílula dispensa, e não resolve: enquanto o problema durar, ela volta em 45 minutos. O botão leva, ou resolve;
// - só com o Início à vista. Sair dele recolhe as pílulas sem contar como dispensa, e o prazo que vence no meio de uma venda
//   espera a volta;
// - o que só informa passa sozinho, e a notícia sai com o clique: nenhum dos dois volta;
// - o modo seguro não vem daqui: ele vale em todas as telas, e quem o diz é a janela (Main);
// - o dispensado que ainda vale acende a luzinha (`temGuardados`), e `vendoGuardados` mostra todos. Rever não recomeça os 45
//   minutos.
//
// Sem o abismo (no celular, ou se ele não abrir), as mesmas pílulas vão para a `reserva`, que o Início mostra embaixo da busca.
Item {
    id: inicio
    // O Início é a tela à vista.
    property bool ativo: false
    // `trabalho_listar`: os rascunhos da queda e o relógio que voltou.
    property var trabalhos: ({})
    // Algo mudou por aqui: o Início relê tudo.
    signal mudou()

    readonly property bool temGuardados: entradas.some(e => e.guardado)
    property bool vendoGuardados: false
    function verGuardados(sim) {
        _fechados = []
        vendoGuardados = sim
        acertar()
    }

    // O que o núcleo mandou da última vez, e os `tela.<assunto>` que ele ainda guarda.
    property var lista: []
    property var dispensados: []
    // O que há para dizer agora, do menos ao mais importante: { assunto, texto, tipo, botoes, chaves, guardado, … }.
    property var entradas: []

    // As pílulas que estão na fila; os assuntos que a pessoa fechou enquanto revia os guardados; e os que esperam uma janelinha
    // que o botão deles abriu.
    property var _postas: []
    property var _fechados: []
    property var _emUso: []
    readonly property string _marcaNaFila: "inicio."
    property bool _pronto: false
    Component.onCompleted: {
        _pronto = true
        if (ativo)
            Qt.callLater(_chegar)
    }
    // A tela fica ativa um instante antes de ser a de cima da pilha, e a fila guarda de quem é cada botão: espera ela chegar.
    property bool _aVista: false
    function _chegar() {
        _aVista = ativo
        acertar()
    }

    readonly property DestinosDosAvisos destinos: DestinosDosAvisos {}
    readonly property var daLoja: ServicosDaTela.estado
    readonly property var daQueda: ServicosDaTela.rascunhosDaQueda
    // O que a pessoa dispensou e o núcleo não guarda.
    readonly property var tirados: ServicosDaTela.avisosTirados
    readonly property string pessoa: daLoja.usuario ? daLoja.usuario.id || "" : ""
    // O que não deu certo ao guardar a volta do relógio. O Início relê a cada 20 s, e o mesmo motivo se diz uma vez só.
    property string _erroDoRelogio: ""

    // ---- O núcleo ----
    readonly property string canal: "avisos-" + Api.novaChave()
    property var porDispensar: []
    property bool conferindo: false
    property int leitura: 0
    function ler() {
        ++leitura
        aplicar(_perguntar())
    }
    function aplicar(r) {
        if (r === null) {
            acertar()
            return
        }
        // Ler não grava. Se o relógio voltou entre duas conferências, guardar a ocorrência antes de mostrar a hora e
        // oferecer a confirmação.
        const pendente = a => a.id === "relogio_contas" && !a.alvo
        if (r.avisos.some(pendente)) {
            const registro = Api.chamar("aviso_relogio_observado")
            if (registro.ok)
                r = _perguntar() || r
            else if (registro.erro !== _erroDoRelogio)
                ServicosDaTela.avisar(registro.erro, "erro")
            _erroDoRelogio = registro.ok ? "" : registro.erro
        }
        lista = r.avisos.filter(a => !pendente(a))
        dispensados = r.dispensados || []
        // O que acabou não fica lembrado: se voltar, é outra ocorrência.
        ServicosDaTela.guardarAvisosTirados(tirados.filter(t => t.pessoa !== pessoa || t.id === "" || t.id.startsWith("tela.")
                                                                || lista.some(a => a.id === t.id)))
        acertar()
    }
    function _perguntar() {
        const r = Api.chamar("avisos_do_dia", { comDispensados: true })
        if (!r.ok || !r.dados)
            return null
        return Array.isArray(r.dados) ? { avisos: r.dados, dispensados: [] } : r.dados
    }

    // ---- A pessoa dispensou ----
    function _dispensar(e, conferencia) {
        for (const c of e.chaves) {
            const d = { id: c.id, marca: c.marca }
            if (conferencia !== undefined && !c.id.startsWith("tela."))
                d.conferencia = conferencia
            const r = c.id !== "" ? Api.chamar("aviso_dispensar", d) : null
            // No modo seguro nada se grava, e a queda só esta janela conhece: vale enquanto o Rustinho estiver aberto.
            if (!r || !r.ok || !r.dados || r.dados.dispensado !== true)
                ServicosDaTela.guardarAvisosTirados(tirados.filter(t => !_mesma(t, c))
                    .concat([{ pessoa: pessoa, id: c.id, marca: c.marca, em: Date.now() }]))
        }
    }
    // A dispensa recalcula os avisos atuais, inclusive os códigos de todas as
    // peças. Fazer a conferência no leitor. Só a gravação volta à janela.
    function conferirFila() {
        if (conferindo || !porDispensar.length)
            return
        conferindo = true
        const sessao = daLoja.geracaoBusca
        Api.consultar(canal + "-dispensa", "avisos_do_dia", {conferirDispensa:true}, r => {
            conferindo = false
            const lote = porDispensar
            porDispensar = []
            if (sessao !== daLoja.geracaoBusca)
                return
            for (const e of lote)
                _dispensar(e, r.ok ? r.dados.conferencia : "")
            reler()
        })
    }
    function reler() {
        if (!daLoja.geracaoBusca) {
            ler()
            return
        }
        if (!ativo || conferindo)
            return
        const pedido = ++leitura, sessao = daLoja.geracaoBusca
        Api.consultar(canal, "avisos_do_dia", {comDispensados:true, paraInicio:true}, r => {
            if (!ativo || sessao !== daLoja.geracaoBusca || pedido !== leitura || conferindo)
                return
            const atual = Api.chamar("avisos_do_dia", {somenteAcesso:true})
            const antes = r.ok && r.dados?.acesso
            if (!antes || !atual.ok || !atual.dados || ["pessoa","gerente","financeiro","simultaneidade"]
                    .some(k => antes[k] !== atual.dados[k])) {
                lista = []
                dispensados = []
                janelaDosDetalhes.close()
                acertar()
                return
            }
            aplicar(r.dados)
        })
    }
    function _mesma(t, c) {
        return t.pessoa === pessoa && t.id === c.id && t.marca === c.marca
    }
    // O relógio que voltou não esconde nada: na dúvida, o aviso aparece.
    function _tirada(c, paraSempre) {
        return tirados.some(t => _mesma(t, c) && (paraSempre || (Date.now() >= t.em && Date.now() - t.em < 45 * 60 * 1000)))
    }

    // ---- O que há para dizer ----
    function _montar() {
        const quantos = {}
        for (const a of lista)
            quantos[a.assunto || a.id] = (quantos[a.assunto || a.id] || 0) + 1
        const grupos = []
        for (const a of lista) {
            if (a.classe === "estado")
                continue
            // Vários do mesmo assunto viram uma pílula só quando há uma frase que fala de todos; sem ela, cada um tem a sua.
            const assunto = quantos[a.assunto || a.id] > 1 && !a.juntos ? a.id : a.assunto || a.id
            const g = grupos.find(x => x.assunto === assunto)
            if (g)
                g.avisos.push(a)
            else
                grupos.push({ assunto: assunto, avisos: [a] })
        }
        const todas = _daTela().concat(grupos.map(_doNucleo)).filter(e => e !== null)
        return todas.map((e, i) => Object.assign(e, { ordem: i })).sort((a, b) => a.peso - b.peso || a.ordem - b.ordem)
    }
    // O mais grave fica embaixo, que é a parte da lista que abre à vista.
    function _peso(a) {
        return a.grave || a.categoria === "critica" ? 5 : a.parado ? 4
             : ({ informa: 0, noticia: 1, dia: 2 })[a.classe] ?? 3
    }
    function _doNucleo(g) {
        const a = g.avisos[0], soConta = a.classe === "informa" || a.classe === "noticia"
        const juntos = g.avisos.length > 1 ? a.juntos : null
        const chaves = g.avisos.map(x => ({ id: x.id, marca: x.marca || "" }))
        if (soConta && chaves.every(c => _tirada(c, true)))
            return null
        // Depois da queda, a pílula com o "Continuar" já diz tudo.
        if (a.id.startsWith("queda_sem_pendencia.") && daQueda.length > 0)
            return null
        const grave = g.avisos.some(x => _peso(x) >= 5)
        return { assunto: g.assunto, aviso: a, chaves: chaves,
                 texto: juntos ? juntos.frase : a.frase || a.resumo || a.tituloLongo || a.titulo || "",
                 tipo: a.classe === "informa" ? "info" : grave ? "erro" : "acao",
                 peso: Math.max(...g.avisos.map(_peso)),
                 guardado: g.avisos.every((x, i) => x.guardado === true || _tirada(chaves[i], false)),
                 botoes: (juntos ? [juntos.botao] : _botoes(a)).filter(b => b && b.nome && (b.acao !== "abrir" || destinos.sabe(b))) }
    }
    // Os botões da frase e, quando o aviso tem um quadro ou um jeito de resolver que não está neles, o caminho até lá.
    function _botoes(a) {
        const b = Array.from(a.botoes || [])
        if (a.classe !== "acao" || b.length === 0 || b.some(x => x.acao === "detalhes"))
            return b
        if ((a.detalhes || []).length > 0)
            return b.length === 1 ? [b[0], { nome: "Detalhes", acao: "detalhes" }]
                                  : b.map(x => x.acao === "abrir" ? { nome: x.nome, acao: "detalhes" } : x)
        if (b.length === 1 && a.resolver && b[0].acao === "abrir")
            return [{ nome: a.resolver, acao: "resolver" }, b[0]]
        return b
    }
    // O que só o computador sabe: a queda, a senha nova que não valeu e o relógio atrasado.
    function _daTela() {
        const daTela = (assunto, texto) => {
            const c = { id: "tela." + assunto, marca: "" }
            return { assunto: "tela." + assunto, aviso: null, chaves: [c], texto: texto, tipo: "acao", peso: 3,
                     guardado: dispensados.includes(c.id) || _tirada(c, false), botoes: [] }
        }
        const l = [], q = daQueda
        if (daLoja.senhaNovaNaoValeu)
            l.push(daTela("senha_nova", daLoja.senhaNovaNaoValeu))
        if (trabalhos && trabalhos.relogioRecuado && !lista.some(a => a.id === "relogio_contas"))
            l.push(daTela("relogio", "O relógio deste computador está atrasado. Nenhum rascunho foi perdido."))
        // A queda já oferece continuar. O assistente retoma o lote desta pessoa neste caixa.
        if ((trabalhos?.meus || []).some(t => t.tipo === "pendencias_xml" && !q.includes(t.id)
                                             && (!t.usuarioId || t.usuarioId === pessoa))) {
            const lote = daTela("lote_xml", "Você tem um lote de XML em andamento.")
            lote.botoes = [{ nome: "Continuar", acao: "abrir", funcao: "pecas", secao: "pendencias_xml" }]
            l.push(lote)
        }
        if (q.length > 0) {
            const c = { id: "", marca: "queda:" + q.join() }
            l.push({ assunto: "queda", aviso: null, chaves: [c], tipo: "acao", peso: 4, guardado: _tirada(c, false),
                     texto: q.length === 1 ? "Você tinha 1 rascunho em andamento quando o Rustinho fechou. Está guardado."
                                           : "Você tinha " + q.length + " rascunhos em andamento quando o Rustinho fechou. Tudo guardado.",
                     botoes: [{ nome: "Continuar", acao: "continuar" }, { nome: "Agora não", acao: "agora_nao" }] })
        }
        return l
    }

    // ---- A fila ----
    readonly property FilaDoAbismo reserva: FilaDoAbismo { prazo: 5000 }
    readonly property bool naReserva: fila === reserva && reserva.itens.count > 0
    readonly property var fila: ServicosDaTela.avisosDoAbismo || reserva
    property var _filaDeAntes: null
    function _tirarDaFila() {
        const postas = _postas
        _postas = []
        for (const e of postas)
            if (_filaDeAntes)
                _filaDeAntes.retirar(_marcaNaFila + e.assunto)
    }
    function acertar() {
        if (!_pronto)
            return
        entradas = _montar()
        if (vendoGuardados && !entradas.some(e => e.guardado && !_fechados.includes(e.assunto)))
            vendoGuardados = false
        if (_filaDeAntes !== fila)
            _tirarDaFila()
        _filaDeAntes = fila
        const valem = !_aVista ? [] : entradas.filter(e => !_emUso.includes(e.assunto) && e.assunto !== _backupDe
                                                         && !porDispensar.some(p => p.assunto === e.assunto)
                                                         && (!e.guardado || (vendoGuardados && !_fechados.includes(e.assunto))))
        const acabaram = _postas.filter(p => !valem.some(e => e.assunto === p.assunto))
        _postas = valem
        for (const e of acabaram)
            fila.retirar(_marcaNaFila + e.assunto)
        for (const e of valem) {
            const [um, dois] = e.botoes
            fila.manter(_marcaNaFila + e.assunto, e.texto, e.tipo,
                        { botao: um ? um.nome : "", acao: um ? () => inicio._fazer(e, um) : null,
                          outro: dois ? dois.nome : "", outraAcao: dois ? () => inicio._fazer(e, dois) : null })
        }
    }
    Connections {
        target: inicio.fila
        function onSaiu(assunto, por) {
            const e = inicio._postas.find(p => inicio._marcaNaFila + p.assunto === assunto)
            if (!e)
                return
            inicio._postas = inicio._postas.filter(p => p !== e)
            if (por === "toque" || por === "tempo") {
                if (e.guardado)
                    inicio._fechados = inicio._fechados.concat(e.assunto)
                else if (inicio.daLoja.geracaoBusca && e.aviso) {
                    inicio.porDispensar = inicio.porDispensar.concat([e])
                    inicio.conferirFila()
                    return
                } else
                    inicio._dispensar(e)
            }
            if (por !== "pessoa")
                Qt.callLater(inicio.reler)
        }
    }

    onAtivoChanged: {
        if (ativo) {
            Qt.callLater(_chegar)
            return
        }
        _aVista = false
        _emUso = []
        verGuardados(false)
    }
    onFilaChanged: acertar()
    onTrabalhosChanged: acertar()
    onDaQuedaChanged: acertar()
    onDaLojaChanged: acertar()
    Connections {
        target: ServicosDaTela
        // A janelinha que o botão abriu fechou: o que não se resolveu volta.
        function onTemJanelinhaAbertaChanged() { if (!ServicosDaTela.temJanelinhaAberta) volta.restart() }
        function onGuiaAtivaChanged() { if (!ServicosDaTela.guiaAtiva) volta.restart() }
    }
    // Trocou a pessoa: os avisos da outra podem ter nome e valor.
    onPessoaChanged: {
        ++leitura
        porDispensar = []
        conferindo = false
        lista = []
        dispensados = []
        _emUso = []
        janelaDosDetalhes.close()
        verGuardados(false)
        if (_pronto && ativo && pessoa !== "")
            Qt.callLater(() => inicio.mudou())
    }
    Component.onDestruction: {
        Api.esquecer(canal)
        Api.esquecer(canal + "-dispensa")
        _pronto = false
        _tirarDaFila()
    }

    // ---- Os botões ----
    // A pílula espera a janelinha que o botão abre. Se nenhuma abriu, ou quando ela fecha, o Início relê.
    Timer {
        id: volta
        interval: 700
        onTriggered: {
            if (ServicosDaTela.temJanelinhaAberta || ServicosDaTela.guiaAtiva || janelaDosDetalhes.visible || inicio._emUso.length === 0)
                return
            inicio._emUso = []
            inicio.mudou()
        }
    }
    function _esperar(e) {
        _emUso = _emUso.concat(e.assunto)
        volta.restart()
    }
    DesfazerLoteXml { id: perguntaDoLote }
    // O quadro com a explicação e as linhas. A janelinha é provisória: o conteúdo vai para dentro do abismo.
    JanelinhaDoConteudo {
        id: janelaDosDetalhes
        objectName: "janelinhaDoAviso"
        DetalhesDoAviso { id: detalhes }
    }

    function _fazer(e, b) {
        const a = e.aviso
        if (b.acao === "continuar" || b.acao === "agora_nao")
            _responderQueda(b.acao === "continuar")
        else if (b.acao === "detalhes")
            _mostrarDetalhes(e)
        else if (b.acao === "resolver")
            _resolver(a)
        else if (b.acao === "fazer_backup")
            _fazerBackup(e)
        else if (b.acao === "desfazer_lote")
            _desfazerLote(e, b)
        // A guia pede o dado ali mesmo, ou leva direto ao campo, e volta quando o núcleo confirma o que foi salvo.
        else if (b.acao === "guia" && ServicosDaTela.guiar(b.alvo, "", () => inicio.mudou(), "Estado e CNPJ da loja salvos."))
            _esperar(e)
        else
            _levar(e, b)
    }
    function _levar(e, b) {
        // Com uma janelinha que não pode fechar, ninguém sai do lugar, e a pílula volta na próxima leitura.
        if (!ServicosDaTela.janelinhasDaoLugar())
            return
        // A notícia acaba no clique, também no do botão. "Ver a lista" do que o assistente associou marca o lote como visto.
        if (e.aviso?.id === "xml_certezas")
            _resolver(e.aviso)
        else if (e.aviso?.classe === "noticia")
            _dispensar(e)
        destinos.levar(b, e.aviso)
    }
    function _resolver(a) {
        const r = Api.chamar("aviso_resolver", { id: a.id, alvo: a.alvo || "" })
        if (!r.ok)
            ServicosDaTela.avisar(r.erro, "erro")
        mudou()
    }
    function _mostrarDetalhes(e) {
        const a = e.aviso, botoes = []
        const abre = (a.botoes || []).find(b => b.acao === "abrir")
        if (a.resolver)
            botoes.push({ nome: a.resolver, tipo: "principal", fazer: () => inicio._resolver(a) })
        if (a.acao) {
            const b = abre || { nome: a.acao, acao: "abrir", funcao: a.funcao, secao: a.secao, vista: "", alvo: a.alvo }
            botoes.push({ nome: a.acao, tipo: botoes.length === 0 ? "principal" : "secundario", fazer: () => inicio.destinos.levar(b, a) })
        }
        _esperar(e)
        detalhes.aviso = a
        detalhes.botoes = botoes
        janelaDosDetalhes.open()
        janelaDosDetalhes.focarNaSeta()
    }
    function _desfazerLote(e, b) {
        _esperar(e)
        perguntaDoLote.pedir(b.alvo.slice(b.alvo.indexOf(":") + 1), r => {
            if (r.ok)
                ServicosDaTela.avisar("Lote desfeito. Os itens voltaram para as pendências.", "ok")
            else if (r.campo === "gerente")
                ServicosDaTela.avisar("Para desfazer um lote com itens descartados, um gerente precisa confirmar.", "erro")
            else
                ServicosDaTela.avisar(r.erro, "erro")
            inicio.mudou()
        })
    }
    // "Continuar" retoma o rascunho; com vários, abre Rascunhos para a pessoa escolher. "Agora não" é uma resposta: não volta.
    function _responderQueda(continuar) {
        const q = daQueda
        const meus = (trabalhos && trabalhos.meus || []).filter(m => q.indexOf(m.id) >= 0)
        for (const a of lista)
            if (a.id.startsWith("queda_sem_pendencia."))
                Api.chamar("aviso_dispensar", { id: a.id, marca: a.marca || "" })
        ServicosDaTela.limparAvisoQueda()
        if (continuar && meus.length > 1)
            ServicosDaTela.abrir("TelaRascunhos", {})
        else if (continuar && meus.length === 1)
            ServicosDaTela.retomarTrabalho(meus[0])
    }
    // "Fazer agora": a cópia corre sem segurar a pessoa, e o resultado chega num aviso.
    property string _backupDe: ""
    function _fazerBackup(e) {
        _backupDe = e.assunto
        ServicosDaTela.chamarGerente("backup_agora", {}, r => {
            if (r.ok) {
                acompanharBackup.start()
                ServicosDaTela.avisar("Fazendo o backup. Pode continuar usando o Rustinho.", "info", { assunto: "backup_agora" })
                return
            }
            inicio._backupDe = ""
            ServicosDaTela.avisar(r.erro, "erro")
            inicio.mudou()
        })
    }
    Timer {
        id: acompanharBackup
        interval: 1500
        repeat: true
        onTriggered: {
            const r = Api.chamar("backup_ler", { semRenovar: true })
            if (r.ok && r.dados && r.dados.ocupado)
                return
            stop()
            const s = r.ok && r.dados ? r.dados.situacao || {} : null
            if (s && s.erro)
                ServicosDaTela.avisar("O backup não deu certo: " + s.erro, "erro")
            else if (s && r.dados.nuvem && s.nuvemErro)
                ServicosDaTela.avisar("Backup feito no computador, mas não foi para o Google Drive: " + s.nuvemErro, "erro")
            else if (s)
                ServicosDaTela.avisar("Backup feito e conferido.", "ok", { assunto: "backup_agora" })
            inicio._backupDe = ""
            inicio.mudou()
        }
    }

    // O relógio da reserva: no abismo, quem conta o tempo é ele.
    Timer {
        interval: 250
        repeat: true
        running: inicio.ativo && inicio.naReserva && inicio.reserva.passageiros > 0
        onTriggered: inicio.reserva.andar(interval, inicio.reserva.vivas())
    }
}
