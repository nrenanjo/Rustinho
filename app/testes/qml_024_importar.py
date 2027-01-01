#!/usr/bin/env python3
"""024 T118 (02b §7.1 a §7.4 e §10): importar cadastros por XML, no programa de verdade (o Main, a tela de Peças e a de
Clientes, a janelinha, a senha do gerente e o Api), com o núcleo de mentira.

O núcleo de mentira conta como o de verdade: em cima, com tudo dentro; nos grupos e no que vai para identificar, com as
opções pedidas; e, ocupado, recusa o resto com "Aguarde". Cada leitura só termina quando a cena manda.

A aba das pendências (T119) tem a bancada dela, com este mesmo núcleo: qml_024_importar_pendencias.py.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_importar.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402
sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_024_configuracoes as loja  # noqa: E402

SISTEMA = r"""pragma Singleton
import QtQuick
QtObject {
    id: s
    signal guardou(string erro, string pasta)
    signal salvou(int pedido, string resposta)
    signal aberto(string erro)
    signal terminou(int pedido, string resposta)
    signal consultado(string canal, int pedido, string resposta)
    function anotar_desenho(api) {}
    function abrir_em_segundo_plano() {}
    function fazendo() { return "" }
    function arquivo_local(a) { return a }

    property var chamados: []
    property var emCurso: null
    property string leitura: ""
    property int _n: 0
    function ocupado() { return emCurso !== null }
    function leitura_dos_xmls() { return leitura }

    // A loja de mentira.
    property bool gerente: true
    property var sumiram: []
    property var rascunhos: ({})
    property var lembrancas: ({})
    readonly property string geracaoBusca: "sessao-importar"
    property var notas: ({})
    property var recusas: ({})          // comando → a resposta da próxima vez
    property bool adiarBuscaDaImportacao: false
    property int versao: 1              // muda quando um cadastro muda
    property int entramNaFrente: 0      // quantos pedidos demorados encontram outra tarefa que começou agora mesmo
    property int largadas: 0            // quantas prévias a tela largou no meio
    // As pendências de identificação: { id, item, codigo, fornecedor, nota, destino, candidatos }.
    property var pendentes: []
    property bool podeDescartar: true   // o gerente está usando o Rustinho
    property int cadastro: 1            // muda quando um cadastro muda: a decisão sobre o de antes é recusada
    property var pecas: []
    property string autorizado: ""      // o pedido que a senha do gerente liberou, e que vale uma vez
    property var decididas: ({})        // a chave da operação → a resposta que ela já teve
    property bool paraLogo: false       // a prévia largada para sozinha, como a de verdade; sem isto, quando a cena manda
    function largar_previa_dos_xmls() {
        if (!emCurso || emCurso.cmd !== "importar_previa")
            return
        largadas++
        emCurso.largada = true
        if (paraLogo)
            Qt.callLater(acabar)
    }
    function zerar() {
        adiarBuscaDaImportacao = false
        lembrancas = {}
        largadas = 0; paraLogo = false
        pendentes = []; podeDescartar = true; cadastro = 1; pecas = []; autorizado = ""; decididas = {}
        chamados = []; emCurso = null; leitura = ""; gerente = true; sumiram = []; rascunhos = {}; recusas = {}; versao = 1; entramNaFrente = 0
        notas = { notas: 46, notasLoja: 31, notasFornecedor: 15, ignorados: 0, avisos: [], clientesNovos: 18, clientesJa: 6,
                  clientesViram: 2, fornecedoresNovos: 4, fornecedoresJa: 2, fornecedoresViram: 0, pecasLojaNovas: 54,
                  pecasFornecedorNovas: 21, comprasNovas: 12, comprasJa: 3, comprasNaoServe: 2, gtinLoja: 0, gtinForn: 3,
                  gtinSemNome: 0,       // as que passam das 6 que o núcleo diz pelo nome
                  gtinJa: 0,            // peças já ligadas ao fornecedor que ganham outro código de barras
                  gtinNasDuas: 0,       // o mesmo GTIN novo nas duas origens: vale pela loja; sem ela, pelo fornecedor
                  identificarLoja: 0, identificarForn: 2, jaAbertas: 0 }
    }
    Component.onCompleted: zerar()
    function pedidos(cmd) { return chamados.filter(c => c.cmd === cmd) }

    function previa(d) {
        const n = notas
        const op = d.clientes === undefined ? {clientes: true, fornecedores: true, pecasLoja: true, pecasFornecedor: true, compras: true}
                 : {clientes: d.clientes, fornecedores: d.fornecedores, pecasLoja: d.pecasLoja, pecasFornecedor: d.pecasFornecedor, compras: d.compras}
        if ((op.pecasFornecedor || op.compras) && !op.fornecedores)
            return {ok: false, erro: "COMBINACAO_RECUSADA", campo: null}
        const forn = op.pecasFornecedor, loja = op.pecasLoja
        const identificar = (loja ? n.identificarLoja : 0) + (forn ? n.identificarForn : 0)
        const daLoja = loja ? ["Vela de ignição", "Bateria 60 Ah"].slice(0, n.gtinLoja).concat(n.gtinNasDuas ? ["Amortecedor"] : []) : []
        const doForn = forn ? ["Pastilha de freio dianteira", "Correia dentada", "Tensor"].slice(0, n.gtinForn)
                              .concat(n.gtinJa ? ["Filtro de óleo"] : [], n.gtinNasDuas && !loja ? ["Amortecedor"] : []) : []
        const mudam = daLoja.concat(doForn)
        return {ok: true, dados: Object.assign({}, n, {
            arquivos: d.arquivos.length, opcoes: op, carimbo: "v" + versao + JSON.stringify(op),
            exemplosClientes: n.clientesNovos ? ["Ana Souza", "Bruno Lima", "Carla Dias"] : [],
            exemplosFornecedores: n.fornecedoresNovos ? ["Freios Brasil Ltda", "Correias do Sul"] : [], exemplosPecas: [],
            categorias: [{codigo: "loja.ja_gtin_novo", quantidade: loja ? n.gtinLoja : 0}, {codigo: "loja.pendencia", quantidade: loja ? n.identificarLoja : 0},
                         {codigo: "forn.ja_pelo_gtin_liga", quantidade: forn ? n.gtinForn : 0}, {codigo: "forn.pendencia", quantidade: forn ? n.identificarForn : 0},
                         {codigo: "forn.ja_pelo_gtin", quantidade: forn ? n.gtinJa + n.gtinNasDuas : 0}],
            vaoParaPendencias: identificar, pecasQueMudam: mudam.length, exemplosPecasQueMudam: mudam,
            mudamPelaLoja: {quantas: daLoja.length, exemplos: daLoja}, mudamPeloFornecedor: {quantas: doForn.length + (forn ? n.gtinSemNome : 0), exemplos: doForn},
            pendenciasPorMotivo: identificar ? [{motivo: "duas", texto: "Mais de uma peça parecida", quantidade: identificar, jaAbertas: n.jaAbertas}] : []
        })}
    }
    function importar(d) {
        const p = previa(d).dados
        if (d.carimbo !== p.carimbo)
            return {ok: false, campo: null, erro: "Os arquivos ou os cadastros mudaram desde a prévia. Nada foi gravado: confira a prévia de novo e cadastre."}
        const n = notas
        const novas = []
        for (let i = n.jaAbertas; i < p.vaoParaPendencias; i++)
            novas.push({id: "nova" + i, item: "ITEM NOVO " + i, codigo: "N-" + i, fornecedor: "Freios Brasil Ltda", nota: "9500"})
        pendentes = novas.concat(pendentes)
        return {ok: true, dados: {clientes: d.clientes ? n.clientesNovos : 0, fornecedores: d.fornecedores ? n.fornecedoresNovos : 0,
                                  pecas: (d.pecasLoja ? n.pecasLojaNovas : 0) + (d.pecasFornecedor ? n.pecasFornecedorNovas : 0),
                                  codigosLigados: 0, compras: d.compras ? n.comprasNovas : 0}}
    }
    // ---- As pendências, com as respostas do xml_pendencias_pagina, do xml_pendencia_abrir e do xml_pendencia_resolver ----
    function pagina(d) {
        const busca = (d.busca || "").toLowerCase()
        const todas = pendentes.filter(p => [p.item, p.codigo, p.fornecedor, p.nota].join(" ").toLowerCase().includes(busca))
        const de = d.depoisDe ? todas.findIndex(p => p.id === d.depoisDe.id) + 1 : 0, ate = de + d.quantidade
        const doGerente = pendentes.filter(p => p.destino === "gerente").length
        return {ok: true, dados: {total: pendentes.length - doGerente, comGerente: doGerente,
            depoisDe: ate < todas.length ? {criadoEm: "2026-12-20", id: todas[ate - 1].id} : null,
            itens: todas.slice(de, ate).map(p => ({pendenciaId: p.id, criadoEm: "2026-12-20", motivoGravado: "sem_vinculo", fornecedorDocumento: "",
                fornecedorNome: p.fornecedor, codigoFornecedor: p.codigo, numeroNfe: p.nota, destino: p.destino || "nova", nomeProposto: p.item,
                codigoOriginal: "", noXml: p.item, valeConferir: false}))}}
    }
    function impressao(id) { return id + "-" + cadastro }
    function abrir(d) {
        const p = pendentes.find(x => x.id === d.id)
        if (!p)
            return {ok: true, dados: null}
        return {ok: true, dados: {id: p.id, fornecedorId: "f1", fornecedorDocumento: "", fornecedorNome: p.fornecedor, chaveNfe: "", numeroNfe: p.nota,
            emissaoNfe: "20/12/2026", codigoFornecedor: p.codigo, descricao: p.item, unidade: "UN", quantidade: "10", valorUnitario: "15,00",
            motivo: p.candidatos ? "codigo_original" : "", candidatos: p.candidatos || [],
            motivoTexto: p.candidatos ? "O código do fornecedor é o código original de uma peça cadastrada: confira se é ela"
                                      : "Peça ainda não identificada no cadastro para este fornecedor",
            destino: p.destino || (p.candidatos ? "escolha" : "nova"), impressao: impressao(p.id),
            proposta: {nome: p.item, codigoFornecedor: p.codigo, codigoBarras: p.gtin || "", unidade: "UN"}}}
    }
    function resolver(d) {
        const nao = (erro, campo) => ({ok: false, erro: erro, campo: campo || null})
        if (decididas[d.chaveOperacao])
            return Object.assign({repetida: true}, decididas[d.chaveOperacao])
        if (d.acao === "descartar") {
            if (d.motivo.trim() === "")
                return nao("Diga por que descartar esta pendência.", "motivo")
            const liberado = autorizado !== "" && autorizado === JSON.stringify(d)
            autorizado = ""
            if (!podeDescartar && !liberado)
                return nao("Só o gerente pode: descartar a pendência.", "gerente")
        }
        const p = pendentes.find(x => x.id === d.id)
        if (!p)
            return nao("Esta pendência já foi resolvida.")
        if (d.impressao && d.impressao !== impressao(p.id))
            return nao("Os cadastros mudaram desde a conferência. Confira de novo.", "impressao")
        if (d.acao === "nova" && d.nome.trim() === "")
            return nao("Informe o nome da peça.", "nome")
        if (d.acao === "nova" && d.codigoFornecedor === "JA-LIGADO")
            return nao("Este código já está ligado à peça 0142.", "codigoFornecedor")
        if (d.acao === "nova" && d.unidade.trim().indexOf(" ") >= 0)
            return nao("A unidade tem no máximo 6 letras, sem espaço (ex.: UN, KG, MT).", "unidade")
        if (d.acao === "nova" && d.codigoBarras === "123")
            return nao("Confira o código de barras.", "codigoBarras")
        if (d.acao === "nova" && d.codigoBarras === "ABC-12345")
            return nao("Este código de barras já é da peça \"Correia dentada\".", "codigoBarras")
        pendentes = pendentes.filter(x => x.id !== d.id)
        const feito = {ok: true, dados: {produtoId: d.produtoId || "p-nova", pendentes: pendentes.length, loteId: "lote-" + d.id,
                                         ligacao: d.acao === "descartar" ? "descartada" : p.ligacao || "ligado"}}
        if (p.saiuDe)
            feito.dados.saiuDe = p.saiuDe
        decididas = Object.assign({}, decididas, {[d.chaveOperacao]: feito})
        return feito
    }
""" + loja.NUCLEO_CONFIG + r"""
    function responder(cmd, d) {
        if (adiarBuscaDaImportacao && cmd === "lembranca_ler" && d.tela === "busca/ImportarCadastros")
            return {ok:false,erro:"Em uso."}
        if (recusas[cmd]) {
            const r = recusas[cmd]
            recusas = Object.assign({}, recusas, {[cmd]: null})
            return r
        }
        switch (cmd) {
        case "config_ler": return {ok: true, dados: novoNucleo().config}
        case "gerente_ler": return {ok: true, dados: novoNucleo().permissoes}
        case "sync_ler": return {ok: true, dados: novoNucleo().sync}
        case "backup_ler": return {ok: true, dados: novoNucleo().backup}
        case "menu": return {ok: true, dados: {todos: [{id: "pecas", pendencias: 0}], pilulas: [], grupos: []}}
        case "avisos_do_dia": return {ok: true, dados: []}
        case "permissao": return {ok: true, dados: {pode: d.acao === "pendencia_xml" ? podeDescartar : gerente}}
        case "gerente_liberar":
            if (d.senha !== "senha-da-prova")
                return {ok: false, erro: "Senha errada.", campo: "senha"}
            autorizado = d.comando ? JSON.stringify(d.dados) : ""
            return {ok: true, dados: null}
        case "gerentes_para_escolher": return {ok: true, dados: []}
        case "xml_pendencias_pagina": return pagina(d)
        case "xml_pendencia_abrir": return abrir(d)
        case "xml_pendencia_resolver": return resolver(d)
        case "unidades_listar": return {ok: true, dados: ["UN", "JG", "PC", "KG"].map(s => ({sigla: s, descricao: s, fracionada: s === "KG", linha: 1, propria: false, emUso: false}))}
        case "gerente_encerrar": return {ok: true, dados: null}
        case "requisito_conferir": return {ok: true, dados: {satisfeito: true}}
        case "produtos_buscar": return {ok: true, dados: {itens: pecas, total: pecas.length}}
        case "pessoas_buscar": return {ok: true, dados: {itens: [], total: 0}}
        case "arquivos_conferir": return {ok: true, dados: {existem: d.arquivos.filter(a => !sumiram.includes(a)), faltam: d.arquivos.filter(a => sumiram.includes(a))}}
        case "importar_previa": return previa(d)
        case "importar_cadastros": return importar(d)
        case "lembranca_ler":
            return {ok:true, dados:{de:"u1", estado:lembrancas[d.tela] || null,
                geracaoBusca: d.tela.startsWith("busca/") ? geracaoBusca : ""}}
        case "lembranca_guardar":
            if (d.de !== "u1") return {ok:false,erro:"Pessoa diferente"}
            if (d.tela.startsWith("busca/") && (d.acesso || d.geracaoBusca !== geracaoBusca))
                return {ok:false,erro:"Sessão diferente"}
            lembrancas = Object.assign({},lembrancas,{[d.tela]:JSON.parse(JSON.stringify(d.estado))})
            return {ok:true,dados:{apagado:d.estado===null,guardado:d.estado!==null}}
        case "trabalho_guardar": {
            const id = d.id || "r" + (Object.keys(rascunhos).length + 1)
            rascunhos = Object.assign({}, rascunhos, {[id]: JSON.parse(JSON.stringify(d))})
            return {ok: true, dados: {id: id, guardadoHora: "10:00", resumoSha256: "x" + Date.now(), retirados: []}}
        }
        case "trabalho_abrir": {
            const t = rascunhos[d.id]
            return {ok: true, dados: t ? {resumo: {id: d.id, tipo: t.tipo, alvoId: t.alvoId, titulo: t.titulo}, estado: t.estado} : null}
        }
        case "trabalho_concluir": case "trabalho_descartar": {
            const ficam = {}
            for (const k of Object.keys(rascunhos)) if (k !== d.id) ficam[k] = rascunhos[k]
            rascunhos = ficam
            return {ok: true, dados: null}
        }
        case "trabalho_gerente_concluir": {
            const outros = Object.assign({}, rascunhos)
            delete outros[d.id]
            rascunhos = outros
            return {ok: true, dados: null}
        }
        case "trabalho_fechamento_avaliar": return {ok: true, dados: {emAndamento: false}}
        }
        return {ok: false, erro: "Prova", campo: null}
    }
    function chamar(cmd, json) {
        if (emCurso) {
            chamados.push({cmd: cmd, dados: JSON.parse(json || "{}"), aguarde: true})
            return JSON.stringify({ok: false, erro: "Aguarde: o Rustinho ainda está terminando a operação anterior.", campo: null})
        }
        const d = JSON.parse(json || "{}")
        chamados.push({cmd: cmd, dados: d})
        return JSON.stringify(responder(cmd, d))
    }
    function consultar(canal, cmd, json) {
        const n = ++_n, r = responder(cmd, JSON.parse(json))
        Qt.callLater(() => s.consultado(canal, n, JSON.stringify(r)))
        return n
    }
    function chamar_demorado(cmd, json) {
        if (emCurso)
            return 0
        if (cmd.startsWith("importar_") && entramNaFrente > 0) {
            entramNaFrente--
            return 0
        }
        const d = JSON.parse(json), n = ++_n
        chamados.push({cmd: cmd, dados: d})
        if (cmd === "gerente_liberar") {
            Qt.callLater(() => s.terminou(n, JSON.stringify(responder(cmd, d))))
            return n
        }
        emCurso = {n: n, cmd: cmd, dados: d}
        return n
    }
    function cancelar_aperto(n) {}
    // A leitura (ou a gravação) em curso acaba, com a resposta do núcleo de agora.
    function acabar() {
        const e = emCurso
        emCurso = null
        leitura = ""
        terminou(e.n, JSON.stringify(e.largada ? {ok: false, erro: "PAROU_NO_MEIO", campo: null} : responder(e.cmd, e.dados)))
    }
}
"""

CENA = r"""//COMECO_DO_COMUM
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "Importar024"
    when: windowShown
    width: 100; height: 100
    property var w: null
    property var tela: null
    property var j: null            // a janelinha
    readonly property var tres: ["/loja/a.xml", "/loja/b.zip", "/loja/c.xml"]

    function todos(item, achar, l) {
        l = l || []
        if (achar(item)) l.push(item)
        for (const f of item.children) todos(f, achar, l)
        return l
    }
    function aVista(item) {
        for (let i = item; i; i = i.parent)
            if (!i.visible || i.opacity === 0) return false
        return true
    }
    function camada() { return w.contentItem.Overlay.overlay }
    function achar(nome) { return todos(camada(), i => i.objectName === nome && aVista(i))[0] || null }
    function dito(nome) { const i = achar(nome); return i ? (i.text !== undefined ? i.text : i.texto) : "" }
    function textos() { return todos(camada(), i => aVista(i) && typeof i.text === "string" && i.text !== "" && i.font !== undefined).map(i => i.text) }
    function temTexto(t) { return textos().some(x => x.indexOf(t) >= 0) }
    function pilha() { return todos(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined)[0] }
    // A janelinha que a tela montou, ou null: ela mora num Loader da tela.
    function janelinhaDe(t) {
        const l = todos(t, i => i.sourceComponent !== undefined && !!i.item && i.item.objectName === "importarCadastros")
        return l.length ? l[0].item : findChild(t, "importarCadastros")
    }
    // A que o "Continuar" dos Rascunhos monta sozinho, quando a tela aparece.
    function continuada(t) {
        tryVerify(() => !!janelinhaDe(t), 1000, "NAO_ABRIU")
        return janelinhaDe(t)
    }
    function abrirTela(nome, props) {
        w.trocarPara(nome, props || {})
        tela = pilha().currentItem
        // A tela abre sem ela: a janelinha só é montada quando alguém a chama, e até lá nada há para guardar.
        const semNada = !props || !props.rascunhoRecuperado
        verify(!semNada || !janelinhaDe(tela), "MONTOU_SEM_PRECISAR")
        verify(!semNada || (!tela.temRascunhoSignificativo() && tela.guardarRascunhoAgora() && !tela.rascunhoFalhou))
        j = tela.importacao()
        verify(j, "a janelinha não está na tela " + nome)
        wait(50)
    }
    function initTestCase() {
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        w.width = 1280; w.height = 760
        Api.esperaTerminou()
        w.abrindo = false
        w.estado = {usuario: {id: "u1", nome: "Ana", papel: "gerente", gerente: true}, loja: "Loja", caixa: "Caixa 1",
                    geracaoBusca: Sistema.geracaoBusca}
        w.requestActivate()
        wait(300)
    }
    function cleanupTestCase() { w.visible = false; w.destroy(); wait(30) }
    // O que o abismo diz agora, do mais antigo para o mais novo.
    function noAbismo() { const f = w.avisosDoAbismo; return f.vivas().map(k => f.dizer(k)) }
    function init() {
        while (Sistema.emCurso) { Sistema.acabar(); wait(80) }
        Sistema.zerar()
        w.abismoLigado = true
        w.avisosDoAbismo.esvaziar()
        w.width = 1280; w.height = 760
        abrirTela("TelaPecas")
        Sistema.chamados = []
    }
    function cleanup() {
        for (const p of Array.from(w.janelinhasAbertas).reverse()) { if (p.desistiu !== undefined) p.desistiu = null; p.close() }
        wait(30)
    }
    function abrir() { j.abrirCom(); tryVerify(() => j.opened && j.liberada, 2000, "a janelinha não abriu"); parar() }
    function digitarSenha() {
        tryVerify(() => temTexto("Importar cadastros: autorize o acesso"), 2000, "a senha não foi pedida")
        const campo = todos(camada(), i => i instanceof TextInput && aVista(i) && i.echoMode === TextInput.Password)[0]
        campo.text = "senha-da-prova"
        clicar(todos(camada(), i => i.text === "Liberar" && i.clicked !== undefined && aVista(i))[0])
        tryVerify(() => j.liberada, 3000, "a senha não valeu")
        tryVerify(() => w.janelinhasAbertas.length === 1, 2000)
    }
    function lendo() { tryVerify(() => Sistema.emCurso && Sistema.emCurso.cmd === "importar_previa", 2000, "a leitura não começou") }
    function acabar() { Sistema.acabar(); wait(30) }
    function escolher(arquivos) { j.ler((arquivos || tres).map(a => "file://" + a)); lendo() }
    // Até a prévia, sem nada a dizer no meio.
    function naPrevia() { abrir(); escolher(); acabar(); tryCompare(j, "passo", 3, 1000) }
    function linha(chave) {
        const i = j.linhas.findIndex(l => l.chave === chave)
        return i < 0 ? null : achar("listaDaPrevia").itemAtIndex(i)
    }
    function selo(chave) { return findChild(linha(chave), "seloDoCadastro").visible }
    // O vão que parte a tela tem de ter parado: até lá, os cliques não vão para lugar nenhum (N6).
    function parar() { wait(20); tryVerify(() => !w.descartandoClique, 3000, "o vão não parou") }
    function clicar(item) { parar(); mouseClick(item, item.width / 2, item.height / 2) }
    // No vão a janelinha é mais baixa: a pessoa rola a prévia até ver o que vai tocar.
    function rolarAte(item) {
        const m = achar("rolagemDoImportar"), y = item.mapToItem(m.contentItem, 0, 0).y
        m.contentY = Math.max(0, Math.min(m.contentHeight - m.height, Math.min(y, Math.max(y + item.height - m.height, m.contentY))))
        wait(20)
        return item
    }
    function trocar(chave) { wait(410); parar(); mouseClick(rolarAte(linha(chave)), 60, 12); wait(20) }
    function cadastrou() { return Sistema.pedidos("importar_cadastros") }
    function guardado() { const k = Object.keys(Sistema.rascunhos); return k.length ? Sistema.rascunhos[k[k.length - 1]] : null }
    function nomeDoCursor() { const f = w.activeFocusItem; return !f ? "" : f.objectName !== "alvoDaLinha" ? f.objectName
                                                              : f.parent.cadastroDaLinha ? f.parent.cadastroDaLinha.titulo : f.parent.nomeDaLinha }
    function clicarNaPergunta(texto) {
        tryVerify(() => todos(camada(), i => i.text === texto && i.clicked !== undefined && aVista(i)).length > 0, 2000, "sem o botão " + texto)
        wait(450)
        clicar(todos(camada(), i => i.text === texto && i.clicked !== undefined && aVista(i))[0])
        wait(30)
    }
//FIM_DO_COMUM
    // ---- Passo 1 ----
    function test_a01_a_senha_vem_antes_de_tudo() {
        Sistema.gerente = false
        j.abrirCom()
        tryVerify(() => temTexto("Importar cadastros: autorize o acesso"), 2000, "a senha não foi pedida")
        compare(achar("escolherArquivos"), null, "CONTEUDO_ANTES_DA_SENHA")
        compare(achar("areaDeSoltar"), null, "CONTEUDO_ANTES_DA_SENHA")
        verify(!findChild(j.contentItem, "soltarArquivos").enabled, "SOLTOU_ANTES_DA_SENHA")
        keyClick(Qt.Key_Escape)
        tryVerify(() => !j.visible, 2000, "desistir da senha não fechou")
        compare(Sistema.pedidos("importar_previa").length, 0)
        // Com a senha, o conteúdo aparece, e o cursor vai para o botão principal. Ao fechar, ela deixa de valer.
        j.abrirCom()
        digitarSenha()
        verify(achar("escolherArquivos") && achar("areaDeSoltar"))
        tryVerify(() => achar("escolherArquivos").activeFocus, 1000, "o cursor não foi para Escolher arquivos")
        escolher()
        const chave = Sistema.emCurso.dados.chaveTela
        verify(chave !== "")
        acabar()
        verify(!JSON.stringify(Sistema.rascunhos).includes("senha-da-prova") && !JSON.stringify(Sistema.rascunhos).includes(chave), "SENHA_GUARDADA")
        while (j.visible && j.voltarUmPasso()) if (w.janelinhasAbertas.length > 1) break
        clicarNaPergunta("Descartar")
        tryVerify(() => !j.visible, 2000)
        compare(Sistema.pedidos("gerente_encerrar").pop().dados.chave, chave, "a senha continuou valendo")
        verify(!j.liberada)
    }

    // ---- Passo 2: a leitura ----
    // Sem número, nenhum número: a barra não promete nada. Com ele, o de verdade.
    function test_b01_o_numero_e_o_da_leitura() {
        abrir(); escolher()
        const p = achar("progressoDaLeitura")
        for (const semTotal of ["", '{"lidos":0,"total":null}', '{"lidos":7,"total":null}', '{"lidos":0,"total":0}']) {
            Sistema.leitura = semTotal
            wait(150)
            compare([p.texto, p.medida, p.medido], ["Abrindo os arquivos…", "", false], "INVENTOU_NUMERO " + semTotal)
        }
        Sistema.leitura = '{"lidos":36,"total":48}'
        tryCompare(p, "medida", "36 de 48 arquivos", 1000)
        compare([p.texto, p.valor], ["Lendo as notas…", 0.75])
        verify(p.Accessible.name.indexOf("36 de 48 arquivos") >= 0)
        Sistema.leitura = '{"lidos":1,"total":1}'
        tryCompare(p, "medida", "1 de 1 arquivo", 1000)
        acabar()
        tryCompare(j, "passo", 3)
        verify(!achar("progressoDaLeitura"))
    }
    // O programa responde durante a leitura: a espera não cobre a janela, não toma o cursor, e o Esc volta um passo.
    function test_b02_a_janelinha_responde_durante_a_leitura() {
        abrir(); escolher()
        wait(100)
        verify(!todos(w.contentItem, i => i.detalhe !== undefined && i.focoAntes !== undefined && i.visible).length, "A_ESPERA_COBRIU")
        verify(j.contentItem.activeFocus || nomeDoCursor() !== "", "o cursor saiu da janelinha")
        keyClick(Qt.Key_Return); keyClick(Qt.Key_Space)
        compare(j.passo, 2, "uma tecla solta desistiu da leitura")
        keyClick(Qt.Key_Escape)
        compare(j.passo, 1, "NAO_RESPONDEU")
        verify(Sistema.ocupado(), "a prova não vale: a leitura já tinha acabado")
        compare(Sistema.largadas, 1, "o Rustinho continua lendo para ninguém")
        compare(dito("arquivosEscolhidos"), "3 arquivos escolhidos: a.xml, b.zip, c.xml")
        // O resultado atrasado não muda nada.
        acabar(); wait(150)
        compare([j.passo, j.previa, j.erro], [1, null, ""], "RESULTADO_ATRASADO")
        compare(achar("seguirComOsArquivos").text, "Ver prévia", "quem só voltou um passo não errou nada")
        verify(!temTexto("Aguarde"))
        // E a leitura nova, pedida com a de antes ainda rodando, espera a vez e mostra só o número dela.
        achar("seguirComOsArquivos").click(); lendo()
        keyClick(Qt.Key_Escape); wait(20)
        Sistema.leitura = '{"lidos":9,"total":10}'
        achar("seguirComOsArquivos").click(); wait(150)
        compare([j.passo, achar("progressoDaLeitura").medida], [2, ""], "NUMERO_DA_LEITURA_DE_ANTES")
        const antes = Sistema.pedidos("importar_previa").length
        acabar(); lendo()
        compare(Sistema.pedidos("importar_previa").length, antes + 1)
        acabar(); tryCompare(j, "passo", 3)
    }
    // O que chega "Aguarde" (outra tarefa entrou na frente) não aparece: o pedido espera a vez.
    function test_b03_o_aguarde_nao_chega_a_pessoa() {
        abrir()
        Sistema.emCurso = {n: 9999, cmd: "backup_agora", dados: {}}
        j.ler(["file:///loja/a.xml"]); wait(200)
        compare([j.passo, j.trabalho, j.erro], [2, "lendo", ""])
        Sistema.emCurso = null
        lendo(); wait(20)
        compare(guardado().estado.arquivos, ["/loja/a.xml"], "não guardou antes de ler")
        acabar(); tryCompare(j, "passo", 3)
        // Nem quando a outra tarefa começa entre a conferência e o pedido.
        Sistema.entramNaFrente = 1
        trocar("qCompras"); wait(100)
        compare(j.erro, "", "MOSTROU_O_AGUARDE"); lendo(); acabar(); wait(30)
        Sistema.entramNaFrente = 1
        clicar(achar("cadastrarImportacao")); wait(200)
        compare(j.erro, "", "MOSTROU_O_AGUARDE"); compare(cadastrou().length, 1); acabar(); wait(80); compare([j.aba, j.passo], ["pendencias", 1])
        verify(Sistema.chamados.every(c => !c.aguarde || c.cmd !== "trabalho_guardar"), "pediu para guardar com o núcleo ocupado")
    }
    function test_b04_com_avisos_para_na_leitura() {
        const aviso = "b.xml: o arquivo está cortado no meio."
        Sistema.notas = Object.assign({}, Sistema.notas, {ignorados: 2, avisos: [aviso]})
        abrir(); escolher(); acabar(); wait(100)
        compare(j.passo, 2, "PULOU_O_AVISO")
        compare([dito("notasLidas"), dito("resumoDaLeitura")], ["46 notas lidas", "31 da loja  ·  15 de fornecedores  ·  2 arquivos ignorados"])
        verify(temTexto(aviso))
        verify(achar("verPrevia").activeFocus, "o cursor não foi para Ver prévia")
        keyClick(Qt.Key_Return)
        compare(j.passo, 3)
        // A seta volta um passo por vez.
        keyClick(Qt.Key_Escape); compare(j.passo, 2)
        keyClick(Qt.Key_Escape); compare(j.passo, 1)
        compare(achar("seguirComOsArquivos").text, "Ver prévia")
        compare(Sistema.pedidos("importar_previa").length, 1, "leu de novo sem precisar")
        // Sem aviso, mas com arquivo ignorado: também há o que dizer.
        Sistema.notas = Object.assign({}, Sistema.notas, {ignorados: 1, avisos: []})
        escolher(); acabar(); wait(50)
        compare([j.passo, dito("resumoDaLeitura")], [2, "31 da loja  ·  15 de fornecedores  ·  1 arquivo ignorado"], "PULOU_O_IGNORADO")
    }
    function test_b05_sem_nota_e_gentil() {
        Sistema.notas = Object.assign({}, Sistema.notas, {notas: 0, notasLoja: 0, notasFornecedor: 0, ignorados: 1, avisos: ["leia-me.txt: não é um XML de nota."]})
        abrir(); escolher(); acabar(); wait(100)
        compare([j.passo, dito("notasLidas"), dito("resumoDaLeitura")], [2, "Não encontrei nenhuma nota nestes arquivos.", "1 arquivo ignorado"])
        verify(!achar("verPrevia") && achar("escolherOutros").activeFocus)
        keyClick(Qt.Key_Space)
        compare(j.passo, 1)
    }
    function test_b06_a_leitura_que_falhou_guarda_os_arquivos() {
        Sistema.recusas = {importar_previa: {ok: false, erro: "Não consegui ler o arquivo b.zip.", campo: null}}
        abrir(); escolher(); acabar(); wait(100)
        compare([j.passo, dito("erroDaImportacao"), j.arquivos.length], [1, "Não consegui ler o arquivo b.zip.", 3])
        const erro = achar("erroDaImportacao"), botao = achar("seguirComOsArquivos"), miolo = achar("rolagemDoImportar")
        compare(botao.text, "Tentar de novo")
        verify(erro.mapToItem(null, 0, 0).y >= miolo.mapToItem(null, 0, miolo.height).y - 1, "o erro está na rolagem")
        verify(erro.mapToItem(null, 0, erro.height).y <= botao.mapToItem(null, 0, 0).y, "o erro não está em cima dos botões")
        verify(botao.activeFocus)
        clicar(botao); lendo(); compare(dito("erroDaImportacao"), "")
        acabar(); tryCompare(j, "passo", 3)
    }
    // A primeira conferência ainda encontra a falta. A seguinte, na volta de Configurações, já encontra o CNPJ.
    function semCnpjNaPrevia() {
        Sistema.recusas = {
            importar_previa: {ok: false, erro: "Falta o CNPJ da loja.", campo: "requisito:loja.cnpj"},
            requisito_conferir: {ok: true, dados: {satisfeito: false, faltam: ["cnpj"], pedeGerente: false}}
        }
    }
    function irPeloPedido() {
        tryVerify(() => !j.visible && j.naGuia && w.guiaAtiva && w.janelinhaDoVao?.opened
                        && w.janelinhaDoVao.objectName === "resolverAli", 4000, "não pediu o CNPJ no vão")
        const link = todos(w.janelinhaDoVao.contentItem, i => i.text === "Abrir a tela de Configurações" && i.clicked !== undefined && aVista(i))[0]
        verify(link)
        clicar(link)
        tryVerify(() => String(pilha().currentItem).includes("TelaConfiguracoes") && !pilha().busy && !!w.guiaAtiva, 5000)
    }
    // Falta um cadastro da loja: a guia leva, e a volta confere os arquivos e lê de novo.
    function test_b07_a_guia_leva_e_traz() {
        semCnpjNaPrevia()
        abrir(); escolher(); acabar()
        irPeloPedido()
        verify(j.temTrabalho && guardado().estado.arquivos.length === 3)
        // Voltou sem resolver: os arquivos continuam ali, e nada é lido sozinho.
        w.concluirGuia(false)
        tryVerify(() => j.opened, 3000, "a janelinha não voltou"); wait(100)
        compare([j.passo, j.arquivos, Sistema.ocupado()], [1, tres, false], "PERDEU_OS_ARQUIVOS")
        semCnpjNaPrevia()
        clicar(achar("seguirComOsArquivos")); lendo(); acabar()
        irPeloPedido()
        wait(400)
        // Resolveu: confere os arquivos (um sumiu enquanto isso) e lê de novo, sem outra senha.
        Sistema.sumiram = ["/loja/b.zip"]
        w.concluirGuia(true)
        tryVerify(() => j.opened, 3000, "a janelinha não voltou")
        lendo()
        compare(Sistema.emCurso.dados.arquivos, ["/loja/a.xml", "/loja/c.xml"])
        acabar(); tryCompare(j, "passo", 3)
        compare(dito("arquivosSumidos"), "Não estão mais no lugar e ficaram de fora: b.zip. Os outros continuam escolhidos.")
    }
    // Quem foi à guia e não voltou abre outra importação: a senha é pedida de novo, e a guia de antes não a reabre.
    function test_b08_a_guia_abandonada_nao_deixa_a_senha() {
        Sistema.gerente = false
        j.abrirCom(); digitarSenha()
        semCnpjNaPrevia()
        escolher()
        const chave = Sistema.emCurso.dados.chaveTela
        Sistema.gerente = true      // as Configurações abrem sem pedir a senha delas
        acabar()
        irPeloPedido()
        wait(400)
        Sistema.gerente = false
        // Voltou a Peças sem terminar a guia.
        w.largarGuia(); pilha().pop(); tryVerify(() => pilha().currentItem === tela && !pilha().busy, 2000); wait(100)
        verify(!j.visible)
        j.abrirCom()
        tryVerify(() => temTexto("Importar cadastros: autorize o acesso"), 2000, "ABRIU_SEM_A_SENHA")
        compare([j.liberada, achar("escolherArquivos")], [false, null], "CONTEUDO_ANTES_DA_SENHA")
        compare(Sistema.pedidos("gerente_encerrar").pop().dados.chave, chave, "a senha de antes continuou valendo")
        digitarSenha(); compare(j.arquivos.length, 0)
        compare(guardado().estado.arquivos, tres, "a de antes continua nos Rascunhos")
        j.voltouDaGuia(true); wait(100)
        compare([j.passo, j.erro, Sistema.ocupado()], [1, "", false], "a guia de antes mexeu na importação nova")
    }
    // O rascunho que estava na prévia também para onde há o que dizer.
    function test_b09_continuar_nao_pula_os_avisos() {
        naPrevia()
        const id = Object.keys(Sistema.rascunhos)[0]
        compare(Sistema.rascunhos[id].estado.passo, 3)
        const aviso = "c.xml: o arquivo está cortado no meio."
        Sistema.notas = Object.assign({}, Sistema.notas, {ignorados: 1, avisos: [aviso]})
        w.retomarTrabalho({id: id}); j = continuada(pilha().currentItem)
        lendo(); acabar(); wait(100)
        compare([j.passo, temTexto(aviso), temTexto("1 arquivo ignorado")], [2, true, true], "PULOU_O_AVISO")
        keyClick(Qt.Key_Return); compare(j.passo, 3)
    }

    // ---- Passo 3: a prévia ----
    function test_c01_as_linhas_dizem_o_que_entra() {
        naPrevia()
        compare(j.linhas.map(l => l.chave), ["qClientes", "qFornecedores", "qPecasLoja", "qPecasFornecedor", "qCompras"])
        const l = linha("qClientes")
        compare([findChild(l, "tituloDoCadastro").text, findChild(l, "novosDoCadastro").text, findChild(l, "jaExistemDoCadastro").text], ["Clientes", "18", "6"])
        compare(findChild(linha("qPecasLoja"), "jaExistemDoCadastro").text, "—")
        for (const t of ["Toque numa linha para deixá-la de fora.", "46 notas lidas", "Ana Souza, Bruno Lima, Carla Dias…", "2 cadastros já existentes passam a ser cliente",
                         "Entra junto com \"Peças de fornecedores\"", "3 já cadastradas ganham GTIN ou código do fornecedor: Pastilha de freio dianteira",
                         "Peça sem código de barras pode ficar repetida", "Entram em rascunho: o estoque e o A pagar só mudam", "Já lançou no sistema antigo? Deixe de fora.",
                         "2 notas não servem para Compras: só os cadastros", "2 itens precisam de identificação."])
            verify(temTexto(t), "falta: " + t)
        verify(linha("qPecasLoja").height >= 48 && linha("qPecasLoja").height < 52, "a linha simples tem 48")
        // Sem novidade nem mudança, a linha não aparece.
        cleanup(); init()
        Sistema.notas = Object.assign({}, Sistema.notas, {clientesNovos: 0, clientesViram: 0, pecasLojaNovas: 0, comprasNaoServe: 0, comprasNovas: 0})
        naPrevia()
        compare(j.linhas.map(l => l.chave), ["qFornecedores", "qPecasFornecedor"])
        compare(Sistema.pedidos("importar_previa").length, 1, "leu duas vezes sem ninguém ter deixado nada de fora")
    }
    // A mutação da T118: importar o que ficou de fora.
    function test_pec03_previa_exige_ficha_ativa_e_leva_a_escolha_ao_cadastro() {
        Sistema.notas = Object.assign({}, Sistema.notas, {fornecedoresConferir:[
            {documento:"teste",nome:"Fornecedor da nota",fichas:[
                {id:"a",nome:"Ficha antiga",codigo:"1",ativo:false},
                {id:"b",nome:"Ficha atual",codigo:"2",ativo:true}
            ]}
        ]})
        abrir(); escolher(); acabar()
        tryVerify(()=>!!achar("opcao_1"),2000)
        verify(!achar("opcao_0").enabled)
        verify(!achar("opcao_1").checked)
        verify(!j.podeCadastrar)
        compare(Sistema.pedidos("importar_cadastros").length,0)
        Sistema.notas = Object.assign({}, Sistema.notas, {fornecedoresConferir:[]})
        wait(410)
        clicar(achar("opcao_1"))
        lendo()
        compare(Sistema.emCurso.dados.fornecedoresEscolhidos.teste,"b")
        acabar()
        tryCompare(j, "passo", 3)
        clicar(achar("cadastrarImportacao")); wait(50)
        compare(Sistema.emCurso.cmd,"importar_cadastros")
        compare(Sistema.emCurso.dados.fornecedoresEscolhidos.teste,"b")
        acabar()
    }
    function test_pec03_desativada_entre_previa_e_cadastro_exige_nova_escolha() {
        failOnWarning(/Cannot set activeFocusOnTab/)
        naPrevia()
        Sistema.recusas = {importar_cadastros: {ok:false, campo:"fornecedorEscolhido", erro:"Confira o fornecedor."}}
        Sistema.notas = Object.assign({}, Sistema.notas, {fornecedoresConferir:[
            {documento:"teste",nome:"Fornecedor",fichas:[
                {id:"a",nome:"Ficha desativada",codigo:"1",ativo:false},
                {id:"b",nome:"Ficha disponível",codigo:"2",ativo:true}
            ]}
        ]})
        clicar(achar("cadastrarImportacao")); wait(50); acabar()
        lendo()
        verify(!j.podeCadastrar)
        acabar()
        tryVerify(()=>!!achar("opcao_1"),2000)
        verify(!achar("opcao_0").enabled)
        compare(cadastrou().length,1)
        Sistema.notas = Object.assign({}, Sistema.notas, {fornecedoresConferir:[]})
        wait(410)
        clicar(achar("opcao_1"))
        lendo()
        compare(Sistema.emCurso.dados.fornecedoresEscolhidos.teste,"b")
        acabar()
        tryVerify(()=>j.podeCadastrar)
        compare(cadastrou().length,1)
        clicar(achar("cadastrarImportacao")); wait(50)
        compare(Sistema.emCurso.dados.fornecedoresEscolhidos.teste,"b")
        acabar()
    }
    function test_com12_outro_destinatario() {
        Sistema.notas = Object.assign({}, Sistema.notas, {notasOutroDestinatario:2})
        naPrevia()
        const incluir = achar("incluirOutroDestinatario")
        verify(!!incluir && incluir.visible && !incluir.checked)
        verify(incluir.text.includes("2"))
        verify(incluir.text.includes("sem destinatário"))
        clicar(incluir)
        lendo()
        compare(Sistema.emCurso.dados.incluirOutroDestinatario,true)
        verify(!achar("cadastrarImportacao").enabled)
        acabar()
        verify(incluir.checked)
        clicar(achar("cadastrarImportacao")); wait(50)
        compare(Sistema.emCurso.dados.incluirOutroDestinatario,true)
        acabar()
    }
    function test_c02_o_que_fica_de_fora_nao_entra() {
        naPrevia()
        trocar("qCompras")
        verify(selo("qCompras"), "sem o selo")
        compare([dito("situacaoDaPrevia"), achar("cadastrarImportacao").enabled], ["Conferindo…", false], "dá para cadastrar conferindo")
        compare(Sistema.emCurso.dados.compras, false)
        acabar()
        trocar("qClientes"); acabar()
        compare([achar("cadastrarImportacao").enabled, linha("qClientes").linhaLigada, linha("qCompras").linhaLigada], [true, false, false])
        // Os cadastros mudaram: a prévia é refeita com o porquê à vista, e o que estava de fora continua.
        Sistema.versao = 2
        clicar(achar("cadastrarImportacao")); wait(50); acabar(); lendo()
        verify(!achar("cadastrarImportacao").enabled)
        acabar(); lendo()
        compare([Sistema.emCurso.dados.compras, Sistema.emCurso.dados.clientes], [false, false], "ESQUECEU_AO_RELER")
        acabar(); wait(50)
        compare(j.passo, 3)
        verify(dito("erroDaImportacao").indexOf("mudaram desde a prévia") >= 0, "não disse por quê")
        verify(selo("qCompras") && selo("qClientes"))
        clicar(achar("cadastrarImportacao")); wait(50); acabar(); wait(100)
        const d = cadastrou().pop().dados
        compare([d.clientes, d.fornecedores, d.pecasLoja, d.pecasFornecedor, d.compras], [false, true, true, true, false], "ENTROU_O_QUE_FICOU_DE_FORA")
        compare(d.arquivos, tres)
    }
    // A última troca vale, também a feita durante o "Conferindo…"; o resultado do meio é ignorado.
    function test_c03_trocas_durante_a_conferencia() {
        naPrevia()
        trocar("qPecasLoja"); compare(Sistema.emCurso.dados.pecasLoja, false)
        trocar("qCompras")
        verify(selo("qPecasLoja") && selo("qCompras"), "a linha não respondeu durante a conferência")
        compare(Sistema.pedidos("importar_previa").length, 2)
        acabar()
        verify(!achar("cadastrarImportacao").enabled, "CADASTRARIA_A_PREVIA_DE_ANTES")
        lendo()
        compare([Sistema.emCurso.dados.pecasLoja, Sistema.emCurso.dados.compras], [false, false])
        acabar(); wait(50)
        verify(achar("cadastrarImportacao").enabled)
        compare(guardado().estado.fora, ["qCompras", "qPecasLoja"], "a troca feita com o núcleo ocupado não foi guardada")
    }
    // FI-1 (a) e A3 da T108: enquanto as peças ou as compras do fornecedor entrarem, ele entra junto, com o porquê.
    function test_c04_o_fornecedor_entra_junto() {
        naPrevia()
        trocar("qFornecedores"); compare([selo("qFornecedores"), j.trabalho], [false, ""], "SOLTOU_O_FORNECEDOR")
        trocar("qPecasFornecedor"); acabar()
        verify(temTexto("Entra junto com \"Compras\""))
        trocar("qFornecedores"); verify(!selo("qFornecedores"))
        trocar("qCompras"); acabar()
        verify(!temTexto("Entra junto com"))
        trocar("qFornecedores"); verify(selo("qFornecedores")); compare(Sistema.emCurso.dados.fornecedores, false); acabar()
        // De volta: ele entra junto outra vez, e volta à escolha da pessoa quando elas saem.
        trocar("qCompras"); compare([Sistema.emCurso.dados.fornecedores, Sistema.emCurso.dados.compras], [true, true]); acabar()
        verify(!selo("qFornecedores") && temTexto("Entra junto com \"Compras\""))
        trocar("qCompras"); compare(Sistema.emCurso.dados.fornecedores, false); acabar()
        compare(j.erro, "")
    }
    function test_c05_nada_escolhido() {
        naPrevia()
        for (const k of ["qCompras", "qPecasFornecedor", "qPecasLoja", "qFornecedores", "qClientes"]) { trocar(k); acabar() }
        const b = achar("cadastrarImportacao")
        verify(!b.enabled, "CADASTRARIA_NADA"); verify(b.Accessible.description !== "")
        compare(dito("instrucaoDaPrevia"), "Tudo ficou de fora. Toque numa linha para trazê-la de volta.")
        compare(j.linhas.length, 5, "a linha de fora sumiu do quadro")
        trocar("qClientes"); acabar(); verify(b.enabled)
    }
    // O duplo clique chega como dois: a linha não vai e volta.
    function test_c06_o_duplo_clique_age_uma_vez() {
        naPrevia(); wait(410); parar()
        mouseDoubleClickSequence(rolarAte(linha("qCompras")), 60, 12); wait(30)
        verify(selo("qCompras"), "AGIU_DUAS_VEZES")
        compare(Sistema.pedidos("importar_previa").length, 2); acabar()
        // Peças de fornecedores encolhe a linha do fornecedor e a dela: o segundo clique cairia noutra linha.
        wait(500); mouseDoubleClickSequence(rolarAte(linha("qPecasFornecedor")), 60, linha("qPecasFornecedor").height - 6); wait(30)
        compare(Object.keys(j.fora).sort(), ["qCompras", "qPecasFornecedor"], "o segundo clique mudou a linha que subiu")
    }
    // Só peças que ganham GTIN, sem nenhuma nova: a linha aparece, entra, e não some ao deixar de fora.
    function test_rev4_so_mudancas_diz_que_atualizou() {
        Sistema.notas = Object.assign({}, Sistema.notas, {clientesNovos: 0, clientesViram: 0, fornecedoresNovos: 0,
            pecasLojaNovas: 0, pecasFornecedorNovas: 0, comprasNovas: 0, comprasNaoServe: 0, gtinForn: 0, gtinLoja: 2, identificarForn: 0})
        naPrevia()
        compare(j.previa.pecasQueMudam, 2)
        clicar(achar("cadastrarImportacao")); wait(50); acabar()
        tryVerify(() => !j.visible)
        compare(noAbismo().map(a => a.texto), ["Cadastros atualizados."])
    }
    function test_rev4_so_pendencias_diz_o_que_falta() {
        Sistema.notas = Object.assign({}, Sistema.notas, {clientesNovos: 0, clientesViram: 0, fornecedoresNovos: 0,
            pecasLojaNovas: 0, pecasFornecedorNovas: 0, comprasNovas: 0, comprasNaoServe: 0, gtinForn: 0, identificarForn: 2})
        naPrevia()
        clicar(achar("cadastrarImportacao")); wait(50); acabar()
        tryCompare(j, "aba", "pendencias")
        compare(noAbismo().map(a => a.texto), ["Falta identificar 2 itens."])
    }
    function test_c07_so_mudancas_nao_some() {
        Sistema.notas = Object.assign({}, Sistema.notas, {clientesNovos: 0, clientesViram: 0, fornecedoresNovos: 0, pecasLojaNovas: 0, pecasFornecedorNovas: 0,
                                                          comprasNovas: 0, comprasNaoServe: 0, gtinForn: 0, gtinLoja: 2, identificarForn: 0})
        naPrevia()
        compare(j.linhas.map(l => l.chave), ["qPecasLoja"]); verify(temTexto("2 já cadastradas ganham GTIN: "))
        trocar("qPecasLoja"); acabar()
        compare([j.linhas.length, selo("qPecasLoja"), achar("cadastrarImportacao").enabled], [1, true, false], "SUMIU_AO_DEIXAR_DE_FORA")
        trocar("qPecasLoja"); acabar()
        clicar(achar("cadastrarImportacao")); wait(50)
        compare(Sistema.emCurso.dados.pecasLoja, true); acabar(); wait(50)
    }
    function test_c08_so_teclado() {
        naPrevia()
        tryVerify(() => nomeDoCursor() === "Clientes", 1000, "o cursor não foi para a lista")
        keyClick(Qt.Key_Down); keyClick(Qt.Key_Down); keyClick(Qt.Key_Up)
        compare(nomeDoCursor(), "Fornecedores")
        keyClick(Qt.Key_Up)
        for (const t of [Qt.Key_Return, Qt.Key_Enter]) keyClick(t)
        compare([selo("qClientes"), cadastrou().length], [false, 0], "O_ENTER_AGIU")
        keyClick(Qt.Key_Space); verify(selo("qClientes")); acabar(); wait(450)
        compare(nomeDoCursor(), "Clientes", "o cursor saiu da linha depois de conferir")
        keyClick(Qt.Key_Space); verify(!selo("qClientes")); acabar(); wait(50)
        keyClick(Qt.Key_Tab); compare(nomeDoCursor(), "conferirPendencias")
        // "Conferir" leva à aba, com os motivos; a seta traz de volta à prévia, na mesma linha.
        keyClick(Qt.Key_Space); wait(30); compare(dito("motivosDasPendencias").split("\n")[1], "Mais de uma peça parecida: 2")
        keyClick(Qt.Key_Escape); wait(30); compare([j.aba, j.passo, nomeDoCursor()], ["cadastros", 3, "Clientes"])
        keyClick(Qt.Key_Tab); keyClick(Qt.Key_Tab); compare(nomeDoCursor(), "cadastrarImportacao")
        keyClick(Qt.Key_Backtab); keyClick(Qt.Key_Backtab); compare(nomeDoCursor(), "Clientes")
        keyClick(Qt.Key_Tab); keyClick(Qt.Key_Tab); keyClick(Qt.Key_Return); wait(30)
        compare(Sistema.emCurso.cmd, "importar_cadastros"); acabar(); wait(100)
        tryVerify(() => nomeDoCursor().startsWith("ITEM NOVO 0"), 1000, "o cursor não foi para a primeira pendência: " + nomeDoCursor())
    }
    function test_c09_leitor_de_tela() {
        naPrevia()
        const alvo = k => findChild(linha(k), "alvoDaLinha").Accessible
        compare([alvo("qCompras").role, alvo("qCompras").checkable, alvo("qCompras").checked], [Accessible.CheckBox, true, true])
        verify(alvo("qClientes").name.startsWith("Clientes: 18 novos, 6 já existem. Ana Souza"), alvo("qClientes").name)
        verify(alvo("qFornecedores").name.indexOf("Entra junto com") > 0)
        wait(410); alvo("qCompras").toggleAction(); wait(20); acabar()
        compare(alvo("qCompras").checked, false)
        verify(alvo("qCompras").name.startsWith("Compras: 12 novas, 3 já existem. fica de fora"), alvo("qCompras").name)
        compare([achar("conferirPendencias").Accessible.name], ["Conferir os itens que precisam de identificação"])
        verify(todos(camada(), i => aVista(i) && i.clicked !== undefined && i.activeFocusOnTab).every(b => b.Accessible.name || b.text), "botão sem nome")
    }
    // A lista não toma o cursor de quem o chamou para si depois de uma janelinha (parecer da fundacao-024-listas v3).
    function test_c10_o_cursor_depois_de_uma_janelinha() {
        naPrevia(); keyClick(Qt.Key_Down)
        w.confirmar("Prova", "Uma pergunta por cima", "Certo", () => {}, "principal")
        tryVerify(() => w.janelinhasAbertas.length === 2, 2000); wait(50)
        keyClick(Qt.Key_Escape); tryVerify(() => w.janelinhasAbertas.length === 1, 2000); wait(50)
        compare(nomeDoCursor(), "Fornecedores", "o cursor não voltou à linha")
        // Cadastrando, o cursor é da janelinha: a lista não o puxa, e nenhuma tecla muda uma linha.
        clicar(achar("cadastrarImportacao")); wait(100)
        verify(!achar("listaDaPrevia").activeFocus, "A_LISTA_TOMOU_O_CURSOR")
        w.confirmar("Prova", "Outra", "Certo", () => {}, "principal")
        tryVerify(() => w.janelinhasAbertas.length === 2, 2000); wait(50)
        keyClick(Qt.Key_Escape); tryVerify(() => w.janelinhasAbertas.length === 1, 2000); wait(100)
        verify(!achar("listaDaPrevia").activeFocus, "A_LISTA_TOMOU_O_CURSOR")
        keyClick(Qt.Key_Space); compare(Object.keys(j.fora), [])
        keyClick(Qt.Key_Escape); wait(30)
        compare([j.visible, j.passo, j.trabalho], [true, 3, "cadastrando"], "saiu no meio do cadastro")
        acabar(); wait(50)
    }
    readonly property var nadaDeNovo: ({clientesNovos: 0, clientesViram: 0, fornecedoresNovos: 0, pecasLojaNovas: 0, pecasFornecedorNovas: 0,
                                         comprasNovas: 0, comprasNaoServe: 0, gtinForn: 0, gtinLoja: 0, identificarForn: 0})
    // B1 da volta 1: a peça já ligada ao fornecedor que ganha outro código de barras é dita pelo nome, e pode ficar de fora.
    function test_c11_a_peca_que_muda_e_sempre_dita() {
        Sistema.notas = Object.assign({}, Sistema.notas, nadaDeNovo, {gtinJa: 1})
        naPrevia()
        compare(j.linhas.map(l => l.chave), ["qPecasFornecedor"], "A_PECA_MUDARIA_CALADA")
        verify(temTexto("1 já cadastrada ganha GTIN ou código do fornecedor: Filtro de óleo"), "NAO_DISSE_QUAL")
        verify(findChild(linha("qPecasFornecedor"), "alvoDaLinha").Accessible.name.indexOf("Filtro de óleo") > 0)
        trocar("qPecasFornecedor"); compare(Sistema.emCurso.dados.pecasFornecedor, false); acabar()
        compare([selo("qPecasFornecedor"), achar("cadastrarImportacao").enabled, temTexto("Filtro de óleo")], [true, false, false])
        trocar("qPecasFornecedor"); acabar()
        clicar(achar("cadastrarImportacao")); wait(50); compare(Sistema.emCurso.dados.pecasFornecedor, true); acabar(); wait(50)
        // Com peças novas na mesma leva, e com a loja também mudando as dela: cada linha diz as suas.
        cleanup(); init()
        Sistema.notas = Object.assign({}, Sistema.notas, {gtinForn: 0, gtinJa: 1, gtinSemNome: 8, gtinLoja: 2})
        naPrevia()
        const diz = (chave, frase) => findChild(linha(chave), "alvoDaLinha").Accessible.name.indexOf(frase) > 0
        verify(diz("qPecasFornecedor", "21 novas. 9 já cadastradas ganham GTIN ou código do fornecedor: Filtro de óleo…"), "NAO_DISSE_QUAL com peças novas")
        verify(diz("qPecasLoja", "54 novas. 2 já cadastradas ganham GTIN: Vela de ignição, Bateria 60 Ah"), "a loja não disse as dela")
    }
    // O GTIN que as duas origens trazem vale pela loja. Sem ela, a peça mudaria pelo fornecedor: a linha dele aparece e diz.
    function test_c12_a_mudanca_passa_de_uma_origem_a_outra() {
        Sistema.notas = Object.assign({}, Sistema.notas, nadaDeNovo, {gtinNasDuas: 1})
        naPrevia()
        compare(j.linhas.map(l => l.chave), ["qPecasLoja"]); verify(temTexto("1 já cadastrada ganha GTIN: Amortecedor"))
        trocar("qPecasLoja"); acabar(); wait(30)
        compare(j.linhas.map(l => l.chave), ["qPecasLoja", "qPecasFornecedor"], "A_PECA_MUDARIA_CALADA")
        verify(temTexto("1 já cadastrada ganha GTIN ou código do fornecedor: Amortecedor"))
        // Deixada de fora também, ela continua no quadro, para poder voltar.
        trocar("qPecasFornecedor"); acabar(); wait(30)
        compare([j.linhas.length, selo("qPecasLoja"), selo("qPecasFornecedor"), achar("cadastrarImportacao").enabled], [2, true, true, false])
        trocar("qPecasFornecedor"); compare([Sistema.emCurso.dados.pecasLoja, Sistema.emCurso.dados.pecasFornecedor], [false, true]); acabar(); wait(30)
        verify(achar("cadastrarImportacao").enabled && temTexto("do fornecedor: Amortecedor"))
        trocar("qPecasLoja"); acabar(); wait(30)
        compare(j.linhas.map(l => l.chave), ["qPecasLoja"], "a linha sem mudança ficou")
    }
    // Outro caixa mexeu nos cadastros depois da leitura: a prévia de uma troca já conta o de agora, e nada entra escondido.
    function test_c13_a_troca_traz_os_numeros_de_agora() {
        Sistema.notas = Object.assign({}, Sistema.notas, {pecasFornecedorNovas: 0, gtinForn: 0, identificarForn: 0})
        naPrevia(); verify(!linha("qPecasFornecedor"))
        Sistema.notas = Object.assign({}, Sistema.notas, {pecasFornecedorNovas: 3, clientesNovos: 19, gtinJa: 1}); Sistema.versao = 2
        trocar("qCompras"); acabar(); wait(30)
        verify(linha("qPecasFornecedor"), "ENTRARIA_ESCONDIDO")
        compare([findChild(linha("qPecasFornecedor"), "novosDoCadastro").text, findChild(linha("qClientes"), "novosDoCadastro").text], ["3", "19"], "NUMEROS_DE_ANTES")
        verify(temTexto("do fornecedor: Filtro de óleo") && selo("qCompras"))
    }
    // Quem é rápido no teclado: cada Espaço é de uma linha, e nenhum se perde.
    function test_c14_o_teclado_rapido_nao_perde_nada() {
        naPrevia()
        tryVerify(() => nomeDoCursor() === "Clientes", 1000)
        keyClick(Qt.Key_Space); keyClick(Qt.Key_Down); keyClick(Qt.Key_Down); keyClick(Qt.Key_Space); keyClick(Qt.Key_Down); keyClick(Qt.Key_Space)
        compare(Object.keys(j.fora).sort(), ["qClientes", "qPecasFornecedor", "qPecasLoja"], "ENGOLIU_O_ESPACO")
        // Outra vez na mesma linha: ela volta.
        keyClick(Qt.Key_Space); compare(Object.keys(j.fora).sort(), ["qClientes", "qPecasLoja"], "ENGOLIU_O_ESPACO")
        acabar(); lendo(); compare(Sistema.emCurso.dados.clientes, false); acabar()
    }
    // "Conferir" leva à aba das pendências, com os motivos à vista, e a prévia continua como estava.
    function test_c15_conferir_leva_a_aba() {
        Sistema.notas = Object.assign({}, Sistema.notas, {gtinLoja: 2, gtinJa: 1, jaAbertas: 1})
        naPrevia(); trocar("qCompras"); acabar()
        clicar(rolarAte(achar("conferirPendencias"))); wait(100)
        compare([j.aba, j.passo], ["pendencias", 3], "Conferir não levou à aba")
        compare(dito("motivosDasPendencias").split("\n"),
                ["2 itens destas notas precisam de identificação. Eles chegam aqui depois de cadastrar.", "Mais de uma peça parecida: 2 (1 já esperava)"])
        compare(String(pilha().currentItem), String(tela), "saiu da importação")
        verify(!temTexto("Tudo o que veio nos XMLs já virou peça."), "disse que não há nada, e há 2 chegando")
        keyClick(Qt.Key_Escape); wait(50)
        compare([j.aba, j.passo, selo("qCompras"), Sistema.pedidos("importar_previa").length], ["cadastros", 3, true, 2], "a prévia não ficou como estava")
    }

    // ---- Cadastrar ----
    function test_d01_com_pendencias_passa_para_a_aba() {
        naPrevia()
        const chave = j.chave
        verify(guardado())
        let avisou = 0
        const conta = () => avisou++
        j.importou.connect(conta)
        parar(); mouseDoubleClickSequence(achar("cadastrarImportacao"), 20, 20); wait(30)
        compare(cadastrou().length, 1, "CADASTROU_DUAS_VEZES"); compare(cadastrou()[0].dados.chaveOperacao, chave)
        acabar(); wait(100)
        j.importou.disconnect(conta)
        compare([j.aba, j.passo, avisou, Object.keys(Sistema.rascunhos).length], ["pendencias", 1, 1, 0], "o rascunho ficou, ou a tela não soube")
        // 023: o abismo diz, e nada se repete dentro da janelinha. As notas ainda pedem a pessoa: o aviso fica, com o caminho.
        compare(noAbismo().map(a => [a.texto, a.tipo, a.botao]),
                [["Cadastrados: 18 clientes, 4 fornecedores, 75 peças. 12 notas de compra foram para Compras, em rascunho.", "acao", "Abrir Compras"]])
        compare([w.avisosDoAbismo.passageiros, achar("recadoDasPendencias")], [0, null], "DISSE_DUAS_VEZES")
        compare([achar("listaDePendencias").count, j.arquivos.length, dito("motivosDasPendencias")], [2, 0, ""], "os itens não chegaram")
        verify(temTexto("Pendências de identificação · 2"))
        // A importação seguinte é outra operação: com a mesma chave, o núcleo diria que já estava feita.
        verify(j.chave !== chave, "A_MESMA_CHAVE")
        // Nada espera resposta: a seta fecha sem perguntar.
        keyClick(Qt.Key_Escape); tryVerify(() => !j.visible, 2000, "perguntou sem ter o quê")
    }
    // Sem nota de compra, é só notícia: passa sozinha. E o que já estava feito é dito uma vez só, com ou sem o botão.
    function test_d01b_o_aviso_do_que_entrou_data() {
        return [{tag: "sem notas", compras: 0, repetida: false}, {tag: "sem notas, repetida", compras: 0, repetida: true},
                {tag: "uma nota", compras: 1, repetida: false}, {tag: "uma nota, repetida", compras: 1, repetida: true}]
    }
    function test_d01b_o_aviso_do_que_entrou(d) {
        abrir()
        j.depoisDeImportar({ok: true, repetida: d.repetida, dados: {clientes: 2, fornecedores: 0, pecas: 1, compras: d.compras}}); wait(50)
        const frase = (d.repetida ? "Já estava feito. " : "") + "Cadastrados: 2 clientes, 1 peça." + (d.compras ? " 1 nota de compra foi para Compras, em rascunho." : "")
        compare(noAbismo().map(a => [a.texto, a.tipo, a.botao]), [[frase, d.compras ? "acao" : "ok", d.compras ? "Abrir Compras" : ""]])
        compare(w.avisosDoAbismo.passageiros, d.compras ? 0 : 1)
        // O próximo aviso, de outra coisa, não herda o "Já estava feito.".
        w.avisosDoAbismo.esvaziar(); ServicosDaTela.avisar("Outra coisa.", "ok"); compare(noAbismo().map(a => a.texto), ["Outra coisa."])
    }
    // A falha ao guardar é dita na hora, com a janelinha aberta: uma vez, até o clique. Guardou e falhou de novo, é dita de novo.
    function test_d01c_nao_guardou_e_dito_na_hora() {
        const cheio = {trabalho_guardar: {ok: false, erro: "O disco está cheio."}}
        const frase = "Não foi possível guardar a importação nos Rascunhos. O disco está cheio."
        naPrevia()
        w.avisosDoAbismo.esvaziar()
        Sistema.recusas = cheio; j.guardarAgora(true); wait(30)
        verify(j.visible && j.rascunhoFalhou, "a prova não vale: guardou")
        compare(noAbismo().map(a => [a.texto, a.tipo]), [[frase, "erro"]], "CALOU")
        w.avisosDoAbismo.esvaziar()
        Sistema.recusas = cheio; j.guardarAgora(true); wait(30)
        compare([j.rascunhoFalhou, noAbismo().length], [true, 0], "REPETIU_A_CADA_TENTATIVA")
        j.guardarAgora(true); verify(!j.rascunhoFalhou)
        Sistema.recusas = cheio; j.guardarAgora(true); wait(30)
        compare(noAbismo().map(a => a.texto), [frase])
    }
    function test_d02_sem_pendencias_fecha() {
        Sistema.notas = Object.assign({}, Sistema.notas, {identificarForn: 0})
        naPrevia(); clicar(achar("cadastrarImportacao")); wait(30); acabar()
        tryVerify(() => !j.visible, 2000, "não fechou")
        compare([Object.keys(Sistema.rascunhos).length, j.temTrabalho], [0, false])
    }
    // A senha venceu no meio: é pedida de novo, e o cadastro continua com o que estava escolhido.
    function test_d03_a_senha_vencida_e_pedida_de_novo() {
        Sistema.gerente = false
        j.abrirCom(); digitarSenha(); escolher(); acabar(); tryCompare(j, "passo", 3)
        trocar("qCompras"); acabar()
        Sistema.recusas = {importar_cadastros: {ok: false, erro: "Só o gerente pode.", campo: "gerente"}}
        clicar(achar("cadastrarImportacao")); wait(30); acabar()
        digitarSenha()
        tryVerify(() => Sistema.emCurso && Sistema.emCurso.cmd === "importar_cadastros", 2000, "não continuou")
        compare(Sistema.emCurso.dados.compras, false); acabar(); wait(100)
        compare(j.aba, "pendencias")
        // Quem desiste da senha no meio não perde nada: a importação espera nos Rascunhos.
        cleanup(); init(); Sistema.gerente = false
        j.abrirCom(); digitarSenha()
        Sistema.recusas = {importar_previa: {ok: false, erro: "Só o gerente pode.", campo: "gerente"}}
        escolher(); acabar()
        tryVerify(() => temTexto("Importar cadastros: autorize o acesso"), 2000)
        keyClick(Qt.Key_Escape); tryVerify(() => !j.visible, 2000, "ficou uma janelinha vazia")
        compare(guardado().estado.arquivos, tres, "PERDEU_OS_ARQUIVOS")
    }

    // ---- Nada se perde ----
    function test_e01_guarda_sozinho_antes_de_ler() {
        abrir(); escolher()
        const t = guardado()
        verify(t, "NAO_GUARDOU"); compare([t.tipo, t.estado.arquivos, t.estado.passo, t.estado.fora, t.estado.origem], ["importacao", tres, 2, [], "pecas"])
        compare(t.chaveOperacao, j.chave)
        verify(Sistema.chamados.findIndex(c => c.cmd === "trabalho_guardar") < Sistema.chamados.findIndex(c => c.cmd === "importar_previa"), "guardou depois de ler")
        acabar(); tryCompare(j, "passo", 3); trocar("qCompras")
        compare([guardado().estado.passo, guardado().estado.fora], [3, ["qCompras"]], "a linha de fora não foi guardada")
        acabar()
        compare(Object.keys(Sistema.rascunhos).length, 1, "um rascunho só")
    }
    // A queda: outra sessão continua dos Rascunhos. Pede a senha, confere os arquivos, diz o que sumiu e lê de novo.
    function continuarDepois(origem, telaDela) {
        abrirTela(origem[0], origem[1])
        Sistema.gerente = false
        j.abrirCom(); digitarSenha(); escolher(); acabar(); tryCompare(j, "passo", 3); trocar("qCompras"); acabar()
        const chave = j.chave, id = Object.keys(Sistema.rascunhos)[0]
        abrirTela("TelaPecas")
        Sistema.chamados = []; Sistema.sumiram = ["/loja/b.zip"]
        w.retomarTrabalho({id: id})
        tela = pilha().currentItem; j = continuada(tela)
        verify(String(tela).indexOf(telaDela) >= 0, "abriu " + tela)
        tryVerify(() => temTexto("Importar cadastros: autorize o acesso"), 2000, "NAO_PEDIU_A_SENHA")
        compare([Sistema.pedidos("arquivos_conferir").length, achar("listaDaPrevia")], [0, null], "mostrou antes da senha")
        digitarSenha(); lendo()
        compare(Sistema.emCurso.dados.arquivos, ["/loja/a.xml", "/loja/c.xml"], "NAO_CONFERIU")
        compare(dito("arquivosSumidos"), "Não estão mais no lugar e ficaram de fora: b.zip. Os outros continuam escolhidos.")
        acabar(); lendo(); compare(Sistema.emCurso.dados.compras, false); acabar(); wait(50)
        compare([j.passo, selo("qCompras"), selo("qClientes")], [3, true, false], "ESQUECEU_O_QUE_FICOU_DE_FORA")
        compare(guardado().estado.arquivos.slice().sort(), tres, "o arquivo que pode voltar foi esquecido")
        clicar(achar("cadastrarImportacao")); wait(50)
        compare([Sistema.emCurso.dados.compras, Sistema.emCurso.dados.chaveOperacao], [false, chave], "ENTROU_O_QUE_FICOU_DE_FORA")
        acabar(); wait(100)
        compare(Object.keys(Sistema.rascunhos).length, 0)
    }
    function test_e02_continua_em_pecas() { continuarDepois(["TelaPecas", {}], "TelaPecas") }
    function test_e03_continua_em_clientes() {
        continuarDepois(["TelaPessoas", {papel: "cliente"}], "TelaPessoas"); compare(tela.papel, "cliente")
        cleanup(); init()
        continuarDepois(["TelaPessoas", {papel: "fornecedor"}], "TelaPessoas"); compare(tela.papel, "fornecedor")
    }
    function test_e04_todos_sumiram() {
        abrir(); escolher(); acabar(); wait(50)
        const id = Object.keys(Sistema.rascunhos)[0]
        abrirTela("TelaPecas")
        Sistema.sumiram = tres
        w.retomarTrabalho({id: id}); j = continuada(pilha().currentItem)
        tryVerify(() => j.liberada, 2000); wait(100)
        compare([j.passo, dito("erroDaImportacao")], [1, "Os arquivos escolhidos não estão mais no lugar (a.xml, b.zip, c.xml). Escolha de novo."])
        compare(Object.keys(Sistema.rascunhos).length, 1, "PERDEU_O_RASCUNHO")
        // O pen drive voltou.
        Sistema.sumiram = []
        compare(achar("seguirComOsArquivos").text, "Tentar de novo")
        clicar(achar("seguirComOsArquivos")); lendo(); compare(Sistema.emCurso.dados.arquivos.length, 3)
        acabar(); tryCompare(j, "passo", 3); compare(dito("arquivosSumidos"), "")
    }
    function test_e05_a_saida_pergunta() {
        abrir(); keyClick(Qt.Key_Escape); tryVerify(() => !j.visible, 2000, "sem nada escolhido, fecha direto")
        abrir(); escolher(); keyClick(Qt.Key_Escape); acabar(); wait(80)
        keyClick(Qt.Key_Escape); tryVerify(() => temTexto("Sair da importação?"), 2000, "SAIU_SEM_PERGUNTAR")
        clicarNaPergunta("Anotar"); tryVerify(() => !j.visible, 2000)
        compare([guardado().anotar, guardado().estado.arquivos], [true, tres])
        abrir(); compare(j.arquivos.length, 0, "a importação nova veio com a de antes")
        escolher(); keyClick(Qt.Key_Escape); acabar(); wait(80); keyClick(Qt.Key_Escape)
        clicarNaPergunta("Descartar"); tryVerify(() => !j.visible, 2000)
        compare(Object.keys(Sistema.rascunhos).length, 1, "descartou o outro, ou não descartou")
    }
    // Com a leitura ainda rodando: a janela mostra a espera, e a anotação (ou o descarte) é feita quando ela acaba.
    function test_e06_sair_com_a_leitura_rodando() {
        const espera = () => todos(w.contentItem, i => i.detalhe !== undefined && i.focoAntes !== undefined && i.visible)[0]
        for (const [resposta, sobram] of [["Anotar", 1], ["Descartar", 1]]) {
            abrir(); escolher(); keyClick(Qt.Key_Escape); wait(20); keyClick(Qt.Key_Escape)
            clicarNaPergunta(resposta); tryVerify(() => !j.visible, 2000)
            verify(Sistema.ocupado())
            tryVerify(() => espera() && espera().texto === "Terminando de ler os arquivos…", 1000, "A_JANELA_FICOU_SEM_ESPERA")
            acabar(); tryVerify(() => !espera(), 1000, "a espera ficou")
            tryCompare(j, "temTrabalho", false, 1000)
            compare(Object.keys(Sistema.rascunhos).length, sobram, resposta)
            compare(guardado().anotar, true, "ANOTOU_SEM_ANOTAR")
        }
        verify(!temTexto("Não foi possível"))
    }
    // Fechar o programa no meio da leitura: tudo já está guardado, e nada diz o contrário.
    function test_e07_fechar_o_programa() {
        abrir(); escolher()
        w.close()
        tryVerify(() => temTexto("O Rustinho está lendo os arquivos"), 2000, "a pergunta não é a da leitura")
        verify(!temTexto("não pôde ser guardad"), "DISSE_QUE_PERDERIA")
        compare(guardado().estado.arquivos, tres)
        keyClick(Qt.Key_Escape); wait(50); acabar(); tryCompare(j, "passo", 3)
        // Com uma troca que ainda não foi guardada (o núcleo está conferindo a anterior), ele avisa.
        trocar("qCompras"); trocar("qClientes")
        verify(!w.guardarRascunhosDaPilha() && tela.rascunhoFalhou, "PERDERIA_CALADO")
        acabar(); lendo(); verify(w.guardarRascunhosDaPilha(), "já guardada, e ainda diz que não"); acabar()
        compare(w.telaComRascunhoNaPilha(), tela)
    }
    // A troca feita durante o "Conferindo…" é guardada logo: a prévia de antes para, em vez de ir até o fim para ninguém.
    function test_e10_a_troca_durante_a_conferencia_e_guardada_logo() {
        naPrevia(); Sistema.paraLogo = true
        trocar("qCompras"); compare(guardado().estado.fora, ["qCompras"])
        trocar("qClientes"); wait(150)
        compare([Sistema.largadas, guardado().estado.fora], [1, ["qClientes", "qCompras"]], "A_QUEDA_LEVARIA_A_TROCA")
        verify(w.guardarRascunhosDaPilha(), "já guardada, e ainda diz que não")
        compare([Sistema.emCurso.dados.clientes, Sistema.emCurso.dados.compras, j.erro], [false, false, ""])
        acabar(); wait(30); verify(achar("cadastrarImportacao").enabled && selo("qClientes") && selo("qCompras"))
    }
    // O rascunho de um usuário desativado: olhar não é mudar, e a saída não oferece descartar por engano.
    function test_e08_o_trabalho_do_desativado() {
        abrir(); escolher(); acabar(); wait(50)
        const id = Object.keys(Sistema.rascunhos)[0], antes = JSON.stringify(Sistema.rascunhos)
        abrirTela("TelaPecas")
        w.abrirTelaDoTrabalho({resumo: {id: id, tipo: "importacao", titulo: "x"}, estado: Sistema.rascunhos[id].estado}, id)
        j = continuada(pilha().currentItem)
        lendo(); acabar(); wait(50); compare(j.passo, 3)
        verify(w.guardarRascunhosDaPilha(), "só de olhar, diria que há mudança perdida")
        compare(JSON.stringify(Sistema.rascunhos), antes, "GRAVOU_POR_CIMA_DO_DESATIVADO")
        while (w.janelinhasAbertas.length === 1 && j.passo > 1) keyClick(Qt.Key_Escape)
        keyClick(Qt.Key_Escape); tryVerify(() => temTexto("Manter trabalho guardado e voltar?"), 2000)
        clicarNaPergunta("Manter e voltar"); tryVerify(() => !j.visible, 2000)
        compare(JSON.stringify(Sistema.rascunhos), antes)
        // O gerente cadastra o que ele deixou: o rascunho dele acaba, pelo caminho do gerente.
        w.abrirTelaDoTrabalho({resumo: {id: id, tipo: "importacao", titulo: "x"}, estado: Sistema.rascunhos[id].estado}, id)
        j = continuada(pilha().currentItem)
        lendo(); acabar(); wait(50)
        achar("cadastrarImportacao").click(); wait(50); acabar(); wait(100)
        compare([j.aba, Sistema.pedidos("trabalho_gerente_concluir").map(c => c.dados.id), Object.keys(Sistema.rascunhos).length], ["pendencias", [id], 0])
    }

    // O que espera em Compras (024 T006) é do mesmo tipo e de outro lugar: não abre a importação de cadastros por engano.
    function test_e09_a_fila_de_compras_nao_abre_aqui() {
        Sistema.rascunhos = {fila: {tipo: "importacao", alvoId: "compras", titulo: "Compras", estado: {semCnpj: [], notas: []}}}
        w.retomarTrabalho({id: "fila"}); wait(300)
        compare(w.janelinhasAbertas.length, 0, "ABRIU_A_FILA_DE_COMPRAS")
        compare(Object.keys(Sistema.rascunhos), ["fila"])
    }

    // ---- O desenho ----
    function test_f01_cabe_em_todos_os_tamanhos_data() {
        const l = []
        for (const t of [[1280, 760], [1366, 768], [1920, 1080], [400, 800], [340, 480]])
            for (const m of ["dely", "dely_noite", "cerejeira", "cerejeira_noite"])
                l.push({tag: t.join("x") + " " + m, l: t[0], a: t[1], modo: m})
        return l
    }
    function test_f01_cabe_em_todos_os_tamanhos(d) {
        Tema.tema = d.modo; w.width = d.l; w.height = d.a; wait(80)
        const conferir = onde => {
            wait(60)
            const fundo = todos(camada(), i => i.objectName === "fundoDaJanelinha" && aVista(i))[0], miolo = achar("rolagemDoImportar")
            verify(fundo.height <= w.height - 15 && fundo.width <= Math.min(840, w.width - 20), onde + ": a janelinha passa da janela")
            for (const i of todos(j.contentItem, x => aVista(x) && x.text !== undefined && x.font !== undefined && x.width > 0)) {
                const p = i.mapToItem(fundo, 0, 0)
                verify(p.x >= 0 && p.x + i.width <= fundo.width + 0.5, onde + ": sai de lado: " + i.text)
                if (i.contentWidth !== undefined) {
                    verify(i.objectName === "arquivosEscolhidos" || !i.truncated, onde + ": cortado: " + i.text)
                    verify(i.contentWidth <= i.width + 1, onde + ": mais largo que o lugar: " + i.text)
                    verify(i.font.pixelSize >= 13, onde + ": pequeno demais: " + i.text)
                }
            }
            // Os botões ficam embaixo do miolo, inteiros e à vista.
            const baixo = todos(j.contentItem, x => aVista(x) && x instanceof Botao && todos(miolo, m => m === x).length === 0)
            for (const b of baixo) {
                const p = b.mapToItem(fundo, 0, 0)
                verify(p.y + b.height <= fundo.height && p.y >= miolo.mapToItem(fundo, 0, miolo.height).y - 1, onde + ": botão fora: " + b.text)
            }
            return baixo.length
        }
        abrir(); compare(conferir("escolher"), 2)
        verify(achar("areaDeSoltar").height >= 92)
        const como = todos(camada(), i => i.text === "Como funciona" && i.clicked !== undefined)[0]
        como.click(); wait(60)
        const e = achar("explicacaoDaImportacao"), rola = achar("rolagemDoImportar")
        verify(e.mapToItem(rola, 0, e.height).y <= rola.height + 1 || como.mapToItem(rola, 0, 0).y <= 1, "a explicação abriu fora da vista")
        conferir("como funciona"); como.click()
        escolher(); conferir("abrindo"); Sistema.leitura = '{"lidos":1036,"total":1048}'; wait(120); conferir("lendo"); acabar()
        conferir("prévia")
        if (d.l < 760) verify(temTexto("18 novos, 6 já existem"), "sem os números na janela estreita")
        for (const k of ["qCompras", "qClientes"]) { wait(410); j.trocar(k); conferir("conferindo"); acabar() }
        conferir("de fora"); verify(selo("qCompras"), "SEM_O_SELO na janela estreita")
        // Pelo teclado, a linha com o cursor está sempre à vista.
        achar("listaDaPrevia").forceActiveFocus(); keyClick(Qt.Key_End); wait(150)
        const u = achar("listaDaPrevia").currentItem, y = u.mapToItem(rola, 0, 0).y
        verify(y + u.height <= rola.height + 1 || y <= 1, "a linha do cursor está fora da vista")
        // A aba, com os motivos e depois de cadastrar, é medida em qml_024_importar_pendencias.py.
        Sistema.versao = 2; achar("cadastrarImportacao").click(); wait(50); conferir("cadastrando"); acabar(); lendo(); acabar(); lendo(); acabar(); conferir("recusada")
        achar("cadastrarImportacao").click(); wait(50); acabar(); wait(80); compare(j.aba, "pendencias")
        Tema.tema = "dely"
    }
    // O dedo (ou o mouse) que começa numa linha rola o miolo, e não muda a linha.
    function test_f03_arrastar_uma_linha_rola() {
        w.width = 340; w.height = 480; naPrevia(); wait(450)
        const m = achar("rolagemDoImportar"), alvo = linha("qFornecedores")
        verify(m.contentHeight > m.height + 80, "a prova não vale: tudo coube")
        rolarAte(alvo)
        const de = m.contentY, x = 60, y = alvo.mapToItem(m, 0, 30).y
        verify(y > 0 && y < m.height, "a linha não está à vista")
        const toque = touchEvent(m)
        toque.press(1, m, x, y).commit()
        for (let i = 1; i <= 10; i++) { toque.move(1, m, x, y - 10 * i).commit(); wait(16) }
        toque.release(1, m, x, y - 100).commit(); wait(400)
        verify(m.contentY > de + 30, "O_DEDO_NAO_ROLOU " + (m.contentY - de))
        compare([Object.keys(j.fora), Sistema.pedidos("importar_previa").length], [[], 1], "O_ARRASTO_MUDOU_A_LINHA")
        // E um toque parado muda.
        wait(400)
        const c = linha("qCompras"); m.contentY = Math.min(m.contentHeight - m.height, c.mapToItem(m.contentItem, 0, 0).y); wait(50)
        const p = c.mapToItem(m, 40, 20)
        verify(p.y > 0 && p.y < m.height, "a linha não está à vista")
        toque.press(2, m, p.x, p.y).commit(); toque.release(2, m, p.x, p.y).commit(); wait(30)
        compare(Object.keys(j.fora), ["qCompras"]); acabar()
    }

    Item {
        id: arrasto
        width: 10; height: 10
        Drag.keys: ["text/uri-list"]
    }
    // Soltar vale na janelinha toda, e só com a senha.
    function test_f02_soltar() {
        abrir()
        const s = findChild(j.contentItem, "soltarArquivos"), fundo = todos(camada(), i => i.objectName === "fundoDaJanelinha" && aVista(i))[0]
        verify(s.enabled)
        const p = s.mapToItem(fundo, 0, 0)
        verify(p.x <= 0.5 && p.y <= 0.5 && s.width >= fundo.width - 1 && s.height >= fundo.height - 1, "SO_O_MEIO")
        // Um arquivo solto sobre o título.
        arrasto.parent = fundo; arrasto.x = 30; arrasto.y = 20
        arrasto.Drag.active = true; wait(30)
        let soltos = 0
        const conta = () => { soltos++ }
        s.dropped.connect(conta)
        verify(s.containsDrag, "o arquivo não foi visto"); arrasto.Drag.drop(); arrasto.Drag.active = false
        compare(soltos, 1, "NAO_SOLTOU")
        s.dropped.disconnect(conta); arrasto.parent = teste
        // O arrasto da prova não leva os endereços (só o do sistema leva): eles entram pela mesma porta.
        j.ler(["file:///loja/x.xml"])
        lendo(); compare(Sistema.emCurso.dados.arquivos, ["/loja/x.xml"]); acabar()
        tryCompare(j, "passo", 3); achar("cadastrarImportacao").click(); wait(30)
        verify(!s.enabled, "soltou no meio do cadastro"); acabar(); wait(50)
    }
}
"""


# O começo da cena (o programa aberto em Peças e o que as provas usam), para a bancada da aba das pendências.
COMUM = CENA.split("//FIM_DO_COMUM")[0].split("//COMECO_DO_COMUM")[1]
CENA = CENA.replace("//COMECO_DO_COMUM", "").replace("//FIM_DO_COMUM", "")


def rodar(raiz, casos=(), cena=CENA, escala="1", tempo=480):
    raiz = Path(raiz)
    return bancada.rodar(raiz, cena, api=(raiz / "app/base/Api.qml").read_text(encoding="utf-8"), extras={"Sistema": SISTEMA},
                         casos=["Importar024::" + c for c in casos], escala=escala, tempo=tempo)


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(rodar(raiz, sys.argv[2:]))
