#!/usr/bin/env python3
"""023. Os avisos do Início no abismo, com o Main, a tela partida de verdade e um núcleo de mentira que conta os 45 minutos.

- tudo o que `avisos_do_dia` manda aparece em pílulas, com os botões e os destinos dele; o quadro de detalhes abre numa
  janelinha em que nada é cortado; no Início não sobra nada da grade antiga;
- o clique dispensa pelo núcleo: volta em 45 minutos se não se resolveu, some sozinho se se resolveu, e só aparece no Início;
  vale por pessoa, também depois de fechar e abrir;
- os graves também voltam, e dispensar não resolve nada;
- o que só informa passa sozinho e não volta; o que pede ação fica até o clique;
- a luzinha, sem número, mostra o que foi dispensado e ainda vale, e rever não recomeça os 45 minutos;
- a queda, a senha nova que não valeu e o relógio atrasado são pílulas;
- no modo seguro nada se grava, e o aviso dele fica;
- o Olho vale nas pílulas, e trocar de pessoa limpa as dela;
- sem o abismo, os mesmos avisos aparecem no próprio Início.

Com RUSTINHO_FOTOS=<pasta>, grava as telas como a pessoa as vê, nos quatro temas.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_023_inicio.py [raiz] [AvisosInicio023::caso...]
"""
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402
import partida_real  # noqa: E402
import qml_023_abismo as abismo  # noqa: E402
import qml_025_laya as laya  # noqa: E402

API = laya.API.rstrip()[:-1] + "    signal conferirConsultas()\n    function comandoAtivo() { return false }\n}\n"

CENA = (abismo.CENA[:abismo.CENA.index("    // ================================================================== Tempo")]
        .replace('name: "Abismo023"', 'name: "AvisosInicio023"')) + r"""
    // ---- O núcleo de mentira: a mesma conta de avisos/dispensa.rs ----
    property var doNucleo: []
    property var dispensas: ({})
    property var trabalhos: ({})
    property bool seguro: false
    // Quantos minutos passaram no relógio do núcleo.
    property real minutos: 0
    function chaveDe(id, marca) { return w.estado.usuario.id + "|" + id + "|" + (marca || "") }
    function noPrazo(a) {
        const em = dispensas[chaveDe(a.id, a.marca)]
        return em !== undefined && a.classe !== "estado" && (["informa", "noticia"].includes(a.classe) || minutos - em < 45)
    }
    function avisosDoDia(p) {
        const l = JSON.parse(JSON.stringify(doNucleo)).map(a => Object.assign(a, {guardado: noPrazo(a)}))
            .filter(a => !(a.guardado && ["informa", "noticia"].includes(a.classe)))
        const daTela = Object.keys(dispensas).map(c => c.split("|")).filter(c => c[0] === w.estado.usuario.id && c[1].startsWith("tela.")
                                                                                 && minutos - dispensas[c.join("|")] < 45).map(c => c[1])
        return ok(p.comDispensados ? {avisos: l, dispensados: daTela} : l)
    }
    function botao(nome, acao, mais) {
        return Object.assign({nome: nome, acao: acao, funcao: "", secao: "", vista: "", alvo: ""}, mais)
    }
    function aviso(id, classe, frase, botoes, mais) {
        return Object.assign({id: id, dia: "2026-12-29", titulo: "Título de " + id, texto: "", atraso: "", funcao: "pecas", categoria: "atencao",
                              tituloLongo: "Título de " + id, resumo: "Resumo de " + id, descricao: "", detalhes: [], acao: "Ver", secao: "",
                              alvo: "", resolver: "", minimizado: true, classe: classe, frase: frase, botoes: botoes || [], marca: "",
                              grave: false, parado: false, assunto: id, juntos: null}, mais)
    }
    readonly property var receber: aviso("receber", "dia", "2 parcelas para receber hoje e 1 atrasada.",
        [botao("Ver crediário", "abrir", {funcao: "receber", alvo: "parcela:9"})], {funcao: "vender", marca: "2026-12-29"})
    readonly property var notas: aviso("fiscal_notas", "acao", "2 notas esperam a conferência no portal da NF-e.",
        [botao("Conferir", "abrir", {funcao: "compras", vista: "aguardando_autorizacao"})], {funcao: "compras", parado: true})
    readonly property var parada: aviso("troca_parada", "acao", "Este caixa parou de trocar dados. As vendas continuam aqui.",
        [botao("Tentar de novo", "resolver"), botao("Ver", "abrir", {funcao: "configuracoes", secao: "caixas", vista: "caixas", alvo: "troca"})],
        {funcao: "configuracoes", secao: "caixas", grave: true, categoria: "critica", resolver: "Tentar de novo", minimizado: false})
    readonly property var lote: aviso("xml_lote_feito", "noticia", "241 peças cadastradas pelo XML. 12 notas de compra destravadas.",
        [botao("Abrir Compras", "abrir", {funcao: "compras"}), botao("Desfazer", "desfazer_lote", {alvo: "lote:L7"})],
        {alvo: "lote:L7", marca: "lote:L7", resolver: "Entendi"})
    readonly property var voltou: aviso("troca_voltou", "informa", "A troca de dados parou e voltou sozinha. Nada se perdeu.", [],
        {funcao: "configuracoes", secao: "caixas", marca: "10:42"})
    readonly property var fechou: aviso("fechamento_inesperado.7", "acao",
        "O Rustinho fechou no meio do trabalho em 29/12, às 17:40. Confira o que foi gravado.", [botao("Ver o que houve", "detalhes")],
        {funcao: "caixa", tituloLongo: "Atenção: o Rustinho fechou sem o encerramento normal", acao: "Ver vendas do caixa", resolver: "Conferi",
         descricao: "Desde 29/12 às 16:58, o Rustinho não fechou pelo caminho normal. Veja abaixo o que foi gravado sem a tela confirmar e o que não foi gravado, e confira antes de refazer qualquer venda, recebimento ou pagamento. O que ficou guardado está nos Rascunhos. Senhas nunca são guardadas.",
         detalhes: [{rotulo: "Gravada", valor: "Venda · nº 1.204 · R$ 1.380,00 · 17:38"},
                    {rotulo: "Confira", valor: "Recebimento do crediário · R$ 250,00 · 17:39 · pode ter gravado só uma parte"},
                    {rotulo: "Não concluída", valor: "Pagamento de conta · R$ 90,00 · 17:40 · nada foi gravado"}]})
    readonly property var defeito: aviso("banco_defeito", "estado",
        "O banco de dados deste caixa tem um problema. O Rustinho bloqueou a gravação. Restaure um backup bom ou chame o suporte.",
        [botao("Restaurar um backup", "abrir", {funcao: "configuracoes", secao: "backup", vista: "restaurar"})],
        {funcao: "configuracoes", secao: "backup", categoria: "critica", grave: true})
    function semContato(n, nome, quantos) {
        return aviso("sem_contato.d" + n, "acao", nome + " está há 5 horas sem trocar dados.",
            [botao("Ver", "abrir", {funcao: "configuracoes", secao: "caixas", vista: "versao", alvo: "caixa:d" + n})],
            {funcao: "configuracoes", secao: "caixas", alvo: "caixa:d" + n, assunto: "sem_contato", acao: "Ver caixas",
             tituloLongo: "Atenção: " + nome + " sem trocar dados há 5 horas", descricao: nome + " não troca dados com este caixa desde 12:10.",
             detalhes: [{rotulo: "Caixa", valor: nome}, {rotulo: "Visto na rede", valor: "não"}],
             juntos: quantos > 1 ? {frase: quantos + " caixas estão sem trocar dados.",
                                    botao: botao("Ver caixas", "abrir", {funcao: "configuracoes", secao: "caixas", vista: "versao"})} : null})
    }

    function preparar(lista) {
        doNucleo = lista
        dispensas = ({})
        minutos = 0
        seguro = false
        trabalhos = {meus: [], deOutroCaixa: [], deUsuariosDesativados: [], deixadosNaQueda: [], relogioRecuado: false,
                     outrosAtivos: {usuariosComTrabalho: 0, totalTrabalhos: 0}}
        ServicosDaTela.guardarAvisosTirados([])
        limpo()
        const r = Object.assign({}, Api.respostas)
        r.avisos_do_dia = p => avisosDoDia(p)
        r.aviso_dispensar = p => {
            if (seguro) return ok({dispensado: false})
            const d = Object.assign({}, dispensas)
            d[chaveDe(p.id, p.marca)] = minutos
            dispensas = d
            return ok({dispensado: true})
        }
        r.aviso_resolver = p => { doNucleo = doNucleo.filter(a => a.id !== p.id); return ok(null) }
        r.aviso_esconder = () => { throw new Error("o Início não esconde mais") }
        r.trabalho_listar = () => ok(JSON.parse(JSON.stringify(trabalhos)))
        r.trabalho_queda_vista = ok(null)
        r.menu_usar = ok(null)
        Api.respostas = r
        w.limparAvisoQueda()
        w.quedaConferida = false
        w.estado = estadoDe("u1", "Ana")
    }
    function estadoDe(id, nome, mais) {
        return Object.assign({usuario: {id: id, nome: nome, papel: "gerente", gerente: true}, loja: "Loja Teste Auto Peças", caixa: "Caixa 1",
                              validadeOrcamento: 7}, mais)
    }
    // O Início aberto e parado, com as pílulas que houver.
    function noInicio(lista) {
        preparar(lista)
        irAoInicio()
    }
    function irAoInicio() {
        w.trocarPara("TelaInicio", {})
        chegouAoInicio()
        Api.chamados = []
    }
    function chegouAoInicio() {
        tryVerify(() => pilha().currentItem && pilha().currentItem.objectName === "telaInicio" && !pilha().busy
                        && pilha().currentItem.StackView.status === StackView.Active, 3000)
        tela = pilha().currentItem
        wait(60)
        parado()
    }
    function reler() { tela.carregar(); wait(30); parado() }
    function chamadas(cmd) { return Api.chamados.filter(c => c.cmd === cmd).map(c => c.dados) }
    function naTela(qual) { return String(pilha().currentItem).includes(qual) }
    // Os botões da pílula, da esquerda para a direita. (O abismo é desenhado à parte: o `aVista` da tela não vale nele.)
    function botoes(p) { return todos(p, i => i.clicked !== undefined && i.text && i.visible) }
    function botoesDe(p) { return botoes(p).map(i => i.text) }
    // O botão de uma pílula, clicado onde a pessoa o vê. A pílula tem de estar inteira à vista.
    function trazer(p) {
        const abismo = dosAvisos()
        for (let n = 0; n < 12 && !abismo.aVista().includes(p.chave); ++n) {
            abismo.rolarAte(abismo.primeira + (fila.vivas().indexOf(p.chave) < abismo.primeira ? -1 : 1))
            wait(260)
        }
        parado()
        verify(abismo.aVista().includes(p.chave), "a pílula não veio à vista: " + p.texto)
    }
    function tocar(frase, nome) {
        const p = pilulaDe(frase)
        verify(p, "não há pílula com: " + frase + "\nhá: " + frases().join(" | "))
        trazer(p)
        const b = botoes(p).find(i => i.text === nome)
        verify(b, "a pílula não tem o botão " + nome + ": " + botoesDe(p))
        clicarOndeVe(b)
    }
    function dispensarNoClique(frase) {
        const p = pilulaDe(frase)
        verify(p, "não há pílula com: " + frase + "\nhá: " + frases().join(" | "))
        trazer(p)
        clicarOndeVe(p, 40)
        tryVerify(() => !pilulaDe(frase), 1500, "O_CLIQUE_NAO_DISPENSOU " + frase)
        parado()
    }
    function luz() { const l = todos(w.contentItem, i => i.objectName === "luzDosAvisos")[0]; return l && aVista(l) ? l : null }
    function janelinha() { return Array.from(ServicosDaTela.janelinhasAbertas)[0] || null }
    function naJanelinha(nome) {
        parado()
        const b = todos(janelinha().contentItem.parent, i => i.clicked !== undefined && i.text === nome && aVista(i))[0]
        verify(b, "a janelinha não tem o botão " + nome)
        clicarOndeVe(b)
    }

    // ================================================================== 1. Tudo o que o núcleo manda, em pílulas
    function test_cada_aviso_vira_uma_pilula() {
        noInicio([receber, notas, parada, lote, voltou, fechou])
        aberto()
        // Do menos ao mais importante: o mais grave fica embaixo, que é a parte da lista que abre à vista.
        compare(frases(), [voltou.frase, lote.frase, receber.frase, fechou.frase, notas.frase, parada.frase], "FALTOU_OU_TROCOU")
        compare(partida.vao, 236)
        verify(dosAvisos().aVista().includes(pilulaDe(parada.frase).chave), "O_GRAVE_NAO_ESTA_A_VISTA")
        compare(botoesDe(pilulaDe(receber.frase)), ["Ver crediário"])
        compare(botoesDe(pilulaDe(parada.frase)), ["Tentar de novo", "Ver"])
        compare(botoesDe(pilulaDe(lote.frase)), ["Abrir Compras", "Desfazer"])
        compare(botoesDe(pilulaDe(fechou.frase)), ["Ver o que houve"])
        compare(botoesDe(pilulaDe(voltou.frase)), [])
        // E nada da grade antiga na tela.
        compare(todos(tela, i => i.aviso !== undefined && i.minimizado !== undefined).length, 0, "SOBROU_A_GRADE")
        verify(!findChild(tela, "faixaContinuarTrabalho"), "SOBROU_A_FAIXA")
        for (const f of frases().concat("Resumo de receber"))
            compare(todos(tela, i => i.text === f && aVista(i)).length, 0, "o aviso está também dentro da tela")
        // A releitura de 20 s não pisca, não empilha e não rola.
        const vezes = pilulas().map(p => p.vezes).join(), chaves = pilulas().map(p => p.chave).join()
        dosAvisos().rolarAte(0)
        wait(300)
        reler()
        compare(pilulas().map(p => p.vezes).join(), vezes, "A_RELEITURA_PISCOU")
        compare(pilulas().map(p => p.chave).join(), chaves, "A_RELEITURA_REFEZ")
        compare(dosAvisos().primeira, 0, "A_RELEITURA_ROLOU")
        // A frase nova entra na mesma pílula, e o aviso novo entra embaixo.
        doNucleo = doNucleo.map(a => a.id === "receber" ? Object.assign({}, a, {frase: "1 parcela atrasada."}) : a)
            .concat(semContato(3, "Balcão 3", 1))
        reler()
        compare(pilulaDe("1 parcela atrasada.").chave, Number(chaves.split(",")[2]))
        compare(frases()[6], "Balcão 3 está há 5 horas sem trocar dados.")
    }
    function test_aviso_que_o_menu_nao_conhece_tambem_aparece() {
        // Os rascunhos de quem saiu da loja não têm função no menu, e o aviso deles nunca aparecia. E um menu que não abre não
        // esconde os avisos.
        const deixados = aviso("rascunhos_desativados", "acao", "Há um carrinho guardado por um usuário desativado.",
            [botao("Abrir como gerente", "abrir", {funcao: "rascunhos", alvo: "trabalho:t1"})], {funcao: "rascunhos"})
        const estranho = aviso("do_futuro", "acao", "Uma novidade.", [botao("Ir", "abrir", {funcao: "nao_existe"})], {funcao: "nao_existe"})
        preparar([deixados, estranho])
        Api.respostas.menu = {ok: false, erro: "prova"}
        irAoInicio()
        aberto()
        verify(pilulaDe(deixados.frase), "SEM_FUNCAO_NO_MENU_SUMIU")
        compare(botoesDe(pilulaDe(estranho.frase)), [], "um botão sem destino")
        tocar(deixados.frase, "Abrir como gerente")
        tryVerify(() => naTela("TelaRascunhos"), 2000)
    }
    function test_destinos_data() {
        const l = [
            ["receber", {funcao: "receber", alvo: "parcela:9"}, "TelaReceber", {clienteInicial: ""}],
            ["vale_acertado_a_mais", {funcao: "receber", alvo: "pessoa:p5"}, "TelaReceber", {clienteInicial: "p5"}],
            ["pagar", {funcao: "financeiro", secao: "pagar", vista: "abertas", alvo: "conta:2"}, "TelaFinanceiro", {secao: "pagar"}],
            ["cheques", {funcao: "financeiro", secao: "cheques", alvo: "cheque:2"}, "TelaFinanceiro", {secao: "cheques"}],
            ["encomendas", {funcao: "estoque", secao: "encomendas", alvo: "encomenda:3"}, "TelaEstoque", {secao: "encomendas"}],
            ["oficina_prontas", {funcao: "oficina", vista: "prontas"}, "TelaOrdens", {quais: "prontas"}],
            ["oficina_atrasadas", {funcao: "oficina", vista: "abertas"}, "TelaOrdens", {quais: "abertas"}],
            ["conflitos", {funcao: "pecas", secao: "duplicatas", vista: "diferencas", alvo: "conflito:4"}, "TelaDuplicatas", {}],
            ["xml_pendencias", {funcao: "pecas", secao: "pendencias_xml"}, "TelaPendenciasXml", {verLote: ""}],
            ["fiscal_notas", {funcao: "compras", vista: "aguardando_autorizacao"}, "TelaCompras", {filtro: "aguardando_autorizacao"}],
            ["arquivos_sem_cnpj", {funcao: "compras", vista: "esperando"}, "TelaCompras", {filtro: ""}],
            ["gaveta_da_restauracao", {funcao: "caixa"}, "TelaCaixa", {}],
            ["senha.u1", {funcao: "usuarios"}, "TelaUsuarios", {}],
            ["backup_nuvem", {funcao: "configuracoes", secao: "backup", vista: "backup", alvo: "drive"}, "TelaConfiguracoes", {secao: "backup"}],
            ["compatibilidade.d3", {funcao: "configuracoes", secao: "caixas", vista: "versao", alvo: "caixa:d3"}, "TelaConfiguracoes", {secao: "caixas"}]
        ]
        return l.map(x => ({tag: x[0], botao: x[1], tela: x[2], props: x[3]}))
    }
    function test_destinos(d) {
        const a = aviso(d.tag, "acao", "Prova de " + d.tag + ".", [botao("Ver", "abrir", d.botao)])
        noInicio([a])
        aberto()
        tocar(a.frase, "Ver")
        tryVerify(() => naTela(d.tela), 3000, "DESTINO " + d.tag + ": " + pilha().currentItem)
        for (const p in d.props)
            compare(pilha().currentItem[p], d.props[p], d.tag + ": " + p)
        // Levar não é dispensar: a pílula sai da vista com o Início, e volta com ele.
        compare(chamadas("aviso_dispensar"), [], "O_BOTAO_DISPENSOU")
        tryVerify(() => !pilulaDe(a.frase), 2000, "FICOU_FORA_DO_INICIO")
        w.trocarPara("TelaInicio", {})
        chegouAoInicio()
        verify(pilulaDe(a.frase), "NAO_VOLTOU_COM_O_INICIO")
    }
    function test_varios_caixas_numa_pilula() {
        noInicio([semContato(3, "Balcão 3", 2), semContato(4, "Depósito", 2)])
        aberto()
        compare(frases(), ["2 caixas estão sem trocar dados."], "UMA_PILULA_POR_ASSUNTO")
        compare(botoesDe(pilulas()[0]), ["Ver caixas"])
        dispensarNoClique("2 caixas estão sem trocar dados.")
        compare(chamadas("aviso_dispensar").map(x => x.id), ["sem_contato.d3", "sem_contato.d4"], "DISPENSOU_UM_SO")
        // Cada conta parada é uma decisão: nunca duas numa pílula, nem com a mesma frase.
        const conta = n => aviso("conta_parada." + n, "dia", "A conta de Ana está parada e sai em 12 dias.",
            [botao("Manter a conta", "resolver"), botao("Ver usuários", "abrir", {funcao: "usuarios"})], {funcao: "usuarios", resolver: "Manter a conta"})
        noInicio([conta("a"), conta("b")])
        aberto()
        compare(pilulas().length, 2, "JUNTOU_DUAS_CONTAS")
        tocar(pilulas()[0].texto, "Manter a conta")
        tryVerify(() => pilulas().length === 1, 2000)
        compare(chamadas("aviso_resolver").map(x => x.id), ["conta_parada.a"])
        compare(chamadas("aviso_dispensar"), [])
    }
    function test_detalhes_numa_janelinha_data() { return [{tag: "1366x768", l: 1366, a: 768}, {tag: "1280x560", l: 1280, a: 560}, {tag: "400x700", l: 400, a: 700}] }
    function test_detalhes_numa_janelinha(d) {
        noInicio([fechou])
        tamanho(d.l, d.a)
        aberto()
        tocar(fechou.frase, "Ver o que houve")
        tryVerify(() => janelinha() !== null, 2000, "O_QUADRO_NAO_ABRIU")
        const j = janelinha(), dentro = j.contentItem.parent
        tryVerify(() => !partida.aberto || !partida.movendo, 2000)
        wait(300)
        compare(j.titulo, "O Rustinho fechou sem o encerramento normal")
        const letras = todos(dentro, i => i.text !== undefined && i.truncated !== undefined && aVista(i))
        for (const t of [fechou.descricao].concat(...fechou.detalhes.map(x => [x.rotulo, x.valor])))
            verify(letras.some(i => i.text === t), "FALTA_NO_QUADRO " + t)
        for (const i of letras)
            verify(!i.truncated && i.contentWidth <= i.width + 1, "CORTADO " + i.text)
        const topo = j.background.mapToItem(null, 0, 0).y
        verify(topo >= partida.corteAgora && topo + j.height <= partida.corteAgora + partida.vao && topo + j.height <= d.a, "a janelinha passa do vão")
        const botoes = todos(dentro, i => i.clicked !== undefined && ["Conferi", "Ver vendas do caixa"].includes(i.text) && aVista(i))
        compare(botoes.map(b => b.text), ["Conferi", "Ver vendas do caixa"])
        for (const b of botoes)
            verify(b.mapToItem(dentro, 0, b.height).y <= dentro.height + 0.5, "o botão ficou fora: " + b.text)
        foto("detalhes_" + d.tag)
        // A pílula espera a janelinha; fechada sem resolver, ela volta, e nada foi contado como dispensa.
        verify(!pilulaDe(fechou.frase), "a pílula ficou atrás da janelinha dela")
        j.close()
        tryVerify(() => !!pilulaDe(fechou.frase), 4000, "FECHAR_O_QUADRO_PERDEU_O_AVISO")
        compare(chamadas("aviso_dispensar"), [])
        // "Conferi" resolve: não volta.
        parado()
        tocar(fechou.frase, "Ver o que houve")
        tryVerify(() => janelinha() !== null, 2000)
        wait(300)
        naJanelinha("Conferi")
        tryVerify(() => janelinha() === null, 2000)
        compare(chamadas("aviso_resolver"), [{id: "fechamento_inesperado.7", alvo: ""}])
        wait(1200)
        compare(pilulas().length, 0, "O_RESOLVIDO_VOLTOU")
        verify(!luz())
    }
    // O conteúdo dos detalhes não sabe onde está: a largura e a superfície vêm de quem o mostra. Na folha preta do vão ou num
    // papel claro, estreito ou largo, dá para ler tudo.
    Component {
        id: lugarQualquer
        Rectangle {
            property alias conteudo: conteudo
            palette.window: color
            height: conteudo.implicitHeight
            DetalhesDoAviso { id: conteudo; width: parent.width }
        }
    }
    function test_conteudo_em_qualquer_lugar_data() {
        const l = []
        for (const t of ["dely", "dely_noite", "cerejeira", "cerejeira_noite"])
            for (const [largura, cor] of [[900, "black"], [300, "black"], [900, "white"], [300, "white"]])
                l.push({tag: t + " " + largura + " " + cor, tema: t, largura: largura, cor: cor})
        return l
    }
    function test_conteudo_em_qualquer_lugar(d) {
        Tema.tema = d.tema
        const lugar = createTemporaryObject(lugarQualquer, w.contentItem, {width: d.largura, color: d.cor})
        verify(lugar, "O_CONTEUDO_PRECISA_DE_UMA_JANELINHA")
        const c = lugar.conteudo, passos = []
        c.aviso = fechou
        c.botoes = [{nome: "Conferi", tipo: "principal", fazer: () => passos.push("fez")}]
        c.terminou.connect(() => passos.push("terminou"))
        waitForPolish(w)
        verify(c.implicitHeight > 100 && Math.abs(c.height - c.implicitHeight) < 1, "a altura não vem do conteúdo")
        compare(c.titulo, "O Rustinho fechou sem o encerramento normal")
        const letras = todos(c, i => i.truncated !== undefined && i.text)
        compare(letras.length, 1 + 2 * fechou.detalhes.length)
        for (const t of letras) {
            verify(!t.truncated && t.contentWidth <= t.width + 1 && t.mapToItem(lugar, t.width, 0).x <= d.largura + 0.5, "CORTADO " + t.text)
            verify(Tema.paletas.contraste(t.color, t.palette.window) >= 4.5, "NAO_DA_PARA_LER " + t.text + " " + t.color + " em " + t.palette.window)
        }
        c.escolher(0)
        compare(passos, ["terminou", "fez"], "o lugar se recolhe antes de a ação começar")
        compare(todos(c, i => i.clicked !== undefined).length, 0, "os botões são de quem mostra")
    }
    function test_quadro_de_quem_tem_um_botao_so() {
        const um = semContato(3, "Balcão 3", 1)
        noInicio([um, Object.assign({}, parada, {detalhes: [{rotulo: "Outro Rustinho (loja)", valor: "Loja 2"}]})])
        aberto()
        compare(botoesDe(pilulaDe(um.frase)), ["Ver", "Detalhes"])
        tocar(um.frase, "Detalhes")
        tryVerify(() => janelinha() !== null, 2000)
        verify(todos(janelinha().contentItem, i => i.text === "Visto na rede").length === 1)
        janelinha().close()
        tryVerify(() => janelinha() === null && !!pilulaDe(um.frase), 4000)
        // Com os dois botões já ocupados, o "Ver" passa pelo quadro, e dele à tela.
        parado()
        tocar(parada.frase, "Ver")
        tryVerify(() => janelinha() !== null, 2000, "O_QUADRO_DA_PORTA_OCUPADA_SUMIU")
        verify(todos(janelinha().contentItem, i => i.text === "Loja 2").length === 1)
        wait(300)
        naJanelinha("Ver")
        tryVerify(() => naTela("TelaConfiguracoes"), 3000)
    }
    function test_desfazer_o_lote() {
        noInicio([lote])
        Api.respostas.xml_lote_itens = ok({itens: [{acao: "criar"}, {acao: "ligar"}], desativarCriadas: true})
        aberto()
        tocar(lote.frase, "Desfazer")
        compare(chamadas("xml_lote_itens").map(x => x.lote), ["L7"])
        tryVerify(() => janelinha() !== null, 2000, "DESFEZ_SEM_PERGUNTAR")
        // Desistiu: a notícia continua, porque a pessoa ainda pode querer desfazer.
        janelinha().close()
        tryVerify(() => !!pilulaDe(lote.frase), 4000, "DESISTIR_PERDEU_O_AVISO")
        compare(chamadas("aviso_dispensar"), [])
        parado()
        // O botão que leva acaba com a notícia: já aconteceu, não há o que resolver.
        tocar(lote.frase, "Abrir Compras")
        tryVerify(() => naTela("TelaCompras"), 3000)
        compare(chamadas("aviso_dispensar"), [{id: "xml_lote_feito", marca: "lote:L7"}])
        w.trocarPara("TelaInicio", {})
        chegouAoInicio()
        compare(pilulas().length, 0, "A_NOTICIA_VOLTOU")
        verify(!luz(), "a notícia não acende a luzinha")
    }
    function test_ver_a_lista_marca_o_lote_como_visto() {
        const certezas = aviso("xml_certezas", "noticia", "Associei 3 itens a peças que já existiam. Só havia um caminho.",
            [botao("Ver a lista", "abrir", {funcao: "pecas", secao: "pendencias_xml", vista: "lote", alvo: "lote:L7"}),
             botao("Desfazer", "desfazer_lote", {alvo: "lote:L7"})], {alvo: "lote:L7", marca: "lote:L7", resolver: "Ver a lista"})
        noInicio([certezas])
        aberto()
        tocar(certezas.frase, "Ver a lista")
        tryVerify(() => naTela("TelaPendenciasXml"), 3000)
        compare(pilha().currentItem.verLote, "L7")
        compare(chamadas("aviso_resolver"), [{id: "xml_certezas", alvo: "lote:L7"}])
    }
    function test_fazer_o_backup_agora() {
        const b = aviso("backup", "acao", "Faz 2 dias que a loja não guarda uma cópia.",
            [botao("Fazer agora", "fazer_backup"), botao("Ver", "abrir", {funcao: "configuracoes", secao: "backup", vista: "backup"})],
            {funcao: "configuracoes", secao: "backup"})
        noInicio([b])
        let ocupado = true
        Api.respostas.backup_agora = () => ok({ocupado: true})
        Api.respostas.backup_ler = () => ok({ocupado: ocupado, situacao: {erro: "", nuvemErro: ""}, nuvem: false})
        aberto()
        tocar(b.frase, "Fazer agora")
        tryVerify(() => pilulaDe("Fazendo o backup. Pode continuar usando o Rustinho."), 1000, "O_BACKUP_NAO_DISSE_NADA")
        reler()
        verify(!pilulaDe(b.frase), "pediu de novo o que já está sendo feito")
        ocupado = false
        doNucleo = []
        tryVerify(() => pilulaDe("Backup feito e conferido."), 4000, "O_BACKUP_NAO_DISSE_O_FIM")
        verify(!pilulaDe(b.frase))
        // Não deu certo: diz, e o aviso volta.
        doNucleo = [b]
        reler()
        Api.respostas.backup_agora = () => ({ok: false, erro: "A pasta do backup não está ligada."})
        tocar(b.frase, "Fazer agora")
        tryVerify(() => pilulaDe("A pasta do backup não está ligada.") && pilulaDe(b.frase), 2000)
    }

    // ================================================================== 2 e 3. Dispensar e os 45 minutos
    function test_dispensar_volta_em_45_minutos_data() { return [{tag: "do dia", a: "receber"}, {tag: "pede ação", a: "notas"}, {tag: "grave", a: "parada"}] }
    function test_dispensar_volta_em_45_minutos(d) {
        const a = teste[d.a]
        noInicio([a])
        aberto()
        dispensarNoClique(a.frase)
        compare(chamadas("aviso_dispensar"), [{id: a.id, marca: a.marca}], "NAO_FOI_PELO_NUCLEO")
        // Dispensar não resolve, não abre nem desliga nada.
        compare(Api.chamados.map(c => c.cmd).filter(c => !["aviso_dispensar", "avisos_do_dia"].includes(c)), [], "DISPENSAR_FEZ_MAIS")
        verify(naTela("TelaInicio"))
        fechado()
        minutos = 44
        reler()
        compare(pilulas().length, 0, "VOLTOU_CEDO")
        minutos = 45
        reler()
        tryVerify(() => !!pilulaDe(a.frase), 2000, "NAO_VOLTOU")
        // Resolvido, some sozinho.
        aberto()
        doNucleo = []
        reler()
        tryVerify(() => pilulas().length === 0, 2000, "O_RESOLVIDO_FICOU")
        verify(!luz())
        compare(chamadas("aviso_dispensar").length, 1, "sumir sozinho contou como dispensa")
    }
    function test_so_no_inicio() {
        noInicio([notas, receber])
        aberto()
        dispensarNoClique(notas.frase)
        // Sair recolhe o que ficou, sem dispensar.
        w.abrir("TelaVender", {})
        tryVerify(() => naTela("TelaVender") && !pilha().busy, 3000)
        tryVerify(() => pilulas().length === 0, 2000, "APARECEU_FORA_DO_INICIO")
        compare(chamadas("aviso_dispensar").length, 1, "SAIR_DISPENSOU")
        // Venceu no meio da venda: espera a volta.
        minutos = 50
        wait(1500)
        compare(pilulas().length, 0, "VOLTOU_NO_MEIO_DA_VENDA")
        compare(fila.total, 0)
        pilha().currentItem.StackView.view.pop(null)
        chegouAoInicio()
        tryVerify(() => !!pilulaDe(notas.frase) && !!pilulaDe(receber.frase), 2000, "NAO_VOLTOU_NO_INICIO")
    }
    function test_por_pessoa_e_fechando() {
        noInicio([notas])
        aberto()
        dispensarNoClique(notas.frase)
        // A outra pessoa vê o que a Ana dispensou.
        w.estado = estadoDe("u2", "Bruno")
        irAoInicio()
        verify(!!pilulaDe(notas.frase), "A_DISPENSA_VALEU_PARA_OUTRA_PESSOA")
        // A Ana volta, com o Início criado de novo: continua dispensado.
        w.estado = estadoDe("u1", "Ana")
        irAoInicio()
        compare(pilulas().length, 0, "PERDEU_A_DISPENSA_DA_ANA")
        verify(luz())
    }

    // ================================================================== 4. O que passa e o que fica
    function test_informa_passa_e_o_resto_fica() {
        noInicio([voltou, receber, lote])
        aberto()
        wait(3000)
        verify(!!pilulaDe(voltou.frase), "PASSOU_CEDO")
        tryVerify(() => !pilulaDe(voltou.frase), 4000, "O_QUE_SO_INFORMA_FICOU")
        compare(chamadas("aviso_dispensar"), [{id: "troca_voltou", marca: "10:42"}], "o núcleo não soube, e a releitura o traria de volta")
        reler()
        verify(!pilulaDe(voltou.frase), "O_QUE_SO_INFORMA_VOLTOU")
        wait(6000)
        compare(frases(), [lote.frase, receber.frase], "O_QUE_ESPERA_O_CLIQUE_PASSOU_SOZINHO")
        compare(luz(), null)
    }

    // ================================================================== O que deu errado fica até o clique
    function test_recusa_e_falha_ficam_data() {
        return [
            {tag: "lote, sem o gerente", r: {ok: false, campo: "gerente", erro: "Um gerente precisa confirmar."},
             frase: "Para desfazer um lote com itens descartados, um gerente precisa confirmar."},
            {tag: "lote, não deu", r: {ok: false, erro: "Este lote já foi usado numa compra."}, frase: "Este lote já foi usado numa compra."},
            {tag: "backup, sem o gerente", backup: true, r: {ok: false, campo: "gerente", erro: "Só um gerente pode fazer o backup."},
             frase: "Só um gerente pode fazer o backup."},
            {tag: "backup, não deu", backup: true, r: {ok: false, erro: "A pasta do backup não está ligada."}, frase: "A pasta do backup não está ligada."}]
    }
    function test_recusa_e_falha_ficam(d) {
        const b = aviso("backup", "acao", "Faz 2 dias que a loja não guarda uma cópia.", [botao("Fazer agora", "fazer_backup")])
        noInicio([d.backup ? b : lote])
        Api.respostas.xml_lote_itens = ok({itens: [{acao: "criar"}], desativarCriadas: false})
        Api.respostas.xml_lote_desfazer = d.r
        Api.respostas.backup_agora = d.r
        aberto()
        tocar(d.backup ? b.frase : lote.frase, d.backup ? "Fazer agora" : "Desfazer")
        if (!d.backup) {
            tryVerify(() => janelinha() !== null, 2000)
            wait(300)
            naJanelinha("Desfazer")
        }
        tryVerify(() => !!pilulaDe(d.frase), 3000, "NAO_DISSE: " + frases())
        compare(pilulaDe(d.frase).tipo, "erro", "A_RECUSA_NAO_E_ERRO")
        fila.andar(600000, fila.vivas())
        parado()
        verify(!!pilulaDe(d.frase), "A_RECUSA_PASSOU_SOZINHA")
    }
    function test_o_relogio_que_nao_se_guardou_e_dito_uma_vez() {
        // O Início relê a cada 20 s: o mesmo erro não volta depois do clique, e o aviso sem ocorrência guardada não aparece.
        const recuo = aviso("relogio_contas", "acao", "O relógio voltou.", [botao("Conferir data e hora", "detalhes")], {resolver: "Confirmar"})
        preparar([recuo])
        Api.respostas.aviso_relogio_observado = {ok: false, erro: "Não deu para conferir a data deste computador."}
        irAoInicio()
        aberto()
        compare(frases(), ["Não deu para conferir a data deste computador."])
        compare(pilulas()[0].tipo, "erro", "A_FALHA_NAO_E_ERRO")
        dispensarNoClique(frases()[0])
        reler()
        reler()
        compare(frases(), [], "REPETIU_A_CADA_LEITURA")
        // Guardou: o aviso aparece. Falhou de novo depois disso: é outra vez.
        Api.respostas.aviso_relogio_observado = () => { doNucleo = [Object.assign({}, recuo, {alvo: "o1"})]; return ok(true) }
        reler()
        compare(frases(), [recuo.frase])
    }

    // ================================================================== 5. A luzinha
    function test_luzinha() {
        noInicio([notas, receber, parada])
        aberto()
        compare(luz(), null, "ACESA_SEM_NADA_GUARDADO")
        dispensarNoClique(receber.frase)
        minutos = 20
        dispensarNoClique(parada.frase)
        verify(luz(), "NAO_ACENDEU")
        // Sem número, com nome para quem não vê, e um lugar de clicar do tamanho dos outros.
        compare(todos(luz(), i => typeof i.text === "string" && /\d/.test(i.text)).length, 0, "TEM_NUMERO")
        compare(luz().Accessible.name, "Ver os avisos guardados")
        verify(luz().width >= 40 && luz().height >= 40)
        const nome = findChild(tela, "lojaNoInicio")
        verify(luz().x + luz().width / 2 > nome.x + nome.width, "a luz está em cima do nome da loja")
        verify(luz().mapToItem(w.contentItem, luz().width, 0).x <= w.width)
        foto("luzinha")
        Api.chamados = []
        clicarOndeVe(luz())
        parado()
        compare(frases(), [notas.frase, receber.frase, parada.frase], "A_LUZINHA_NAO_MOSTROU")
        compare(luz().Accessible.name, "Esconder os avisos guardados")
        // Rever e fechar de novo não recomeça os 45 minutos.
        dispensarNoClique(receber.frase)
        compare(chamadas("aviso_dispensar"), [], "REVER_RECOMECOU_OS_45")
        verify(!!pilulaDe(parada.frase))
        // A segunda vez guarda de volta.
        clicarOndeVe(luz())
        tryVerify(() => frases().join() === notas.frase, 2000, "NAO_GUARDOU_DE_VOLTA")
        minutos = 45
        reler()
        verify(!!pilulaDe(receber.frase) && !pilulaDe(parada.frase), "o prazo de cada um é o dele: " + frases())
        // Pelo teclado também; e o resolvido apaga a luz.
        luz().forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Space)
        tryVerify(() => !!pilulaDe(parada.frase), 2000, "TECLADO")
        doNucleo = [notas]
        reler()
        tryVerify(() => frases().join() === notas.frase && luz() === null, 2000, "A_LUZ_FICOU_SEM_NADA_GUARDADO")
    }

    // ================================================================== 6. A queda, a senha e o relógio
    function comQueda(quantos) {
        preparar([aviso("queda_sem_pendencia.7", "informa", "O Rustinho fechou de repente às 17:40. O que você digitou está guardado, menos senhas.", [])])
        const meus = [{id: "r1", tipo: "venda", titulo: "Marina Costa"}, {id: "r2", tipo: "venda", titulo: "João"}]
        trabalhos.meus = meus
        trabalhos.deixadosNaQueda = meus.slice(0, quantos).map(m => m.id)
        irAoInicio()
        aberto()
    }
    readonly property string umRascunho: "Você tinha 1 rascunho em andamento quando o Rustinho fechou. Está guardado."
    function test_queda() {
        comQueda(1)
        compare(frases(), [umRascunho], "QUEDA")
        compare(botoesDe(pilulas()[0]), ["Continuar", "Agora não"])
        // O clique no resto guarda, e a luzinha traz de volta com os botões; em 45 minutos ela volta sozinha.
        dispensarNoClique(umRascunho)
        verify(luz(), "a queda dispensada não acendeu a luzinha")
        compare(w.rascunhosDaQueda.length, 1, "DISPENSAR_FOI_RESPONDER")
        irAoInicio()
        compare(pilulas().length, 0)
        ServicosDaTela.guardarAvisosTirados(ServicosDaTela.avisosTirados.map(t => Object.assign({}, t, {em: t.em - 45 * 60 * 1000})))
        reler()
        verify(!!pilulaDe(umRascunho), "NAO_VOLTOU_EM_45")
        // "Agora não" é uma resposta: não volta, nem fica na luzinha.
        parado()
        tocar(umRascunho, "Agora não")
        tryVerify(() => pilulas().length === 0, 2000)
        reler()
        compare(pilulas().length, 0, "AGORA_NAO_VOLTOU")
        compare(luz(), null)
        compare(chamadas("trabalho_abrir").length, 0)
    }
    function test_queda_continuar() {
        comQueda(1)
        let retomado = ""
        Api.respostas.trabalho_abrir = p => { retomado = p.id || "x"; return {ok: false, erro: "Prova"} }
        tocar(umRascunho, "Continuar")
        tryVerify(() => retomado === "r1", 2000, "NAO_CONTINUOU " + retomado)
        comQueda(2)
        compare(frases(), ["Você tinha 2 rascunhos em andamento quando o Rustinho fechou. Tudo guardado."])
        tocar(frases()[0], "Continuar")
        tryVerify(() => naTela("TelaRascunhos"), 2000, "com vários, a pessoa escolhe")
    }
    function test_senha_nova_e_relogio() {
        const texto = "A senha nova que você criou neste computador não valeu. Continue usando a de antes."
        preparar([])
        w.estado = estadoDe("u1", "Ana", {senhaNovaNaoValeu: texto})
        trabalhos.relogioRecuado = true
        irAoInicio()
        aberto()
        const relogio = "O relógio deste computador está atrasado. Nenhum rascunho foi perdido."
        compare(frases(), [texto, relogio])
        verify(!findChild(tela, "senhaNovaNaoValeu"), "SOBROU_NA_TELA")
        wait(6500)
        compare(pilulas().length, 2, "PASSOU_SEM_A_PESSOA_LER")
        dispensarNoClique(texto)
        compare(chamadas("aviso_dispensar"), [{id: "tela.senha_nova", marca: ""}])
        minutos = 44; reler()
        compare(frases(), [relogio])
        minutos = 45; reler()
        verify(!!pilulaDe(texto), "NAO_VOLTOU")
        // Valeu depois: some.
        w.estado = estadoDe("u1", "Ana")
        tryVerify(() => frases().join() === relogio, 2000)
        // O núcleo já fala do relógio: um aviso só.
        doNucleo = [aviso("relogio_contas", "acao", "O relógio voltou. A contagem de contas sem uso está pausada.",
                          [botao("Conferir data e hora", "detalhes")], {alvo: "o1", resolver: "Confirmar"})]
        reler()
        compare(frases(), [doNucleo[0].frase], "DOIS_AVISOS_DO_RELOGIO")
    }

    // ================================================================== 7. O modo seguro
    function test_modo_seguro() {
        preparar([defeito, receber, voltou])
        seguro = true
        w.estado = Object.assign({}, w.estado, {modoSeguro: true})
        irAoInicio()
        aberto()
        // O defeito é uma pílula presa, embaixo dos avisos: o que o núcleo manda ao Início não faz outra.
        const presa = () => partida.presas().map(p => p.texto).join()
        compare(presa(), defeito.frase)
        compare(frases(), [voltou.frase, receber.frase], "o defeito foi dito duas vezes")
        clicarOndeVe(partida.presas()[0], 40)
        wait(400)
        compare(presa(), defeito.frase, "O_ESTADO_SAIU_NO_CLIQUE")
        // O resto sai da vista só enquanto o Rustinho estiver aberto, sem erro nenhum.
        dispensarNoClique(receber.frase)
        compare(dispensas, {}, "gravou no modo seguro")
        reler()
        verify(!pilulaDe(receber.frase), "VOLTOU_NA_RELEITURA")
        verify(luz())
        irAoInicio()
        verify(!pilulaDe(receber.frase), "VOLTOU_AO_REABRIR_O_INICIO")
        compare(presa(), defeito.frase)
        ServicosDaTela.guardarAvisosTirados(ServicosDaTela.avisosTirados.map(t => Object.assign({}, t, {em: t.em - 45 * 60 * 1000})))
        reler()
        verify(!!pilulaDe(receber.frase), "NAO_VOLTOU_EM_45")
        // O relógio do computador voltou: na dúvida, aparece.
        dispensarNoClique(receber.frase)
        ServicosDaTela.guardarAvisosTirados(ServicosDaTela.avisosTirados.map(t => Object.assign({}, t, {em: t.em + 3600 * 1000})))
        reler()
        verify(!!pilulaDe(receber.frase), "O_RELOGIO_ATRASADO_ESCONDEU")
        clicarOndeVe(botoes(partida.presas()[0])[0])
        tryVerify(() => naTela("TelaConfiguracoes"), 3000)
        compare(pilha().currentItem.secao, "backup")
    }

    // ================================================================== 8. O Olho e a troca de pessoa
    function test_olho_e_outra_pessoa() {
        const vale = aviso("vale_acertado_a_mais", "acao", "O vale 31 de Marina foi acertado a mais: R$ 48,00.",
                           [botao("Ver crediário", "abrir", {funcao: "receber", alvo: "pessoa:p5"})])
        noInicio([vale, Object.assign({}, fechou, {detalhes: [{rotulo: "Gravada", valor: "Venda · R$ 1.380,00"}]})])
        aberto()
        Tema.oculto = true
        wait(50)
        const letras = () => todos(raizDaJanela(), i => typeof i.text === "string" && aVista(i)).map(i => i.text)
        verify(!pilulaDe(vale.frase).frase.includes("48,00"), "O_OLHO_NAO_ESCONDEU")
        compare(letras().filter(t => t.includes("48,00")).length, 0)
        tocar(fechou.frase, "Ver o que houve")
        tryVerify(() => janelinha() !== null, 2000)
        compare(letras().filter(t => t.includes("1.380,00")).length, 0, "O_OLHO_NAO_ESCONDEU_NO_QUADRO")
        // Outra pessoa entrou: as pílulas e o quadro da Ana saem na hora.
        doNucleo = [receber]
        w.estado = estadoDe("u2", "Bruno")
        tryVerify(() => janelinha() === null && !pilulaDe(vale.frase) && !pilulaDe(fechou.frase), 2000, "FICOU_O_DA_ANA")
        irAoInicio()
        compare(frases(), [receber.frase])
        compare(luz(), null)
        Tema.oculto = false
    }

    // ================================================================== A reserva
    function test_sem_o_abismo_os_avisos_ficam_no_inicio() {
        noInicio([receber, parada, voltou])
        aberto()
        w.abismoLigado = false
        const aqui = () => todos(tela, i => i.objectName === "pilulaDoAviso" && aVista(i) && !i.saindo)
        tryVerify(() => aqui().length === 3, 2000, "OS_AVISOS_SUMIRAM_SEM_O_ABISMO")
        verify(!cartao().ativo, "foram parar no cartão, que não tem botão: " + cartao().texto)
        foto("sem_o_abismo")
        tryVerify(() => aqui().length === 2, 8000, "o que só informa ficou")
        mouseClick(aqui().find(p => p.texto === receber.frase), 40, 20)
        tryVerify(() => aqui().length === 1, 2000)
        compare(chamadas("aviso_dispensar").map(x => x.id), ["troca_voltou", "receber"])
        mouseClick(todos(aqui()[0], i => i.text === "Tentar de novo" && i.clicked !== undefined)[0])
        compare(chamadas("aviso_resolver").map(x => x.id), ["troca_parada"])
        tryVerify(() => aqui().length === 0, 2000)
        w.abismoLigado = true
    }

    // ================================================================== As fotos
    function test_fotos_data() {
        return ["dely", "dely_noite", "cerejeira", "cerejeira_noite"].map(t => ({tag: t}))
    }
    function test_fotos(d) {
        if (fotos === "") return  // sem a pasta, não há o que gravar (um caso pulado reprova a rodada)
        Tema.tema = d.tag
        noInicio([receber, notas, parada])
        aberto()
        wait(400)
        foto("inicio_" + d.tag)
        dispensarNoClique(receber.frase)
        doNucleo = doNucleo.concat(lote)
        reler()
        wait(400)
        foto("inicio_luzinha_" + d.tag)
        doNucleo = [fechou]
        reler()
        wait(300)
        foto("inicio_um_" + d.tag)
        tocar(fechou.frase, "Ver o que houve")
        tryVerify(() => janelinha() !== null, 2000)
        wait(500)
        foto("detalhes_" + d.tag)
        janelinha().close()
        wait(300)
        comQueda(1)
        wait(400)
        foto("queda_" + d.tag)
        tamanho(400, 760)
        parado()
        wait(300)
        foto("queda_estreita_" + d.tag)
    }
}
"""


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(AQUI.parents[1])
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    if fotos:
        os.makedirs(fotos, exist_ok=True)
    with TemporaryDirectory(prefix="rustinho-023-") as pasta:
        try:
            os.environ["QML_IMPORT_PATH"] = partida_real.compilar(raiz, pasta)
        except partida_real.Inconclusivo as e:
            print(f"INCONCLUSIVO: {e}")
            return 2
        return bancada.rodar(raiz, CENA.replace("FOTOS", '"' + fotos + '"'), api=API, extras=partida_real.TIPOS,
                             casos=[c if "::" in c else "AvisosInicio023::" + c for c in sys.argv[2:]], tempo=300)


if __name__ == "__main__":
    sys.exit(main())
