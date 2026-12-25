#!/usr/bin/env python3
"""017 (T011). A saída de um gerente, da tela até o banco: o Main.qml, as telas, o Api e o núcleo de verdade.

O núcleo roda à parte (`servir_as_telas`, em nucleo/tests/lojas_de_teste.rs), com lojas de verdade em pastas temporárias, e
cada comando das telas vai até ele. Quando ele cai, é religado na mesma pasta, como o programa aberto de novo.

- deixar de ser gerente e sair da loja: o que cada senha abre depois, na tela de entrada;
- as recusas do núcleo, cada uma no campo dela: senha errada, senha de operador igual à de gerente;
- o último gerente: sem ninguém para escolher, a pessoa cadastrada pela tela, a escolha e a loja com quem ficou;
- as permissões deixadas: recusar não gasta nada, a senha errada também não, e aceitar vale uma vez;
- o toque duplo e o Enter repetido: um pedido só, uma saída só;
- a queda em qualquer instante: ou a pessoa saiu por inteiro, ou nada mudou;
- o último toque antes de a sessão acabar está nos Rascunhos.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_017_saida_nucleo.py [raiz] [caso...]
"""
import json
import os
import socket
import subprocess
import sys
import threading
from pathlib import Path
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import _aux_nucleo  # noqa: E402
import bancada  # noqa: E402
from qml_017_saida import AJUDAS  # noqa: E402

# A ponte do programa (app/rust/src/sistema.rs), com o núcleo do outro lado da linha.
SISTEMA = """pragma Singleton
import QtQuick
QtObject {
    signal guardou(string erro, string pasta)
    signal aberto(string erro)
    signal salvou(int pedido, string resposta)
    signal terminou(int pedido, string resposta)
    signal consultado(string canal, int pedido, string resposta)
    property var mandados: []      // {cmd, dados}, na ordem em que a tela mandou
    property int pedidos: 0
    property int rodando: 0
    property bool caiu: false      // o núcleo caiu com um pedido no meio
    function ligar(rota, corpo, pronto) {
        const x = new XMLHttpRequest()
        if (pronto)
            x.onreadystatechange = () => { if (x.readyState === XMLHttpRequest.DONE) pronto(x.responseText) }
        x.open("POST", "http://127.0.0.1:@PORTA@/" + rota, !!pronto)
        try { x.send(corpo) } catch (e) { return "" }
        return x.responseText
    }
    function chamar(comando, json) {
        mandados.push({cmd: comando, dados: JSON.parse(json)})
        const r = ligar(comando, json)
        if (r === "") caiu = true
        return r || JSON.stringify({ok: false, erro: "O núcleo caiu", campo: null})
    }
    function chamar_demorado(comando, json) {
        const n = ++pedidos
        mandados.push({cmd: comando, dados: JSON.parse(json)})
        ++rodando
        ligar(comando, json, r => {
            --rodando
            if (r === "") caiu = true
            else terminou(n, r)
        })
        return n
    }
    function consultar(canal, comando, json) {
        const n = ++pedidos
        ligar(comando, json, r => { if (r !== "") consultado(canal, n, r) })
        return n
    }
    function cancelar_aperto(n) {}
    function ocupado() { return rodando > 0 }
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

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "Saida017Nucleo"
    when: windowShown
    width: 200; height: 100
    property var w: null
    property string loja: ""
    property int lojas: 0
    property int preparos: 0
@AJUDAS@

    // ---- O núcleo de verdade ----
    readonly property string ana: "gerente-ana"
    readonly property string bia: "gerente-bia"
    readonly property string caixa: "operador-0"
    function nucleo(comando, dados) {
        const r = JSON.parse(Sistema.ligar(comando, JSON.stringify(Object.assign({chaveOperacao: "preparo-" + (++preparos)}, dados || {}))))
        verify(r.ok, comando + ": " + r.erro)
        return r.dados
    }
    function numero(sql) { return Number(Sistema.ligar("_sql", sql)) }
    function linha(nome) { return numero("SELECT gerente * 10 + ativo FROM usuario WHERE nome = '" + nome + "'") }
    readonly property string sqlSaidas: "SELECT COUNT(*) FROM conta_evento WHERE tipo IN ('sair_da_loja', 'deixar_de_ser_gerente')"
    function abrirLoja(nome) {
        loja = nome
        tryVerify(() => Sistema.ligar("_loja", nome) === "ok", 60000, "o núcleo não responde")
        Sistema.caiu = false
        Sistema.mandados = []
    }
    // A Ana, gerente; a Bia, gerente também se `duas`; o Caio, operador se `caio`.
    function lojaNova(duas, caio) {
        abrirLoja("loja" + (++lojas))
        nucleo("configurar_inicio", {loja: "Loja Exemplo", caixa: "Caixa 1", nome: "Ana", senha: ana, senha2: ana})
        if (duas)
            nucleo("usuario_salvar", {nome: "Bia", ativo: true, gerente: true, senha: bia, senha2: bia, senha_gerente: ana})
        if (caio)
            nucleo("usuario_salvar", {nome: "Caio", ativo: true, senha: caixa, senha2: caixa})
        nucleo("sair")
    }
    function ligarPrograma(largura, altura) {
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        w.width = largura || 1366; w.height = altura || 768
        Sistema.aberto("")
        tryVerify(() => (naTela("TelaEntrar") || naTela("TelaInicio")) && !pilha().busy, 10000)
        w.requestActivate()
        tryVerify(() => w.active, 3000)
    }
    function desligarPrograma() {
        if (!w) return
        passar(60)
        w.visible = false
        w.destroy()
        w = null
        wait(30)
    }
    function init() { failOnWarning(/TypeError|ReferenceError/) }
    function cleanup() {
        tryVerify(() => Sistema.rodando === 0, 60000)
        desligarPrograma()
    }

    // ---- O que a pessoa faz ----
    // Devolve "" se entrou; senão, o que a tela de entrada disse.
    function entrar(nome, senha) {
        if (!naTela("TelaEntrar")) {
            w.trocarUsuario()
            tryVerify(() => naTela("TelaEntrar") && !pilha().busy, 5000)
        }
        const t = pilha().currentItem
        t.escolhido = t.usuarios.findIndex(u => u.nome === nome)
        if (t.escolhido < 0)
            return "não está na lista"
        const campo = todos(t, i => i.rotulo === "Senha de " + nome && aVista(i))[0]
        campo.texto = ""
        campo.entrada.forceActiveFocus()
        for (const letra of senha) keyClick(letra)
        const antes = Sistema.mandados.filter(m => m.cmd === "entrar").length
        keyClick(Qt.Key_Return)
        tryVerify(() => Sistema.mandados.filter(m => m.cmd === "entrar").length === antes + 1 && Sistema.rodando === 0, 60000)
        wait(50)
        return naTela("TelaEntrar") ? campo.erro || todos(t, i => i.erro !== undefined && i.erro !== "" && aVista(i)).map(i => i.erro)[0] || "recusada, sem dizer por quê" : ""
    }
    function janelinha() {
        let j = null
        tryVerify(() => { j = abertas().find(p => p.objectName === "janelaDaSaida"); return !!j && j.opened }, 10000, "a janelinha da saída não abriu: " + textos().join(" | ") + " / " + telaAtual())
        waitForRendering(j.contentItem)
        return j
    }
    // De Configurações › Minha conta, pelo botão.
    function pedirSaida(texto) {
        w.abrir("TelaConfiguracoes", {secao: "loja"})
        tryVerify(() => naTela("TelaConfiguracoes") && !pilha().busy, 5000)
        assentar(w.contentItem, 80)
        clicar(texto)
        return janelinha()
    }
    function mandou(cmd) { return Sistema.mandados.filter(m => m.cmd === cmd) }
    function acabou() { tryVerify(() => Sistema.rodando === 0, 60000); wait(50) }
    function escolherCaio(j, hoje, nova) {
        compare(j.passo, 0)
        compare(j.pessoa.nome, "Caio", "um só para escolher já vem escolhido")
        escrever("senhaDeQuemCuida", hoje)
        escrever("senhaNovaDeQuemCuida", nova)
        escrever("senhaNovaDeQuemCuida2", nova)
        clicar("continuarSaida")
        compare(j.passo, 1)
    }

    // ---- Deixar de ser gerente ----
    function test_deixar_de_ser_gerente() {
        lojaNova(true, false)
        ligarPrograma()
        compare(entrar("Bia", bia), "")
        const j = pedirSaida("Deixar de ser gerente")
        const antes = numero("SELECT COUNT(*) FROM conta_evento")
        escrever("senhaDeQuemSai", "errada-1")
        escrever("senhaDeOperadorNova", "operador-9")
        escrever("senhaDeOperadorNova2", "operador-9")
        clicar("confirmarSaida")
        acabou()
        compare(achar("senhaDeQuemSai").erro, "A senha não confere.")
        compare(achar("senhaDeOperadorNova").texto, "operador-9")
        escrever("senhaDeQuemSai", bia)
        escrever("senhaDeOperadorNova", bia)
        escrever("senhaDeOperadorNova2", bia)
        clicar("confirmarSaida")
        acabou()
        verify(/senha de operador.*diferente|diferente.*senha/i.test(achar("senhaDeOperadorNova").erro), achar("senhaDeOperadorNova").erro)
        compare([numero("SELECT COUNT(*) FROM conta_evento"), linha("Bia")], [antes, 11], "recusado, nada muda")
        escrever("senhaDeOperadorNova", "operador-9")
        escrever("senhaDeOperadorNova2", "operador-9")
        clicar("confirmarSaida")
        acabou()
        verify(!j.opened)
        tryVerify(() => naTela("TelaInicio") && w.estado.usuario.nome === "Bia" && !w.estado.usuario.gerente, 5000)
        compare([linha("Bia"), numero(sqlSaidas)], [1, 1])
        verify(entrar("Bia", bia) !== "", "a senha de gerente antiga ainda entra")
        compare(entrar("Bia", "operador-9"), "")
        verify(!w.estado.usuario.gerente)
        // E o bloco some das Configurações dela.
        w.abrir("TelaConfiguracoes", {secao: "loja"})
        tryVerify(() => naTela("TelaConfiguracoes") && !pilha().busy, 5000)
        verify(!achar("minhaConta"))
    }

    // ---- Sair da loja, com o que estava preenchido ----
    function test_sair_da_loja_guarda_o_ultimo_toque() {
        lojaNova(true, false)
        ligarPrograma()
        compare(entrar("Bia", bia), "")
        w.abrir("TelaPeca")
        tryVerify(() => naTela("TelaPeca") && !pilha().busy, 5000)
        wait(60)
        const nome = todos(pilha().currentItem, i => i.rotulo !== undefined && i.entrada !== undefined && /^Nome/.test(i.rotulo) && aVista(i))[0]
        verify(nome, "o campo do nome da peça")
        nome.entrada.forceActiveFocus()
        for (const letra of "Farol dianteiro") keyClick(letra)
        w.pedirSaida("sair_da_loja")
        const j = janelinha()
        escrever("senhaDeQuemSai", "errada-1")
        clicar("confirmarSaida")
        acabou()
        compare(achar("senhaDeQuemSai").erro, "A senha não confere.")
        compare(numero(sqlSaidas), 0)
        escrever("senhaDeQuemSai", bia)
        // A última mudança, um instante antes do botão: a tela ainda não a guardou sozinha.
        nome.entrada.insert(nome.entrada.length, " LED")
        clicar("confirmarSaida")
        acabou()
        verify(!j.opened)
        tryVerify(() => naTela("TelaEntrar"), 5000)
        compare([linha("Bia"), numero(sqlSaidas), w.estado.usuario], [0, 1, null])
        verify(entrar("Bia", bia) !== "", "quem saiu ainda entra")
        // Um gerente da loja recupera o preenchimento dela.
        compare(entrar("Ana", ana), "")
        const l = nucleo("trabalho_listar")
        compare(l.deUsuariosDesativados.length, 1)
        verify(JSON.stringify(nucleo("trabalho_gerente_abrir", {id: l.deUsuariosDesativados[0].id, motivo: "Continuar o cadastro"})).indexOf("Farol dianteiro LED") >= 0, "PERDEU o último toque")
        // Usuários diz quem saiu.
        w.abrir("TelaUsuarios")
        tryVerify(() => naTela("TelaUsuarios") && !pilha().busy, 5000)
        tryVerify(() => le("Bia (saiu)"), 3000)
    }
    // A sessão acaba por outra pessoa, com a tela preenchida: o último toque também fica.
    function test_a_sessao_que_acaba_guarda_o_ultimo_toque() {
        lojaNova(true, true)
        ligarPrograma()
        compare(entrar("Caio", caixa), "")
        w.abrir("TelaPeca")
        tryVerify(() => naTela("TelaPeca") && !pilha().busy, 5000)
        wait(60)
        const nome = todos(pilha().currentItem, i => i.rotulo !== undefined && i.entrada !== undefined && /^Nome/.test(i.rotulo) && aVista(i))[0]
        nome.entrada.forceActiveFocus()
        for (const letra of "Retrovisor direito") keyClick(letra)
        Sistema.ligar("_sql", "UPDATE usuario SET ativo = 0 WHERE nome = 'Caio'")
        Api.chamar("trabalho_listar")
        tryVerify(() => naTela("TelaEntrar"), 5000)
        compare(numero("SELECT COUNT(*) FROM trabalho t JOIN usuario u ON u.id = t.usuario_id WHERE u.nome = 'Caio' AND estado_json LIKE '%Retrovisor direito%'"), 1)
        compare(entrar("Ana", ana), "")
        const l = nucleo("trabalho_listar")
        verify(JSON.stringify(nucleo("trabalho_gerente_abrir", {id: l.deUsuariosDesativados[0].id, motivo: "Continuar o cadastro"})).indexOf("Retrovisor direito") >= 0)
    }

    // ---- O último gerente ----
    function test_o_ultimo_gerente() {
        lojaNova(false, false)
        ligarPrograma()
        compare(entrar("Ana", ana), "")
        // Ninguém para escolher: a janelinha leva ao cadastro, já no formulário novo.
        let j = pedirSaida("Sair da loja")
        verify(le("cadastre antes a pessoa que vai cuidar da loja"), textos().join(" | "))
        clicar("Cadastrar pessoa")
        tryVerify(() => naTela("TelaUsuarios") && !pilha().busy && !j.visible, 5000)
        const t = pilha().currentItem
        const nome = todos(t, i => i.entrada !== undefined && i.rotulo === "Nome" && aVista(i))[0]
        verify(nome && nome.entrada.activeFocus, "o cadastro não abriu pronto para o nome")
        for (const letra of "Caio") keyClick(letra)
        todos(t, i => i.entrada !== undefined && i.dica === "Pelo menos 4 caracteres" && aVista(i))[0].entrada.forceActiveFocus()
        for (const letra of caixa) keyClick(letra)
        escrever("repitaASenha", caixa)
        clicar("Salvar")
        acabou()
        compare(linha("Caio"), 1)
        w.trocarPara("TelaInicio")
        tryVerify(() => !pilha().busy, 3000)
        // Agora dá para escolher. A senha errada do Caio volta ao campo dela.
        j = pedirSaida("Sair da loja")
        verify(le("escolha quem vai cuidar da loja"))
        escolherCaio(j, "errada-1", "gerente-caio")
        escrever("senhaDeQuemSai", ana)
        clicar("confirmarSaida")
        acabou()
        compare(j.passo, 0)
        verify(achar("senhaDeQuemCuida").erro !== "" && achar("senhaDeQuemCuida").texto === "")
        compare([linha("Ana"), linha("Caio"), numero(sqlSaidas)], [11, 1, 0])
        escrever("senhaDeQuemCuida", caixa)
        clicar("continuarSaida")
        clicar("confirmarSaida")
        acabou()
        tryVerify(() => naTela("TelaEntrar"), 5000)
        compare([linha("Ana"), linha("Caio"), numero(sqlSaidas)], [0, 11, 1])
        verify(entrar("Ana", ana) !== "")
        compare(entrar("Caio", "gerente-caio"), "")
        verify(w.estado.usuario.gerente, "a loja ficou sem gerente")
        compare(numero("SELECT COUNT(*) FROM usuario WHERE gerente = 1 AND ativo = 1"), 1)
    }

    // ---- As permissões de criar gerentes deixadas por outro ----
    function test_permissoes_deixadas() {
        lojaNova(true, false)
        const idAna = JSON.parse(Sistema.ligar("usuarios_entrada", "{}")).dados.find(u => u.nome === "Ana").id
        nucleo("entrar", {id: idAna, senha: ana})
        const previa = nucleo("conta_saida_previa")
        verify(previa.permissoesParaDeixar > 0)
        nucleo("vagas_passar", {para: previa.gerentes[0].conta, quantas: 1, senha: ana})
        nucleo("sair")
        ligarPrograma()
        const oferta = () => { let j = null; tryVerify(() => { j = abertas().find(p => p.objectName === "janelaOfertas"); return !!j && j.opened }, 5000, "a oferta não apareceu"); waitForRendering(j.contentItem); return j }
        const eventos = () => numero("SELECT COUNT(*) FROM conta_evento")
        const antes = eventos()
        compare(entrar("Bia", bia), "")
        const tenho = nucleo("conta_saida_previa").permissoesParaDeixar
        let j = oferta()
        verify(textos(j.contentItem).some(t => t.indexOf("Ana") >= 0))
        clicar("agoraNao")
        tryVerify(() => !j.visible, 3000)
        compare([eventos(), nucleo("conta_saida_previa").permissoesParaDeixar], [antes, tenho], "recusar não gasta nada")
        // Na próxima entrada, a oferta continua lá.
        compare(entrar("Bia", bia), "")
        j = oferta()
        clicar("aceitarOferta")
        escrever("senhaDeQuemAceita", "errada-1")
        clicar("aceitarOferta")
        acabou()
        verify(achar("senhaDeQuemAceita").erro !== "")
        compare(eventos(), antes)
        escrever("senhaDeQuemAceita", bia)
        clicar("aceitarOferta")
        acabou()
        tryVerify(() => !j.visible, 3000)
        compare([eventos() > antes, nucleo("conta_saida_previa").permissoesParaDeixar], [true, tenho + 1])
        compare(entrar("Bia", bia), "")
        wait(400)
        verify(!abertas().some(p => p.objectName === "janelaOfertas"), "a oferta aceita não volta")
    }
    // Quem sai deixa as permissões com outro gerente, na mesma janelinha.
    function test_sair_deixando_as_permissoes() {
        lojaNova(true, false)
        ligarPrograma()
        compare(entrar("Ana", ana), "")
        const j = pedirSaida("Sair da loja")
        const quantas = j.permissoes
        verify(quantas > 0)
        achar("deixarPermissoesCom").indice = 1
        escrever("senhaDeQuemSai", ana)
        clicar("confirmarSaida")
        tryVerify(() => naTela("TelaEntrar"), 60000)
        compare(linha("Ana"), 0)
        const id = JSON.parse(Sistema.ligar("usuarios_entrada", "{}")).dados.find(u => u.nome === "Bia").id
        nucleo("entrar", {id: id, senha: bia})
        const ofertas = nucleo("vagas_ofertas")
        compare(ofertas.reduce((s, o) => s + o.quantas, 0), quantas)
    }

    // ---- Um pedido só ----
    function test_um_pedido_so_data() { return [{tag: "toque duplo", como: "toque"}, {tag: "Enter repetido", como: "enter"}] }
    function test_um_pedido_so(d) {
        lojaNova(true, false)
        ligarPrograma()
        compare(entrar("Bia", bia), "")
        pedirSaida("Sair da loja")
        const campo = escrever("senhaDeQuemSai", bia)
        if (d.como === "toque") {
            mouseDoubleClickSequence(achar("confirmarSaida"))
        } else {
            campo.entrada.forceActiveFocus()
            for (let k = 0; k < 5; ++k) keyClick(Qt.Key_Return)
        }
        tryVerify(() => naTela("TelaEntrar"), 60000)
        acabou()
        compare([mandou("conta_sair_da_loja").length, numero(sqlSaidas), linha("Bia")], [1, 1, 0])
    }

    // ---- A queda no meio ----
    readonly property string sqlHistorico: "SELECT COUNT(*) FROM auditoria WHERE detalhes LIKE '%Saiu da loja%'"
    // Derruba o núcleo em vários instantes da saída, cada vez mais perto do que separa "nada mudou" de "já saiu" (é onde a
    // gravação acontece). Depois de religado: ou a Bia saiu por inteiro (uma saída no registro e no histórico, a linha
    // desligada, a senha não entra), ou nada mudou e ela entra como antes.
    function test_a_queda_no_meio() {
        const id = () => JSON.parse(Sistema.ligar("usuarios_entrada", "{}")).dados.find(u => u.nome === "Bia").id
        let nada = 0, saiu = 0, nova = true, idBia = ""
        let cedo = 0, tarde = 0   // o último instante em que nada mudou, e o primeiro em que já tinha saído
        for (let vez = 0; vez < 14; ++vez) {
            const ms = vez === 0 ? 0 : tarde ? (cedo + tarde) / 2 : Math.max(30, cedo * 2)
            if (nova) {
                lojaNova(true, false)
                idBia = id()
            }
            // Já com a Bia dentro, e a janela pequena: o que se prova aqui é o banco, e não a tela.
            nucleo("entrar", {id: idBia, senha: bia})
            ligarPrograma(340, 480)
            const antes = numero("SELECT COUNT(*) FROM conta_evento")
            w.pedirSaida("sair_da_loja")
            janelinha()
            escrever("senhaDeQuemSai", bia)
            compare(Sistema.ligar("_cair", String(Math.round(ms))), "ok")
            keyClick(Qt.Key_Return)
            compare(mandou("conta_sair_da_loja").length, 1)
            acabou()
            tryVerify(() => Sistema.ligar("_sql", "SELECT 1") !== "1", 60000, "o núcleo não caiu")
            desligarPrograma()
            abrirLoja(loja)
            const estado = [linha("Bia"), numero(sqlSaidas), numero("SELECT COUNT(*) FROM conta_evento") - antes, numero(sqlHistorico)]
            const entrou = JSON.parse(Sistema.ligar("entrar", JSON.stringify({id: idBia, senha: bia, chaveOperacao: "volta"}))).ok
            nova = !entrou
            compare(estado, entrou ? [11, 0, 0, 0] : [0, 1, 1, 1], "pela metade, caindo aos " + ms + " ms")
            if (entrou) { ++nada; cedo = tarde ? Math.min(ms, tarde) : ms }
            else { ++saiu; tarde = ms }
        }
        console.info("a queda: nada mudou em", nada, "e já tinha saído em", saiu, "; a gravação fica entre", cedo, "e", tarde, "ms")
        verify(nada > 0 && saiu > 0, "os instantes não pegaram os dois lados: " + nada + " e " + saiu)
    }
}
"""


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(AQUI.parents[1])
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        porta = str(s.getsockname()[1])
    # Compila antes, para a espera do teste não contar a compilação, e roda o binário direto: matar o cargo não o mataria.
    if not os.path.isfile(os.environ.get("RUSTINHO_BIN_LOJAS", "")):
        p = subprocess.run(["cargo", "test", "-p", "rustinho-nucleo", "--test", "lojas_de_teste", "--no-run", "--message-format=json"],
                           cwd=raiz, stdout=subprocess.PIPE, text=True, check=True)
        for linha in p.stdout.splitlines():
            feito = json.loads(linha) if linha.startswith("{") else {}
            if feito.get("executable") and feito["target"]["name"] == "lojas_de_teste":
                os.environ["RUSTINHO_BIN_LOJAS"] = feito["executable"]
    with TemporaryDirectory(prefix="rustinho-017-") as pasta:
        fim, atual = threading.Event(), []

        def manter():
            while not fim.is_set():
                p = _aux_nucleo.iniciar("lojas_de_teste", "servir_as_telas",
                                        {"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_PORTA": porta}, raiz=raiz)
                atual[:] = [p]
                p.wait()
                fim.wait(0.05)

        religa = threading.Thread(target=manter, daemon=True)
        religa.start()
        try:
            cena = CENA.replace("@AJUDAS@", AJUDAS)
            codigo = bancada.rodar(raiz, cena, api=bancada.fontes(raiz)["Api"], extras={"Sistema": SISTEMA.replace("@PORTA@", porta)},
                                   casos=["Saida017Nucleo::" + c for c in sys.argv[2:]], tempo=400)
        finally:
            fim.set()
            for p in atual:
                p.kill()
            religa.join(10)
    return codigo


if __name__ == "__main__":
    raise SystemExit(main())
