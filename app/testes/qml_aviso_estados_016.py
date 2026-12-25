#!/usr/bin/env python3
"""016, item 4 (T051; T-41, T-42, T-44, T-49 e o T-50 lógico): a máquina de estados do aviso curto, proposta (a) da Decisão
4a (contrato §12), testada no `Aviso.qml` de verdade, sem janela do programa (qmltestrunner).

  T-41  ok e info somem pelo prazo de 4 s do Timer (medidos no relógio entre 3,8 e 6 s, pela máquina carregada:
        revisão 35, achado 7); o erro continua depois de 10 s e sai no toque, na troca de tela, quando a
        janelinha em que nasceu fecha, quando uma janelinha abre por cima e quando um aviso novo chega com o erro há
        5 s ou mais. O gesto duplo (T3-2): o erro avisado junto com a troca de tela fica na tela de chegada; só uma
        troca seguinte o tira.
  T-42  info e logo um erro: os dois aparecem, um depois do outro; com a fila cheia, sai o mais antigo da fila; o igual
        renova o tempo e não repete. A regra dos 5 s (T4-1): um ok 0,3 s depois de um erro vai para a fila, e o erro
        continua à vista depois de 10 s; um toque no erro mostra o ok na hora; um aviso que chega com o erro há 6 s
        toma o lugar dele na hora, e o da fila vem depois; a troca de tela leva o erro e a fila.
  T-44  Com um erro à vista, o Esc vai para a tela (o campo continua com o foco), e o aviso não fecha com ele.
  T-49  O texto curto ("Configurações salvas.", "Pago R$ 56,78."...) cabe numa linha só: a largura do cartão é a
        medida arredondada para cima (com a fração cortada, o texto quebrava em duas linhas; t051a, 11/12/2026).
  T-50  (estático) a formaErradaGerente do Main.qml diz a frase da R4.9, e as duas frases antigas não existem.
  R35   Revisão 35: (a1) os avisos da importação com arquivos que não entraram não cortam, em 760 px e em 340 px
        (estreito); (a1b) nem os avisos de sucesso (uma parte só ou a frase que leva ao cartão do resumo, com números
        grandes; antes as 4 partes juntas cortavam a 340 px); (a2) com a fila cheia, sai o ok ou o info mais
        antigo, e o erro ainda não visto fica (só erros: sai o mais antigo).

Os tempos são os de verdade (cerca de 1 minuto). Sai com 0 (passou) ou 1 (reprovou).

    python3 app/testes/qml_aviso_estados_016.py [raiz do projeto]
"""

import os
import shutil
import subprocess
import sys
import tempfile

RAIZ = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", ".."))

# O Tema dos testes: o que o Aviso (o de hoje e o de antes) e o Icone leem, com o sigilo de verdade.
TEMA = """pragma Singleton
import QtQuick
QtObject {
    property bool escuro: false
    property color principal: vermelho
    property color sobrePrincipal: claro
    property color cartao: claro
    property bool roxo: false
    property color destaqueInicio: "#ead9f1"
    property color destaqueFim: "#e2d0ed"
    property color foco: "#ab0988"
    property int raioCartao: 24
    readonly property var sombraCartao: ({nome: "cartao", desce: 6, desfoque: 22, dentro: 30, forca: 0.17})
    readonly property QtObject paletas: QtObject { function contraste(a, b) { return 21 } }
    function sombraDoCartao(cor, atras, curta) { return sombraCartao }
    property int raio: 11
    function tintaNo(c) { return tinta }
    property bool oculto: false
    property bool estreito: false
    property bool movimentoReduzido: false
    property string texto: "sans-serif"
    property color tinta: "#2b2230"
    property color claro: "#ffffff"
    property color vermelho: "#b3261e"
    property color verdeEscuro: "#1e6b3a"
    function duracaoEsmaecer(ms) { return movimentoReduzido ? Math.min(ms, 80) : ms }
    function sigiloTexto(t) {
        return oculto && t ? String(t).replace(/R\\$ ?-?[\\d.]+,\\d\\d/g, "R$ •••") : (t || "")
    }
}
"""

TESTE = """import QtQuick
import QtTest
import rustinho

// O palco fica FORA do TestCase: o TestCase é um item invisível, e o que estivesse dentro dele também ficaria invisível
// (o toque não chegaria ao aviso).
Item {
    id: raiz
    width: 800
    height: 600

    Item {
        id: telaA
    }
    Item {
        id: telaB
    }
    Item {
        id: palco
        width: 800
        height: 600
        // A tela: o campo com o foco trata o Esc (como as telas do programa).
        property int escapes: 0
        TextInput {
            id: campo
            x: 20; y: 300; width: 300; height: 30
            focus: true
            Keys.onEscapePressed: palco.escapes += 1
        }
        Aviso {
            id: aviso
            topo: 0
        }
        // Revisão 24, A1: cada mudança do y do aviso, para o T-48 medir a entrada quadro a quadro.
        property var ysDoAviso: []
        Connections {
            target: aviso
            function onYChanged() { palco.ysDoAviso = palco.ysDoAviso.concat([aviso.y]) }
        }
    }

    TestCase {
    id: caso
    name: "AvisoEstados016"
    when: windowShown

    function init() {
        // Um estado limpo: sem aviso, sem fila, na tela A, sem janelinhas.
        aviso.telaAtual = telaA
        aviso.janelinhas = 0
        aviso.fila = []
        aviso.ativo = false
        aviso.fechadoPor = ""
        palco.escapes = 0
        campo.forceActiveFocus()
        wait(20)
    }

    function tocar() {
        verify(aviso.visible, "o aviso não está visível para o toque")
        mouseClick(aviso, aviso.width / 2, aviso.height / 2)
        wait(20)
    }

    // O texto só ganha a largura e as linhas dele no quadro seguinte ao mostrar(), e num computador ocupado o quadro demora.
    function arrumado() {
        verify(waitForPolish(palco.Window.window, 20000), "o aviso não terminou de se arrumar")
    }

    function esperarSair(limite) {
        const t0 = Date.now()
        tryVerify(function() { return !aviso.ativo }, limite)
        return Date.now() - t0
    }

    // ---- T-49: o texto curto cabe numa linha só (a largura do cartão arredondada para cima) ----
    function test_49_texto_curto_numa_linha_so() {
        const textos = ["Configurações salvas.", "Pago R$ 56,78.", "Copiado.", "Notas fiscais chega na etapa 5.",
                        "Não deu para fazer isto agora. Nada foi feito."]
        const texto = findChild(aviso, "textoDoAviso")
        verify(texto !== null, "falta o textoDoAviso")
        for (let i = 0; i < textos.length; ++i) {
            aviso.fila = []
            aviso.ativo = false
            aviso.mostrar(textos[i], "ok")
            wait(30)
            arrumado()
            compare(texto.lineCount, 1, "'" + textos[i] + "' quebrou: " + texto.lineCount + " linhas, o texto com "
                    + texto.width + " px e precisa de " + texto.implicitWidth)
        }
    }

    // ---- Revisão 35, achado 1: o aviso da importação com arquivos que não entraram cabe inteiro ----
    // Na janela mais estreita sem o modo estreito (760 px) e na menor janela do programa (340 px, modo estreito).
    function test_r35_a1_aviso_da_importacao_nao_corta() {
        const textos = ["1 arquivo não entrou. O motivo está na tela.",
                        "9 arquivos não entraram. Os motivos estão na tela.",
                        "120 arquivos não entraram. Os motivos estão na tela."]
        const texto = findChild(aviso, "textoDoAviso")
        verify(texto !== null, "falta o textoDoAviso")
        const larguraAntes = palco.width
        try {
            const casos = [[false, 760], [true, 340]]
            for (let c = 0; c < casos.length; ++c) {
                Tema.estreito = casos[c][0]
                palco.width = casos[c][1]
                for (let i = 0; i < textos.length; ++i) {
                    aviso.fila = []
                    aviso.ativo = false
                    aviso.mostrar(textos[i], "erro")
                    wait(30)
                    arrumado()
                    verify(!texto.truncated, "'" + textos[i] + "' cortou com " + casos[c][1] + " px: "
                           + texto.lineCount + " linhas")
                    compare(texto.text, textos[i])
                }
            }
            // Revisão 35, achado 1b: as 4 partes juntas cortavam a 340 px (8 linhas; o aviso mostra 4). Agora, sem
            // erro, o aviso "ok" leva uma parte só (as duas ou mais vão ao cartão da TelaCompras) ou a frase que diz
            // onde está o resumo. Cada uma, com números grandes, cabe inteira nas duas larguras. (Os textos são os da
            // TelaCompras.importar; o qml_t108 confere que o aviso é um deles.)
            const oks = ["Importação concluída. O resumo está na tela de Compras.",
                         "1200 notas importadas. Abra cada uma para conferir e lançar.",
                         "3400 peças novas cadastradas automaticamente.",
                         "2500 itens com identificação duvidosa enviados para conferência em Peças.",
                         "1200 notas já estavam em Compras e não entraram de novo."]
            for (let c = 0; c < casos.length; ++c) {
                Tema.estreito = casos[c][0]
                palco.width = casos[c][1]
                for (let i = 0; i < oks.length; ++i) {
                    aviso.fila = []
                    aviso.ativo = false
                    aviso.mostrar(oks[i], "ok")
                    wait(30)
                    arrumado()
                    verify(!texto.truncated, "'" + oks[i] + "' cortou com " + casos[c][1] + " px: "
                           + texto.lineCount + " linhas")
                    compare(texto.text, oks[i])
                    console.log("MEDIDA R35A1B largura=" + casos[c][1] + " linhas=" + texto.lineCount + " '"
                                + oks[i].slice(0, 24) + "…'")
                }
            }
        } finally {
            Tema.estreito = false
            palco.width = larguraAntes
            aviso.fila = []
            aviso.ativo = false
        }
    }

    // ---- T-41 ----
    // Revisão 35, achado 7: o instante em que o aviso sai é medido (a cada 20 ms), sem um wait(3700) que, atrasado
    // pela máquina carregada, reprovava o programa certo. O prazo exato (4 s) é conferido no Timer; o relógio aceita
    // de 3,8 a 6 s (o atraso da máquina) e a MEDIDA fica no registro.
    function saidaPeloTempo(texto, tipo) {
        const timer = findChild(aviso, "tempoDoAviso")
        verify(timer !== null, "falta o tempoDoAviso")
        compare(timer.interval, 4000, "o prazo do " + tipo + " não é 4 s")
        const t0 = Date.now()
        aviso.mostrar(texto, tipo)
        let total = -1
        while (Date.now() - t0 < 8000) {
            wait(20)
            if (!aviso.ativo) {
                total = Date.now() - t0
                break
            }
        }
        console.log("MEDIDA T-41 " + tipo + " saiu em " + total + " ms")
        verify(total >= 3800 && total <= 6000, "o " + tipo + " sumiu em " + total + " ms")
        compare(aviso.fechadoPor, "tempo")
    }
    function test_41a_ok_some_entre_3800_e_6000() {
        saidaPeloTempo("Configurações salvas.", "ok")
    }
    function test_41b_info_some_entre_3800_e_6000() {
        saidaPeloTempo("Notas fiscais chega na etapa 5.", "info")
    }
    function test_41c_erro_continua_depois_de_10s_e_sai_no_toque() {
        aviso.mostrar("Não deu para salvar a peça.", "erro")
        wait(10200)
        verify(aviso.ativo, "o erro sumiu sozinho")
        compare(aviso.tipo, "erro")
        tocar()
        verify(!aviso.ativo, "o toque não fechou o erro")
        compare(aviso.fechadoPor, "toque")
    }
    function test_41d_erro_sai_na_troca_de_tela() {
        aviso.mostrar("Não deu para salvar a peça.", "erro")
        wait(200)
        aviso.telaAtual = telaB
        wait(20)
        verify(!aviso.ativo, "o erro sobreviveu à troca de tela")
        compare(aviso.fechadoPor, "tela")
    }
    function test_41e_gesto_duplo_o_erro_fica_na_tela_de_chegada() {
        // avisar(erro) e voltar() no mesmo gesto: o erro pertence à tela de chegada.
        aviso.mostrar("Não deu para gravar.", "erro")
        aviso.telaAtual = telaB
        wait(10200)
        verify(aviso.ativo, "o erro saiu com a troca de tela do próprio gesto")
        aviso.telaAtual = telaA
        wait(20)
        verify(!aviso.ativo, "a troca de tela seguinte não tirou o erro")
        compare(aviso.fechadoPor, "tela")
    }
    function test_41f_erro_sai_quando_a_janelinha_em_que_nasceu_fecha() {
        aviso.janelinhas = 1
        aviso.mostrar("Não deu para salvar.", "erro")
        wait(200)
        aviso.janelinhas = 0
        wait(20)
        verify(!aviso.ativo, "o erro ficou depois de a janelinha fechar")
        compare(aviso.fechadoPor, "janelinha")
    }
    function test_41g_erro_sai_quando_uma_janelinha_abre_por_cima() {
        aviso.mostrar("Não deu para salvar.", "erro")
        wait(200)
        aviso.janelinhas = 1
        wait(20)
        verify(!aviso.ativo, "o erro ficou com a janelinha aberta por cima")
        compare(aviso.fechadoPor, "janelinha")
    }
    function test_41h_aviso_novo_com_o_erro_ha_5s_toma_o_lugar() {
        aviso.mostrar("Não deu para salvar.", "erro")
        wait(5200)
        aviso.mostrar("Configurações salvas.", "ok")
        wait(20)
        verify(aviso.ativo)
        compare(aviso.tipo, "ok")
        compare(aviso.texto, "Configurações salvas.")
        compare(aviso.fechadoPor, "troca", "o motivo da saída do erro se perdeu")
    }
    // Revisão 24, A2: com o erro há 4,5 s o aviso novo ainda espera (o limite é 5 s, não menos).
    function test_41i_aviso_novo_com_o_erro_ha_4s5_vai_para_a_fila() {
        aviso.mostrar("Não deu para salvar.", "erro")
        wait(4500)
        aviso.mostrar("Configurações salvas.", "ok")
        wait(20)
        compare(aviso.tipo, "erro", "o aviso novo tomou o lugar do erro antes dos 5 s")
        compare(aviso.texto, "Não deu para salvar.")
        compare(aviso.fila.length, 1, "o aviso novo não foi para a fila")
    }

    // ---- T-48 (revisão 24, A1): a entrada sem deslizar, medida a cada quadro do esmaecer ----
    // O prazo de 400 ms conta no relógio da janela, o mesmo do esmaecer: o computador ocupado atrasa os dois juntos.
    Timer { id: relogio }
    function test_48_entrada_sem_deslizar_quadro_a_quadro() {
        const ys = []
        let meios = 0, parada = 0
        palco.ysDoAviso = []
        // O esmaecer dura 160 ms. Se o computador parou por boa parte disso, não houve quadros no meio para medir: mede-se
        // a entrada seguinte. O que decide é a parada, nunca o resultado, e todo y já visto continua valendo.
        for (let vez = 0; vez < 20; ++vez) {
            aviso.fila = []
            aviso.ativo = false
            relogio.interval = 400
            relogio.restart()
            tryVerify(() => !relogio.running, 60000, "o relógio da janela parou")
            verify(!aviso.visible, "o aviso do caso anterior ainda está na tela")
            aviso.mostrar("Configurações salvas.", "ok")
            let antes = Date.now()
            meios = 0
            parada = 0
            relogio.restart()
            while (relogio.running) {
                ys.push(aviso.y)
                if (aviso.opacity > 0 && aviso.opacity < 1)
                    ++meios
                wait(5)
                if (aviso.opacity < 1 || meios === 0)
                    parada = Math.max(parada, Date.now() - antes)
                antes = Date.now()
            }
            compare(aviso.opacity, 1, "o aviso não chegou a aparecer inteiro")
            if (meios >= 2 || parada < 60)
                break
        }
        verify(meios >= 2, "a medida não pegou o esmaecer (quadros no meio: " + meios + ", parada de " + parada + " ms)")
        compare(palco.ysDoAviso.length, 0, "o y mudou durante a entrada: " + JSON.stringify(palco.ysDoAviso))
        const unicos = ys.filter(function(v, i) { return ys.indexOf(v) === i })
        compare(unicos.length, 1, "o y variou na entrada: " + JSON.stringify(unicos))
        compare(ys[0], aviso.topo + aviso.espaco)
    }

    // ---- T-42 ----
    function test_42a_info_e_logo_um_erro_aparecem_um_depois_do_outro() {
        aviso.mostrar("Notas fiscais chega na etapa 5.", "info")
        aviso.mostrar("Não deu para abrir.", "erro")
        compare(aviso.tipo, "info", "o erro tomou o lugar do info na hora")
        compare(aviso.texto, "Notas fiscais chega na etapa 5.")
        tryVerify(function() { return aviso.ativo && aviso.tipo === "erro" }, 5000, "o erro não apareceu depois do info")
        compare(aviso.texto, "Não deu para abrir.")
    }
    function test_42b_fila_cheia_sai_o_mais_antigo() {
        aviso.mostrar("A", "info")
        aviso.mostrar("B", "info")
        aviso.mostrar("C", "info")
        aviso.mostrar("D", "info")
        aviso.mostrar("E", "info")
        compare(aviso.texto, "A")
        compare(aviso.fila.length, 3)
        compare(aviso.fila.map(function(f) { return f.texto }).join(""), "CDE", "o mais antigo da fila não saiu")
    }
    // Revisão 35, achado 2: com a fila cheia, o erro ainda não visto fica; sai o ok ou o info mais antigo.
    function test_r35_a2_fila_cheia_guarda_o_erro() {
        aviso.mostrar("Info na tela.", "info")
        aviso.mostrar("Erro X", "erro")
        aviso.mostrar("Ok 1", "ok")
        aviso.mostrar("Ok 2", "ok")
        aviso.mostrar("Ok 3", "ok")
        compare(aviso.texto, "Info na tela.")
        compare(aviso.fila.length, 3)
        compare(aviso.fila.map(function(f) { return f.texto }).join("|"), "Erro X|Ok 2|Ok 3",
                "o erro da fila foi descartado")
        // Só erros: sai o erro mais antigo.
        aviso.fila = []
        aviso.mostrar("E1", "erro")
        aviso.mostrar("E2", "erro")
        aviso.mostrar("E3", "erro")
        aviso.mostrar("E4", "erro")
        compare(aviso.fila.map(function(f) { return f.texto }).join("|"), "E2|E3|E4")
    }
    function test_42c_o_igual_renova_o_tempo_e_nao_repete() {
        aviso.mostrar("Copiado.", "ok")
        wait(3000)
        aviso.mostrar("Copiado.", "ok")
        compare(aviso.fila.length, 0, "o igual entrou na fila")
        wait(2000)
        verify(aviso.ativo, "o igual não renovou o tempo")
        tryVerify(function() { return !aviso.ativo }, 3000)
        wait(300)
        verify(!aviso.ativo, "o igual apareceu de novo")
    }
    function test_42d_ok_logo_depois_do_erro_espera_e_o_toque_mostra_na_hora() {
        aviso.mostrar("Não deu para salvar.", "erro")
        wait(300)
        aviso.mostrar("Configurações salvas.", "ok")
        compare(aviso.fila.length, 1)
        wait(10000)
        verify(aviso.ativo, "o erro sumiu")
        compare(aviso.tipo, "erro", "a fila trocou o erro sozinha")
        tocar()
        verify(aviso.ativo, "o toque não mostrou o ok da fila")
        compare(aviso.tipo, "ok")
        compare(aviso.texto, "Configurações salvas.")
        compare(aviso.fechadoPor, "toque", "o motivo da saída do erro se perdeu")
    }
    function test_42e_aviso_com_o_erro_ha_6s_toma_o_lugar_e_a_fila_vem_depois() {
        aviso.mostrar("Não deu para salvar.", "erro")
        wait(300)
        aviso.mostrar("Primeiro da fila.", "info")
        wait(5800)
        aviso.mostrar("Chegou agora.", "ok")
        wait(20)
        compare(aviso.texto, "Chegou agora.", "o aviso novo não tomou o lugar do erro velho")
        tocar()
        compare(aviso.texto, "Primeiro da fila.", "o da fila não veio depois")
    }
    function test_42f_troca_de_tela_leva_o_erro_e_a_fila() {
        aviso.mostrar("Não deu para salvar.", "erro")
        wait(200)
        aviso.mostrar("Configurações salvas.", "ok")
        aviso.telaAtual = telaB
        wait(20)
        verify(!aviso.ativo, "o erro ficou")
        compare(aviso.fila.length, 0, "a fila ficou")
        wait(300)
        verify(!aviso.ativo, "o da fila apareceu na tela nova")
    }
    // Revisão 24, A2: o igual que já espera na fila não entra outra vez.
    function test_42g_o_igual_que_ja_espera_na_fila_nao_entra_de_novo() {
        aviso.mostrar("Não deu para salvar.", "erro")
        aviso.mostrar("Configurações salvas.", "ok")
        aviso.mostrar("Configurações salvas.", "ok")
        compare(aviso.fila.length, 1, "o igual entrou duas vezes na fila")
    }
    // Revisão 24, A2: o mesmo texto com outro tipo é outro aviso (entra na fila).
    function test_42h_mesmo_texto_com_outro_tipo_e_outro_aviso() {
        aviso.mostrar("Pronto.", "erro")
        aviso.mostrar("Pronto.", "info")
        compare(aviso.tipo, "erro")
        compare(aviso.fila.length, 1, "o mesmo texto com outro tipo foi tratado como igual")
        compare(aviso.fila[0].tipo, "info")
    }
    // Revisão 25, achado 4: na fila, o mesmo texto com outro tipo também é outro aviso (enfileirar compara os dois).
    function test_42i_na_fila_o_mesmo_texto_com_outro_tipo_entra() {
        aviso.mostrar("Não deu para salvar.", "erro")
        aviso.mostrar("Pronto.", "info")
        aviso.mostrar("Pronto.", "ok")
        compare(aviso.fila.length, 2, "na fila, o mesmo texto com outro tipo foi tratado como igual")
        compare(aviso.fila[1].tipo, "ok")
    }

    // ---- T-44 ----
    function test_44_esc_vai_para_a_tela_e_o_aviso_nao_fecha() {
        campo.forceActiveFocus()
        aviso.mostrar("Não deu para salvar.", "erro")
        wait(200)
        verify(campo.activeFocus, "o aviso pegou o foco")
        keyClick(Qt.Key_Escape)
        compare(palco.escapes, 1, "o Esc não chegou à tela")
        verify(aviso.ativo, "o Esc fechou o aviso")
        verify(campo.activeFocus, "o foco saiu do campo")
    }
    }
}
"""


def runner():
    """O qmltestrunner do Qt 6 (o /usr/bin/qmltestrunner pode ser o do Qt 5)."""
    candidatos = [os.environ.get("RUSTINHO_QMLTESTRUNNER", "")]
    if os.environ.get("QT_ROOT_DIR"):
        candidatos.append(os.path.join(os.environ["QT_ROOT_DIR"], "bin", "qmltestrunner"))
    candidatos += ["/usr/lib/qt6/bin/qmltestrunner", shutil.which("qmltestrunner6") or "",
                   shutil.which("qmltestrunner") or ""]
    for c in candidatos:
        if c and os.access(c, os.X_OK):
            return c
    sys.exit("falta o qmltestrunner do Qt 6")


def estatico():
    """T-50 (a parte do código): a frase da R4.9 na formaErradaGerente, sem as duas antigas."""
    main = open(os.path.join(RAIZ, "app", "qml", "Main.qml"), encoding="utf-8").read()
    ok = True
    if 'avisar("Não deu para fazer isto agora. Nada foi feito.", "erro")' not in main:
        print("FAIL! T-50: a formaErradaGerente não diz a frase da R4.9")
        ok = False
    for antiga in ("Erro interno do programa", "Não deu certo agora, e nada foi feito"):
        if antiga in main:
            print(f"FAIL! T-50: a frase antiga \"{antiga}\" ainda está no Main.qml")
            ok = False
    if ok:
        print("PASS   : T-50: a frase da R4.9, sem as antigas")
    return ok


def main():
    qmltestrunner = runner()
    ok_estatico = estatico()
    pasta = tempfile.mkdtemp(prefix="rustinho-qml-aviso-016-")
    try:
        mod = os.path.join(pasta, "rustinho")
        os.makedirs(mod)
        for nome in ("Aviso.qml", "Icone.qml", "SuperficieCartao.qml", "Sombra.qml", "ProtecaoAviso.qml", "TravaRolagem.qml"):
            with open(os.path.join(RAIZ, "app", "qml", nome), encoding="utf-8") as f, open(os.path.join(mod, nome), "w", encoding="utf-8") as g:
                g.write(f.read().replace("qrc:/qt/qml/rustinho/", "file://" + os.path.join(RAIZ, "app") + "/"))
        with open(os.path.join(mod, "Tema.qml"), "w", encoding="utf-8") as f:
            f.write(TEMA)
        with open(os.path.join(mod, "qmldir"), "w", encoding="utf-8") as f:
            f.write("module rustinho\nsingleton Tema 1.0 Tema.qml\nAviso 1.0 Aviso.qml\nIcone 1.0 Icone.qml\nSuperficieCartao 1.0 SuperficieCartao.qml\nSombra 1.0 Sombra.qml\nProtecaoAviso 1.0 ProtecaoAviso.qml\nTravaRolagem 1.0 TravaRolagem.qml\n")
        with open(os.path.join(pasta, "tst_aviso_estados_016.qml"), "w", encoding="utf-8") as f:
            f.write(TESTE)
        r = subprocess.run([qmltestrunner, "-import", pasta, "-input",
                            os.path.join(pasta, "tst_aviso_estados_016.qml")],
                           env=dict(os.environ, QT_QPA_PLATFORM="offscreen"), capture_output=True, text=True,
                           errors="replace", timeout=600)
        print(r.stdout + r.stderr)
        sys.exit(0 if r.returncode == 0 and ok_estatico else 1)
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    main()
