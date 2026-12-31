#!/usr/bin/env python3
"""017 T012. Entrada, recuperação, cartão e renovação de código no mesmo cadastro.
Provas com telas e Api reais e respostas sintéticas. Qt fora da tela física.
"""
import contextlib
import io
import os
import re
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parent / "bancada024")]
import bancada  # noqa: E402
import qml_017_saida as das_saidas  # noqa: E402

SISTEMA = das_saidas.SISTEMA
COMUNS = """
    function ok(d) { return {ok: true, dados: d} }
    function nao(campo, erro) { return {ok: false, campo: campo, erro: erro} }
    function pessoa(id, nome, muda) {
        return Object.assign({id: id, nome: nome, nomeNaLista: nome, ativo: true, gerente: false, comissao: "", ultimoAcesso: "", senhaFraca: false, voce: false, saiuDaLoja: false,
            semSenha: false, contasDeGerente: 0, antiga: false}, muda || {})
    }
    function mandou(cmd) { return Sistema.mandados.filter(m => m.cmd === cmd) }
    function tamanho(l, a) { w.width = l; w.height = a; wait(40) }
    function voltar(como) {
        if (como === "Esc") {
            keyClick(Qt.Key_Escape)
            return
        }
        const setas = todos(w.Overlay.overlay, i => i.objectName === "setaDeRetorno" && aVista(i))
        mouseClick(setas[setas.length - 1])
    }
    // O que está cortado, encostado ou por cima de outra coisa dentro da janelinha.
    function defeitos(j) {
        const achados = [], fundo = todos(w.Overlay.overlay, i => i.objectName === "fundoDaJanelinha" && aVista(i)).pop()
        const caixa = i => { const p = i.mapToItem(fundo, 0, 0); return {x: p.x, y: p.y, l: i.width, a: i.height} }
        const escritos = todos(j.contentItem.parent, i => typeof i.text === "string" && i.text !== "" && i.contentHeight !== undefined && i.lineCount !== undefined && aVista(i) && !dentroDeCampo(i))
        for (const t of escritos) {
            const c = caixa(t)
            if (t.objectName === "ultimaMudancaDoCodigo") {
                if (c.y < 0 || c.y + c.a > fundo.height + 0.5)
                    achados.push("AVISO_FORA_DA_VISTA: " + t.objectName)
                for (let p = t.parent; p; p = p.parent) {
                    if (!p.clip && !(p instanceof Flickable) && p !== w.Overlay.overlay)
                        continue
                    const pos = t.mapToItem(p, 0, 0)
                    if (pos.x < -0.5 || pos.y < -0.5 || pos.x + t.width > p.width + 0.5 || pos.y + t.height > p.height + 0.5)
                        achados.push("AVISO_FORA_DA_VISTA: " + t.objectName)
                }
            }
            if (t.truncated || t.contentWidth > t.width + 1 || t.contentHeight > t.height + 1)
                achados.push("CORTADO: " + t.text)
            if (c.x < 6 || c.x + Math.min(c.l, t.contentWidth) > fundo.width - 6)
                achados.push("PASSOU_DA_BORDA: " + t.text)
        }
        // Os blocos do miolo e os do pé, na ordem: nenhum entra no de baixo.
        const rolagem = todos(j.contentItem, i => i.conteudoDoMiolo !== undefined)[0]
        const colunas = [j.contentItem].concat(rolagem ? [rolagem.contentItem.children[0]] : [])
        for (const coluna of colunas) {
            const itens = Array.from(coluna.children).filter(i => i.visible && i.height > 0 && i.width > 0).sort((a, b) => a.y - b.y)
            for (let k = 1; k < itens.length; ++k)
                if (itens[k].y < itens[k - 1].y + itens[k - 1].height - 0.5)
                    achados.push("SOBREPOSTO: " + itens[k - 1] + " e " + itens[k])
        }
        const pop = {x: j.x, y: j.y, l: j.width, a: j.height}
        if (pop.x < 0 || pop.y < 0 || pop.x + pop.l > w.width + 0.5 || pop.y + pop.a > w.height + 0.5)
            achados.push("FORA_DA_JANELA " + JSON.stringify(pop))
        for (const b of todos(j.contentItem, i => i.altura !== undefined && i.tipo !== undefined && aVista(i))) {
            const c = caixa(b)
            if (c.x < 0 || c.y < 0 || c.x + c.l > fundo.width + 0.5 || c.y + c.a > fundo.height + 0.5)
                achados.push("BOTAO_FORA: " + b.text)
        }
        return achados
    }
    function dentroDeCampo(i) {
        for (let p = i; p; p = p.parent)
            if (p instanceof TextField || p instanceof ComboBox) return true
        return false
    }
    function comFoco() {
        for (let i = w.activeFocusItem; i; i = i.parent)
            if (i.objectName && !/Combo$/.test(i.objectName)) return i.objectName
        return ""
    }
"""
# As senhas e o código que os casos usam.
SEGREDOS = re.compile(r"zebra-\d|gerente-\d|ABCD-EFGH|WXYZ-2345")

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "Codigo017"
    when: windowShown
    width: 200; height: 100
    property var w: null
    property var daLoja: null
    property var guardado: null      // o que o codigo_de_recuperacao_ver ainda tem para mostrar
    property var antes: null         // o que o codigo_de_recuperacao_previa diz
    property var pessoas: []
    readonly property string capturas: "@CAPTURAS@"
    SignalSpy { id: assuntos; target: Api; signalName: "assuntoMudou" }
    // A área de transferência, para provar que nada chegou lá.
    TextEdit { id: area }
@AJUDAS@
@COMUNS@

    // ---- O núcleo de mentira ----
    readonly property string codigo: "ABCD-EFGH-JKMN-PQRS-TVWX"
    readonly property string txAntes: "O código anterior deixa de valer neste programa. Mas quem tiver uma cópia antiga dos dados da loja ainda consegue entrar nela com o código anterior. Se você acha que alguém viu o seu código, avise os outros gerentes."
    readonly property string txUltima: "Esta é a última mudança que a sua conta aceita: depois dela, a senha não muda mais e não há outro código. Deixe papel e caneta à mão: se o Rustinho fechar antes de você tocar em \\"Anotei\\", o código novo não aparece de novo."
    readonly property string txSemMudancas: "Esta conta de gerente já usou todas as mudanças. Fale com outro gerente da loja."
    readonly property string txSenhaNova: "Pronto. Sua senha nova já vale, e todos os seus códigos anteriores deixaram de valer. Anote o seu código novo:"
    readonly property string txPrimeiro: "Este é o seu código de recuperação. Se um dia você esquecer a senha, ele deixa você entrar e criar outra. Anote e guarde num lugar seguro:"
    readonly property string txNaoValeu: "Seu código não valeu, porque outra mudança desta conta chegou junto. Entre de novo para receber outro."
    readonly property string txNaoConfere: "Esse nome e esse código não conferem. Confira as letras e tente de novo."
    // Um QR de verdade tem 25 linhas ou mais.
    function oCodigo(texto) {
        return {codigo: codigo, matriz: Array.from({length: 25}, (_, i) => i % 2 ? "0101010101010101010101010" : "1010101010101010101010101"),
                loja: "Loja Exemplo", computador: "Caixa 1", geradoEm: "2026-12-25 13:00", texto: texto}
    }

    function initTestCase() { Tema.oculto = false }
    function init() {
        failOnWarning(/TypeError|ReferenceError/)
        guardado = null
        antes = {texto: txAntes, outroCodigo: false, ultima: "", semMudancas: ""}
        daLoja = {usuario: {id: "u1", nome: "Ana", gerente: true}, loja: "Loja Exemplo", caixa: "Caixa 1", tema: "dely", configurado: true, saidaEsperando: null,
                  codigoPendente: false, codigoNaoValeu: null}
        pessoas = [pessoa("u1", "Ana", {gerente: true, voce: true, contasDeGerente: 1}),
                   pessoa("u2", "Bia", {gerente: true, contasDeGerente: 1, contaParaSubstituir: "cb"}), pessoa("u3", "Caio")]
        Sistema.segurar = false
        Sistema.presas = []
        Sistema.mandados = []


        const semCodigo = {codigo: null, matriz: null, loja: null, computador: null, geradoEm: null, texto: null}
        Sistema.nucleo = {
            estado: () => ok(daLoja), menu: ok({todos: [{id: "usuarios", nome: "Usuários", icone: "usuarios", disponivel: true}]}), avisos_do_dia: ok([]),
            trabalho_listar: ok({meus: [], deOutroCaixa: [], deUsuariosDesativados: []}),
            trabalho_fechamento_avaliar: ok({emAndamento: false}), backup_ao_fechar: ok(null),
            permissao: () => ok({pode: !!daLoja.usuario && daLoja.usuario.gerente}), entrega_confirmar: ok(null), gerente_encerrar: ok(null),
            usuarios_entrada: ok([{id: "u1", nome: "Ana", gerente: true}, {id: "u2", nome: "Bia", gerente: true}]),
            config_ler: () => ok({loja: "Loja Exemplo", caixa: "Caixa 1", cnpj: "", uf: "", ufs: ["RJ", "SP"], endereco: "", telefone: "", imprimirDireto: false,
                     imprimirLocal: false, crediarioMulta: "", crediarioJuros: "", crediarioCarencia: "", orcamentoValidade: "30", rodapeVenda: "", rodapeOrcamento: "", rodapeOs: "",
                     verLucro: false, versao: "0", pecas: 0, dados: "", dispositivo: "d1", tabelas: [{numero: 1, nome: "Revenda", lucroPadrao: "", lucroServico: ""}]}),
            gerente_ler: ok({acoes: [], usuarios: []}), p4_mudancas_restantes: ok({restantes: 12}),
            conta_saida_previa: () => ok(daLoja.usuario && daLoja.usuario.gerente ? {ultimoGerente: false, permissoesParaDeixar: 0, gerentes: [], candidatos: [], esperando: null, texto: ""} : null),
            vagas_ofertas: ok([]), gerentes_que_posso_criar: ok({quantos: 4, motivo: null}), usuarios_listar: () => ok(pessoas),
            sair: () => { daLoja.usuario = null; return ok(null) },
            codigo_de_recuperacao_ver: () => { const c = guardado; guardado = null; return ok(c || semCodigo) },
            codigo_de_recuperacao_anotado: ok(null), codigo_de_recuperacao_previa: () => ok(antes),
            codigo_de_recuperacao_gerar: () => { guardado = oCodigo(""); return ok({codigoPendente: true}) },
            entrar_com_codigo: () => { daLoja.usuario = {id: "u1", nome: "Ana", gerente: true}; guardado = oCodigo(txSenhaNova); return ok(Object.assign({}, daLoja, {entrou: true, codigoPendente: true})) },
        }
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        tamanho(1366, 768)
        Sistema.aberto("")
        tryVerify(() => naTela("TelaEntrar"), 3000)
        w.requestActivate()
        tryVerify(() => w.active, 3000)
        verify(w.trocarPara("TelaInicio"))
        area.text = ""
        assuntos.clear()
        wait(30)
    }
    function cleanup() {
        Sistema.soltar()
        passar(60)
        w.visible = false
        w.destroy()
        w = null
        wait(30)
    }
    function aberta(nome) {
        let j = null
        tryVerify(() => { j = abertas().find(p => p.objectName === nome); return !!j && j.opened }, 3000, "não abriu: " + nome)
        waitForRendering(j.contentItem)
        return j
    }
    function campos(nomes) { return nomes.map(n => achar(n) ? achar(n).texto : null) }
    // Na janelinha que rola, o campo do cursor fica inteiro à vista, com o motivo da recusa.
    function inteiroNoMiolo(campo) {
        let m = campo.parent
        while (m.conteudoDoMiolo === undefined)
            m = m.parent
        const y = campo.mapToItem(m, 0, 0).y
        return y >= -0.5 && y + campo.height <= m.height + 0.5
    }
    function fechou(j) { tryVerify(() => !j.opened && !abertas().includes(j), 3000, "a janelinha continua aberta") }

    // ---- A entrada ----
    function test_assistencia_no_mesmo_cadastro() {
        w.abrir("TelaUsuarios")
        tryVerify(() => naTela("TelaUsuarios") && !pilha().busy, 3000)
        const t = pilha().currentItem
        for (const u of [pessoas[0], pessoas[2], Object.assign({}, pessoas[1], {cargoPendente:true}),
                         Object.assign({}, pessoas[1], {ativo:false})]) {
            t.editar(u)
            verify(!achar("assistirGerente"))
        }
        t.editar(pessoas[1])
        tryVerify(() => !!achar("assistirGerente"), 1500, "falta recuperar o acesso de outro gerente")
        clicar("assistirGerente")
        const j = aberta("recuperarOutroGerente")
        escrever("novaAssistida", "primeira-1")
        escrever("novaAssistida2", "errada-1")
        clicar("confirmarAssistida")
        compare(mandou("gerente_criar_substituta").length, 0)
        escrever("novaAssistida2", "primeira-1")
        clicar("confirmarAssistida")
        compare(mandou("gerente_criar_substituta").length, 0)
        Sistema.nucleo.gerente_criar_substituta = nao("senha", "Senha errada.")
        escrever("autorAssistida", "errada-2")
        clicar("confirmarAssistida")
        tryCompare(achar("autorAssistida"), "erro", "Senha errada.")
        compare(achar("autorAssistida").texto, "")
        compare(achar("novaAssistida").texto, "")
        const nomes = pessoas.map(u => u.id)
        Sistema.nucleo.gerente_criar_substituta = ok({id:"u2",nome:"Bia",antiga:{id:"u2",nome:"Bia"}})
        escrever("novaAssistida", "outra-3")
        escrever("novaAssistida2", "outra-3")
        escrever("autorAssistida", "assinatura-1")
        clicar("confirmarAssistida")
        fechou(j)
        const pedidos = mandou("gerente_criar_substituta")
        compare(pedidos.length, 2)
        const p = pedidos[1].dados
        compare([p.contaAntiga, p.nome, p.senhaNova, p.senhaNova2, p.senha],
                ["cb", "Bia", "outra-3", "outra-3", "assinatura-1"])
        compare(t.usuarios.map(u=>u.id), nomes)
        compare(t.editando.id, "u2")
        compare(mandou("usuario_salvar").length, 0)
    }
    function test_reparo_so_com_registro_ilegivel_data() {
        return [{tag:"pasta local", url:"file:///simulada/teste.rbk", caminho:"/simulada/teste.rbk"},
                {tag:"raiz da unidade", url:"file:///E:/teste.rbk", caminho:"E:/teste.rbk"},
                {tag:"percentual literal", url:"file:///simulada/%2520/teste.rbk", caminho:"/simulada/%20/teste.rbk"}]
    }
    function test_reparo_so_com_registro_ilegivel(caso) {
        const t = sairParaAEntrada()
        verify(!achar("escolherReparo"))
        daLoja = Object.assign({}, daLoja, {repararRegistro:true})
        w.atualizarEstado()
        tryVerify(() => !!achar("escolherReparo"), 1000, "reparo na entrada")
        t.escolher(1)
        assentar(t, 100)
        Sistema.nucleo.inicio_restaurar = nao("notaFiscal.manual.revisao1", "Confira os dois históricos.")
        t.proporReparo(caso.url)
        tryVerify(() => !!achar("senhaReparo"))
        compare(mandou("inicio_restaurar").length, 0)
        escrever("senhaReparo", "beta-1")
        clicar("confirmarReparo")
        tryVerify(() => !!achar("reparoComputador"))
        const d = mandou("inicio_restaurar")[0].dados
        compare([d.arquivo, d.gerente, d.senha, d.conferencias.length], [caso.caminho,"u2","beta-1",0])
        compare(d.pasta, undefined, "só o núcleo separa a pasta do caminho local")
        verify(!achar("confirmarReparo"))
        clicar("reparoComputador")
        compare(mandou("inicio_restaurar").length, 1)
        compare(achar("senhaReparo").texto, "")
        escrever("senhaReparo", "beta-2")
        Sistema.nucleo.inicio_restaurar = () => { daLoja.repararRegistro = false; return ok({}) }
        clicar("confirmarReparo")
        tryVerify(() => mandou("inicio_restaurar").length === 2)
        const novo = mandou("inicio_restaurar")[1].dados
        compare(novo.conferencias, [{revisao:"revisao1", origem:"computador", conferiSefaz:true}])
        compare(novo.senha, "beta-2")
        tryVerify(() => naTela("TelaEntrar") && !achar("escolherReparo"))
        compare(mandou("entrar").length, 0)
    }
    function test_homonimos_com_nome_longo() {
        const nome = "Pessoa de teste com sobrenome comprido"
        Sistema.nucleo.usuarios_entrada = ok([1,2].map(i => ({id:"u"+i, nome:nome+i, gerente:true})))
        const tela = sairParaAEntrada()
        for (const i of [1,2]) {
            const rotulos = todos(tela, t => t.text === nome+i && t.visible)
            compare(rotulos.length, 1)
            verify(rotulos[0].truncated)
            compare(rotulos[0].elide, Text.ElideMiddle, "mostrar o fim do nome " + i)
            mouseClick(rotulos[0])
            compare(tela.usuarios[tela.escolhido].id, "u"+i)
        }
    }
    function sairParaAEntrada() {
        daLoja.usuario = null
        w.atualizarEstado()
        verify(w.trocarPara("TelaEntrar"))
        tryVerify(() => naTela("TelaEntrar") && !pilha().busy, 3000)
        wait(40)
        Sistema.mandados = []
        return pilha().currentItem
    }
    function entrar(resposta, codigoGuardado) {
        const t = sairParaAEntrada()
        guardado = codigoGuardado || null
        Sistema.nucleo.entrar = () => { daLoja.usuario = {id: "u1", nome: "Ana", gerente: true}; return ok(Object.assign({}, daLoja, resposta, {codigoPendente: !!codigoGuardado})) }
        t.escolher(0)
        todos(t, i => i.senha === true && i.entrada !== undefined)[0].texto = "gerente-1"
        t.entrar()
        tryVerify(() => naTela("TelaInicio"), 3000)
        wait(60)
    }
    // As telas dizem ao núcleo o que sabem mostrar: sem isso, ele não gera o código nem conta a troca como lida.
    function test_a_entrada_diz_o_que_sabe_mostrar() {
        entrar({})
        const d = mandou("entrar")[0].dados
        compare(d.mostraCodigo, true)
    }
    function test_sem_pendencia_nao_busca_cartao() {
        entrar({})
        compare(mandou("codigo_de_recuperacao_ver").length, 0, "leu sem pendência")
    }
    function test_a_loja_nova_mostra_o_codigo() {
        sairParaAEntrada()
        verify(w.trocarPara("TelaBoasVindas"))
        wait(60)
        Sistema.nucleo.configurar_inicio = () => { daLoja.usuario = {id: "u1", nome: "Ana", gerente: true}; guardado = oCodigo(txPrimeiro); return ok(Object.assign({}, daLoja, {codigoPendente: true})) }
        pilha().currentItem.comecar()
        aberta("painelCodigoDeRecuperacao")
        compare(mandou("configurar_inicio")[0].dados.mostraCodigo, true)
        compare(achar("porQueOCodigoAparece").text, txPrimeiro)
    }

    // ---- "Esqueci minha senha" ----
    function esqueci(escolhido) {
        const t = sairParaAEntrada()
        if (escolhido !== undefined) {
            // A entrada rola até a senha de quem foi escolhido.
            t.escolher(escolhido)
            assentar(t, 150)
        }
        clicar("esqueciMinhaSenha")
        return aberta("janelaEsqueciASenha")
    }
    readonly property var camposDoEsqueci: ["nomeDeQuemEsqueceu", "codigoDeQuemEsqueceu", "senhaNovaDeQuemEsqueceu", "senhaNovaDeQuemEsqueceu2"]
    function preencherEsqueci() {
        escrever("codigoDeQuemEsqueceu", codigo)
        escrever("senhaNovaDeQuemEsqueceu", "zebra-1")
        escrever("senhaNovaDeQuemEsqueceu2", "zebra-1")
    }
    // O caminho não depende de quem está escolhido: não diz quem é gerente.
    function test_a_entrada_oferece_o_caminho() {
        const t = sairParaAEntrada()
        verify(achar("esqueciMinhaSenha") && le("A senha de operador é trocada por um gerente da loja."))
        compare(t.escolhido, -1)
        t.escolher(1)
        wait(40)
        verify(achar("esqueciMinhaSenha") && le("A senha de operador é trocada por um gerente da loja."))
        clicar("esqueciMinhaSenha")
        const j = aberta("janelaEsqueciASenha")
        compare([achar("nomeDeQuemEsqueceu").texto, comFoco()], ["Bia", "codigoDeQuemEsqueceu"], "o nome escolhido já vem")
        voltar("Esc")
        fechou(j)
        verify(naTela("TelaEntrar"))
    }
    function test_esqueci_corrigindo_o_nome() {
        esqueci(1)
        compare(achar("nomeDeQuemEsqueceu").texto, "Bia")
        escrever("nomeDeQuemEsqueceu", "Ana")
        preencherEsqueci()
        Sistema.nucleo.entrar_com_codigo = nao("codigo", txNaoConfere)
        clicar("criarSenhaEEntrar")
        tryVerify(() => le(txNaoConfere), 3000)
        const d = mandou("entrar_com_codigo")[0].dados
        verify(d.id === null && d.nome === "Ana", "o nome corrigido não usa o cadastro anterior")
        compare(campos(camposDoEsqueci), ["Ana", codigo, "zebra-1", "zebra-1"])
    }
    function test_recuperacao_recarrega_preferencias_da_pessoa() {
        const j = esqueci(0)
        preencherEsqueci()
        Sistema.nucleo.corretor_ler = ok({ligado:false})
        PreferenciasCorretor.pronta = true
        PreferenciasCorretor.ligado = true
        const anterior = PreferenciasCorretor.sessao
        clicar("criarSenhaEEntrar")
        fechou(j)
        tryVerify(() => naTela("TelaInicio"), 3000)
        verify(PreferenciasCorretor.sessao > anterior, "a sessão do corretor não mudou")
        verify(PreferenciasCorretor.pronta && !PreferenciasCorretor.ligado)
    }

    function test_trocar_nome_apos_digitar_limpa_os_dados_da_outra_pessoa() {
        esqueci(0)
        preencherEsqueci()
        escrever("nomeDeQuemEsqueceu", "Bia")
        compare(campos(camposDoEsqueci), ["Bia", "", "", ""])
        clicar("criarSenhaEEntrar")
        compare(mandou("entrar_com_codigo").length, 0)
    }

    function test_esqueci_ate_o_codigo_novo() {
        const j = esqueci()
        compare(comFoco(), "nomeDeQuemEsqueceu")
        escrever("nomeDeQuemEsqueceu", "Ana")
        preencherEsqueci()
        assuntos.clear()
        clicar("criarSenhaEEntrar")
        tryVerify(() => naTela("TelaInicio"), 3000)
        fechou(j)
        const d = mandou("entrar_com_codigo")
        compare(d.length, 1)
        compare([d[0].dados.nome, d[0].dados.codigo, d[0].dados.senhaNova, d[0].dados.senhaNova2, d[0].dados.ciente],
                ["Ana", codigo, "zebra-1", "zebra-1", false])
        aberta("painelCodigoDeRecuperacao")
        compare(achar("porQueOCodigoAparece").text, txSenhaNova)
        compare(assuntos.signalArguments.map(a => a[0]).filter(a => a === "entrar_com_codigo").length, 1, "o que é de cada pessoa se refaz")
        compare(ondeEsta("zebra-1"), [])
    }
    function test_esqueci_falta_alguma_coisa() {
        const j = esqueci()
        compare(achar("nomeDeQuemEsqueceu").rotulo, "Seu nome no cadastro")
        for (const [campo, motivo, valor] of [["nomeDeQuemEsqueceu", "Digite o nome do seu cadastro.", "Ana"], ["codigoDeQuemEsqueceu", "Digite o código que você guardou.", "abcd"],
                                              ["senhaNovaDeQuemEsqueceu", "Crie a sua senha nova.", "zebra-1"], ["senhaNovaDeQuemEsqueceu2", "As duas senhas não são iguais.", "zebra-1"]]) {
            clicar("criarSenhaEEntrar")
            compare([achar(campo).erro, comFoco()], [motivo, campo])
            escrever(campo, valor)
        }
        compare(mandou("entrar_com_codigo").length, 0)
        verify(j.opened)
    }
    function test_esqueci_recusas_data() {
        return [{tag: "o código", campo: "codigo", onde: "codigoDeQuemEsqueceu", ficam: ["Ana", codigo, "zebra-1", "zebra-1"]},
                {tag: "a senha nova", campo: "senhaNova", onde: "senhaNovaDeQuemEsqueceu", ficam: ["Ana", codigo, "", ""]},
                {tag: "a senha repetida", campo: "senhaNova2", onde: "senhaNovaDeQuemEsqueceu2", ficam: ["Ana", codigo, "zebra-1", ""]},
                {tag: "sem campo", campo: null, onde: "erroDoEsqueci", ficam: ["Ana", codigo, "zebra-1", "zebra-1"]}]
    }
    function test_esqueci_recusas(d) {
        tamanho(340, 480)
        const j = esqueci(0)
        preencherEsqueci()
        Sistema.nucleo.entrar_com_codigo = nao(d.campo, txNaoConfere)
        assuntos.clear()
        clicar("criarSenhaEEntrar")
        tryVerify(() => le(txNaoConfere), 3000)
        const onde = achar(d.onde)
        compare(onde.erro !== undefined ? onde.erro : onde.text, txNaoConfere)
        if (d.campo !== null)
            tryVerify(() => inteiroNoMiolo(onde), 1000, "FORA_DA_VISTA: o campo recusado")
        compare(campos(camposDoEsqueci), d.ficam, "o nome e o código ficam, para conferir as letras")
        compare([j.opened, naTela("TelaEntrar"), assuntos.count], [true, true, 0], "ninguém entrou")
    }
    // Nada muda antes de a pessoa saber que é a última vez.
    function test_esqueci_a_ultima_mudanca_data() { return [{tag: "continua"}, {tag: "Esc"}, {tag: "seta"}] }
    function test_esqueci_a_ultima_mudanca(d) {
        const j = esqueci(0), aceita = Sistema.nucleo.entrar_com_codigo
        preencherEsqueci()
        Sistema.nucleo.entrar_com_codigo = dados => dados.ciente ? aceita(dados) : ok({entrou: false, ultimaMudanca: txUltima})
        assuntos.clear()
        clicar("criarSenhaEEntrar")
        tryVerify(() => achar("ultimaMudancaDaEntrada"), 3000)
        compare([achar("ultimaMudancaDaEntrada").text, achar("criarSenhaEEntrar").text, assuntos.count], [txUltima, "Continuar mesmo assim", 0])
        verify(!achar("codigoDeQuemEsqueceu") && comFoco() !== "criarSenhaEEntrar", "o Enter distraído não confirma")
        if (d.tag === "continua") {
            clicar("criarSenhaEEntrar")
            tryVerify(() => naTela("TelaInicio"), 3000)
            compare(mandou("entrar_com_codigo").map(m => m.dados.ciente), [false, true])
            compare(mandou("entrar_com_codigo").map(m => m.dados.id), ["u1", "u1"])
            aberta("painelCodigoDeRecuperacao")
            return
        }
        voltar(d.tag)
        wait(40)
        compare([j.opened, achar("criarSenhaEEntrar").text], [true, "Criar a senha e entrar"])
        compare(campos(camposDoEsqueci), ["Ana", codigo, "zebra-1", "zebra-1"], "volta um passo, com o que estava")
        voltar(d.tag)
        fechou(j)
        compare(mandou("entrar_com_codigo").length, 1)
    }
    // A senha nova já vale, e a entrada não terminou: falta entrar com ela.
    function test_esqueci_a_senha_ja_vale_data() {
        return [{tag: "Ana", antes: 0, alvo: 0}, {tag: "corrigiu Bia para Ana", antes: 1, alvo: 0}, {tag: "sem escolha", alvo: 1}]
    }
    function test_esqueci_a_senha_ja_vale(d) {
        const j = esqueci(d.antes)
        const alvo = pilha().currentItem.usuarios[d.alvo]
        if (d.antes !== d.alvo)
            escrever("nomeDeQuemEsqueceu", alvo.nome.toLowerCase())
        preencherEsqueci()
        Sistema.nucleo.entrar_com_codigo = ok({entrou: false, usuarioId: alvo.id, texto: "Pronto. Sua senha nova já vale. Entre com ela para continuar."})
        clicar("criarSenhaEEntrar")
        fechou(j)
        tryVerify(() => le("Pronto. Sua senha nova já vale. Entre com ela para continuar."), 2000)
        if (d.antes !== d.alvo)
            compare(mandou("entrar_com_codigo")[0].dados.id, null)
        compare(pilha().currentItem.escolhido, d.alvo, "a senha nova é do cadastro recuperado")
        const senha = todos(pilha().currentItem, i => i.senha === true && i.entrada !== undefined && aVista(i))[0]
        compare(senha.rotulo, "Senha de " + alvo.nome)
        tryVerify(() => senha.entrada.activeFocus, 2000)
        compare([senha.texto, naTela("TelaEntrar")], ["", true])
    }
    function test_um_pedido_so_data() {
        return [{tag: "esqueci, toque duplo", cmd: "entrar_com_codigo", espera: "esperaDoEsqueci", botao: "criarSenhaEEntrar", abre: () => { const j = esqueci(0); preencherEsqueci(); return j }},
                {tag: "código novo, toque duplo", cmd: "codigo_de_recuperacao_gerar", espera: "esperaDoCodigoNovo", botao: "confirmarCodigoNovo", abre: () => { const j = codigoNovo(); escrever("senhaDoCodigoNovo", "gerente-1"); return j }}]
    }
    function test_um_pedido_so(d) {
        const j = d.abre()
        Sistema.segurar = true
        const b = achar(d.botao)
        rolarAte(b)
        tryVerify(livre, 2000)
        mouseDoubleClickSequence(b)
        keyClick(Qt.Key_Return)
        keyClick(Qt.Key_Enter)
        compare(mandou(d.cmd).length, 1)
        tryVerify(() => achar(d.espera), 1000, "a espera não está à vista")
        verify(!achar(d.botao), "não dá para mandar outro")
        for (const sair of ["Esc", "seta"]) {
            voltar(sair)
            wait(60)
            verify(j.opened, sair)
        }
        Sistema.soltar()
        fechou(j)
        compare(mandou(d.cmd).length, 1)
    }

    // ---- A janelinha do código ----
    function verOCodigo(texto) {
        guardado = oCodigo(texto)
        verify(w.mostrarCodigoDeRecuperacao())
        return aberta("painelCodigoDeRecuperacao")
    }
    function anotar(j) {
        tryVerify(() => botao("Anotei") && botao("Anotei").enabled, 2000)
        clicar("Anotei")
        fechou(j)
    }
    // 016 D-T039-M5. Na falha de geração do QR, conferir o painel da entrada,
    // inclusive o espaço da imagem, antes de confirmar que o código foi anotado.
    function test_codigo_sem_matriz_data() {
        return [[340, 480], [1366, 768]].map(t => ({tag: String(t[0]), tamanho: t}))
    }
    function test_codigo_sem_matriz(d) {
        tamanho(d.tamanho[0], d.tamanho[1])
        entrar({}, Object.assign(oCodigo(txPrimeiro), {matriz: []}))
        const j = aberta("painelCodigoDeRecuperacao")
        tryVerify(() => j.codigoAVista && botao("Anotei").enabled, 2000)
        assentar(j.contentItem, 100)
        for (const nome of ["qrDoCodigoDeRecuperacao", "legendaDoQr", "botaoPrintDoCodigo"]) {
            const itens = todos(j.contentItem, i => i.objectName === nome)
            compare(itens.length, 1, nome)
            verify(!aVista(itens[0]), nome + " apareceu sem a matriz")
        }
        const escrito = achar("codigoDeRecuperacaoMostrado")
        verify(escrito.text === codigo && escrito.segredoNoDespejo)
        verify(!escrito.truncated && escrito.contentWidth <= escrito.width + 1)
        verify(escrito.width >= escrito.parent.width - 1, "sobrou espaço reservado ao QR")
        compare(mandou("codigo_de_recuperacao_anotado").length, 0)
        anotar(j)
        tryVerify(() => mandou("codigo_de_recuperacao_anotado").length === 1)
        verify(ondeEsta(codigo).length === 0)
    }
    function test_o_codigo_aparece_uma_vez_data() {
        return [{tag: "pedido", texto: "", diz: "O código anterior deixou de valer neste programa. Anote este:"}, {tag: "o primeiro", texto: txPrimeiro, diz: txPrimeiro},
                {tag: "depois da senha nova", texto: txSenhaNova, diz: txSenhaNova}]
    }
    function test_o_codigo_aparece_uma_vez(d) {
        const j = verOCodigo(d.texto)
        compare([achar("porQueOCodigoAparece").text, achar("codigoDeRecuperacaoMostrado").text], [d.diz, codigo])
        verify(le("Ele também abre a cópia de segurança da loja."))
        verify(ondeEsta(codigo).length > 0, "a varredura não acha nem o código que está na tela")
        // Só o "Anotei" fecha.
        voltar("Esc")
        wait(60)
        verify(j.opened)
        compare(mandou("codigo_de_recuperacao_anotado").length, 0)
        anotar(j)
        passar(100)
        compare(mandou("codigo_de_recuperacao_anotado").length, 1)
        compare(ondeEsta(codigo), [], "SOBROU o código")
        compare([w.mostrarCodigoDeRecuperacao(), abertas().length], [false, 0], "não aparece outra vez")
    }
    // Decisão do proprietário (22/12/2026): o código não se copia por caminho nenhum; só sai no cartão.
    function semCopiar(oQue) {
        area.text = "o que já estava lá"
        area.selectAll()
        area.copy()
        area.text = ""
        oQue()
        for (const atalho of ["Ctrl+A", "Ctrl+C", "Ctrl+Insert", "Ctrl+X"])
            keySequence(atalho)
        area.text = ""
        area.paste()
        compare(area.text, "o que já estava lá", "O CÓDIGO FOI COPIADO")
    }
    function test_o_codigo_nao_se_copia() {
        const j = verOCodigo("")
        const escrito = achar("codigoDeRecuperacaoMostrado")
        semCopiar(() => {
            mouseDoubleClickSequence(escrito)
            mouseClick(escrito)
            mouseDrag(escrito, 4, escrito.height / 2, escrito.width - 8, 0)
            mouseClick(escrito, escrito.width / 2, escrito.height / 2, Qt.RightButton)
        })
        compare(textos().filter(t => /copiar/i.test(t)), [])
        verify(j.opened)
    }
    function test_o_codigo_digitado_nao_se_copia() {
        esqueci(0)
        const c = escrever("codigoDeQuemEsqueceu", codigo)
        compare([c.entrada.echoMode, c.senhaAberta], [TextInput.Normal, true], "quem copia do papel vê o que digita")
        semCopiar(() => c.entrada.forceActiveFocus())
        compare(c.texto, codigo)
        // O botão esconde e mostra.
        const olho = todos(c, i => i.dica === "Esconder" || i.dica === "Mostrar" || /[Ee]sconder|[Mm]ostrar/.test(i.nomeAcessivel || "")).filter(aVista)[0]
        verify(olho, "não há botão para esconder")
        mouseClick(olho)
        verify(c.entrada.echoMode !== TextInput.Normal)
        semCopiar(() => c.entrada.forceActiveFocus())
    }

    function configuracoes() {
        w.abrir("TelaConfiguracoes", {secao: "loja"})
        tryVerify(() => naTela("TelaConfiguracoes") && !pilha().busy, 3000)
        wait(60)
        return pilha().currentItem
    }
    function codigoNovo() {
        configuracoes()
        clicar("gerarCodigoNovo")
        return aberta("janelaCodigoNovo")
    }
    function test_gerar_codigo_novo() {
        const j = codigoNovo()
        verify(textos(j.contentItem.parent).some(t => t.indexOf(txAntes) >= 0) && !achar("ultimaMudancaDoCodigo"))
        compare(comFoco(), "senhaDoCodigoNovo")
        clicar("confirmarCodigoNovo")
        compare([achar("senhaDoCodigoNovo").erro, mandou("codigo_de_recuperacao_gerar").length], ["Digite a sua senha de gerente.", 0])
        const aceita = Sistema.nucleo.codigo_de_recuperacao_gerar
        Sistema.nucleo.codigo_de_recuperacao_gerar = nao("senha", "Senha errada.")
        escrever("senhaDoCodigoNovo", "gerente-0")
        keyClick(Qt.Key_Return)
        tryVerify(() => achar("senhaDoCodigoNovo") && achar("senhaDoCodigoNovo").erro === "Senha errada.", 3000)
        compare([achar("senhaDoCodigoNovo").texto, comFoco()], ["", "senhaDoCodigoNovo"])
        Sistema.nucleo.codigo_de_recuperacao_gerar = aceita
        escrever("senhaDoCodigoNovo", "gerente-1")
        Sistema.nucleo.p4_mudancas_restantes = ok({restantes: 11})
        keyClick(Qt.Key_Return)
        const c = aberta("painelCodigoDeRecuperacao")
        fechou(j)
        compare(achar("codigoDeRecuperacaoMostrado").text, codigo)
        const idas = mandou("codigo_de_recuperacao_gerar").map(m => m.dados)
        compare([idas.length, idas[0].chaveOperacao === idas[1].chaveOperacao, !!idas[0].chaveOperacao], [2, true, true])
        compare(ondeEsta("gerente-1"), [])
        anotar(c)
        verify(naTela("TelaConfiguracoes") && le("ainda pode fazer 11 mudanças"), "a conta das mudanças acompanha")
    }
    function test_gerar_a_ultima_mudanca() {
        antes = {texto: txAntes, outroCodigo: false, ultima: txUltima, semMudancas: ""}
        codigoNovo()
        compare(achar("ultimaMudancaDoCodigo").text, txUltima)
        verify(achar("confirmarCodigoNovo"))
    }
    function test_para_que_serve_o_codigo() {
        const t = configuracoes()
        const nota = achar("paraQueServeOCodigo")
        verify(nota.text.includes("Com o código de recuperação") && nota.text.includes("outra senha"))
        Sistema.nucleo.p4_mudancas_restantes = ok({restantes: 0})
        t.carregarMudancas()
        compare(nota.text, "Esta conta não aceita outra senha. O código ainda serve para restaurar uma cópia feita quando ele valia.")
    }
    function test_gerar_sem_mudancas() {
        antes = {texto: txAntes, outroCodigo: false, ultima: "", semMudancas: txSemMudancas}
        const j = codigoNovo()
        compare(achar("textoDoCodigoNovo").text, txSemMudancas)
        verify(!achar("senhaDoCodigoNovo") && todos(j.contentItem, i => i.tipo !== undefined && i.altura !== undefined && aVista(i)).length === 0, "não oferece o que o núcleo recusa")
        voltar("Esc")
        fechou(j)
    }
    // A tela mudou com o pedido no meio: o código foi gerado, e só aparece uma vez.
    function test_gerar_e_a_tela_muda() {
        const j = codigoNovo()
        escrever("senhaDoCodigoNovo", "gerente-1")
        Sistema.segurar = true
        clicar("confirmarCodigoNovo")
        verify(w.trocarPara("TelaInicio"))
        fechou(j)
        Sistema.soltar()
        aberta("painelCodigoDeRecuperacao")
        compare(achar("codigoDeRecuperacaoMostrado").text, codigo)
        compare(ondeEsta("gerente-1"), [])
    }
    function test_gerar_e_nao_deu_para_mostrar() {
        Sistema.nucleo.codigo_de_recuperacao_gerar = ok({codigoPendente: true})
        const j = codigoNovo()
        escrever("senhaDoCodigoNovo", "gerente-1")
        clicar("confirmarCodigoNovo")
        fechou(j)
        tryVerify(() => le("Não deu para mostrar o código novo. Gere outro."), 2000)
    }
    // O que está mudado nas configurações continua lá.
    function test_gerar_nao_mexe_no_que_estava_digitado() {
        const t = configuracoes()
        const campo = todos(t, i => i.rotulo === "Telefone / WhatsApp" && i.entrada !== undefined)[0]
        campo.entrada.forceActiveFocus()
        for (const letra of "9999") keyClick(letra)
        clicar("gerarCodigoNovo")
        const j = aberta("janelaCodigoNovo")
        escrever("senhaDoCodigoNovo", "gerente-1")
        clicar("confirmarCodigoNovo")
        const c = aberta("painelCodigoDeRecuperacao")
        fechou(j)
        anotar(c)
        compare([campo.texto, t.alterado, naTela("TelaConfiguracoes")], ["9999", true, true])
    }
    function test_so_gerente_gera() {
        daLoja.usuario.gerente = false
        Sistema.nucleo.permissao = d => ok({pode: d.acao === "configuracoes"})
        w.atualizarEstado()
        configuracoes()
        verify(!botao("Trocar minha senha") && !achar("gerarCodigoNovo") && !le("Com o código de recuperação"))
        w.pedirNovoCodigo()
        compare(mandou("codigo_de_recuperacao_previa").length, 0)
        compare(mandou("codigo_de_recuperacao_gerar").length, 0)
    }

    function test_cartao_antes_do_aviso() {
        entrar({codigoNaoValeu:txNaoValeu}, oCodigo(txPrimeiro))
        const c = aberta("painelCodigoDeRecuperacao")
        passar(300)
        compare(abertas().length, 1)
        verify(!le(txNaoValeu))
        anotar(c)
        tryVerify(() => w.avisosDoAbismo.vivas().some(c => w.avisosDoAbismo.dizer(c).texto === txNaoValeu), 3000)
        compare(abertas().length, 0, "RECADO_FORA_DO_ABISMO")
    }

    function test_restaurar_mostra_o_que_digitou_data() { return [{tag: "Boas-vindas"}, {tag: "Backup"}] }
    function test_restaurar_mostra_o_que_digitou(d) {
        let c = null
        if (d.tag === "Boas-vindas") {
            Sistema.nucleo.inicio_copias = ok([{caminho: "/c", quando: "ontem", loja: "Loja"}])
            sairParaAEntrada()
            verify(w.trocarPara("TelaBoasVindas"))
            wait(60)
            clicar("Restaurar a loja a partir da cópia")
        } else {
            Sistema.nucleo.backup_estado = ok({lista: [], pasta: "/b", drive: false, hora: "18:00", dias: "30", ligado: true, senha: true})
            w.abrir("TelaConfiguracoes", {secao: "backup"})
            tryVerify(() => naTela("TelaConfiguracoes") && !pilha().busy, 3000)
            tryVerify(() => todos(pilha().currentItem, i => i.pedirSenhaDe !== undefined).length === 1, 3000)
            todos(pilha().currentItem, i => i.pedirSenhaDe !== undefined)[0].pedirSenhaDe = {quando: "ontem"}
        }
        const raiz = d.tag === "Boas-vindas" ? w.Overlay.overlay : pilha().currentItem
        tryVerify(() => {
            c = todos(raiz, i => i.rotulo === "Senha de um gerente ou código de recuperação"
                      && i.entrada !== undefined && aVista(i))[0]
            return !!c
        }, 3000, "não achei o campo")
        rolarAte(c)
        c.entrada.forceActiveFocus()
        for (const letra of codigo) keyClick(letra)
        compare([c.texto, c.podeVer, c.entrada.echoMode], [codigo, true, TextInput.Normal])
        semCopiar(() => c.entrada.forceActiveFocus())
    }

    readonly property var vistas: ({
        "ajuda do gerente": () => {
            w.abrir("TelaUsuarios")
            tryVerify(() => naTela("TelaUsuarios") && !pilha().busy, 3000)
            const t = pilha().currentItem
            t.editar(pessoas[1])
            assentar(t, 100)
            const ajuda = findChild(t, "assistirGerente")
            verify(ajuda && ajuda.visible)
            ajuda.forceActiveFocus(Qt.TabFocusReason)
            assentar(t, 120)
            keyClick(Qt.Key_Return)
            return aberta("recuperarOutroGerente")
        },
        "esqueci": () => esqueci(0),
        "esqueci, recusado": () => {
            const j = esqueci(0)
            preencherEsqueci()
            Sistema.nucleo.entrar_com_codigo = nao("codigo", "Muitos erros seguidos com este nome. Espere 4 minutos e tente de novo.")
            clicar("criarSenhaEEntrar")
            tryVerify(() => achar("codigoDeQuemEsqueceu") && achar("codigoDeQuemEsqueceu").erro !== "", 3000)
            return j
        },
        "esqueci, ultima mudanca": () => {
            const j = esqueci(0)
            preencherEsqueci()
            Sistema.nucleo.entrar_com_codigo = ok({entrou: false, ultimaMudanca: txUltima})
            clicar("criarSenhaEEntrar")
            tryVerify(() => achar("ultimaMudancaDaEntrada"), 3000)
            return j
        },
        "esqueci, conferindo": () => { const j = esqueci(0); preencherEsqueci(); Sistema.segurar = true; clicar("criarSenhaEEntrar"); return j },
        "codigo novo": codigoNovo,
        "codigo novo, ultima": () => { antes = {texto: txAntes, outroCodigo: false, ultima: txUltima, semMudancas: ""}; return codigoNovo() },
        "codigo novo, sem mudancas": () => { antes = {texto: txAntes, outroCodigo: false, ultima: "", semMudancas: txSemMudancas}; return codigoNovo() },
        "codigo, pedido": () => verOCodigo(""),
        "codigo, senha nova": () => verOCodigo(txSenhaNova)
    })
    function emModo(d) {
        daLoja.tema = d.modo
        Tema.tema = d.modo
        tamanho(d.tamanho[0], d.tamanho[1])
    }
    function casos(nomes) {
        const l = []
        for (const v of nomes)
            for (const m of modos)
                // Na larga sobra lugar em todos os temas: um basta, e os outros só para as imagens.
                for (const t of m === "dely" || capturas !== "" ? [[340, 480], [1366, 768]] : [[340, 480]])
                    l.push({tag: v + ", " + m + ", " + t[0], vista: v, modo: m, tamanho: t})
        return l
    }
    function fotografar(d) {
        if (capturas === "")
            return
        passar(260)
        grabImage(w.contentItem).save(capturas + "/" + d.vista.replace(/[^a-z]+/g, "-") + "_" + d.modo + "_" + d.tamanho[0] + ".png")
    }
    function test_nada_cortado_data() { return casos(Object.keys(vistas)) }
    function test_nada_cortado(d) {
        emModo(d)
        const j = vistas[d.vista]()
        compare(Tema.tema, d.modo)
        assentar(j.contentItem, 300)
        if (d.vista === "codigo novo, ultima") {
            verify(achar("confirmarCodigoNovo") && achar("ultimaMudancaDoCodigo"))
            compare(achar("ultimaMudancaDoCodigo").text, txUltima)
        }
        compare(defeitos(j), [], defeitos(j).join(" | "))
        fotografar(d)
        if (d.vista === "codigo novo, ultima") {
            achar("senhaDoCodigoNovo").entrada.forceActiveFocus()
            assentar(j.contentItem, 150)
            verify(inteiroNoMiolo(achar("senhaDoCodigoNovo")))
            compare(defeitos(j), [])
            fotografar(Object.assign({}, d, {vista: "aviso com senha"}))
        }
        if (d.vista.startsWith("codigo, "))
            verify(j.codigoAVista && botao("Anotei").enabled, "o código não está inteiro à vista")
        // Com a letra quase meio tamanho maior (outro sistema, outra letra), o miolo rola e nada se corta.
        for (const t of todos(j.contentItem, i => typeof i.text === "string" && i.font !== undefined && i.lineCount !== undefined && !dentroDeCampo(i)))
            t.font.pixelSize = Math.round(t.font.pixelSize * 1.4)
        assentar(j.contentItem, 300)
        compare(defeitos(j), [], "com a letra maior")
    }
    function test_teclado_data() {
        return [{tag: "esqueci", vista: "esqueci", passa: camposDoEsqueci.concat(["criarSenhaEEntrar"])},
                {tag: "ajuda de outro gerente", vista: "ajuda do gerente", passa: ["novaAssistida", "novaAssistida2", "autorAssistida", "confirmarAssistida"]},
                {tag: "código novo", vista: "codigo novo, ultima", passa: ["senhaDoCodigoNovo", "confirmarCodigoNovo"]}]
    }
    function test_teclado(d) {
        tamanho(340, 480)
        const j = vistas[d.vista](), passou = []
        passar(150)
        for (let k = 0; k < 14; ++k) {
            const nome = comFoco()
            if (d.passa.includes(nome)) {
                if (!passou.includes(nome)) passou.push(nome)
                const fundo = todos(w.Overlay.overlay, x => x.objectName === "fundoDaJanelinha" && aVista(x)).pop()
                assentar(fundo, 40)
                const foco = w.activeFocusItem, p = foco.mapToItem(fundo, 0, 0)
                verify(p.y >= 0 && p.y + foco.height <= fundo.height + 1, "FORA_DA_VISTA: " + nome)
            }
            keyClick(Qt.Key_Tab)
            wait(10)
        }
        compare(passou.slice().sort(), d.passa.slice().sort(), "o Tab não chega a tudo")
        const inicio = d.passa.indexOf(passou[0])
        compare(passou, d.passa.slice(inicio).concat(d.passa.slice(0, inicio)), "fora de ordem")
        verify(j.opened)
    }
    function test_so_com_o_teclado() {
        const t = sairParaAEntrada()
        const digitar = texto => { for (const letra of texto) keyClick(letra) }
        achar("esqueciMinhaSenha").forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        aberta("janelaEsqueciASenha")
        for (const texto of ["Ana", codigo, "zebra-1", "zebra-1"]) { digitar(texto); keyClick(Qt.Key_Return) }
        tryVerify(() => mandou("entrar_com_codigo").length === 1 && naTela("TelaInicio"), 3000)
        compare(mandou("entrar_com_codigo")[0].dados.codigo, codigo)
    }
}
"""

if __name__ == "__main__":
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(Path(__file__).resolve().parents[2])
    pasta = os.environ.get("RUSTINHO_CAPTURAS", "")
    if pasta:
        os.makedirs(pasta, exist_ok=True)
    api = bancada.fontes(raiz)["Api"]
    cena = CENA.replace("@AJUDAS@", das_saidas.AJUDAS).replace("@COMUNS@", COMUNS).replace("@CAPTURAS@", pasta)
    saida = io.StringIO()
    with contextlib.redirect_stdout(saida):
        codigo = bancada.rodar(raiz, cena, api=api, extras={"Sistema": SISTEMA}, casos=["Codigo017::" + c for c in sys.argv[2:]], tempo=900)
    print(saida.getvalue(), end="")
    # O que o programa escreve no registro (as linhas do teste são PASS, FAIL e as dos valores comparados).
    vazou = [linha for linha in saida.getvalue().splitlines() if SEGREDOS.search(linha) and re.match(r"Q[A-Z]+ ", linha)]
    if vazou:
        print("REPROVADO: segredo no registro:\n  " + "\n  ".join(vazou[:5]))
    raise SystemExit(codigo or bool(vazou))
