#!/usr/bin/env python3
"""024. O dado que falta, pedido no próprio vão: abrir o caixa, o CNPJ e o estado da loja, com o Main e a tela partida de verdade.

- em Vender e em Receber, com o caixa fechado, e em Compras, em Trazer cadastros e no Início, sem o CNPJ ou o estado: ninguém
  sai da tela. O pedido abre no vão, grava só aquele dado, uma vez, e a pessoa segue de onde estava;
- a seta e o Esc desistem sem gravar nada; "Abrir a tela" leva o que já estava escrito, nunca a senha;
- quem não é gerente dá a senha ali mesmo. Errada, só ela se apaga. Ela só sai no pedido de liberar;
- dois dados faltando e a janela sem o vão continuam na guia que leva até a tela. No modo seguro só se guia a restauração;
- Configurações, aberta embaixo com o valor velho, mostra o de agora e não apaga o que foi gravado.

O núcleo aqui é de mentira; o caminho até o banco está em qml_024_resolver_ali_nucleo.py. Com RUSTINHO_FOTOS=<pasta>, grava as
telas como a pessoa as vê.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_resolver_ali.py [raiz] [caso...]
"""
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402
import partida_real  # noqa: E402
import qml_024_guia_no_vao as guia  # noqa: E402
import qml_janelinha_no_vao as janelinha  # noqa: E402


def trocar(texto, de, para):
    assert texto.count(de) == 1, (texto.count(de), de)
    return texto.replace(de, para)


# A chave da operação e a espera da senha como no Api de verdade: a resposta chega depois, e só se a janelinha ainda espera.
API = trocar(guia.API, "    function comChave(d) { return d }\n", """    function comChave(d, chave) { return Object.assign({}, d, {chaveOperacao: d.chaveOperacao || chave || novaChave()}) }
    property bool segurar: false
    property var presa: null
    function soltar() { const f = presa; presa = null; if (f) f() }
""")
API = trocar(API, "    function chamarAperto(quem, cmd, dados, depois) { depois(responder(cmd, dados)); return 1 }\n", """    function chamarAperto(quem, cmd, dados, depois) {
        if (!quem.opened || quem.pedidoAperto !== 0)
            return
        quem.pedidoAperto = 7
        painelDoAperto = quem
        const r = responder(cmd, dados)
        presa = () => {
            painelDoAperto = null
            if (quem.pedidoAperto !== 7 || !quem.opened)
                return
            quem.pedidoAperto = 0
            depois(r)
        }
        if (!segurar)
            Qt.callLater(soltar)
    }
""")
API = trocar(API, "    function gravar(cmd, dados) { return responder(cmd, dados) }", "    function gravar(cmd, dados, chave) { return responder(cmd, comChave(dados, chave)) }")
SISTEMA = trocar(guia.SISTEMA, """return tipo === "cnpj" && texto.replace(/[^0-9]/g, "") === "11222333000181" }""",
                 """const t = texto.replace(/[^0-9]/g, ""); return tipo !== "cpf" && t === "11222333000181" || tipo !== "cnpj" && t === "52998224725" }""")

_daLoja = janelinha.CENA[janelinha.CENA.index("    // ================================================================== A loja inventada"):
                         janelinha.CENA.index("    // ================================================================== O que a pessoa vê")]
CENA = (guia.CENA[:guia.CENA.index("    // ================================================================== 1. As pílulas presas")]
        .replace('name: "GuiaNoVao"', 'name: "ResolverAli"')) + _daLoja + r"""
    // ================================================================== O que falta na loja
    // O caixa, os dados da loja e quem está usando. `liberado`: os dados exatos que a senha do gerente liberou.
    property var f: ({})
    readonly property string cpfBom: "52998224725"
    readonly property var estados: "AC AL AM AP BA CE DF ES GO MA MG MS MT PA PB PE PI PR RJ RN RO RR RS SC SE SP TO".split(" ")
    function limpoDe(t) { return String(t || "").replace(/[^0-9A-Za-z]/g, "") }
    function naoTem(id) {
        if (id === "caixa.aberto") return f.caixa ? [] : f.semGaveta ? null : ["troco"]
        const doc = limpoDe(f.cnpj)
        return (id === "loja.uf_cnpj" && f.uf === "" ? ["uf"] : []).concat(doc.length === 14 || (doc.length === 11 && id === "loja.uf_cnpj") ? [] : ["cnpj"])
    }
    function falta(o) {
        naLoja()
        zerarCompras()
        visto_ = null
        f = Object.assign({caixa: true, uf: "SP", cnpj: cnpjBom, gerente: true, senha: "certa-1", liberado: ""}, o)
        n.config = Object.assign(n.config, {ufs: estados, uf: f.uf, cnpj: f.cnpj})
        w.estado = Object.assign({}, w.estado, {usuario: {id: "u1", nome: "Ana", papel: f.gerente ? "gerente" : "caixa", gerente: f.gerente}})
        const r = Object.assign({}, Api.respostas), soOGerente = {ok: false, campo: "gerente", erro: "Só o gerente pode: mudar as configurações. Peça para o gerente digitar a senha."}
        r.permissao = d => ok({pode: f.gerente || f.consulta === true})
        r.requisito_conferir = d => {
            const l = naoTem(d.id)
            return ok({id: d.id, satisfeito: l !== null && l.length === 0, falta: "Ainda falta.", faltam: l || [], pedeGerente: !f.gerente && l !== null && l.length > 0 && l[0] !== "troco"})
        }
        r.caixa_estado = () => ok({caixa: "Caixa 1", aberto: f.caixa, souGaveta: true, gaveta: {nome: "Caixa 1", dispositivo: "x"}, computadores: [], lojaToda: null, historico: [], caixaDaLoja: null,
                                   resumo: f.caixa ? {sessao: {id: "s1", abertoPor: "Ana", abertoEm: "2026-12-30T08:00:00"}, esperado: "150,00", valorInicial: "150,00", vendas: 0, totalVendido: "0,00", porForma: [], recebimentos: 0, totalRecebido: "0,00", recebidoPorForma: [],
                                       suprimentos: "0,00", sangrias: "0,00", devolvido: "0,00", canceladas: 0, desfeitasFora: 0, porUsuario: [], movimentos: [], formas: []} : null})
        r.caixa_abrir = d => {
            if (f.recusaCaixa) return f.recusaCaixa
            if (f.caixa) return {ok: false, erro: "O caixa deste computador já está aberto."}
            f.caixa = true
            return ok({id: "s1"})
        }
        r.ufs_listar = ok({ufs: estados})
        r.gerente_liberar = d => {
            if (d.senha !== f.senha) return {ok: false, campo: "senha", erro: "A senha não confere."}
            if (d.comando) f.liberado = JSON.stringify(d.dados); else f.consulta = true
            return ok({})
        }
        r.loja_documentos_salvar = d => {
            if (!f.gerente && f.liberado !== JSON.stringify(d)) return soOGerente
            f.liberado = ""
            for (const k of ["uf", "cnpj"]) if (d[k] !== undefined) f[k] = n.config[k] = limpoDe(d[k])
            return ok({id: d.requisito, satisfeito: true, falta: "", faltam: [], pedeGerente: false, gravados: Object.keys(d).filter(k => k === "uf" || k === "cnpj")})
        }
        r.config_ler = () => ok(JSON.parse(JSON.stringify(n.config)))
        // Como o núcleo: em branco, sem a pessoa ter visto o que está gravado, não apaga.
        r.config_salvar = d => {
            const antes = {uf: n.config.uf, cnpj: n.config.cnpj}
            Object.assign(n.config, d)
            for (const k of ["uf", "cnpj"]) {
                const lido = d[k + "Lido"]
                if (lido === undefined ? d[k] === "" : limpoDe(d[k]) === limpoDe(lido) || (d[k] === "" && limpoDe(lido) !== limpoDe(antes[k]))) n.config[k] = antes[k]
                f[k] = n.config[k]
            }
            return ok(n.config)
        }
        r.estado = () => ok(Object.assign({}, w.estado, {tema: Tema.tema}))
        r.arquivos_conferir = d => ok({existem: d.arquivos, faltam: []})
        r.compra_importar = d => {
            if (naoTem("loja.cnpj").length) {
                esperando = {arquivos: d.caminhos.map(c => arquivo(c.split("/").pop())), notas: [], recusados: []}
                return {ok: false, erro: "Falta o CNPJ da loja.", campo: "requisito:loja.cnpj"}
            }
            esperando = {arquivos: [], notas: [], recusados: []}
            return ok(chegou)
        }
        r.compras_espera = () => ok(esperando)
        Api.respostas = r
        Api.segurar = false
        Api.presa = null
        Api.chamados = []
    }
    // ================================================================== O pedido
    function abertas() { return Array.from(ServicosDaTela.janelinhasAbertas) }
    function oPedido() { return abertas().find(j => j.objectName === "resolverAli") || null }
    function mandou(cmd) { return Api.chamados.filter(c => c.cmd === cmd).map(c => c.dados) }
    function assentou_() {
        tryVerify(() => !w.temJanelinhaAberta || partida.comFolha, 3000, "o vão não veio para a janelinha")
        quieto()
    }
    // Com um erro novo a janelinha cresce, e o vão vai atrás dela.
    function seAjeitou() { wait(60); tryVerify(() => partida.alturaDaFolha === oPedido().alturaNoVao, 2000, "o vão não acompanhou"); quieto() }
    // O pedido à vista, sozinho e sem a frase da guia.
    property var visto_: null
    function pediu(titulo, porque) {
        tryVerify(() => oPedido() && oPedido().opened, 3000, "o pedido não abriu; na tela: " + abertas().map(j => j.titulo) + " / " + frase())
        assentou_()
        const p = visto_ = oPedido()
        compare([p.titulo, p.subtitulo], [titulo, porque])
        compare([abertas().length, frase()], [1, ""], "ABRIU_MAIS_DE_UMA")
        verify(p.noVao, "o pedido não está no vão")
        return p
    }
    function doPedido(passa) { return todos(oPedido().contentItem, i => passa(i) && aVista(i))[0] || null }
    function campo(rotulo) { return doPedido(i => i.rotulo === rotulo && i.erro !== undefined) }
    function botao(texto) { return doPedido(i => i.text === texto && i.clicked !== undefined && i.down !== undefined) }
    function escrever(rotulo, texto) {
        const c = campo(rotulo)
        verify(c, "sem o campo " + rotulo)
        c.focarSempre()
        for (const d of texto) keyClick(d)
        return c
    }
    function tocar(b, vezes) {
        verify(b, "sem o botão")
        quieto()
        tryVerify(() => !ServicosDaTela.descartandoCliqueNaLista && !ServicosDaTela.descartandoCliqueNoMovimento && !partida.descartando, 3000)
        const p = visto(b)
        for (let i = 0; i < (vezes || 1); ++i)
            mouseClick(raizDaJanela(), p.x, p.y, Qt.LeftButton, Qt.NoModifier, 0)
    }
    function setaDoPedido() { return todos(oPedido().background, i => i.objectName === "setaDeRetorno" && aVista(i))[0] }
    function fechou(quando) {
        tryVerify(() => oPedido() === null && w.janelinhasFechando.length === 0, 3000, quando || "o pedido não fechou")
    }
    function sobrouNada() {
        compare(w.guiaAtiva, null)
        if (!visto_) return
        compare([visto_.digitado, visto_.aoAcabar, visto_.pedidoAperto], ["", null, 0], "SOBROU_DO_PEDIDO")
        semSenha(visto_)
    }
    function semSenha(p) {
        for (const c of todos(p.contentItem, i => i.senha === true))
            compare(c.texto, "", "A_SENHA_FICOU_NO_CAMPO")
    }
    // A senha só aparece no pedido de liberar.
    function aSenhaSoSaiuParaLiberar() {
        for (const c of Api.chamados)
            if (c.cmd !== "gerente_liberar")
                verify(!JSON.stringify(c.dados || {}).includes(f.senha) && !JSON.stringify(c.dados || {}).includes("errada-9"), "A_SENHA_SAIU: " + c.cmd)
        for (const t of todos(raizDaJanela(), i => typeof i.text === "string" && i.echoMode === undefined))
            verify(!t.text.includes(f.senha) && !t.text.includes("errada-9"), "A_SENHA_NA_TELA: " + t.text)
    }
    function vendendo() {
        ir("TelaVender", {orcamentoId: "o1"})
        tryVerify(() => tela.carrinho.length === 4, 2000)
        quieto()
    }
    function receber() { return todos(tela, i => i.clicked !== undefined && i.down !== undefined && aVista(i) && i.text === (tela.caixaAberto ? "Receber" : "Abrir caixa"))[0] }
    function venderSemCaixa() {
        vendendo()
        tocar(receber())
        return pediu("O caixa está fechado", "Conte o troco da gaveta para receber esta venda.")
    }
    function oRecebimento() {
        tryVerify(() => abertas().length === 1 && abertas()[0].objectName !== "resolverAli" && abertas()[0].opened, 3000, "o recebimento não abriu: " + abertas().map(j => j.titulo))
        assentou_()
        return abertas()[0]
    }
    function guardarFoto(nome) { if (fotos !== "") { wait(150); grabImage(raizDaJanela()).save(fotos + "/" + nome + ".png") } }

    // ================================================================== 1. O caixa
    function noCaixa() { return mandou("caixa_abrir") }
    function test_abre_o_caixa_e_segue_para_o_recebimento() {
        falta({caixa: false})
        const p = venderSemCaixa(), antes = JSON.stringify(tela.carrinho)
        const c = escrever("Troco na gaveta", "150,00")
        // O Enter passa adiante, e não grava.
        keyClick(Qt.Key_Return)
        verify(botao("Abrir caixa").activeFocus, "o Enter não foi ao botão")
        compare([noCaixa().length, p.opened, c.texto], [0, true, "150,00"], "O_ENTER_GRAVOU")
        tocar(botao("Abrir caixa"))
        const r = oRecebimento()
        verify(naTela("TelaVender") && r.titulo.startsWith("Receber"), r.titulo)
        compare([noCaixa().length, noCaixa()[0].valor, JSON.stringify(tela.carrinho) === antes], [1, "150,00", true])
        verify(noCaixa()[0].chaveOperacao, "SEM_A_CHAVE")
        compare(mandou("venda_concluir").length, 0, "a venda se concluiu sozinha")
        sobrouNada()
        guardarFoto("depois_o_recebimento")
    }
    // A seta e o Esc: nada gravado, e a pessoa está onde estava.
    function test_desistir_data() { return [{tag: "seta"}, {tag: "Esc"}] }
    function test_desistir(d) {
        falta({caixa: false})
        const p = venderSemCaixa(), antes = JSON.stringify(tela.carrinho)
        escrever("Troco na gaveta", "80")
        if (d.tag === "seta") tocar(setaDoPedido()); else keyClick(Qt.Key_Escape)
        fechou()
        fechou_()
        compare([noCaixa().length, JSON.stringify(tela.carrinho) === antes, naTela("TelaVender"), frase(), abertas().length], [0, true, true, "", 0])
        sobrouNada()
        // E começa limpo da outra vez.
        tocar(receber())
        pediu("O caixa está fechado", "Conte o troco da gaveta para receber esta venda.")
        compare(campo("Troco na gaveta").texto, "")
    }
    // Já aberto por outro caminho: ninguém pergunta nada; aberto com o pedido à vista, segue.
    function test_ja_estava_aberto_data() { return [{tag: "antes do toque"}, {tag: "com o pedido aberto"}] }
    function test_ja_estava_aberto(d) {
        falta({caixa: false})
        if (d.tag === "antes do toque") {
            vendendo()
            f.caixa = true
            tocar(receber())
        } else {
            venderSemCaixa()
            escrever("Troco na gaveta", "10")
            f.caixa = true
            tocar(botao("Abrir caixa"))
        }
        verify(oRecebimento().titulo.startsWith("Receber"))
        sobrouNada()
    }
    function test_grava_uma_vez_so_data() { return [{tag: "clique duplo"}, {tag: "Enter repetido"}] }
    function test_grava_uma_vez_so(d) {
        falta({caixa: false})
        venderSemCaixa()
        escrever("Troco na gaveta", "50")
        if (d.tag === "clique duplo") {
            tocar(botao("Abrir caixa"), 2)
        } else {
            // Um para passar ao botão, um para abrir o caixa e um a mais, que não conclui a venda.
            for (let i = 0; i < 3; ++i) keyClick(Qt.Key_Return)
        }
        oRecebimento()
        compare([noCaixa().length, noCaixa()[0].valor, mandou("venda_concluir").length], [1, "50", 0], "GRAVOU_DE_NOVO")
    }
    // O leitor passa o código e um Enter. Duas vezes seguidas, também com letras, nada se abre sozinho.
    function test_leitor_de_codigo_data() { return [{tag: "7891234567895"}, {tag: "AB12"}] }
    function test_leitor_de_codigo(d) {
        falta({caixa: false})
        const p = venderSemCaixa()
        for (let v = 0; v < 3; ++v) {
            for (const x of d.tag) keyClick(x)
            keyClick(Qt.Key_Return)
            wait(20)
            compare([noCaixa().length, p.opened], [0, true], "O_LEITOR_ABRIU_O_CAIXA na passada " + (v + 1))
        }
        if (d.tag[0] === "7") compare(campo("Troco na gaveta").texto, d.tag, "o número não voltou ao campo")
    }
    // Sem troco nenhum vale R$ 0,00, só com o toque no botão. O valor que o núcleo recusa fica escrito, com o motivo.
    function test_troco_vazio_e_troco_recusado() {
        falta({caixa: false, recusaCaixa: {ok: false, campo: "valorInicial", erro: "O valor não pode ser negativo."}})
        const p = venderSemCaixa()
        tocar(botao("Abrir caixa"))
        compare([noCaixa().length, noCaixa()[0].valor, p.opened], [1, "", true])
        compare(campo("Troco na gaveta").erro, "O valor não pode ser negativo.")
        guardarFoto("recusado_o_troco")
        f.recusaCaixa = null
        tocar(botao("Abrir caixa"))
        oRecebimento()
        compare(noCaixa()[1].chaveOperacao, noCaixa()[0].chaveOperacao, "OUTRA_CHAVE")
    }

    // ================================================================== 2. O CNPJ e o estado
    function semCnpj(o) {
        falta(Object.assign({cnpj: ""}, o))
        emCompras()
        importar()
        return pediu("Falta o CNPJ da loja", "Sem ele, não dá para saber se a nota é sua.")
    }
    function salvos() { return mandou("loja_documentos_salvar") }
    // Vindo de Compras, o CPF não serve; o que não serve nem chega ao núcleo. O arquivo continua esperando a pessoa.
    function test_compras_pede_o_cnpj() {
        const p = semCnpj()
        for (const [escrito, erro] of [["", "Digite o CNPJ da loja."], ["112223", "CNPJ inválido. Confira os números e as letras."],
                                       [cpfBom, "Aqui precisa ser o CNPJ. O CPF não serve para importar notas."]]) {
            const c = escrever("CNPJ da loja", escrito)
            tocar(botao("Salvar"))
            compare([c.erro, c.texto, salvos().length], [erro, escrito, 0], "ACEITOU")
        }
        guardarFoto("cpf_recusado")
        escrever("CNPJ da loja", cnpjBom)
        const outras = Object.assign({}, n.config)
        tocar(botao("Salvar"))
        fechou()
        compare(salvos().map(s => [s.requisito, limpoDe(s.cnpj), s.uf, Object.keys(s).length]), [["loja.cnpj", cnpjBom, undefined, 3]], "GRAVOU_MAIS_QUE_O_CNPJ")
        for (const k of Object.keys(outras)) if (k !== "cnpj") compare(JSON.stringify(n.config[k]), JSON.stringify(outras[k]), k)
        compare(mandou("compra_importar").length, 1, "importou sozinho")
        // A luz vai ao botão que falta tocar.
        tryVerify(() => frase() === "Pronto. Agora toque em Importar agora.", 3000, frase())
        verify(naTela("TelaCompras"))
        sobrouNada()
    }
    // Quem não é gerente: a senha errada some, e o CNPJ fica; a certa grava, com os mesmos dados e a mesma chave.
    function test_a_senha_do_gerente() {
        const p = semCnpj({gerente: false})
        const c = escrever("CNPJ da loja", cnpjBom), senha = campo("Senha do gerente")
        verify(senha, "não pediu a senha")
        tocar(botao("Salvar"))
        compare([senha.erro, mandou("gerente_liberar").length], ["Digite a senha do gerente.", 0])
        c.focarSempre()
        keyClick(Qt.Key_Return)
        verify(senha.entrada.activeFocus, "o Enter não foi à senha")
        for (const x of "errada-9") keyClick(x)
        keyClick(Qt.Key_Return)
        tryCompare(senha, "erro", "A senha não confere.")
        compare([senha.texto, c.texto, salvos().length, p.opened, senha.entrada.activeFocus], ["", cnpjBom, 0, true, true], "SENHA_ERRADA")
        guardarFoto("senha_errada")
        for (const x of f.senha) keyClick(x)
        aSenhaSoSaiuParaLiberar()
        tocar(botao("Salvar"), 2)
        fechou()
        const l = mandou("gerente_liberar")
        compare([l.length, l[1].comando, JSON.stringify(l[1].dados), JSON.stringify(l[0].dados), salvos().length],
                [2, "loja_documentos_salvar", JSON.stringify(salvos()[0]), JSON.stringify(salvos()[0]), 1], "OUTRA_CHAVE")
        compare(f.cnpj, cnpjBom)
        aSenhaSoSaiuParaLiberar()
        sobrouNada()
    }
    // A conferência da senha demora: um pedido só, e a seta no meio desiste de verdade.
    function test_desistir_com_a_senha_conferindo() {
        const p = semCnpj({gerente: false})
        escrever("CNPJ da loja", cnpjBom)
        campo("Senha do gerente").focarSempre()
        for (const x of f.senha) keyClick(x)
        Api.segurar = true
        tocar(botao("Salvar"), 3)
        compare([mandou("gerente_liberar").length, salvos().length, p.opened], [1, 0, true])
        p.retornar()
        fechou()
        Api.soltar()
        wait(50)
        compare([salvos().length, f.cnpj], [0, ""], "GRAVOU_DEPOIS_DE_DESISTIR")
        sobrouNada()
    }
    // Deixou de ser gerente com o pedido aberto: a senha aparece ali, e o que estava escrito fica.
    function test_perdeu_o_cargo_no_meio() {
        semCnpj()
        const c = escrever("CNPJ da loja", cnpjBom)
        verify(!campo("Senha do gerente"))
        f.gerente = false
        tocar(botao("Salvar"))
        tryVerify(() => campo("Senha do gerente") && campo("Senha do gerente").entrada.activeFocus, 2000, "não pediu a senha")
        compare([c.texto, f.cnpj], [cnpjBom, ""])
        for (const x of f.senha) keyClick(x)
        keyClick(Qt.Key_Return)
        fechou()
        compare(f.cnpj, cnpjBom)
    }

    // ================================================================== 3. Do Início
    readonly property string daFalta: "Faltam dados da loja para a conferência fiscal."
    function doInicio(o, titulo, porque) {
        falta(o)
        Api.respostas.avisos_do_dia = () => ok({dispensados: [], avisos: naoTem("loja.uf_cnpj").length === 0 ? [] : [
            {id: "fiscal_loja", marca: "m", classe: "acao", assunto: "fiscal_loja", frase: daFalta, botoes: [{nome: "Informar UF e CNPJ", acao: "guia", funcao: "configuracoes", secao: "loja", vista: "", alvo: "requisito:loja.uf_cnpj"}]}]})
        w.trocarPara("TelaInicio", {})
        tryVerify(() => pilulaDe(daFalta) !== null, 3000, "a pílula não veio")
        tela = pilha().currentItem
        quieto()
        tocar(todos(pilulaDe(daFalta), i => i.objectName === "botaoDoAviso" && i.visible)[0])
        return titulo ? pediu(titulo, porque) : null
    }
    function osAvisosDoInicio() { return todos(tela, i => i.entradas !== undefined && i.destinos !== undefined)[0] }
    function test_do_inicio_o_estado() {
        const p = doInicio({uf: ""}, "Falta o estado da loja", "Ele decide as regras de imposto das notas de compra.")
        const e = campo("Estado")
        // O Início relê sozinho com o pedido à vista: a mesma falta não aparece embaixo dele.
        const semPilula = quando => { osAvisosDoInicio().ler(); wait(900); compare(frases(), [], "A_PILULA_VOLTOU " + quando) }
        semPilula("com o pedido aberto")
        tocar(botao("Salvar"))
        compare([e.erro, salvos().length], ["Escolha o estado da loja.", 0])
        // A lista abre no mesmo vão, e volta com o escolhido.
        let fechouNoMeio = false
        const olhar = () => { if (partida.vao < 60) fechouNoMeio = true }
        partida.vaoChanged.connect(olhar)
        tocar(e.combo)
        tryVerify(() => abertas().length === 2 && abertas()[1].opened, 2000, "a lista não abriu")
        assentou_()
        guardarFoto("lista_de_estados")
        semPilula("com a lista aberta")
        tocar(todos(abertas()[1].contentItem, i => i.text === "PR" && i.clicked !== undefined)[0])
        tryVerify(() => abertas().length === 1 && w.janelinhasFechando.length === 0, 2000)
        assentou_()
        partida.vaoChanged.disconnect(olhar)
        verify(!fechouNoMeio, "O_VAO_FECHOU_NO_MEIO")
        compare([p.digitado, e.combo.activeFocus, e.erro], ["PR", true, ""])
        tocar(botao("Salvar"))
        fechou()
        compare(salvos().map(s => [s.requisito, s.uf, s.cnpj]), [["loja.uf_cnpj", "PR", undefined]])
        tryCompare(teste.f, "uf", "PR")
        tryVerify(() => frase() === "Estado da loja salvo.", 3000, frase())
        guardarFoto("depois_do_estado")
        wait(1500)
        compare(frases(), [], "resolvida, a pílula voltou")
        verify(naTela("TelaInicio"))
    }
    function test_do_inicio_o_cnpj_aceita_cpf_e_a_pilula_volta_se_desiste() {
        doInicio({cnpj: ""}, "Falta o CNPJ da loja", "Ele separa as notas da loja das notas de fornecedores.")
        keyClick(Qt.Key_Escape)
        fechou()
        tryVerify(() => pilulaDe(daFalta) !== null, 3000, "A_PILULA_NAO_VOLTOU")
        quieto()
        tocar(todos(pilulaDe(daFalta), i => i.objectName === "botaoDoAviso" && i.visible)[0])
        pediu("Falta o CNPJ da loja", "Ele separa as notas da loja das notas de fornecedores.")
        escrever("CNPJ da loja", cpfBom)
        tocar(botao("Salvar"))
        fechou()
        compare([f.cnpj, salvos().length], [cpfBom, 1])
        tryVerify(() => frase() === "CNPJ da loja salvo.", 3000, frase())
    }

    // ================================================================== 4. "Abrir a tela"
    function test_a_tela_do_caixa_recebe_o_troco() {
        falta({caixa: false})
        venderSemCaixa()
        escrever("Troco na gaveta", "37,50")
        tocar(botao("Abrir a tela do Caixa"))
        tryVerify(() => naTela("TelaCaixa"), 6000, "não foi ao Caixa")
        tela = pilha().currentItem
        chegou_()
        compare(frase(), "Abra o caixa para receber. Conte o troco da gaveta e toque em Abrir caixa. Depois o Rustinho volta para Vender.")
        const c = todos(tela, i => i.rotulo === "Troco na gaveta" && aVista(i))[0]
        compare([c.texto, c.entrada.activeFocus, noCaixa().length, oPedido()], ["37,50", true, 0, null], "O_TROCO_SE_PERDEU")
        tocar(botaoDaTela("Abrir caixa"))
        tryVerify(() => naTela("TelaVender"), 4000)
        tela = pilha().currentItem
        verify(oRecebimento().titulo.startsWith("Receber"))
        compare([noCaixa().length, noCaixa()[0].valor], [1, "37,50"])
    }
    function test_configuracoes_recebe_o_que_estava_escrito_data() {
        return [{tag: "o CNPJ inteiro", o: {cnpj: ""}, escrito: "11222333000181", frase: "Pronto. Agora toque em Salvar (F2)."},
                {tag: "o CNPJ pela metade", o: {cnpj: ""}, escrito: "112223", frase: "Falta o CNPJ da loja. Digite o CNPJ e toque em Salvar (F2)."},
                {tag: "o estado", o: {uf: ""}, escrito: "PR", frase: "Pronto. Agora toque em Salvar (F2)."},
                {tag: "nada", o: {uf: ""}, escrito: "", frase: "Falta o estado da loja. Escolha o estado e toque em Salvar (F2)."}]
    }
    function test_configuracoes_recebe_o_que_estava_escrito(d) {
        const uf = d.o.uf === ""
        const p = uf ? doInicio(d.o, "Falta o estado da loja", "Ele decide as regras de imposto das notas de compra.")
                     : doInicio(d.o, "Falta o CNPJ da loja", "Ele separa as notas da loja das notas de fornecedores.")
        if (uf && d.escrito !== "") { const e = campo("Estado"); e.indice = e.modelo.indexOf(d.escrito) }
        else if (!uf) escrever("CNPJ da loja", d.escrito)
        tocar(botao("Abrir a tela de Configurações"))
        // A frase, no vão, já diz o que falta de verdade.
        tryVerify(() => frase().startsWith(uf ? "Falta o estado da loja. Escolha o estado e toque em Salvar" : "Falta o CNPJ da loja. Digite o CNPJ e toque em Salvar"), 2000, frase())
        tryVerify(() => naTela("TelaConfiguracoes"), 6000, "não foi a Configurações")
        tela = pilha().currentItem
        chegou_()
        compare(frase(), d.frase)
        const c = campoDaLoja("CNPJ da loja"), e = campoDaLoja("Estado")
        compare(uf ? e.modelo[e.indice] : c.texto, d.escrito, "O_DIGITADO_SE_PERDEU")
        compare([salvos().length, mandou("config_salvar").length, oPedido()], [0, 0, null])
        guardarFoto("em_configuracoes_" + d.tag.replace(/ /g, "_"))
        if (d.frase.startsWith("Pronto")) {
            keyClick(Qt.Key_F2)
            tryVerify(() => naTela("TelaInicio"), 4000, "salvo, não voltou")
            compare(uf ? f.uf : f.cnpj, d.escrito)
        }
    }
    // Quem não é gerente: Configurações pede a senha. Cancelada, o pedido volta com o que estava escrito, sem a senha.
    function test_cancelar_a_senha_de_configuracoes_volta_ao_pedido() {
        semCnpj({gerente: false})
        escrever("CNPJ da loja", "112223")
        campo("Senha do gerente").focarSempre()
        for (const x of "errada-9") keyClick(x)
        tocar(botao("Abrir a tela de Configurações"))
        tryVerify(() => abertas().length === 1 && abertas()[0].titulo === "Senha do gerente" && abertas()[0].opened, 6000, "não pediu a senha")
        assentou_()
        semSenha(abertas()[0])
        keyClick(Qt.Key_Escape)
        const p = pediu("Falta o CNPJ da loja", "Sem ele, não dá para saber se a nota é sua.")
        compare(p.digitado, "112223", "O_DIGITADO_SE_PERDEU")
        semSenha(p)
        aSenhaSoSaiuParaLiberar()
        keyClick(Qt.Key_Escape)
        fechou()
        verify(naTela("TelaCompras"))
        compare([frase(), w.guiaAtiva], ["", null])
    }
    // Sempre à vista, também com a senha pedida e a janela baixa; e nada cortado.
    function test_o_pe_sempre_a_vista_data() {
        const l = []
        for (const t of [[1366, 768], [1024, 480], [340, 480]])
            for (const [oQue, erro] of [["cnpj", ""], ["cnpj", "com erro"], ["caixa", ""]])
                l.push({tag: oQue + " " + t.join("x") + " " + erro, t: t, oQue: oQue, erro: erro !== ""})
        return l
    }
    function test_o_pe_sempre_a_vista(d) {
        if (d.oQue === "caixa") {
            falta({caixa: false}); tamanho(d.t[0], d.t[1]); venderSemCaixa()
        } else {
            falta({cnpj: "", gerente: false}); tamanho(d.t[0], d.t[1]); emCompras(); importar()
            pediu("Falta o CNPJ da loja", "Sem ele, não dá para saber se a nota é sua.")
        }
        if (d.erro) { escrever("CNPJ da loja", cpfBom); tocar(botao("Salvar")); seAjeitou() }
        const vao = [partida.corteAgora, partida.corteAgora + partida.vao]
        for (const b of [botao(oPedido().jeito.gravar), botao(oPedido().jeito.tela)]) {
            const de = visto(b, 0, 0), ate = visto(b, b.width, b.height)
            verify(de.y >= vao[0] && ate.y <= vao[1] && ate.y <= w.height && de.x >= 0 && ate.x <= w.width, "FORA_DA_VISTA " + b.text + ": " + de + " a " + ate + " em " + vao)
            for (const t of todos(b, i => i.truncated !== undefined && aVista(i))) verify(!t.truncated, "CORTADO: " + t.text)
        }
        for (const t of todos(oPedido().background, i => i.truncated !== undefined && aVista(i))) verify(!t.truncated, "CORTADO: " + t.text)
        // O campo do cursor inteiro à vista.
        const c = campo(d.oQue === "caixa" ? "Troco na gaveta" : "CNPJ da loja"), r = todos(oPedido().contentItem, i => i.flickableDirection !== undefined)[0]
        const y = c.mapToItem(r, 0, 0).y
        verify(y >= -0.5 && y + c.height <= r.height + 0.5, "O_CAMPO_CORTADO: " + y + " a " + (y + c.height) + " em " + r.height)
        if (d.erro) guardarFoto("pe_" + d.tag.replace(/ /g, "_"))
    }

    // ================================================================== 5. O que não cabe no vão
    // Faltam os dois: a guia de sempre, com o passo.
    function test_faltam_os_dois() {
        doInicio({uf: "", cnpj: ""})
        tryVerify(() => frase().startsWith("Faltam o estado e o CNPJ da loja."), 2000, frase())
        tryVerify(() => naTela("TelaConfiguracoes"), 6000, "não foi a Configurações")
        chegou_()
        compare([frase(), oPedido()], ["Passo 1 de 2. Escolha o estado da loja.", null])
    }
    function test_o_caminho_de_sempre_data() { return [{tag: "sem o vão"}, {tag: "modo seguro"}, {tag: "gaveta em outro computador"}] }
    function test_o_caminho_de_sempre(d) {
        falta({caixa: false, semGaveta: d.tag === "gaveta em outro computador"})
        if (d.tag === "sem o vão") w.abismoLigado = false
        vendendo_(d.tag)
        if (d.tag === "modo seguro") noModoSeguro(true)
        if (d.tag === "modo seguro") {
            abriu_()
            const p = presas()[0], vezes = p.vezes
            compare(w.guiar("requisito:caixa.aberto", "x", () => {}), false)
            verify(p.vezes > vezes && naTela("TelaVender") && !w.guiaAtiva)
        } else {
            w.guiar("requisito:caixa.aberto", "x", () => {})
            tryVerify(() => naTela("TelaCaixa"), 6000, "não foi ao Caixa")
        }
        compare([oPedido(), noCaixa().length], [null, 0])
        noModoSeguro(false)
        w.abismoLigado = true
    }
    function test_uma_falta_desde_o_primeiro_instante_data() {
        return ["uf", "cnpj", "uf aqui", "cnpj aqui"].map(tag => ({tag, k: tag.split(" ")[0], mesma: tag.includes("aqui")}))
    }
    function test_uma_falta_desde_o_primeiro_instante(d) {
        falta({[d.k]: ""})
        if (d.mesma) ir("TelaConfiguracoes")
        else { emCompras(); w.abismoLigado = false }
        verify(w.guiar("requisito:loja.uf_cnpj", "", () => {}))
        compare(guia.titulo, d.k === "uf" ? "Falta o estado da loja" : "Falta o CNPJ da loja")
        verify(!oPedido())
        w.abismoLigado = true
    }
    function vendendo_(como) {
        ir("TelaVender", {orcamentoId: "o1"})
        tryVerify(() => tela.carrinho.length === 4, 2000)
        if (como !== "sem o vão") quieto()
    }

    // ================================================================== 6. Trazer cadastros
    // A janelinha dele sai, o pedido toma o lugar no mesmo vão, e na volta ela reabre.
    function test_no_lugar_de_outra_janelinha() {
        falta({cnpj: ""})
        ir("TelaVender", {})
        const outra = Qt.createQmlObject('import rustinho; import QtQuick; import QtQuick.Layouts; Painel { titulo: "Trazer cadastros"; contentItem: ColumnLayout { Botao { text: "Ler" } } }', tela)
        outra.open()
        tryVerify(() => abertas().length === 1 && partida.comFolha, 2000)
        assentou_()
        const vezes = []
        const olhar = () => { if (partida.vao < 60) vezes.push(partida.vao) }
        partida.vaoChanged.connect(olhar)
        const volta = []
        w.guiar("requisito:loja.cnpj", "", s => { volta.push(s); outra.open() }, "", () => false)
        outra.close()
        const p = pediu("Falta o CNPJ da loja", "Ele separa as notas da loja das notas de fornecedores.")
        escrever("CNPJ da loja", cnpjBom)
        tocar(botao("Salvar"))
        tryVerify(() => abertas().length === 1 && abertas()[0] === outra && outra.opened, 3000, "não reabriu")
        assentou_()
        partida.vaoChanged.disconnect(olhar)
        compare([volta, vezes, frase()], [[true], [], ""], "O_VAO_FECHOU_NO_MEIO")
        outra.close()
        outra.destroy()
    }

    // ================================================================== 7. O que fecha tudo
    function test_ninguem_fica_com_o_que_era_do_outro_data() { return ["trocar de usuário", "fim da sessão", "Início"].map(t => ({tag: t})) }
    function test_ninguem_fica_com_o_que_era_do_outro(d) {
        const p = semCnpj({gerente: false})
        escrever("CNPJ da loja", cnpjBom)
        campo("Senha do gerente").focarSempre()
        for (const x of f.senha) keyClick(x)
        // Um pedido de senha a caminho também não vale mais.
        Api.segurar = true
        tocar(botao("Salvar"))
        campo("Senha do gerente").texto = f.senha
        if (d.tag === "trocar de usuário") w.trocarPara("TelaEntrar", {})
        else if (d.tag === "fim da sessão") Api.sessaoEncerrada("A sessão acabou.")
        else w.inicio()
        fechou()
        Api.soltar()
        wait(100)
        compare([salvos().length, f.cnpj, abertas().length], [0, "", 0], "GRAVOU_DE_QUEM_SAIU")
        sobrouNada()
        aSenhaSoSaiuParaLiberar()
        Tema.oculto = false
    }
    // As teclas da tela de baixo não valem com o pedido aberto.
    function test_as_teclas_nao_passam_para_baixo() {
        falta({caixa: false})
        const p = venderSemCaixa(), embaixo = pilha().currentItem, antes = JSON.stringify(tela.carrinho)
        for (const t of [Qt.Key_F2, Qt.Key_F6, Qt.Key_F11, Qt.Key_F4]) {
            keyClick(t)
            wait(60)
            compare([pilha().currentItem === embaixo, abertas().length, p.opened, noCaixa().length, JSON.stringify(tela.carrinho) === antes], [true, 1, true, 0, true], "A tecla passou")
        }
    }

    // ================================================================== 8. Configurações com o valor velho
    // Aberta embaixo de Compras enquanto o CNPJ e o estado eram gravados no vão: mostra o de agora, guarda o que a pessoa
    // digitou em outro campo, e o "Salvar" não apaga nada.
    function configuracoesEmbaixo(o) {
        falta(o)
        ir("TelaConfiguracoes", {secao: "loja"})
        const c = tela
        tryVerify(() => campoDaLoja("CNPJ da loja"), 2000)
        return c
    }
    function porCima(c, pedir) {
        w.abrir("TelaCompras", {})
        tryVerify(() => naTela("TelaCompras"), 3000)
        tela = pilha().currentItem
        quieto()
        pedir()
        fechou()
        w.voltar()
        tryVerify(() => pilha().currentItem === c && !pilha().busy, 3000)
        tela = c
        wait(100)
    }
    function salvarAqui() {
        tela.salvarAVista()
        wait(50)
        const l = mandou("config_salvar")
        verify(l.length > 0, "não salvou")
        return l[l.length - 1]
    }
    function test_configuracoes_nao_apaga_o_que_acabou_de_ser_gravado() {
        const c = configuracoesEmbaixo({cnpj: "", uf: ""}), fone = campoDaLoja("Telefone / WhatsApp")
        fone.focarSempre()
        for (const x of "3222-1111") keyClick(x)
        porCima(c, () => {
            f.uf = n.config.uf = "PR"
            importar()
            pediu("Falta o CNPJ da loja", "Sem ele, não dá para saber se a nota é sua.")
            escrever("CNPJ da loja", cnpjBom)
            tocar(botao("Salvar"))
        })
        const uf = campoDaLoja("Estado")
        compare([limpoDe(campoDaLoja("CNPJ da loja").texto), uf.modelo[uf.indice], fone.texto, tela.alterado], [cnpjBom, "PR", "3222-1111", true], "O_VALOR_VELHO_FICOU")
        const d = salvarAqui()
        compare([limpoDe(d.cnpjLido), d.ufLido], [cnpjBom, "PR"], "NAO_DISSE_O_QUE_LEU")
        compare([f.cnpj, f.uf, n.config.telefone], [cnpjBom, "PR", "3222-1111"], "APAGOU")
        verify(!tela.alterado)
    }
    // O que a pessoa digitou não é trocado pelo que chegou, e apagar de propósito vale.
    function test_configuracoes_respeita_o_que_a_pessoa_fez() {
        const c = configuracoesEmbaixo({cnpj: "", uf: "SP"}), doc = campoDaLoja("CNPJ da loja")
        doc.focarSempre()
        for (const x of "1122") keyClick(x)
        porCima(c, () => { f.cnpj = n.config.cnpj = cnpjBom })
        compare(doc.texto, "1122", "TROCOU_O_DIGITADO")
        doc.focarSempre()
        for (const x of cpfBom) keyClick(x)
        compare(limpoDe(salvarAqui().cnpj), cpfBom)
        compare(f.cnpj, cpfBom)
        doc.focarSempre()
        keyClick(Qt.Key_Delete)
        const d = salvarAqui()
        compare([d.cnpj, limpoDe(d.cnpjLido), f.cnpj], ["", cpfBom, ""], "O_APAGADO_VOLTOU")
    }

    // ================================================================== As fotos
    readonly property var tamanhos: [[1366, 768], [1024, 600], [340, 480]]
    function test_fotos_data() {
        const l = []
        for (const t of tamanhos)
            for (const [oQue, gerente] of [["caixa", true], ["cnpj", true], ["cnpj", false], ["estado", true], ["estado", false]])
                l.push({tag: [oQue, gerente ? "gerente" : "senha", t.join("x")].join("_"), t: t, oQue: oQue, gerente: gerente})
        return l
    }
    function test_fotos(d) {
        const noInicio = d.oQue === "estado"
        falta({caixa: d.oQue !== "caixa", cnpj: d.oQue === "cnpj" ? "" : cnpjBom, uf: noInicio ? "" : "SP", gerente: d.gerente})
        tamanho(d.t[0], d.t[1])
        if (d.oQue === "caixa") {
            venderSemCaixa()
        } else if (d.oQue === "cnpj") {
            emCompras(); importar()
            pediu("Falta o CNPJ da loja", "Sem ele, não dá para saber se a nota é sua.")
        } else {
            ir("TelaVender", {})
            w.guiar("requisito:loja.uf_cnpj", "", () => {}, "x")
            pediu("Falta o estado da loja", "Ele decide as regras de imposto das notas de compra.")
        }
        guardarFoto(d.tag)
    }
}
"""


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(AQUI.parents[1])
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    if fotos:
        os.makedirs(fotos, exist_ok=True)
    with TemporaryDirectory(prefix="rustinho-ali-") as pasta:
        try:
            os.environ["QML_IMPORT_PATH"] = partida_real.compilar(raiz, pasta)
        except partida_real.Inconclusivo as e:
            print(f"INCONCLUSIVO: {e}")
            return 2
        return bancada.rodar(raiz, CENA.replace("FOTOS", '"' + fotos + '"'), api=API, extras=dict(partida_real.TIPOS, Sistema=SISTEMA),
                             casos=[c if "::" in c else "ResolverAli::" + c for c in sys.argv[2:]], tempo=600)


if __name__ == "__main__":
    sys.exit(main())
