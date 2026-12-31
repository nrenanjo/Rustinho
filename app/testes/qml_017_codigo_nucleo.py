#!/usr/bin/env python3
"""017 T012. Testes com o núcleo e dados fictícios no mesmo cadastro de gerente.

Entrada por código, código que ficou sem confirmação, renovação e aviso da última mudança.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_017_saida_nucleo as lojas  # noqa: E402

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "Codigo017Nucleo"
    when: windowShown
    width: 200; height: 100
@AJUDAS@
@NUCLEO@

    readonly property string sqlEventos: "SELECT COUNT(*) FROM conta_evento"
    function aberta(nome) {
        let j = null
        tryVerify(() => { j = abertas().find(p => p.objectName === nome); return !!j && j.opened }, 10000, "não abriu: " + nome )
        waitForRendering(j.contentItem)
        return j
    }
    function sair() {
        w.trocarUsuario()
        tryVerify(() => naTela("TelaEntrar") && !pilha().busy, 5000)
        wait(50)
    }
    // Da tela de entrada; devolve a recusa no campo do código, ou "" se entrou.
    function esqueci(nome, codigo, senha) {
        clicar("esqueciMinhaSenha")
        const j = aberta("janelaEsqueciASenha")
        escrever("nomeDeQuemEsqueceu", nome)
        escrever("codigoDeQuemEsqueceu", codigo)
        escrever("senhaNovaDeQuemEsqueceu", senha)
        escrever("senhaNovaDeQuemEsqueceu2", senha)
        clicar("criarSenhaEEntrar")
        acabou()
        if (!j.opened)
            return ""
        const erro = achar("codigoDeQuemEsqueceu") ? achar("codigoDeQuemEsqueceu").erro : ""
        if (erro !== "") {
            verify(achar("codigoDeQuemEsqueceu").texto === codigo, "o código fica, para conferir as letras")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !j.opened, 3000)
        }
        return erro || "parou: " + textos(j.contentItem).join(" | ")
    }

    function test_recuperar_outro_gerente_sem_duplicar() {
        lojaNova(true, false)
        ligarPrograma()
        compare(entrar("Bia", bia), "")
        const anterior = codigoMostrado
        verify(anterior !== "")
        compare(entrar("Ana", ana), "")
        w.abrir("TelaUsuarios")
        tryVerify(() => naTela("TelaUsuarios") && !pilha().busy, 5000)
        const t = pilha().currentItem
        const alvo = t.usuarios.find(u => u.nome === "Bia")
        verify(!!alvo && !!alvo.contaParaSubstituir)
        t.editar(alvo)
        assentar(t, 100)
        clicar("assistirGerente")
        const j = aberta("recuperarOutroGerente")
        const antes = numero(sqlEventos)
        for (const senha of ["incorreta-1", ana]) {
            escrever("novaAssistida", "girassol-3")
            escrever("novaAssistida2", "girassol-3")
            escrever("autorAssistida", senha)
            const anteriores = mandou("gerente_criar_substituta").length
            clicar("confirmarAssistida")
            tryVerify(() => mandou("gerente_criar_substituta").length === anteriores + 1, 3000)
            acabou()
            if (senha !== ana) {
                verify(j.opened, "a recusa não fecha a janela")
                tryVerify(() => achar("autorAssistida").erro !== "", 2000,
                          "faltou indicar a senha recusada. " + j.erro + " " + achar("novaAssistida").erro)
                compare(numero(sqlEventos), antes)
            }
        }
        tryVerify(() => !j.opened)
        compare(t.editando.id, alvo.id)
        compare(numero("SELECT COUNT(*) FROM usuario"), 2)
        compare(w.estado.usuario.nome, "Ana")
        sair()
        verify(esqueci("Bia", anterior, "girassol-4") !== "")
        verify(entrar("Bia", bia) !== "")
        compare(entrar("Bia", "girassol-3"), "")
        compare(w.estado.usuario.id, alvo.id)
        verify(codigoMostrado !== "" && codigoMostrado !== anterior)
    }

    function test_esqueci_minha_senha() {
        lojaNova(true, false)
        ligarPrograma()
        compare(entrar("Bia", bia), "")
        const primeiro = codigoMostrado
        verify(/^[A-Z0-9]{4}(-[A-Z0-9]{4})+$/.test(primeiro), "o código não apareceu")
        sair()
        const antes = numero(sqlEventos)
        const outro = (primeiro[0] === "A" ? "B" : "A") + primeiro.slice(1)
        verify(esqueci("Bia", outro, "zebra-1") !== "", "um código errado abriu a loja")
        compare([numero(sqlEventos), w.estado.usuario, naTela("TelaEntrar")], [antes, null, true], "recusado, nada muda")
        // As letras pequenas e os espaços de quem copia do papel também servem.
        compare(esqueci("bia", primeiro.toLowerCase().replace(/-/g, " "), "zebra-1"), "")
        tryVerify(() => naTela("TelaInicio") && w.estado.usuario && w.estado.usuario.nome === "Bia", 5000)
        verify(aberta("painelCodigoDeRecuperacao") && /^Pronto\\. Sua senha nova já vale/.test(achar("porQueOCodigoAparece").text), achar("porQueOCodigoAparece").text)
        const segundo = anotarOCodigo()
        verify(segundo !== "" && segundo !== primeiro)
        verify(w.estado.usuario.gerente && numero(sqlEventos) > antes)
        verify(entrar("Bia", bia) !== "", "a senha esquecida ainda entra")
        compare([entrar("Bia", "zebra-1"), codigoMostrado], ["", ""], "o código anotado não volta a aparecer")
        sair()
        verify(esqueci("Bia", primeiro, "zebra-2") !== "", "o código usado ainda vale")
        compare(entrar("Bia", "zebra-1"), "")
    }

    // Quem fecha o Rustinho sem anotar não fica com um código que nunca leu.
    function test_o_codigo_nao_anotado() {
        lojaNova(true, false)
        ligarPrograma()
        const t = pilha().currentItem
        t.escolher(t.usuarios.findIndex(u => u.nome === "Bia"))
        const campo = todos(t, i => i.rotulo === "Senha de Bia" && aVista(i))[0]
        campo.entrada.forceActiveFocus()
        for (const letra of bia) keyClick(letra)
        compare(campo.texto, bia)
        keyClick(Qt.Key_Return)
        tryVerify(() => mandou("entrar").length === 1, 5000)
        acabou()
        aberta("painelCodigoDeRecuperacao")
        const primeiro = achar("codigoDeRecuperacaoMostrado").text
        compare(achar("porQueOCodigoAparece").text.slice(0, 38), "Este é o seu código de recuperação. Se")
        desligarPrograma()
        nucleo("sair")
        ligarPrograma()
        compare(entrar("Bia", bia), "")
        verify(codigoMostrado !== "" && codigoMostrado !== primeiro, "o código não anotado se perdeu")
        sair()
        verify(esqueci("Bia", primeiro, "zebra-1") !== "")
        compare(esqueci("Bia", codigoMostrado, "zebra-1"), "")
        verify(anotarOCodigo() !== "")
    }
    function test_gerar_codigo_novo() {
        lojaNova(true, false)
        ligarPrograma()
        compare(entrar("Bia", bia), "")
        const primeiro = codigoMostrado
        w.abrir("TelaConfiguracoes", {secao: "loja"})
        tryVerify(() => naTela("TelaConfiguracoes") && !pilha().busy, 5000)
        assentar(w.contentItem, 80)
        clicar("gerarCodigoNovo")
        const j = aberta("janelaCodigoNovo")
        verify(achar("textoDoCodigoNovo").text.indexOf("O código anterior deixa de valer neste programa.") >= 0, achar("textoDoCodigoNovo").text)
        const antes = numero(sqlEventos)
        escrever("senhaDoCodigoNovo", "errada-1")
        clicar("confirmarCodigoNovo")
        acabou()
        compare([achar("senhaDoCodigoNovo").erro, numero(sqlEventos)], ["A senha não confere.", antes])
        escrever("senhaDoCodigoNovo", bia)
        clicar("confirmarCodigoNovo")
        acabou()
        tryVerify(() => !j.opened, 3000)
        aberta("painelCodigoDeRecuperacao")
        const novo = achar("codigoDeRecuperacaoMostrado").text
        clicar("Anotei")
        verify(novo !== "" && novo !== primeiro && numero(sqlEventos) > antes)
        sair()
        verify(esqueci("Bia", primeiro, "zebra-1") !== "", "o código anterior ainda vale")
        compare(esqueci("Bia", novo, "zebra-1"), "")
        tryVerify(() => naTela("TelaInicio"), 5000)
    }

    // Uma conta com uma mudança só: o código serve, mas a pessoa sabe antes que não haverá outra.
    function test_a_ultima_mudanca() {
        lojaNova(true, false)
        ligarPrograma()
        compare(entrar("Bia", bia), "")
        const codigo = codigoMostrado
        let senha = bia
        for (let vez = 0; nucleo("p4_mudancas_restantes").restantes > 1; ++vez) {
            verify(vez < 40)
            const nova = "senha-" + vez
            nucleo("senha_trocar", {atual: senha, nova: nova, nova2: nova})
            senha = nova
        }
        sair()
        const antes = numero(sqlEventos)
        const parou = esqueci("Bia", codigo, "zebra-1")
        verify(/última mudança/.test(parou), parou)
        compare(numero(sqlEventos), antes, "MUDOU antes de a pessoa confirmar")
        compare(achar("criarSenhaEEntrar").text, "Continuar mesmo assim")
        clicar("criarSenhaEEntrar")
        acabou()
        tryVerify(() => naTela("TelaInicio"), 5000)
        verify(numero(sqlEventos) > antes)
        aberta("painelCodigoDeRecuperacao")
        const ultimo = anotarOCodigo()
        verify(ultimo !== "" && ultimo !== codigo, "faltou o cartão novo na última mudança")
        passar(200)
        verify(entrar("Bia", senha) !== "")
        compare(entrar("Bia", "zebra-1"), "")
        compare(codigoMostrado, "", "o cartão anotado apareceu de novo")
    }
}
"""

if __name__ == "__main__":
    raise SystemExit(lojas.main(CENA, "Codigo017Nucleo"))
