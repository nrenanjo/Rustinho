#!/usr/bin/env python3
"""017 (T011). Deixar de ser gerente, sair da loja, as permissões deixadas e os recados da entrada, com o programa inteiro.

O Main.qml, as telas e o Api de verdade; o núcleo é de mentira (o caminho até o banco está em qml_017_saida_nucleo.py).

- Configurações: o bloco "Minha conta" só para quem tem conta de gerente, com os dois botões, ou "Escolher agora" quando a
  saída já espera; mudança por salvar é perguntada antes;
- a janelinha: cada recusa aparece no campo dela, no passo dela, e só a senha recusada sai; o último gerente escolhe quem
  cuida da loja; sem ninguém para escolher, ou com alguém sem senha, a tela leva aonde se resolve;
- um pedido só, com toque duplo e Enter repetido; esperando, a seta e o Esc não fecham;
- as telas guardam o preenchimento antes de a saída ser pedida e, com a sessão que acaba sozinha, antes de sair da tela;
- nenhuma senha sobra em campo, texto, propriedade ou registro depois de fechar, seja como for que feche;
- a entrada: "sua saída valeu", "está esperando" e as permissões deixadas, um de cada vez;
- Usuários: quem saiu, quem ainda não tem senha, e "Criar e sair";
- nada cortado nem sobreposto nos 4 temas, em 340 × 480 e com a letra maior; o teclado chega a tudo.

`RUSTINHO_CAPTURAS=<pasta>`: grava a imagem de cada janelinha, nos 4 temas (dados inventados).

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_017_saida.py [raiz] [caso...]
"""
import contextlib
import io
import os
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

# A ponte de mentira. O Api é o de verdade: a chave da operação, a espera e o fim da sessão são os do programa.
SISTEMA = """pragma Singleton
import QtQuick
QtObject {
    signal guardou(string erro, string pasta)
    signal aberto(string erro)
    signal salvou(int pedido, string resposta)
    signal terminou(int pedido, string resposta)
    signal consultado(string canal, int pedido, string resposta)
    property var nucleo: ({})        // comando → a resposta, ou a função que a dá
    property var mandados: []        // {cmd, dados}, na ordem em que a tela mandou
    property bool segurar: false     // a resposta do pedido demorado espera o soltar()
    property var presas: []
    property int pedidos: 0
    function responder(comando, dados) {
        const r = nucleo[comando]
        return JSON.stringify(typeof r === "function" ? r(dados) : r !== undefined ? r : {ok: false, erro: "Prova", campo: null})
    }
    function chamar(comando, json) {
        const dados = JSON.parse(json)
        mandados.push({cmd: comando, dados: dados})
        return responder(comando, dados)
    }
    function chamar_demorado(comando, json) {
        const n = ++pedidos, dados = JSON.parse(json)
        mandados.push({cmd: comando, dados: dados})
        const responde = () => terminou(n, responder(comando, dados))
        if (segurar)
            presas.push(responde)
        else
            Qt.callLater(responde)
        return n
    }
    function soltar() { segurar = false; const l = presas; presas = []; l.forEach(f => f()) }
    function consultar(canal, comando, json) {
        const n = ++pedidos
        Qt.callLater(() => consultado(canal, n, chamar(comando, json)))
        return n
    }
    function cancelar_aperto(n) {}
    function ocupado() { return presas.length > 0 }
    function fazendo() { return "" }
    function abrir_em_segundo_plano() {}
    function anotar_desenho(api) {}
    function movimento_reduzido_sistema() { return true }
    function excluir_da_captura(sim) { return true }
    function loja_de_antes_da_beta() { return false }
    function atualizacao_falhou() { return false }
    function dados_de_versao_mais_nova() { return false }
}
"""

# As senhas que os casos digitam.
SENHAS = re.compile(r"zebra-\d|gerente-\d|operador-\d|(caixa|nova)-do-caio")

# Uma tela com preenchimento, como a venda ou a ficha: guarda nos Rascunhos quando o programa pede.
PROVA = """import QtQuick
import rustinho
FocusScope {
    property string escrito: "Farol dianteiro"
    property bool rascunhoFalhou: false
    function guardarRascunhoAgora() { rascunhoFalhou = !Api.chamar("trabalho_guardar", {estado: escrito}).ok }
}
"""

AJUDAS = """
    readonly property var modos: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]
    function filhosDe(o) {
        const l = []
        for (const nome of ["contentData", "data", "children", "resources"])
            if (o[nome] !== undefined && o[nome] !== null && o[nome].length !== undefined)
                for (const f of Array.from(o[nome])) l.push(f)
        for (const nome of ["contentItem", "item", "currentItem", "background"])
            if (o[nome]) l.push(o[nome])
        return l
    }
    // Todos os objetos do programa, à vista ou não.
    function tudo() {
        const vistos = new Set(), fila = [w, w.contentItem, w.Overlay.overlay]
        while (fila.length) {
            const o = fila.pop()
            if (!o || typeof o !== "object" || vistos.has(o)) continue
            vistos.add(o)
            for (const f of filhosDe(o)) fila.push(f)
        }
        return Array.from(vistos)
    }
    function todos(item, passa, lista) {
        lista = lista || []
        if (!item) return lista
        if (passa(item)) lista.push(item)
        for (const f of item.children) todos(f, passa, lista)
        return lista
    }
    function aVista(item) {
        for (let i = item; i; i = i.parent)
            if (!i.visible || i.opacity === 0) return false
        return true
    }
    function achar(nome) {
        for (const raiz of [w.Overlay.overlay, w.contentItem]) {
            const l = todos(raiz, i => i.objectName === nome && aVista(i))
            if (l.length) return l[0]
        }
        return null
    }
    function textos(raiz) {
        return todos(raiz || w.Overlay.overlay, i => typeof i.text === "string" && i.text !== "" && aVista(i)).map(i => i.text)
    }
    function le(texto) {
        const f = w.avisosDoAbismo // os avisos ficam fora das telas, na raiz da janela
        return textos(w.Overlay.overlay).concat(textos(w.contentItem), f.vivas().map(c => f.dizer(c).texto)).some(t => t.indexOf(texto) >= 0)
    }
    function conferirAviso(texto, limite, fechou) {
        const pronto = () => (!fechou || abertas().length === 0) && le(texto)
        const inicio = Date.now()
        while (!pronto() && Date.now() - inicio < limite)
            wait(25)
        const a = w.avisosDoAbismo
        verify(pronto(), "aviso " + a.tipo + " ativo=" + a.ativo + ", janelas=" + abertas().length
               + ", na fila=" + JSON.stringify(a.vivas().map(c => a.dizer(c).texto)))
    }
    function botao(texto) {
        for (const raiz of [w.Overlay.overlay, w.contentItem]) {
            const l = todos(raiz, i => i.altura !== undefined && i.tipo !== undefined && i.text === texto && aVista(i))
            if (l.length) return l[l.length - 1]
        }
        return null
    }
    function rolarAte(item) {
        for (let p = item.parent; p; p = p.parent)
            if (p instanceof Flickable && p.contentHeight > p.height + 1)
                p.contentY = Math.max(0, Math.min(p.contentHeight - p.height, item.mapToItem(p.contentItem, 0, 0).y - 20))
    }
    function livre() { return !ServicosDaTela.descartandoCliqueNaLista && !ServicosDaTela.conferindoLinhaDoToque && !ServicosDaTela.descartandoCliqueNoMovimento }
    function clicar(quem) {
        const b = typeof quem === "string" ? achar(quem) || botao(quem) : quem
        verify(b, "não achei o botão " + quem)
        rolarAte(b)
        tryVerify(livre, 3000)
        wait(20)
        mouseClick(b)
        wait(20)
    }
    function escrever(nome, texto) {
        let c = null
        tryVerify(() => { c = achar(nome); return c !== null }, 3000, "não achei o campo " + nome)
        c.entrada.forceActiveFocus()
        c.entrada.selectAll()
        for (const letra of texto) keyClick(letra)
        compare(c.texto, texto)
        return c
    }
    function abertas() { return Array.from(ServicosDaTela.janelinhasAbertas || []) }
    function pilha() { return todos(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined)[0] }
    function telaAtual() { return String(pilha().currentItem) }
    function naTela(nome) { return telaAtual().startsWith(nome) }
    // Onde um segredo aparece: em qualquer propriedade de texto (ou lista de textos) de qualquer objeto do programa.
    function ondeEsta(segredo) {
        const achados = [], soltos = [Api, ServicosDaTela, Tema]
        for (const o of tudo().concat(soltos))
            for (const nome in o) {
                let v
                try { v = o[nome] } catch (e) { continue }
                // Os outros objetos entram pela varredura; aqui, o que é texto, e as listas e os dados guardados.
                if (typeof v === "string" ? v.indexOf(segredo) >= 0
                    : v && typeof v === "object" && !eObjeto(v) && !(v.length > 0 && eObjeto(v[0])) && copia(v).indexOf(segredo) >= 0)
                    achados.push(String(o) + "." + nome)
            }
        return achados
    }
    function eObjeto(v) { return v instanceof QtObject }
    function copia(v) { try { return JSON.stringify(v) || "" } catch (e) { return "" } }
"""

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "Saida017"
    when: windowShown
    width: 200; height: 100
    property var w: null
    property var daLoja: null
    property var previa: null
    readonly property string capturas: "@CAPTURAS@"
    SignalSpy { id: registro; target: Api; signalName: "sessaoEncerrada" }
@AJUDAS@

    // ---- O núcleo de mentira ----
    readonly property string cmdSair: "conta_sair_da_loja"
    readonly property string cmdDeixar: "conta_deixar_de_ser_gerente"
    readonly property string txUltimo: "Você é o último gerente. Antes de sair, escolha quem vai cuidar da loja."
    readonly property string txNinguem: "Para sair, cadastre antes a pessoa que vai cuidar da loja."
    readonly property string txEsperando: "Sua saída está esperando e vale quando a loja tiver outro gerente. Você pode escolher agora quem vai cuidar da loja."
    readonly property string txOutra: "Você tem outra conta de gerente neste cadastro. Ela continua valendo: para deixar de ser gerente de vez, saia também com ela. Se não foi você quem criou essa conta, avise os outros gerentes. A loja pode cadastrar você de novo como operador."
    readonly property string txJaSaiu: "Você já saiu da loja com a sua outra conta de gerente. Com esta, só dá para sair da loja também. Para continuar trabalhando aqui, peça depois a um gerente para cadastrar você de novo."
    function ok(d) { return {ok: true, dados: d} }
    function nao(campo, erro) { return {ok: false, campo: campo, erro: erro} }
    function novaPrevia(muda) {
        return Object.assign({ultimoGerente: false, permissoesParaDeixar: 0, gerentes: [{conta: "cb", nome: "Bia"}], candidatos: [{id: "u3", nome: "Caio", temSenha: true}],
            escolhasRestantes: 3, outraConta: false, esperando: null, texto: "", textoSoSairDaLoja: "", textoOutraConta: "", textoSemEscolha: "", lojaCheia: false,
            textoSemSenha: "Esta pessoa ainda não tem senha. Defina a senha dela em Usuários antes.",
            textoRascunhos: "O que você deixou preenchendo fica guardado. Na maior parte dos casos, um gerente da loja pode recuperar."}, muda || {})
    }
    function pessoa(id, nome, muda) {
        return Object.assign({id: id, nome: nome, nomeNaLista: nome, ativo: true, gerente: false, comissao: "", ultimoAcesso: "", senhaFraca: false, voce: false, saiuDaLoja: false,
            semSenha: false, contasDeGerente: 0, antiga: false}, muda || {})
    }
    function mandou(cmd) { return Sistema.mandados.filter(m => m.cmd === cmd) }
    function ordem(a, b) {
        const l = Sistema.mandados.map(m => m.cmd)
        return l.indexOf(a) >= 0 && l.indexOf(b) >= 0 && l.indexOf(a) < l.indexOf(b)
    }

    function initTestCase() { Tema.oculto = false }
    function init() {
        failOnWarning(/TypeError|ReferenceError/)
        previa = novaPrevia()
        daLoja = {usuario: {id: "u1", nome: "Ana", gerente: true}, loja: "Loja Exemplo", caixa: "Caixa 1", tema: "dely", configurado: true, saidaEsperando: null}
        Sistema.segurar = false
        Sistema.presas = []
        Sistema.mandados = []
        Sistema.nucleo = {
            estado: () => ok(daLoja), menu: ok({todos: []}), avisos_do_dia: ok([]), trabalho_listar: ok({meus: [], deOutroCaixa: [], deUsuariosDesativados: []}),
            lembranca_ler: () => ok({de: daLoja.usuario?.id || "", estado: null}),
            lembranca_guardar: d => ok(d.estado === null ? {apagado:true} : {guardado:true}),
            permissao: () => ok({pode: !!daLoja.usuario && daLoja.usuario.gerente}), entrega_confirmar: ok(null), gerente_encerrar: ok(null),
            usuarios_entrada: ok([{id: "u1", nome: "Ana", gerente: true}, {id: "u2", nome: "Bia", gerente: true}]),
            config_ler: () => ok({loja: "Loja Exemplo", caixa: "Caixa 1", cnpj: "", uf: "", ufs: ["RJ", "SP"], endereco: "", telefone: "", imprimirDireto: false,
                     imprimirLocal: false, crediarioMulta: "", crediarioJuros: "", crediarioCarencia: "", orcamentoValidade: "30", rodapeVenda: "", rodapeOrcamento: "", rodapeOs: "",
                     verLucro: false, versao: "0", pecas: 0, dados: "", dispositivo: "d1", tabelas: [{numero: 1, nome: "Revenda", lucroPadrao: "", lucroServico: ""}]}),
            config_salvar: d => ok(d), computador_salvar: d => ok(d),
            gerente_ler: ok({acoes: [], usuarios: [{id: "u1", nome: "Ana", gerente: true, travado: true}]}), p4_mudancas_restantes: ok({restantes: 12}),
            conta_saida_previa: () => ok(daLoja.usuario && daLoja.usuario.gerente ? previa : null),
            conta_sair_da_loja: () => { daLoja.usuario = null; return ok({outraConta: false, texto: ""}) },
            conta_deixar_de_ser_gerente: () => { daLoja.usuario.gerente = false; return ok({outraConta: false, texto: "Você deixou de ser gerente. Continue como operador."}) },
            vagas_ofertas: ok([]), vagas_passar: d => ok({quantas: d.quantas}), vagas_aceitar: ok({quantas: 5}),
            sair: () => { daLoja.usuario = null; return ok(null) }, trabalho_guardar: ok({id: "t1"}),
            usuarios_listar: ok([pessoa("u1", "Ana", {gerente: true, voce: true, contasDeGerente: 1}), pessoa("u3", "Caio")]), gerentes_que_posso_criar: ok({quantos: 4, motivo: null}),
            sync_ler: ok({ligado: false, enderecos: "", interfaces: "", interfacesIgnoradas: [], pares: [], vpns: [], nomesResolvidos: [], referencias: [],
                          pendencias: 0, atrasadas: 0, quebradas: 0, meuEndereco: "", tarefasComFalha: []}),
            caixas_conhecidos: ok({caixas: [{dispositivo: "d9", nome: "Caixa 2", situacao: "compativel", texto: "Na mesma versão.", naoEnviadas: 0, identidades: [],
                                             avisoSaidas: "Este computador está numa versão antiga. Atualize-o para que as saídas de gerente valham nele também."},
                                            {dispositivo: "d8", nome: "Caixa 3", situacao: "compativel", texto: "Na mesma versão.", naoEnviadas: 0, identidades: [], avisoSaidas: ""}], prazoDias: 7}),
            pendencias_listar: ok([]), conflitos_listar: ok([])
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
        registro.clear()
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
    function tamanho(l, a) { w.width = l; w.height = a; wait(40) }
    function configuracoes() {
        w.abrir("TelaConfiguracoes", {secao: "loja"})
        tryVerify(() => naTela("TelaConfiguracoes") && !pilha().busy, 3000)
        wait(60)
        return pilha().currentItem
    }
    function janelinha() {
        let j = null
        tryVerify(() => { j = abertas().find(p => p.objectName === "janelaDaSaida"); return !!j && j.opened }, 3000, "a janelinha da saída não abriu")
        waitForRendering(j.contentItem)
        return j
    }
    function abrirSaida(tipo) {
        w.pedirSaida(tipo)
        return janelinha()
    }
    function escolherCaio(j) {
        const quem = achar("quemVaiCuidar")
        if (quem.indice < 0) {
            clicar(quem.combo)
            tryVerify(() => abertas().length === 2, 3000)
            const cartoes = todos(w.Overlay.overlay, i => i.text === "Caio" && aVista(i))
            mouseClick(cartoes[cartoes.length - 1])
            tryVerify(() => abertas().length === 1, 3000)
        }
        compare(j.pessoa.nome, "Caio")
        escrever("senhaDeQuemCuida", "caixa-do-caio")
        escrever("senhaNovaDeQuemCuida", "nova-do-caio")
        escrever("senhaNovaDeQuemCuida2", "nova-do-caio")
    }

    // ---- Configurações › Minha conta ----
    function test_minha_conta_fica_logo_abaixo_de_minha_senha() {
        const t = configuracoes(), bloco = achar("minhaConta")
        verify(bloco, "o bloco não aparece para o gerente")
        const senha = achar("cartaoMinhaSenha")
        verify(senha && senha.visible)
        verify(senha.mapToItem(bloco,0,senha.height).y <= 0)
        verify(botao("Deixar de ser gerente") && botao("Sair da loja") && !botao("Escolher agora"))
        clicar("deixarDeSerGerente")
        compare(janelinha().titulo, "Deixar de ser gerente")
        keyClick(Qt.Key_Escape)
        tryVerify(() => abertas().length === 0, 2000)
        clicar("sairDaLoja")
        compare(janelinha().titulo, "Sair da loja")
        verify(naTela("TelaConfiguracoes"))
        compare(t.alterado, false)
    }
    function test_minha_conta_so_para_gerente() {
        daLoja.usuario = {id: "u3", nome: "Caio", gerente: false}
        // Loja liberada para o caixa, sem liberar os controles de gerente.
        Sistema.nucleo.permissao = d => ok({pode: d.acao === "configuracoes"})
        w.atualizarEstado()
        configuracoes()
        verify(!achar("minhaConta"))
        compare(mandou("conta_saida_previa").length, 0, "nem se pergunta ao núcleo")
    }
    function test_minha_conta_com_a_saida_esperando() {
        previa = novaPrevia({esperando: "sair_da_loja", texto: txEsperando, ultimoGerente: true})
        configuracoes()
        compare(achar("notaDaMinhaConta").text, txEsperando)
        verify(!botao("Deixar de ser gerente") && !botao("Sair da loja"))
        clicar("escolherAgora")
        compare(janelinha().tipo, "sair_da_loja")
    }
    // As configurações mudadas não têm rascunho: a pessoa decide antes, e nada some calado.
    function test_mudanca_por_salvar_e_perguntada() {
        const t = configuracoes()
        const campo = todos(t, i => i.rotulo === "Telefone / WhatsApp")[0]
        campo.entrada.forceActiveFocus()
        for (const letra of "2199") keyClick(letra)
        clicar("sairDaLoja")
        tryVerify(() => le("Salvar antes de continuar?"), 2000)
        compare(abertas().filter(p => p.objectName === "janelaDaSaida").length, 0)
        clicar("Salvar")
        janelinha()
        compare(mandou("config_salvar").length, 1)
        compare(mandou("config_salvar")[0].dados.telefone, "2199")
    }

    // ---- A janelinha ----
    // A pessoa escolhida saiu da lista com as senhas dela digitadas, e sobrou outra, que já vem escolhida: as senhas eram da
    // primeira. Só mudando de lugar na lista, ela continua a mesma, e nada se apaga.
    function test_a_escolhida_mudou_sozinha_data() {
        const davi = {id: "u4", nome: "Davi", temSenha: true}, caio = {id: "u3", nome: "Caio", temSenha: true}
        return [{tag: "sumiu e sobrou outra", ficam: [davi], quem: "Davi", senhas: ["", "", ""]},
                {tag: "mudou de lugar", ficam: [davi, caio], quem: "Caio", senhas: ["caixa-do-caio", "nova-do-caio", "nova-do-caio"]}]
    }
    function test_a_escolhida_mudou_sozinha(d) {
        previa = novaPrevia({ultimoGerente: true, texto: txUltimo, gerentes: [], candidatos: [{id: "u3", nome: "Caio", temSenha: true}, {id: "u4", nome: "Davi", temSenha: true}]})
        const j = abrirSaida("sair_da_loja")
        escolherCaio(j)
        clicar("continuarSaida")
        escrever("senhaDeQuemSai", "gerente-1")
        previa = Object.assign({}, previa, {candidatos: d.ficam})
        Sistema.nucleo.conta_sair_da_loja = nao("quemCuida", "Escolha outra pessoa.")
        clicar("confirmarSaida")
        tryVerify(() => j.passo === 0 && achar("senhaDeQuemCuida"), 3000)
        compare(j.pessoa.nome, d.quem)
        compare([achar("senhaDeQuemCuida").texto, achar("senhaNovaDeQuemCuida").texto, achar("senhaNovaDeQuemCuida2").texto], d.senhas, "senhas da escolha anterior")
        compare(ondeEsta("caixa-do-caio").length > 0, d.quem === "Caio", "a senha de uma pessoa com o nome de outra")
    }

    function test_senha_unica_saida() {
        abrirSaida("deixar_de_ser_gerente")
        verify(!achar("senhaDeOperadorNova") && !achar("senhaDeOperadorNova2"))
        escrever("senhaDeQuemSai", "gerente-1")
        clicar("confirmarSaida")
        tryVerify(() => mandou(cmdDeixar).length === 1)
        const d = mandou(cmdDeixar)[0].dados
        compare([d.senha,d.senhaOperador,d.senhaOperador2], ["gerente-1",undefined,undefined])
    }
    function test_copias_anteriores_data() { return ["deixar_de_ser_gerente", "sair_da_loja"].map(t => ({tag:t})) }
    function test_aviso_ao_repassar_data() { return modos.map(m => ({tag: m})) }
    function test_aviso_ao_repassar(d) {
        daLoja.tema = d.tag
        Tema.tema = d.tag
        tamanho(340, 480)
        const j = vistas["sair, com permissoes"]()
        assentar(j.contentItem, 120)
        const miolo = todos(j.contentItem, i => i.conteudoDoMiolo !== undefined)[0]
        const aviso = todos(miolo, i => typeof i.text === "string"
                            && i.text.startsWith("Sua senha ainda pode abrir cópias anteriores.") && aVista(i))[0]
        verify(!!aviso)
        const y = aviso.mapToItem(miolo, 0, 0).y
        verify(y >= -0.5 && y + aviso.height <= miolo.height + 0.5,
               "Aviso fora da área visível ao abrir " + [y, aviso.height, miolo.height])
        verify(comFoco() !== "confirmarSaida")
    }
    function test_copias_anteriores(d) {
        abrirSaida(d.tag)
        verify(le("Sua senha ainda pode abrir cópias anteriores. A mudança protege as próximas cópias em cada caixa que já recebeu o aviso."))
        compare(mandou(cmdDeixar).length, 0)
    }
    function test_deixar_de_ser_gerente() {
        const j = abrirSaida("deixar_de_ser_gerente")
        verify(le("Você continua como caixa com a mesma senha. Ela deixa de autorizar ações de gerente."))
        verify(!le("deixou preenchendo"), "quem continua na loja recupera os próprios rascunhos")
        clicar("confirmarSaida")
        compare(achar("senhaDeQuemSai").erro, "Digite a sua senha de gerente.")
        const aceita = Sistema.nucleo.conta_deixar_de_ser_gerente
        Sistema.nucleo.conta_deixar_de_ser_gerente = nao("senha", "Senha errada.")
        escrever("senhaDeQuemSai", "errada-1")
        clicar("confirmarSaida")
        tryCompare(achar("senhaDeQuemSai"), "erro", "Senha errada.")
        compare(achar("senhaDeQuemSai").texto, "")
        verify(achar("senhaDeQuemSai").entrada.activeFocus)
        verify(j.opened)
        escrever("senhaDeQuemSai", "gerente-1")
        Sistema.nucleo.conta_deixar_de_ser_gerente = aceita
        clicar("confirmarSaida")
        tryVerify(() => naTela("TelaInicio") && !w.estado.usuario.gerente, 3000)
        conferirAviso("Você deixou de ser gerente. Continue como operador.", 2000, false)
        compare(mandou(cmdDeixar).length, 2)
        const d = mandou(cmdDeixar)[1].dados
        compare([d.senha, d.senhaOperador, d.senhaOperador2, d.quemCuida], ["gerente-1", undefined, undefined, undefined])
        compare(new Set(mandou(cmdDeixar).map(m => m.dados.chaveOperacao)).size, 1, "a nova tentativa é a mesma operação")
        verify(!le("A tela mudou"))
    }
    function test_sair_da_loja() {
        abrirSaida("sair_da_loja")
        verify(le("Sua conta deixa de entrar neste e nos outros computadores da loja. Suas vendas e registros ficam guardados."))
        verify(le("O que você deixou preenchendo fica guardado."))
        verify(!achar("deixarPermissoesCom"), "não há permissões para deixar")
        escrever("senhaDeQuemSai", "gerente-1")
        clicar("confirmarSaida")
        tryVerify(() => naTela("TelaEntrar"), 3000)
        compare(mandou(cmdSair).length, 1)
        compare(w.estado.usuario, null)
        tryVerify(() => le("Pronto: você saiu da loja."), 2000)
        verify(!le("A tela mudou"))
        compare(abertas().length, 0)
    }
    function test_ultimo_gerente_escolhe_quem_cuida() {
        previa = novaPrevia({ultimoGerente: true, texto: txUltimo, gerentes: [], candidatos: [{id: "u3", nome: "Caio", temSenha: true}, {id: "u4", nome: "Davi", temSenha: true}]})
        const j = abrirSaida("sair_da_loja")
        verify(le(txUltimo))
        verify(!achar("senhaDeQuemSai") && !achar("confirmarSaida"), "primeiro, quem cuida da loja")
        verify(!achar("senhaDeQuemCuida"), "ninguém vem escolhido")
        clicar("continuarSaida")
        compare(achar("quemVaiCuidar").erro, "Escolha quem vai cuidar da loja.")
        escolherCaio(j)
        escrever("senhaNovaDeQuemCuida2", "outra")
        clicar("continuarSaida")
        compare(achar("senhaNovaDeQuemCuida2").erro, "As duas senhas não são iguais.")
        escrever("senhaNovaDeQuemCuida2", "nova-do-caio")
        clicar("continuarSaida")
        verify(le("Quem vai cuidar da loja: Caio."))
        escrever("senhaDeQuemSai", "gerente-1")
        // A recusa da senha de quem cuida volta ao passo dela, com a pessoa ainda escolhida.
        const aceita = Sistema.nucleo.conta_sair_da_loja
        for (const [campo, onde, ficam] of [["quemCuidaSenha", "senhaDeQuemCuida", ["", "nova-do-caio", "nova-do-caio"]],
                                            ["quemCuidaSenhaNova", "senhaNovaDeQuemCuida", ["caixa-do-caio", "", ""]]]) {
            Sistema.nucleo.conta_sair_da_loja = nao(campo, "Recusa de " + campo)
            clicar("confirmarSaida")
            tryVerify(() => j.passo === 0 && achar(onde), 3000)
            compare(achar(onde).erro, "Recusa de " + campo)
            compare([achar("senhaDeQuemCuida").texto, achar("senhaNovaDeQuemCuida").texto, achar("senhaNovaDeQuemCuida2").texto], ficam)
            compare(j.pessoa.nome, "Caio")
            escolherCaio(j)
            clicar("continuarSaida")
            compare(achar("senhaDeQuemSai").texto, "gerente-1")
        }
        Sistema.nucleo.conta_sair_da_loja = aceita
        clicar("confirmarSaida")
        tryVerify(() => naTela("TelaEntrar"), 3000)
        const d = mandou(cmdSair)[2].dados
        compare(d.quemCuida, {usuario: "u3", senha: "caixa-do-caio", senhaNova: "nova-do-caio", senhaNova2: "nova-do-caio"})
        compare(d.senha, "gerente-1")
    }
    // Outro gerente saiu com a janelinha aberta: a tela conduz para a escolha, e o que já foi digitado continua.
    function test_virou_o_ultimo_gerente_no_meio() {
        const j = abrirSaida("deixar_de_ser_gerente")
        escrever("senhaDeQuemSai", "gerente-1")


        previa = novaPrevia({ultimoGerente: true, texto: txUltimo, gerentes: []})
        const aceita = Sistema.nucleo.conta_deixar_de_ser_gerente
        Sistema.nucleo.conta_deixar_de_ser_gerente = nao("quemCuida", txUltimo)
        clicar("confirmarSaida")
        tryVerify(() => j.passo === 0 && le(txUltimo), 3000)
        compare(achar("quemVaiCuidar").erro, "", "o mesmo texto não aparece duas vezes")
        Sistema.nucleo.conta_deixar_de_ser_gerente = aceita
        escolherCaio(j)
        clicar("continuarSaida")
        compare(achar("senhaDeQuemSai").texto, "gerente-1")
        clicar("confirmarSaida")
        tryVerify(() => naTela("TelaInicio") && !w.estado.usuario.gerente, 3000)
        compare(mandou(cmdDeixar)[1].dados.quemCuida.usuario, "u3")
    }
    function test_sem_quem_escolher_data() {
        const tres = "Esta conta já escolheu 3 vezes quem cuida da loja. Para sair, crie antes outro gerente em Usuários."
        const cheia = "A loja chegou ao limite de contas de gerente e não aceita mais uma. Por isso você não pode sair agora."
        return [{tag: "ninguem", muda: {candidatos: [], texto: txNinguem, textoSemEscolha: txNinguem}, botao: "Cadastrar pessoa", novo: true},
                {tag: "tres vezes", muda: {escolhasRestantes: 0, texto: tres, textoSemEscolha: tres}, botao: "Abrir Usuários", novo: false},
                {tag: "loja cheia", muda: {texto: cheia, textoSemEscolha: cheia, lojaCheia: true}, botao: ""},
                {tag: "esperando e ninguem", muda: {candidatos: [], esperando: "sair_da_loja", texto: txEsperando, textoSemEscolha: txNinguem}, botao: "Cadastrar pessoa", novo: true}]
    }
    function test_sem_quem_escolher(d) {
        previa = novaPrevia(Object.assign({ultimoGerente: true, gerentes: []}, d.muda))
        const j = abrirSaida("sair_da_loja")
        compare(textos().filter(t => t === d.muda.textoSemEscolha).length, 1, "o motivo, uma vez só")
        verify(le(d.muda.texto))
        verify(!achar("quemVaiCuidar") && !achar("continuarSaida") && !achar("senhaDeQuemSai"))
        if (d.botao === "") {
            verify(!achar("irAUsuarios"))
            keyClick(Qt.Key_Escape)
            tryVerify(() => !j.opened, 2000)
            return
        }
        const destino = achar("irAUsuarios")
        verify(destino !== null, "Falta o botão " + d.botao)
        compare(destino.text, d.botao)
        clicar("irAUsuarios")
        tryVerify(() => naTela("TelaUsuarios") && !pilha().busy, 3000)
        compare(abertas().length, 0)
        // Sem pessoa nova a cadastrar, Usuários abre na ficha de quem entrou.
        compare([pilha().currentItem.editando?.id, pilha().currentItem.mostrarFicha], [d.novo ? undefined : "u1", d.novo])
    }
    function test_pessoa_sem_senha_leva_a_ficha_dela() {
        const caio = pessoa("u3", "Caio", {semSenha: true})
        Sistema.nucleo.usuarios_listar = ok([pessoa("u1", "Ana", {gerente: true, voce: true, contasDeGerente: 1}), caio])
        previa = novaPrevia({ultimoGerente: true, texto: txUltimo, gerentes: [], candidatos: [{id: "u3", nome: "Caio", temSenha: false}]})
        abrirSaida("deixar_de_ser_gerente")
        verify(le("Esta pessoa ainda não tem senha. Defina a senha dela em Usuários antes."))
        verify(!achar("senhaDeQuemCuida") && !achar("continuarSaida"))
        clicar("irAUsuarios")
        tryVerify(() => naTela("TelaUsuarios") && !pilha().busy, 3000)
        compare(pilha().currentItem.editando.id, "u3")
        verify(le("Esta pessoa ainda não tem senha. Crie a senha dela aqui embaixo."))
    }
    function test_duas_contas_no_mesmo_cadastro() {
        previa = novaPrevia({outraConta: true, textoOutraConta: txOutra})
        Sistema.nucleo.conta_deixar_de_ser_gerente = ok({outraConta: true, texto: txOutra})
        abrirSaida("deixar_de_ser_gerente")
        verify(le(txOutra), "a pessoa sabe antes de confirmar")
        escrever("senhaDeQuemSai", "gerente-1")


        clicar("confirmarSaida")
        conferirAviso(txOutra, 3000, true)
        ficaAteOClique(txOutra)
    }
    // Os recados da entrada são pílulas do abismo.
    function pilula(texto) {
        let raiz = w.contentItem
        while (raiz.parent) raiz = raiz.parent
        return todos(raiz, i => i.objectName === "pilulaDoAviso" && !i.saindo && i.texto === texto)[0] || null
    }
    function clicarNaPilula(texto, rotulo) {
        tryVerify(() => pilula(texto) !== null, 2000, "não está no abismo: " + texto)
        passar(700)
        const p = pilula(texto), b = rotulo ? todos(p, i => i.text === rotulo && i.clicked !== undefined && i.visible)[0] : p
        verify(b, "a pílula não tem o botão " + rotulo)
        mouseClick(b, rotulo ? b.width / 2 : 40, b.height / 2)
        tryVerify(() => pilula(texto) === null, 2000)
    }
    // O recado comprido, com o alerta de segurança, não passa sozinho; quem saiu da loja também o lê, na entrada.
    function ficaAteOClique(texto) {
        const f = w.avisosDoAbismo
        verify(f.vivas().some(c => f.dizer(c).texto === texto), "não está no abismo: " + texto)
        f.andar(600000, f.vivas())
        verify(f.vivas().some(c => f.dizer(c).texto === texto), "PASSOU_SOZINHO " + texto)
    }
    function test_sair_da_loja_com_outra_conta() {
        previa = novaPrevia({outraConta: true, textoOutraConta: txOutra})
        Sistema.nucleo.conta_sair_da_loja = () => { daLoja.usuario = null; return ok({outraConta: true, texto: txOutra}) }
        abrirSaida("sair_da_loja")
        escrever("senhaDeQuemSai", "gerente-1")
        clicar("confirmarSaida")
        tryVerify(() => naTela("TelaEntrar"), 3000)
        conferirAviso(txOutra, 3000, true)
        ficaAteOClique(txOutra)
    }
    // Já saiu da loja com a outra conta: continuar como operador não é possível, e a tela leva ao que é.
    function test_ja_saiu_com_a_outra_conta() {
        previa = novaPrevia({textoSoSairDaLoja: txJaSaiu})
        const j = abrirSaida("deixar_de_ser_gerente")
        verify(le(txJaSaiu))
        verify(!achar("senhaDeOperadorNova") && !achar("senhaDeQuemSai"))
        clicar("preferirSairDaLoja")
        compare([j.titulo, j.opened], ["Sair da loja", true])
        escrever("senhaDeQuemSai", "gerente-1")
        clicar("confirmarSaida")
        tryVerify(() => naTela("TelaEntrar"), 3000)
        compare([mandou(cmdDeixar).length, mandou(cmdSair).length], [0, 1])
    }
    function test_deixar_as_permissoes() {
        previa = novaPrevia({permissoesParaDeixar: 5})
        const j = abrirSaida("sair_da_loja")
        verify(le("Antes de sair, você pode deixar para outro gerente as permissões de criar gerentes que você ainda tem."))
        const com = achar("deixarPermissoesCom")
        compare([com.rotulo, com.indice, com.modelo], ["Deixar 5 permissões com", 0, ["Ninguém", "Bia"]])
        com.indice = 1
        // Uma gravação só: a recusa não deixa nada pela metade, a escolha continua, e a nova tentativa manda tudo de novo.
        const aceita = Sistema.nucleo.conta_sair_da_loja
        Sistema.nucleo.conta_sair_da_loja = nao(null, "Outra mudança chegou agora. Tente de novo.")
        escrever("senhaDeQuemSai", "gerente-1")
        clicar("confirmarSaida")
        tryVerify(() => achar("erroDaSaida"), 3000)
        compare(achar("erroDaSaida").text, "Outra mudança chegou agora. Tente de novo.")
        compare([achar("deixarPermissoesCom").indice, achar("senhaDeQuemSai").texto, j.feitoNela], [1, "gerente-1", false])
        Sistema.nucleo.conta_sair_da_loja = aceita
        clicar("confirmarSaida")
        tryVerify(() => naTela("TelaEntrar"), 3000)
        const idas = mandou(cmdSair).map(m => m.dados)
        compare(idas.map(d => d.deixar), [{para: "cb", quantas: 5}, {para: "cb", quantas: 5}])
        compare(idas[0].chaveOperacao, idas[1].chaveOperacao, "é a mesma operação")
        compare(mandou("vagas_passar").length, 0, "nada fora da saída")
    }
    // Quem ia ficar com elas, ou quantas são, mudou com a janelinha aberta: a tela lê de novo, e a pessoa confere antes.
    function test_deixar_as_permissoes_mudou_no_meio_data() {
        return [{tag: "são menos", campo: "quantas", muda: {permissoesParaDeixar: 2}, fica: 1, rotulo: "Deixar 2 permissões com"},
                {tag: "a Bia saiu", campo: "para", muda: {permissoesParaDeixar: 5, gerentes: [{conta: "cd", nome: "Davi"}]}, fica: 0, rotulo: "Deixar 5 permissões com"},
                {tag: "a Bia mudou de lugar", campo: "para", muda: {permissoesParaDeixar: 5, gerentes: [{conta: "cd", nome: "Davi"}, {conta: "cb", nome: "Bia"}]}, fica: 2,
                 rotulo: "Deixar 5 permissões com"},
                {tag: "não há mais", campo: "quantas", muda: {permissoesParaDeixar: 0}}]
    }
    function test_deixar_as_permissoes_mudou_no_meio(d) {
        previa = novaPrevia({permissoesParaDeixar: 5})
        const j = abrirSaida("sair_da_loja")
        achar("deixarPermissoesCom").indice = 1
        escrever("senhaDeQuemSai", "gerente-1")
        Sistema.nucleo.conta_sair_da_loja = nao(d.campo, "Confira as permissões.")
        previa = novaPrevia(d.muda)
        clicar("confirmarSaida")
        tryVerify(() => le("Confira as permissões."), 3000)
        const com = achar("deixarPermissoesCom")
        compare(com ? [com.rotulo, com.indice, com.erro] : null, d.rotulo ? [d.rotulo, d.fica, "Confira as permissões."] : null)
        compare([j.opened, mandou(cmdSair).length, achar("senhaDeQuemSai").texto], [true, 1, "gerente-1"])
    }
    function test_ficar_com_as_permissoes_nao_passa_nada() {
        previa = novaPrevia({permissoesParaDeixar: 1})
        abrirSaida("sair_da_loja")
        compare(achar("deixarPermissoesCom").rotulo, "Deixar 1 permissão com")
        escrever("senhaDeQuemSai", "gerente-1")
        clicar("confirmarSaida")
        tryVerify(() => naTela("TelaEntrar"), 3000)
        compare([mandou("vagas_passar").length, mandou(cmdSair)[0].dados.deixar], [0, undefined])
    }

    // ---- Um pedido só, e a espera à vista ----
    function test_um_pedido_so_data() {
        return [{tag: "toque duplo", como: b => mouseDoubleClickSequence(b)}, {tag: "Enter repetido", como: () => { for (let i = 0; i < 4; ++i) keyClick(Qt.Key_Return) }},
                {tag: "o clique e o Enter", como: b => { mouseClick(b); keyClick(Qt.Key_Return); keyClick(Qt.Key_Enter) }}]
    }
    function test_um_pedido_so(d) {
        const j = abrirSaida("sair_da_loja")
        const campo = escrever("senhaDeQuemSai", "gerente-1"), b = achar("confirmarSaida")
        tryVerify(livre, 2000)
        Sistema.segurar = true
        d.como(b)
        compare(mandou(cmdSair).length, 1)
        tryVerify(() => achar("esperaDaSaida"), 1000, "a espera não está à vista")
        verify(le("Conferindo a senha…"))
        verify(!achar("confirmarSaida") && !campo.enabled, "não dá para mandar outro")
        // A espera é de poucos segundos, e fechar não desfaria o pedido: a seta e o Esc esperam com a pessoa.
        for (const sair of ["Esc", "seta"]) {
            voltar(sair)
            wait(60)
            verify(j.opened, sair)
        }
        Sistema.soltar()
        tryVerify(() => naTela("TelaEntrar"), 3000)
        compare(mandou(cmdSair).length, 1)
    }
    function voltar(como) {
        if (como === "Esc") {
            keyClick(Qt.Key_Escape)
            return
        }
        const setas = todos(w.Overlay.overlay, i => i.objectName === "setaDeRetorno" && aVista(i))
        mouseClick(setas[setas.length - 1])
    }
    function test_esc_igual_a_seta_data() { return [{tag: "Esc"}, {tag: "seta"}] }
    function test_esc_igual_a_seta(d) {
        previa = novaPrevia({ultimoGerente: true, texto: txUltimo, gerentes: []})
        const j = abrirSaida("sair_da_loja")
        escolherCaio(j)
        clicar("continuarSaida")
        compare(j.passo, 1)
        voltar(d.tag)
        compare([j.opened, j.passo, achar("senhaDeQuemCuida").texto], [true, 0, "caixa-do-caio"], "volta um passo, com o que estava")
        voltar(d.tag)
        tryVerify(() => !j.opened && abertas().length === 0, 2000)
        compare([mandou(cmdSair).length, naTela("TelaInicio")], [0, true])
    }

    // ---- Nada se perde ----
    function prova(escrito) {
        w.abrir("TelaDeProva", {escrito: escrito})
        tryVerify(() => naTela("TelaDeProva") && !pilha().busy, 3000)
        return pilha().currentItem
    }
    function test_guarda_antes_de_pedir_a_saida_data() { return [{tag: cmdSair, tipo: "sair_da_loja"}, {tag: cmdDeixar, tipo: "deixar_de_ser_gerente"}] }
    function test_guarda_antes_de_pedir_a_saida(d) {
        prova("Farol dianteiro direito")
        abrirSaida(d.tipo)
        escrever("senhaDeQuemSai", "gerente-1")
        if (d.tag === cmdDeixar) {


        }
        clicar("confirmarSaida")
        tryVerify(() => !naTela("TelaDeProva"), 3000)
        compare(mandou("trabalho_guardar")[0].dados.estado, "Farol dianteiro direito")
        verify(ordem("trabalho_guardar", d.tag), "GUARDOU_DEPOIS")
    }
    function test_nao_guardou_pergunta_antes() {
        prova("Farol")
        Sistema.nucleo.trabalho_guardar = nao(null, "O disco está cheio.")
        const j = abrirSaida("sair_da_loja")
        escrever("senhaDeQuemSai", "gerente-1")
        clicar("confirmarSaida")
        tryVerify(() => le("Alterações não guardadas"), 2000)
        compare(mandou(cmdSair).length, 0, "nada foi pedido sem a pessoa saber")
        keyClick(Qt.Key_Escape)
        tryVerify(() => abertas().length === 1, 2000)
        compare([j.opened, achar("senhaDeQuemSai").texto], [true, "gerente-1"])
        clicar("confirmarSaida")
        tryVerify(() => le("Alterações não guardadas"), 2000)
        clicar("Sair sem guardar")
        tryVerify(() => naTela("TelaEntrar"), 3000)
        compare(mandou(cmdSair).length, 1)
    }
    // A sessão que acaba sozinha (a saída que esperava valeu, por outro computador): o último toque é guardado antes de a
    // tela sair.
    function test_sessao_que_acaba_guarda_o_ultimo_toque_data() {
        return [{tag: "guardou", guarda: ok({id: "t1"}), parte: false}, {tag: "nao guardou", guarda: nao(null, "O disco está cheio."), parte: true}]
    }
    function test_sessao_que_acaba_guarda_o_ultimo_toque(d) {
        const t = prova("Farol")
        t.escrito = "Farol dianteiro direito"
        Sistema.nucleo.trabalho_guardar = d.guarda
        Sistema.mandados = []
        daLoja.usuario = null
        Sistema.nucleo.menu = nao("sessao", "Sua saída valeu: a loja já tem outro gerente.")
        Api.chamar("menu")
        tryVerify(() => naTela("TelaEntrar"), 3000)
        compare(mandou("trabalho_guardar").map(m => m.dados.estado), ["Farol dianteiro direito"], "PERDEU o último toque")
        verify(ordem("trabalho_guardar", "usuarios_entrada"), "guardou depois de trocar a tela")
        tryVerify(() => le("Sua saída valeu: a loja já tem outro gerente."), 2000)
        compare(le("Parte do que estava sendo preenchido não pôde ser guardada."), d.parte)
    }

    // ---- As senhas somem ----
    readonly property var segredos: ["zebra-1", "zebra-2", "zebra-3", "zebra-4"]
    function preencherTudo(j) {
        escrever("senhaDeQuemCuida", segredos[0])
        escrever("senhaNovaDeQuemCuida", segredos[1])
        escrever("senhaNovaDeQuemCuida2", segredos[1])
        clicar("continuarSaida")
        escrever("senhaDeQuemSai", segredos[2])


        verify(ondeEsta(segredos[2]).length > 0, "a varredura não acha nem a senha que está no campo")
    }
    function test_as_senhas_somem_data() {
        return [{tag: "seta"}, {tag: "Esc"}, {tag: "deu certo"}, {tag: "a tela troca"}, {tag: "a sessao acaba"}, {tag: "a tela troca no meio do pedido"}]
    }
    function test_as_senhas_somem(d) {
        previa = novaPrevia({ultimoGerente: true, texto: txUltimo, gerentes: []})
        const j = abrirSaida("deixar_de_ser_gerente")
        preencherTudo(j)
        if (d.tag === "seta" || d.tag === "Esc") {
            voltar(d.tag)
            voltar(d.tag)
        } else if (d.tag === "deu certo") {
            clicar("confirmarSaida")
        } else if (d.tag === "a tela troca") {
            verify(w.trocarPara("TelaInicio"))
        } else if (d.tag === "a sessao acaba") {
            Sistema.nucleo.conta_deixar_de_ser_gerente = nao("sessao", "Entre de novo.")
            clicar("confirmarSaida")
        } else {
            Sistema.segurar = true
            clicar("confirmarSaida")
            compare(mandou(cmdDeixar).length, 1)
            verify(w.trocarPara("TelaInicio"))
            tryVerify(() => !j.opened, 2000)
            // Com o vão aberto, a espera é desenhada na raiz da janela, por cima dele.
            tryVerify(() => le("Conferindo a senha…") || textos(w.telaPartida.raiz).some(x => x.startsWith("Conferindo a senha…")), 2000, "o Rustinho continua ocupado, e a espera passa a ser a da janela")
            Sistema.soltar()
        }
        tryVerify(() => !j.opened && abertas().length === 0, 3000)
        passar(200)
        for (const s of segredos)
            compare(ondeEsta(s), [], "SOBROU a senha")
        if (d.tag === "a tela troca no meio do pedido")
            tryVerify(() => naTela("TelaInicio") && !w.estado.usuario.gerente, 3000)
        // Aberta de novo, começa vazia.
        if (!w.estado.usuario || !w.estado.usuario.gerente)
            return
        const outra = abrirSaida("deixar_de_ser_gerente")
        compare([achar("senhaDeQuemCuida").texto, achar("senhaNovaDeQuemCuida").texto, outra.passo], ["", "", 0])
    }
    function test_outra_pessoa_comeca_com_os_campos_vazios() {
        previa = novaPrevia({ultimoGerente: true, texto: txUltimo, gerentes: [], candidatos: [{id: "u3", nome: "Caio", temSenha: true}, {id: "u4", nome: "Davi", temSenha: true}]})
        const j = abrirSaida("sair_da_loja")
        escolherCaio(j)
        const quem = achar("quemVaiCuidar")
        quem.combo.forceActiveFocus()
        keyClick(Qt.Key_Space)
        tryVerify(() => abertas().length === 2, 2000)
        const davi = todos(w.Overlay.overlay, i => i.text === "Davi" && aVista(i))
        mouseClick(davi[davi.length - 1])
        tryVerify(() => abertas().length === 1 && j.pessoa.nome === "Davi", 2000)
        compare([achar("senhaDeQuemCuida").texto, achar("senhaNovaDeQuemCuida").texto, achar("senhaNovaDeQuemCuida2").texto], ["", "", ""])
    }

    // ---- Os recados da entrada ----
    function entrar(resposta) {
        daLoja.usuario = null
        w.atualizarEstado()
        verify(w.trocarPara("TelaEntrar"))
        const quem = {id: "u1", nome: "Ana", gerente: resposta.gerente !== false}
        Sistema.nucleo.entrar = () => { daLoja.usuario = quem; return ok(Object.assign({}, daLoja, resposta)) }
        const t = pilha().currentItem
        t.escolher(0)
        const senha = todos(t, i => i.senha === true && i.entrada !== undefined)[0]
        senha.texto = "gerente-1"
        Sistema.mandados = []
        t.entrar()
        tryVerify(() => naTela("TelaInicio"), 3000)
        wait(60)
    }
    function test_a_saida_valeu() {
        entrar({gerente: false, saidaValeu: "Sua saída valeu: a loja já tem outro gerente. Agora você entra como operador."})
        tryVerify(() => le("Sua saída valeu: a loja já tem outro gerente. Agora você entra como operador."), 2000)
        compare(mandou("vagas_ofertas").length, 0, "as permissões são só de gerente")
        const texto = "Sua saída valeu: a loja já tem outro gerente. Agora você entra como operador."
        compare(abertas().length, 0, "RECADO_FORA_DO_ABISMO")
        ficaAteOClique(texto)
        clicarNaPilula(texto)
    }
    function test_a_saida_esperando_e_depois() {
        previa = novaPrevia({esperando: "deixar_de_ser_gerente", texto: txEsperando, ultimoGerente: true, gerentes: []})
        entrar({saidaEsperando: txEsperando})
        tryVerify(() => le(txEsperando), 2000)
        ficaAteOClique(txEsperando)
        clicarNaPilula(txEsperando, "Depois")
        passar(200)
        compare([abertas().length, mandou("conta_saida_previa").length], [0, 0])
    }
    function test_a_saida_esperando_e_escolher_agora() {
        previa = novaPrevia({esperando: "deixar_de_ser_gerente", texto: txEsperando, ultimoGerente: true, gerentes: []})
        entrar({saidaEsperando: txEsperando})
        tryVerify(() => le(txEsperando), 2000)
        clicarNaPilula(txEsperando, "Escolher agora")
        const j = janelinha()
        compare([j.tipo, j.passo], ["deixar_de_ser_gerente", 0])
        escolherCaio(j)
        clicar("continuarSaida")
        escrever("senhaDeQuemSai", "gerente-1")


        clicar("confirmarSaida")
        tryVerify(() => mandou(cmdDeixar).length === 1 && naTela("TelaInicio") && abertas().length === 0, 3000)
    }
    readonly property var duasOfertas: [{de: "cb", nome: "Bia", quantas: 5}, {de: "cc", nome: "Caio", quantas: 1}]
    function ofertas() {
        let j = null
        tryVerify(() => { j = abertas().find(p => p.objectName === "janelaOfertas"); return !!j && j.opened }, 3000, "as permissões não apareceram")
        return j
    }
    function test_os_recados_e_as_permissoes() {
        Sistema.nucleo.vagas_ofertas = ok(duasOfertas)
        entrar({saidaEsperando: txEsperando, codigoNaoValeu: "O código novo não valeu. Use o de antes."})
        tryVerify(() => pilula(txEsperando) && pilula("O código novo não valeu. Use o de antes."), 2000)
        ofertas()
        compare(abertas().length, 1)
        compare(achar("textoDaOferta").text, "Bia quer deixar para você 5 permissões de criar gerentes.")
    }
    function test_agora_nao_nao_gasta_nada_data() { return [{tag: "Agora não"}, {tag: "Esc"}, {tag: "seta"}] }
    function test_agora_nao_nao_gasta_nada(d) {
        Sistema.nucleo.vagas_ofertas = ok(duasOfertas)
        entrar({})
        const j = ofertas()
        verify(!achar("senhaDeQuemAceita"), "a senha só para quem aceita")
        if (d.tag === "Agora não") {
            clicar("agoraNao")
            compare(achar("textoDaOferta").text, "Caio quer deixar para você 1 permissão de criar gerentes.")
            clicar("agoraNao")
        } else {
            voltar(d.tag)
        }
        tryVerify(() => !j.opened, 2000)
        compare(mandou("vagas_aceitar").length, 0)
    }
    function test_aceitar_as_permissoes() {
        Sistema.nucleo.vagas_ofertas = ok([duasOfertas[0]])
        entrar({})
        const j = ofertas()
        clicar("aceitarOferta")
        compare(mandou("vagas_aceitar").length, 0, "sem a senha, nada")
        const senha = achar("senhaDeQuemAceita")
        verify(senha.entrada.activeFocus)
        keyClick(Qt.Key_Return)
        compare(senha.erro, "Digite a sua senha de gerente.")
        Sistema.nucleo.vagas_aceitar = nao("senha", "Senha errada.")
        escrever("senhaDeQuemAceita", "zebra-9")
        keyClick(Qt.Key_Return)
        tryCompare(senha, "erro", "Senha errada.")
        compare([senha.texto, j.opened], ["", true])
        Sistema.nucleo.vagas_aceitar = ok({quantas: 5})
        escrever("senhaDeQuemAceita", "zebra-9")
        Sistema.segurar = true
        mouseDoubleClickSequence(achar("aceitarOferta"))
        keyClick(Qt.Key_Return)
        compare(mandou("vagas_aceitar").length, 2, "o toque duplo manda um só")
        verify(achar("esperaDaOferta"))
        voltar("Esc")
        verify(j.opened)
        Sistema.soltar()
        tryVerify(() => !j.opened, 3000)
        compare(mandou("vagas_aceitar")[1].dados.de, "cb")
        tryVerify(() => le("Pronto: você recebeu 5 permissões de criar gerentes."), 2000)
        compare(ondeEsta("zebra-9"), [])
    }
    // Um recado que ainda não apareceu não vai para a próxima pessoa.
    function test_o_recado_e_de_quem_entrou() {
        Sistema.nucleo.vagas_ofertas = ok(duasOfertas)
        entrar({saidaEsperando: txEsperando})
        tryVerify(() => le(txEsperando), 2000)
        w.trocarUsuario(true)
        tryVerify(() => naTela("TelaEntrar"), 2000)
        passar(200)
        compare(abertas().length, 0)
        verify(!le("quer deixar para você"))
        verify(!le(txEsperando), "o recado ficou para a próxima pessoa")
    }

    // ---- Usuários ----
    function usuarios(lista) {
        Sistema.nucleo.usuarios_listar = ok(lista)
        w.abrir("TelaUsuarios")
        tryVerify(() => naTela("TelaUsuarios") && !pilha().busy, 3000)
        wait(60)
        return pilha().currentItem
    }
    function test_lista_de_usuarios() {
        const lista = [pessoa("u1", "Ana", {gerente: true, voce: true, contasDeGerente: 1}),
                       pessoa("u2", "Bia", {ativo: false, saiuDaLoja: true, nomeNaLista: "Bia (saiu)"}), pessoa("u3", "Caio", {semSenha: true}), pessoa("u4", "Davi", {ativo: false})]
        const t = usuarios(lista)
        for (const nome of ["Ana  (você)", "Bia (saiu)", "Caio", "Davi  · desativado"])
            compare(textos(t).filter(x => x === nome).length, 1, nome)
        verify(le("nunca entrou  ·  ainda sem senha"))
        compare(textos(t).filter(x => x.indexOf("ainda sem senha") >= 0).length, 1)
        // Quem saiu volta com um cadastro novo: a ficha diz, e não oferece o que o núcleo recusa.
        t.editar(lista[1])
        wait(40)
        verify(le("Esta pessoa saiu da loja. Para ela voltar, crie um usuário novo."))
        verify(!achar("usuarioAtivo") && !achar("virarGerente") && !achar("repitaASenha"))
        t.editar(lista[2])
        wait(40)
        verify(!achar("notaSaiuDaLoja") && achar("usuarioAtivo") && achar("virarGerente") && achar("repitaASenha") && achar("notaSemSenha"))
        t.editar(lista[0])
        wait(40)
        compare(achar("notaGerenteTravado").text, "Para deixar de ser gerente ou sair da loja, use 'Minha conta' em Configurações, na aba Loja.")
    }
    function promoverCaio(t) {
        t.editar(pessoa("u3", "Caio"))
        achar("virarGerente").checked = true
        wait(40)
        const senhas = todos(t, i => i.senha === true && i.entrada !== undefined && aVista(i))
        senhas.forEach(c => c.texto = "nova-do-caio")
    }
    function test_criar_e_sair_data() { return [{tag: "deixou de ser gerente", fica: true}, {tag: "saiu da loja", fica: false}] }
    function test_criar_e_sair(d) {
        daLoja.saidaEsperando = txEsperando
        w.atualizarEstado()
        const t = usuarios([pessoa("u1", "Ana", {gerente: true, voce: true, contasDeGerente: 1}), pessoa("u3", "Caio")])
        promoverCaio(t)
        Sistema.nucleo.usuario_salvar = () => {
            daLoja.saidaEsperando = null
            daLoja.usuario = d.fica ? {id: "u1", nome: "Ana", gerente: false} : null
            Sistema.nucleo.usuarios_listar = d.fica ? nao("gerente", "Só o gerente pode.") : nao("sessao", "Sua saída valeu: a loja já tem outro gerente.")
            return ok({id: "u3", gerente: true})
        }
        clicar("Salvar")
        tryVerify(() => le("Sua saída vai valer quando este gerente for criado."), 2000)
        compare(mandou("usuario_salvar").length, 0)
        clicar("Cancelar")
        tryVerify(() => abertas().length === 0, 2000)
        compare([mandou("usuario_salvar").length, achar("virarGerente").checked, achar("repitaASenha").texto], [0, true, "nova-do-caio"], "o preenchimento continua")
        clicar("Salvar")
        tryVerify(() => le("Sua saída vai valer quando este gerente for criado."), 2000)
        clicar("Criar e sair")
        tryVerify(() => naTela(d.fica ? "TelaInicio" : "TelaEntrar"), 3000)
        compare(mandou("usuario_salvar").length, 1)
    }
    function test_sem_saida_esperando_cria_sem_perguntar() {
        const t = usuarios([pessoa("u1", "Ana", {gerente: true, voce: true, contasDeGerente: 1}), pessoa("u3", "Caio")])
        promoverCaio(t)
        Sistema.nucleo.usuario_salvar = ok({id: "u3", gerente: true})
        clicar("Salvar")
        tryVerify(() => mandou("usuario_salvar").length === 1, 2000)
        verify(naTela("TelaUsuarios"))
    }

    // ---- Caixas: o aviso das saídas ----
    function test_o_caixa_antigo_avisa() {
        const t = configuracoes()
        t.escolherSecao("caixas")
        let abrir = null
        tryVerify(() => { abrir = todos(t, i => i.text === "Versão dos caixas" && i.clicked !== undefined && aVista(i))[0]; return !!abrir }, 3000, "não há como abrir a versão dos caixas")
        clicar(abrir)
        tryVerify(() => le("Na mesma versão."), 3000)
        compare(textos(t).filter(x => x === "Este computador está numa versão antiga. Atualize-o para que as saídas de gerente valham nele também.").length, 1, "só no caixa que precisa")
    }

    // ---- A aparência ----
    // Cada janelinha, como se chega nela.
    readonly property var vistas: ({
        "deixar de ser gerente": () => abrirSaida("deixar_de_ser_gerente"),
        "deixar, com outra conta": () => { previa = novaPrevia({outraConta: true, textoOutraConta: txOutra}); return abrirSaida("deixar_de_ser_gerente") },
        "sair da loja": () => abrirSaida("sair_da_loja"),
        "sair, com permissoes": () => { previa = novaPrevia({permissoesParaDeixar: 5}); return abrirSaida("sair_da_loja") },
        "quem vai cuidar": () => { previa = novaPrevia({ultimoGerente: true, texto: txUltimo, gerentes: []}); return abrirSaida("sair_da_loja") },
        "ninguem para cuidar": () => { previa = novaPrevia({ultimoGerente: true, texto: txNinguem, textoSemEscolha: txNinguem, candidatos: [], gerentes: []}); return abrirSaida("sair_da_loja") },
        "pessoa sem senha": () => { previa = novaPrevia({ultimoGerente: true, texto: txUltimo, gerentes: [], candidatos: [{id: "u3", nome: "Caio", temSenha: false}]}); return abrirSaida("sair_da_loja") },
        "senha recusada": () => {
            Sistema.nucleo.conta_sair_da_loja = nao("senha", "Senha errada. Depois de 5 erros seguidos, é preciso esperar um pouco.")
            const j = abrirSaida("sair_da_loja")
            escrever("senhaDeQuemSai", "gerente-1")
            clicar("confirmarSaida")
            tryVerify(() => achar("senhaDeQuemSai") && achar("senhaDeQuemSai").erro !== "", 3000)
            return j
        },
        "conferindo a senha": () => {
            const j = abrirSaida("sair_da_loja")
            escrever("senhaDeQuemSai", "gerente-1")
            Sistema.segurar = true
            clicar("confirmarSaida")
            return j
        },
        "permissoes para voce": () => { Sistema.nucleo.vagas_ofertas = ok([duasOfertas[0]]); entrar({}); return ofertas() },
        "aceitar permissoes": () => { Sistema.nucleo.vagas_ofertas = ok([duasOfertas[0]]); entrar({}); const j = ofertas(); clicar("aceitarOferta"); return j },
        // Os recados da entrada são pílulas (test_recados_inteiros_na_pilula); a janelinha deles é a reserva.
        "saida esperando": () => { w.abismoLigado = false; entrar({saidaEsperando: txEsperando}); tryVerify(() => abertas().length === 1, 2000); return abertas()[0] },
        "saida valeu": () => {
            w.abismoLigado = false
            entrar({gerente: false, saidaValeu: "Sua saída valeu: a loja já tem outro gerente. Agora você entra como operador."})
            tryVerify(() => abertas().length === 1, 2000)
            return abertas()[0]
        }
    })
    // O que está cortado, encostado ou por cima de outra coisa dentro da janelinha.
    function defeitos(j) {
        const achados = [], fundo = todos(w.Overlay.overlay, i => i.objectName === "fundoDaJanelinha" && aVista(i)).pop()
        const caixa = i => { const p = i.mapToItem(fundo, 0, 0); return {x: p.x, y: p.y, l: i.width, a: i.height} }
        const escritos = todos(j.contentItem.parent, i => typeof i.text === "string" && i.text !== "" && i.contentHeight !== undefined && i.lineCount !== undefined && aVista(i) && !dentroDeCampo(i))
        for (const t of escritos) {
            const c = caixa(t)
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
    function test_nada_cortado_data() {
        const l = []
        for (const v in vistas)
            for (const m of modos)
                // Na larga sobra lugar em todos os temas: um basta, e os outros só para as imagens.
                for (const t of m === "dely" || capturas !== "" ? [[340, 480], [1366, 768]] : [[340, 480]])
                    l.push({tag: v + ", " + m + ", " + t[0], vista: v, modo: m, tamanho: t})
        return l
    }
    function test_nada_cortado(d) {
        daLoja.tema = d.modo
        Tema.tema = d.modo
        tamanho(d.tamanho[0], d.tamanho[1])
        const j = vistas[d.vista]()
        compare(Tema.tema, d.modo)
        assentar(j.contentItem, 80)
        compare(defeitos(j), [])
        if (capturas !== "") {
            passar(260)
            const nome = d.vista.replace(/[^a-z]+/g, "-") + "_" + d.modo + "_" + d.tamanho[0] + ".png"
            const foto = grabImage(w.contentItem)
            foto.save(capturas + "/" + nome)
        }
        // Com a letra quase meio tamanho maior (outro sistema, outra letra), o miolo rola e nada se corta.
        for (const t of todos(j.contentItem, i => typeof i.text === "string" && i.font !== undefined && i.lineCount !== undefined && !dentroDeCampo(i)))
            t.font.pixelSize = Math.round(t.font.pixelSize * 1.4)
        assentar(j.contentItem, 80)
        compare(defeitos(j), [], "com a letra maior")
    }
    // O recado mais comprido, com os dois botões, inteiro na pílula: na janela estreita e na larga, com a letra maior também.
    function test_recados_inteiros_na_pilula_data() { return [{tag: "340", l: 340, a: 480}, {tag: "1366", l: 1366, a: 768}] }
    function test_recados_inteiros_na_pilula(d) {
        tamanho(d.l, d.a)
        entrar({saidaEsperando: txEsperando})
        tryVerify(() => pilula(txEsperando) !== null, 2000)
        passar(700)
        for (const vezes of [1, 1.4]) {
            const p = pilula(txEsperando), letras = todos(p, i => typeof i.text === "string" && i.lineCount !== undefined && aVista(i))
            for (const i of letras)
                i.font.pixelSize = Math.round(i.font.pixelSize * vezes)
            assentar(p, 80)
            verify(letras.some(i => i.text === txEsperando), "FRASE_CORTADA")
            for (const i of letras)
                verify(!i.truncated && i.contentWidth <= i.width + 1 && i.contentHeight <= i.height + 1, "CORTADO: " + i.text + " x" + vezes)
            const x = p.mapToItem(w.contentItem, 0, 0).x
            verify(x >= 0 && x + p.width <= d.l + 0.5, "FORA_DA_JANELA")
            for (const nome of ["Escolher agora", "Depois"])
                verify(todos(p, i => i.text === nome && i.clicked !== undefined && aVista(i)).length === 1, "falta o botão " + nome)
        }
    }
    // O bloco e a lista de Usuários, na tela estreita e na larga.
    function test_minha_conta_na_tela_data() { return test_nada_cortado_data().filter(d => d.vista === "sair da loja") }
    function test_minha_conta_na_tela(d) {
        daLoja.tema = d.modo
        Tema.tema = d.modo
        tamanho(d.tamanho[0], d.tamanho[1])
        const t = configuracoes(), bloco = achar("minhaConta")
        rolarAte(bloco)
        assentar(bloco, 80)
        verify(bloco.mapToItem(t, 0, 0).y >= 0, "o título do bloco fica à vista")
        for (const x of todos(bloco, i => typeof i.text === "string" && i.lineCount !== undefined && aVista(i)))
            verify(!x.truncated && x.contentWidth <= x.width + 1 && x.mapToItem(t, 0, 0).x + x.contentWidth <= t.width, "CORTADO: " + x.text)
        for (const b of [achar("deixarDeSerGerente"), achar("sairDaLoja")])
            verify(b.mapToItem(bloco, 0, 0).x + b.width <= bloco.width && b.mapToItem(bloco, 0, 0).y + b.height <= bloco.height, "BOTAO_FORA: " + b.text)
        if (capturas !== "") {
            rolarAte(achar("sairDaLoja"))
            passar(200)
            grabImage(w.contentItem).save(capturas + "/minha-conta_" + d.modo + "_" + d.tamanho[0] + ".png")
        }
    }

    // ---- O teclado ----
    // O Tab passa por tudo o que se usa, em ordem, e o que tem o foco fica à vista. O botão que faz sair nunca nasce com o
    // foco.
    function test_teclado_data() {
        return [{tag: "deixar", vista: "deixar de ser gerente", passa: ["senhaDeQuemSai", "confirmarSaida"]},
                {tag: "sair", vista: "sair, com permissoes", passa: ["deixarPermissoesCom", "senhaDeQuemSai", "confirmarSaida"]},
                {tag: "quem cuida", vista: "quem vai cuidar", passa: ["quemVaiCuidar", "senhaDeQuemCuida", "senhaNovaDeQuemCuida", "senhaNovaDeQuemCuida2", "continuarSaida"]},
                {tag: "ofertas", vista: "aceitar permissoes", passa: ["senhaDeQuemAceita", "aceitarOferta", "agoraNao"]}]
    }
    function comFoco() {
        for (let i = w.activeFocusItem; i; i = i.parent)
            if (i.objectName && !/Combo$/.test(i.objectName)) return i.objectName
        return ""
    }
    function test_teclado(d) {
        tamanho(340, 480)
        const j = vistas[d.vista]()
        verify(comFoco() !== "confirmarSaida", "PERIGO_COM_FOCO")
        // Uma volta inteira, a partir do primeiro.
        const passou = []
        for (let k = 0; k < 12; ++k) {
            const nome = comFoco()
            if (d.passa.includes(nome)) {
                if (!passou.includes(nome)) passou.push(nome)
                const i = achar(nome), fundo = todos(w.Overlay.overlay, x => x.objectName === "fundoDaJanelinha" && aVista(x)).pop()
                assentar(i, 40)
                const foco = w.activeFocusItem, p = foco.mapToItem(fundo, 0, 0)
                // A seta mora no canto do vão, em cima da janelinha (dono, 30/12/2026).
                verify(foco.objectName === "setaDeRetorno" ? foco.mapToItem(null, 0, 0).y >= 0
                       : p.y >= 0 && p.y + foco.height <= fundo.height + 1, "FORA_DA_VISTA: " + nome)
            }
            keyClick(Qt.Key_Tab)
            wait(10)
        }
        compare(passou.slice().sort(), d.passa.slice().sort(), "o Tab não chega a tudo")
        const inicio = d.passa.indexOf(passou[0])
        compare(passou, d.passa.slice(inicio).concat(d.passa.slice(0, inicio)), "fora de ordem")
        verify(j.opened)
    }
    // Só com o teclado, do começo ao fim: o Enter leva ao campo seguinte e, no último, faz.
    function test_so_com_o_teclado() {
        previa = novaPrevia({ultimoGerente: true, texto: txUltimo, gerentes: []})
        const j = abrirSaida("deixar_de_ser_gerente")
        const digitar = texto => { for (const letra of texto) keyClick(letra) }
        compare(comFoco(), "quemVaiCuidar")
        keyClick(Qt.Key_Tab)
        for (const senha of ["caixa-do-caio", "nova-do-caio", "nova-do-caio"]) { digitar(senha); keyClick(Qt.Key_Return) }
        compare([j.passo, comFoco()], [1, "senhaDeQuemSai"])
        digitar("gerente-1"); keyClick(Qt.Key_Return)
        tryVerify(() => mandou(cmdDeixar).length === 1 && naTela("TelaInicio"), 3000)
        compare(mandou(cmdDeixar)[0].dados.quemCuida.senhaNova, "nova-do-caio")
    }
}
"""

if __name__ == "__main__":
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(Path(__file__).resolve().parents[2])
    pasta = os.environ.get("RUSTINHO_CAPTURAS", "")
    if pasta:
        os.makedirs(pasta, exist_ok=True)
    api = bancada.fontes(raiz)["Api"]
    cena = CENA.replace("@AJUDAS@", AJUDAS).replace("@CAPTURAS@", pasta)
    saida = io.StringIO()
    with contextlib.redirect_stdout(saida):
        codigo = bancada.rodar(raiz, cena, api=api, extras={"Sistema": SISTEMA, "TelaDeProva": PROVA},
                               casos=["Saida017::" + c for c in sys.argv[2:]], tempo=600)
    print(saida.getvalue(), end="")
    # O que o programa escreve no registro (as linhas do teste são PASS, FAIL e as dos valores comparados).
    vazou = [l for l in saida.getvalue().splitlines() if SENHAS.search(l) and re.match(r"Q[A-Z]+ ", l)]
    if vazou:
        print("REPROVADO: senha no registro:\n  " + "\n  ".join(vazou[:5]))
    raise SystemExit(codigo or bool(vazou))
