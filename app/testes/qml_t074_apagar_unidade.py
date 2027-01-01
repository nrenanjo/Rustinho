#!/usr/bin/env python3
"""016 T074 (revisão 12 do Sonnet, C4): os ramos do apagar unidade que ficaram sem teste.

Roda no `qmltestrunner` do Qt 6 (offscreen), com a `EscolherUnidade`, o `Painel` e os componentes de verdade
(app/qml). O `Api` e a janela são dublês: o Api responde o que cada caso manda, e a janela anota os avisos e os
pedidos com a senha do gerente.
  1. A tecla Delete no cartão em foco abre a confirmação daquela unidade (pergunta o uso ao núcleo). No cartão da UN
     (sem lixeira), não faz nada.
  2. O erro do núcleo ao perguntar o uso vira aviso de erro, e a confirmação não abre.
  3. Apagar passa SEMPRE pelo pedido com a senha do gerente (`ServicosDaTela.chamarGerente`), nunca direto no Api: é assim
     que quem não é gerente recebe o pedido da senha. A peça aberta que usava a unidade apagada passa para a que
     ficou no lugar (o ramo `escolher.atual === sigla`), com o aviso de quantas peças passaram.
  4. Apagar outra unidade não mexe na unidade da peça aberta.
  5. O erro do núcleo ao apagar vira aviso de erro; a confirmação fica aberta e nada muda na tela.
  6. (C5) A lixeira meio escondida pela rolagem fica desligada e sem ícone: o clique na parte à vista não apaga.
     O 6b repete com o corte embaixo (revisão 14).
     O 6c: no cartão cortado, o teclado (Enter e Espaço) só mostra a unidade; o toque seguinte escolhe.
  7. (C5) A lixeira fica fora do Tab, e a dica ensina o Delete no cartão.
  8. (C5) A sigla de 6 letras não passa por baixo da lixeira.
  R35 a3. A confirmação abriu sem peças e o núcleo recusou porque achou uma: a tela relê o uso e mostra as unidades
     que podem ficar no lugar (o Apagar espera a escolha).
  R35 a4. A unidade da peça aberta, apagada sem nenhuma peça salva, sai da ficha: a peça fica com a UN, e o aviso
     diz isso. Os avisos dizem "a unidade PC" (achado 5).

    python3 app/testes/qml_t074_apagar_unidade.py [raiz do projeto]
"""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

RAIZ = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", ".."))

API = """pragma Singleton
import QtQuick
QtObject {
    signal sessaoEncerrada(string motivo)
    signal esperaComecou(string texto)
    signal esperaTerminou()
    signal gravou()
    property var respostas: ({})
    property var chamadas: []
    property var chaves: ({proxima: 0})
    function chamar(comando, dados) {
        chamadas = chamadas.concat([{ comando: comando, dados: dados }])
        return respostas[comando] || { ok: false, erro: "o dublê não tem resposta para " + comando }
    }
    function novaChave() { return "chave" + (++chaves.proxima) }
    function comChave(dados, chave) { return dados }
    function cancelarAperto(pedido) {}
}
"""

TESTE = """import QtQuick
import QtTest
import rustinho

Item {
    id: janela
    width: 900
    height: 800
    property var avisos: []
    property var pedidosDoGerente: []
    property var respostaApagar: ({ ok: false, erro: "sem resposta" })
    function avisar(texto, tipo) { avisos = avisos.concat([[texto, tipo]]) }
    function chamarGerente(comando, dados, depois, chave) {
        pedidosDoGerente = pedidosDoGerente.concat([{ comando: comando, dados: dados, chave: chave }])
        depois(respostaApagar)
    }

    EscolherUnidade { id: esc }
    SignalSpy { id: espia; target: esc; signalName: "escolhida" }

    TestCase {
        name: "T074C4"
        when: windowShown

        function initTestCase() { verify(ServicosDaTela.registrar(janela)) }
        function cleanupTestCase() { ServicosDaTela.desregistrar(janela) }
        function test_sem_atendente_nao_pede_nem_grava() {
            abrir("PC")
            ServicosDaTela.desregistrar(janela)
            try {
                esc.apagar("CXX", "PC")
                compare(janela.pedidosDoGerente.length, 0)
                compare(chamadasDe("unidade_apagar").length, 0)
            } finally {
                verify(ServicosDaTela.registrar(janela))
            }
        }

        function lista(siglas) {
            return siglas.map(s => ({ sigla: s, descricao: "Unidade " + s, fracionada: false, produtos: 0,
                                      vendida: 0, linha: 1 }))
        }
        function confirmacao() {
            const p = findChild(esc, "apagarUnidade")
            verify(p !== null, "INSTRUMENTAÇÃO: não achei a confirmação apagarUnidade")
            return p
        }
        function chamadasDe(comando) { return Api.chamadas.filter(c => c.comando === comando) }
        function abrir(atual, siglas) {
            Api.respostas = { "unidades_listar": { ok: true, dados: lista(siglas || ["UN", "PC", "CXX"]) } }
            Api.chamadas = []
            janela.avisos = []
            janela.pedidosDoGerente = []
            espia.clear()
            esc.abrirCom(atual, "")
            tryVerify(() => esc.opened, 3000, "o seletor abriu")
            const ultima = (siglas || ["UN", "PC", "CXX"]).slice(-1)[0]
            tryVerify(() => findChild(esc.contentItem, "unidade_" + ultima) !== null, 3000, "os cartões apareceram")
        }
        function cleanup() {
            const p = findChild(esc, "apagarUnidade")
            if (p && p.opened)
                p.close()
            if (esc.opened)
                esc.close()
            tryVerify(() => !esc.opened && !(p && p.opened), 3000)
        }

        function test_1_delete_no_cartao_em_foco() {
            abrir("PC")
            Api.respostas["unidade_uso"] = { ok: true, dados: { pecas: 2 } }
            const cartao = findChild(esc.contentItem, "unidade_CXX")
            cartao.forceActiveFocus()
            verify(cartao.activeFocus, "o cartão da CXX está em foco")
            // 019 R5 (29/12/2026): o Delete só vale com a lixeira inteira à vista, e a janelinha só sabe a altura que tem
            // no quadro seguinte ao de abrir.
            const lixeira = findChild(cartao, "apagarUnidade_CXX")
            tryVerify(() => lixeira.enabled, 1000, "com três unidades, a lixeira da CXX aparece inteira")
            keyClick(Qt.Key_Delete)
            compare(chamadasDe("unidade_uso").length, 1, "Delete perguntou o uso ao núcleo")
            compare(chamadasDe("unidade_uso")[0].dados.sigla, "CXX")
            const p = confirmacao()
            tryVerify(() => p.opened, 3000, "Delete abriu a confirmação")
            compare(p.sigla, "CXX")
            compare(p.pecas, 2)
            p.close()
            tryVerify(() => !p.opened, 3000)
            // A UN não tem lixeira: o Delete nela não faz nada.
            const un = findChild(esc.contentItem, "unidade_UN")
            un.forceActiveFocus()
            verify(un.activeFocus, "o cartão da UN está em foco")
            keyClick(Qt.Key_Delete)
            wait(200)
            compare(chamadasDe("unidade_uso").length, 1, "Delete na UN não perguntou nada")
            verify(!p.opened, "Delete na UN não abriu a confirmação")
        }

        function test_2_erro_do_nucleo_no_uso() {
            abrir("PC")
            Api.respostas["unidade_uso"] = { ok: false, erro: "Não deu para ler o uso." }
            esc.pedirApagar("CXX")
            compare(janela.avisos.length, 1)
            compare(janela.avisos[0][0], "Não deu para ler o uso.")
            compare(janela.avisos[0][1], "erro")
            wait(200)
            verify(!confirmacao().opened, "com o erro, a confirmação não abre")
        }

        function test_3_apagar_pela_senha_do_gerente_e_a_peca_aberta_passa_para_a_outra() {
            abrir("CXX")
            Api.respostas["unidade_uso"] = { ok: true, dados: { pecas: 1 } }
            esc.pedirApagar("CXX")
            const p = confirmacao()
            tryVerify(() => p.opened, 3000)
            janela.respostaApagar = { ok: true, dados: { lista: lista(["UN", "PC"]), pecas: 1, substituta: "PC" } }
            p.substituta = "PC"
            const botao = findChild(p.contentItem, "confirmarApagarUnidade")
            verify(botao !== null && botao.enabled, "o Apagar está liberado com a que fica no lugar")
            mouseClick(botao)
            compare(janela.pedidosDoGerente.length, 1, "apagar foi pelo pedido com a senha do gerente")
            compare(janela.pedidosDoGerente[0].comando, "unidade_apagar")
            compare(janela.pedidosDoGerente[0].dados.sigla, "CXX")
            compare(janela.pedidosDoGerente[0].dados.substituta, "PC")
            compare(chamadasDe("unidade_apagar").length, 0, "nunca direto no Api (sem a senha)")
            compare(esc.atual, "PC", "a peça aberta passou para a PC")
            compare(espia.count, 1, "a ficha foi avisada uma vez")
            compare(espia.signalArguments[0][0], "PC")
            tryVerify(() => !p.opened, 3000, "a confirmação fechou")
            compare(esc.lista.length, 2, "a lista nova veio do núcleo")
            compare(janela.avisos.length, 1)
            compare(janela.avisos[0][0], "Unidade CXX apagada. 1 peça passou para a unidade PC.")
            compare(janela.avisos[0][1], "ok")
        }

        function test_4_apagar_outra_unidade_nao_mexe_na_peca_aberta() {
            abrir("PC")
            janela.respostaApagar = { ok: true, dados: { lista: lista(["UN", "PC"]), pecas: 3, substituta: "UN" } }
            esc.apagar("CXX", "UN")
            compare(esc.atual, "PC")
            compare(espia.count, 0, "a ficha não foi avisada")
            compare(janela.avisos[0][0], "Unidade CXX apagada. 3 peças passaram para a unidade UN.")
        }

        // Revisão 35, achado 4: a unidade da peça aberta, sem nenhuma peça salva, sai da ficha: a peça fica com a UN.
        function test_r35_a4_sem_pecas_a_peca_aberta_fica_com_a_un() {
            abrir("CXX")
            janela.respostaApagar = { ok: true, dados: { lista: lista(["UN", "PC"]), pecas: 0, substituta: "" } }
            esc.apagar("CXX", "")
            compare(esc.atual, "UN", "a ficha ficou com a sigla apagada")
            compare(espia.count, 1, "a ficha não foi avisada")
            compare(espia.signalArguments[0][0], "UN")
            compare(janela.avisos[0][0], "Unidade CXX apagada. A peça aberta ficou com a unidade UN.")
            // Outra unidade sem peças: a peça aberta não muda, e o aviso não fala dela.
            abrir("PC")
            esc.apagar("CXX", "")
            compare(esc.atual, "PC")
            compare(espia.count, 0)
            compare(janela.avisos[0][0], "Unidade CXX apagada.")
        }

        // Revisão 35, achado 3: a confirmação abriu sem peças, e o núcleo achou uma (outro caixa mudou a peça).
        // A tela relê o uso, e a confirmação passa a mostrar as que podem ficar no lugar.
        function test_r35_a3_nucleo_ve_pecas_que_a_tela_nao_viu() {
            abrir("PC")
            Api.respostas["unidade_uso"] = { ok: true, dados: { pecas: 0 } }
            esc.pedirApagar("CXX")
            const p = confirmacao()
            tryVerify(() => p.opened, 3000)
            const quadro = findChild(p.contentItem, "substitutas")
            verify(quadro !== null, "INSTRUMENTAÇÃO: falta o quadro das substitutas")
            verify(!quadro.visible, "sem peças, o quadro não aparece")
            Api.respostas["unidade_uso"] = { ok: true, dados: { pecas: 1 } }
            janela.respostaApagar = { ok: false, campo: "substituta",
                                      erro: "1 peça usa a unidade CXX. Escolha a unidade que vai ficar no lugar dela." }
            esc.apagar("CXX", "")
            compare(chamadasDe("unidade_uso").length, 2, "o uso não foi lido de novo")
            compare(p.pecas, 1)
            verify(p.opened, "a confirmação fechou")
            tryVerify(() => quadro.visible, 3000, "o quadro das substitutas não apareceu")
            const botao = findChild(p.contentItem, "confirmarApagarUnidade")
            verify(!botao.enabled, "o Apagar ficou liberado sem a que fica no lugar")
            compare(janela.avisos[janela.avisos.length - 1][1], "erro")
        }

        function test_5_erro_do_nucleo_no_apagar() {
            abrir("CXX")
            Api.respostas["unidade_uso"] = { ok: true, dados: { pecas: 1 } }
            esc.pedirApagar("CXX")
            const p = confirmacao()
            tryVerify(() => p.opened, 3000)
            janela.respostaApagar = { ok: false, campo: "substituta", erro: "Alguma peça tem estoque quebrado." }
            esc.apagar("CXX", "PC")
            compare(janela.avisos.length, 1)
            compare(janela.avisos[0][0], "Alguma peça tem estoque quebrado.")
            compare(janela.avisos[0][1], "erro")
            wait(200)
            verify(p.opened, "com o erro, a confirmação continua aberta")
            compare(esc.atual, "CXX", "a peça aberta não mudou")
            compare(espia.count, 0)
            compare(esc.lista.length, 3, "a lista não mudou")
        }

        // C5 (revisão 12): os detalhes da lixeira.
        function muitas() {
            const l = ["UN", "MWMWMW"]
            for (let i = 0; i < 60; i++)
                l.push("U" + i)
            return l
        }
        function test_6_lixeira_cortada_pela_rolagem_nao_apaga() {
            abrir("PC", muitas())
            const rol = findChild(esc.contentItem, "unidadesGrupos")
            verify(rol !== null, "INSTRUMENTAÇÃO: não achei a rolagem das unidades")
            const cartao = findChild(esc.contentItem, "unidade_U20")
            const lix = findChild(cartao, "apagarUnidade_U20")
            // A grade se arruma depois que os cartões aparecem: esperar a lista crescer antes de medir.
            tryVerify(() => rol.contentHeight > rol.height + 200, 3000, "INSTRUMENTAÇÃO: a lista não rola")
            // A lixeira da U20 fica com 10 px escondidos em cima da área que rola.
            const y = lix.mapToItem(rol.contentItem, 0, 0).y
            verify(y > 100, "INSTRUMENTAÇÃO: a U20 não está longe do topo (y " + y + ")")
            rol.contentY = y + 10
            wait(50)
            compare(lix.mapToItem(rol, 0, 0).y, -10, "a lixeira está 10 px para cima da área que rola")
            verify(!lix.enabled, "a lixeira cortada fica desligada")
            const icone = findChild(lix, "iconeLixeira_U20")
            verify(icone !== null && !icone.visible, "o ícone da lixeira cortada não aparece")
            const antes = chamadasDe("unidade_uso").length
            // Na parte dela que está à vista: quem clica só vê o cartão, então o clique escolhe a U20, sem apagar.
            mouseClick(lix, 14, 22)
            wait(100)
            compare(chamadasDe("unidade_uso").length, antes, "a lixeira sem o ícone à vista apagou")
            compare(espia.count, 1, "o clique no cartão escolheu a unidade")
            compare(espia.signalArguments[0][0], "U20")
            // Inteira à vista, ela liga de novo e apaga.
            abrir("PC", muitas())
            tryVerify(() => rol.contentHeight > rol.height + 200, 3000, "INSTRUMENTAÇÃO: a lista não rola")
            const lix2 = findChild(findChild(esc.contentItem, "unidade_U20"), "apagarUnidade_U20")
            compare(lix2.mapToItem(rol.contentItem, 0, 0).y, y, "INSTRUMENTAÇÃO: a U20 mudou de lugar")
            rol.contentY = y - 20
            wait(50)
            verify(lix2.enabled, "a lixeira inteira à vista fica ligada")
            verify(findChild(lix2, "iconeLixeira_U20").visible, "o ícone da lixeira inteira à vista aparece")
            Api.respostas["unidade_uso"] = { ok: true, dados: { pecas: 0 } }
            mouseClick(lix2)
            compare(chamadasDe("unidade_uso").length, 1, "a lixeira à vista pergunta o uso")
            compare(espia.count, 0, "o clique na lixeira não escolheu a unidade")
            const p = confirmacao()
            tryVerify(() => p.opened, 3000)
            compare(p.sigla, "U20")
        }
        function test_6b_lixeira_cortada_embaixo_nao_apaga() {
            // Revisão 14 (ressalva média): o vazamento da foto t074-confirma-zz era na borda de baixo; aqui a lixeira
            // fica com 10 px escondidos embaixo da área que rola.
            abrir("PC", muitas())
            const rol = findChild(esc.contentItem, "unidadesGrupos")
            verify(rol !== null, "INSTRUMENTAÇÃO: não achei a rolagem das unidades")
            // A última unidade da lista: longe do topo, para o corte embaixo pedir rolagem.
            const lix = findChild(findChild(esc.contentItem, "unidade_U59"), "apagarUnidade_U59")
            tryVerify(() => rol.contentHeight > rol.height + 200, 3000, "INSTRUMENTAÇÃO: a lista não rola")
            const y = lix.mapToItem(rol.contentItem, 0, 0).y
            rol.contentY = y + lix.height - 10 - rol.height
            verify(rol.contentY > 0, "INSTRUMENTAÇÃO: a U59 está perto demais do topo para cortar embaixo")
            wait(50)
            compare(lix.mapToItem(rol, 0, 0).y + lix.height, rol.height + 10, "a lixeira passa 10 px da área que rola")
            verify(!lix.enabled, "a lixeira cortada embaixo fica desligada")
            const icone = findChild(lix, "iconeLixeira_U59")
            verify(icone !== null && !icone.visible, "o ícone da lixeira cortada embaixo não aparece")
            const antes = chamadasDe("unidade_uso").length
            mouseClick(lix, 14, 6)
            wait(100)
            compare(chamadasDe("unidade_uso").length, antes, "a lixeira cortada embaixo apagou")
            compare(espia.count, 1, "o clique no cartão escolheu a unidade")
            compare(espia.signalArguments[0][0], "U59")
        }
        // 019 R5 (rodadas 238 e 241): o teclado não escolhe a unidade que não aparece inteira; o primeiro toque só a mostra.
        function test_6c_teclado_no_cartao_cortado_so_mostra_data() {
            return [{ tag: "Enter", tecla: Qt.Key_Return }, { tag: "Espaço", tecla: Qt.Key_Space }]
        }
        function test_6c_teclado_no_cartao_cortado_so_mostra(d) {
            abrir("PC", muitas())
            const rol = findChild(esc.contentItem, "unidadesGrupos")
            const cartao = findChild(esc.contentItem, "unidade_U20")
            tryVerify(() => rol.contentHeight > rol.height + 200, 3000, "INSTRUMENTAÇÃO: a lista não rola")
            cartao.forceActiveFocus(Qt.TabFocusReason)
            rol.contentY = cartao.mapToItem(rol.contentItem, 0, 0).y + 10
            wait(50)
            verify(cartao.activeFocus && cartao.mapToItem(rol, 0, 0).y < 0, "INSTRUMENTAÇÃO: a U20 não ficou cortada")
            keyClick(d.tecla)
            compare(espia.count, 0, "o primeiro toque escolheu a unidade cortada")
            verify(esc.opened && cartao.mapToItem(rol, 0, 0).y >= 0, "o primeiro toque não mostrou a unidade inteira")
            keyClick(d.tecla)
            compare(espia.count, 1, "com ela inteira à vista, o toque escolhe")
            compare(espia.signalArguments[0][0], "U20")
        }
        function test_7_a_lixeira_diz_que_o_delete_faz_o_mesmo() {
            // A lixeira não recebe o foco do teclado (o Tab anda de cartão em cartão); quem usa o teclado apaga com o
            // Delete no cartão, e a dica da lixeira conta isso.
            abrir("PC")
            const lix = findChild(findChild(esc.contentItem, "unidade_CXX"), "apagarUnidade_CXX")
            compare(lix.focusPolicy, Qt.NoFocus)
            verify(lix.dica !== undefined && lix.dica.indexOf("Delete") >= 0, "a dica da lixeira não fala do Delete: " + lix.dica)
        }
        function test_8_sigla_de_6_letras_nao_fica_embaixo_da_lixeira() {
            abrir("PC", muitas())
            const cartao = findChild(esc.contentItem, "unidade_MWMWMW")
            const lix = findChild(cartao, "apagarUnidade_MWMWMW")
            const sigla = cartao.contentItem.children[0]
            compare(sigla.text, "MWMWMW", "INSTRUMENTAÇÃO: o 1º texto do cartão não é a sigla")
            const livre = sigla.width - sigla.leftPadding - sigla.rightPadding
            const x0 = sigla.leftPadding + (livre - sigla.contentWidth) / 2
            const a = sigla.mapToItem(cartao, x0, 0), b = sigla.mapToItem(cartao, x0 + sigla.contentWidth, sigla.contentHeight)
            const l = lix.mapToItem(cartao, 0, 0)
            const cruza = a.x < l.x + lix.width && b.x > l.x && a.y < l.y + lix.height && b.y > l.y
            verify(!cruza, "a sigla (x " + Math.round(a.x) + " a " + Math.round(b.x) + ", y " + Math.round(a.y) + " a "
                   + Math.round(b.y) + ") fica embaixo da lixeira (x " + Math.round(l.x) + " a " + Math.round(l.x + lix.width)
                   + ", y " + Math.round(l.y) + " a " + Math.round(l.y + lix.height) + ")")
            // A sigla continua inteira: nenhuma letra cortada.
            verify(sigla.contentWidth <= livre + 0.5, "a sigla não cabe na largura que sobrou")
        }
    }
}
"""


def runner():
    candidatos = [os.environ.get("RUSTINHO_QMLTESTRUNNER", "")]
    if os.environ.get("QT_ROOT_DIR"):
        candidatos.append(os.path.join(os.environ["QT_ROOT_DIR"], "bin", "qmltestrunner"))
    candidatos += ["/usr/lib/qt6/bin/qmltestrunner", "/usr/lib64/qt6/bin/qmltestrunner",
                   shutil.which("qmltestrunner6") or "", shutil.which("qmltestrunner") or ""]
    for c in candidatos:
        if c and os.access(c, os.X_OK):
            return c
    sys.exit("falta o qmltestrunner do Qt 6")


def main():
    pasta = tempfile.mkdtemp(prefix="rustinho-qml-t074-")
    try:
        mod = os.path.join(pasta, "rustinho")
        os.makedirs(mod)
        app = Path(RAIZ) / "app"

        def copiar_qml(origem):
            codigo = origem.read_text(encoding="utf-8").replace("qrc:/qt/qml/rustinho/", app.as_uri() + "/")
            (Path(mod) / origem.name).write_text(codigo, encoding="utf-8")

        tipos = []
        for f in sorted(os.listdir(os.path.join(RAIZ, "app", "qml"))):
            if f.endswith(".qml") and f != "Main.qml":
                copiar_qml(app / "qml" / f)
                tipos.append(f[:-4])
        copiar_qml(app / "base" / "Tema.qml")
        shutil.copy(os.path.join(RAIZ, "app", "base", "Paleta019.qml"), os.path.join(mod, "Paleta019.qml"))
        shutil.copy(os.path.join(RAIZ, "app", "base", "ServicosDaTela.qml"), mod)
        with open(os.path.join(mod, "Api.qml"), "w", encoding="utf-8") as f:
            f.write(API)
        with open(os.path.join(mod, "qmldir"), "w", encoding="utf-8") as f:
            f.write("module rustinho\nsingleton Tema 1.0 Tema.qml\nPaleta019 1.0 Paleta019.qml\nsingleton Api 1.0 Api.qml\n")
            f.write("singleton ServicosDaTela 1.0 ServicosDaTela.qml\n")
            for t in tipos:
                f.write(f"{t} 1.0 {t}.qml\n")
        arquivo = os.path.join(pasta, "tst_t074.qml")
        with open(arquivo, "w", encoding="utf-8") as f:
            f.write(TESTE)
        r = subprocess.run([runner(), "-import", pasta, "-input", arquivo],
                           env=dict(os.environ, QT_QPA_PLATFORM="offscreen"),
                           capture_output=True, text=True, errors="replace", timeout=180)
        print(r.stdout + r.stderr)
        passou = (r.returncode == 0 and "Totals:" in r.stdout and " 0 failed" in r.stdout and " 0 skipped" in r.stdout
                  and not any(erro in r.stdout + r.stderr for erro in ("ReferenceError:", "TypeError:", "Binding loop",
                                                                      "Cannot load font", "Cannot open", "Unable to assign")))
        print("RESULTADO:", "T074 C4/C5, revisão 35 a3/a4 e T101 C8 provados" if passou else "REPROVOU")
        return 0 if passou else 1
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
