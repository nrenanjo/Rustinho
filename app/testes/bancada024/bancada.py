"""Bancada dos testes da 024 (organização visual): as telas e os componentes de verdade, com o núcleo de mentira.

Copia `app/qml` e `app/base` para uma pasta, troca só o `Api` e roda uma cena no qmltestrunner. As figuras e as letras
saem da própria árvore (o endereço `qrc:` vira o da pasta `app/`).
"""
import os
import re
import subprocess
import threading
import time
from pathlib import Path
from tempfile import TemporaryDirectory

UNICOS = ("Tema", "ServicosDaTela", "Api", "PreferenciasCorretor", "Sistema")

# Devolve recusa a tudo; `respostas` (comando → resposta ou função) diz o que cada cena precisa.
API = """pragma Singleton
import QtQuick
QtObject {
    signal esperaComecou(string texto)
    signal esperaTerminou()
    signal gravou()
    signal trabalhoMudou(string mensagem)
    signal sessaoEncerrada(string motivo)
    property var tratarRespostaTrabalho
    property var painelDoAperto: null
    property bool repetidaAgora: false
    property var respostas: ({})
    property var chamados: []
    function esquecer(canal) {}
    function consultar() {}
    function novaChave() { return "prova" }
    function comChave(d) { return d }
    function cancelarAperto(n) {}
    // As cenas que simulam lembranças usam a mesma geração da leitura até a limpeza.
    // Só as buscas têm geração. Recusas e respostas especiais continuam a cargo de cada cena.
    function lerLembranca(p, sessao, estado) {
        const de = sessao.usuario?.id || ""
        const dados = {de, estado}
        if (de && !p.acesso && p.tela.startsWith("busca/"))
            dados.geracaoBusca = sessao.geracaoBusca || "sessao-" + de
        return {ok: true, dados}
    }
    function guardarLembranca(p, sessao) {
        if (p.tela.startsWith("busca/")) {
            const de = sessao.usuario?.id
            if (!de || p.de !== de || p.acesso || p.geracaoBusca !== (sessao.geracaoBusca || "sessao-" + de))
                return {ok: false, erro: "A busca não pertence a esta sessão."}
        }
        return {ok: true, dados: {guardado: p.estado !== null, apagado: p.estado === null}}
    }
    function responder(cmd, dados) {
        chamados.push({cmd: cmd, dados: dados === undefined ? null : dados})
        const r = respostas[cmd]
        if (typeof r === "function")
            return r(dados)
        return r !== undefined ? r : {ok: false, erro: "Prova"}
    }
    function chamar(cmd, dados) { return responder(cmd, dados) }
    function executarDireto(cmd, dados) { return responder(cmd, dados) }
    function gravar(cmd, dados) { return responder(cmd, dados) }
    function chamarEmSeguida(cmd, dados) { const r = responder(cmd, dados); return r.ok === true ? r : {ok: false} }
}
"""

SISTEMA = """pragma Singleton
import QtQuick
QtObject {
    signal guardou(string erro, string pasta)
    signal aberto(string erro)
    function anotar_desenho(api) {}
    function abrir_em_segundo_plano() {}
    function fazendo() { return "" }
}
"""

# Os tipos feitos em C++ (app/cpp/tela_partida.h) que a TelaPartida usa, sem fazer nada: o abismo abre e tira a altura dele da
# tela, mas a imagem não se parte e nenhum toque muda de lugar. De verdade, só com o partida_real.py (qml_023_abismo). Os
# mesmos do qml_t019_min.
TIPOS_DO_CPP = {
    "EntradaPartida": """import QtQuick
QtObject {
    property var alvo
    property bool ligada
    property real corte
    property real vao
    property bool descartar
    property bool gesto
    property bool noLugar
    property real densidade: 1
    signal rodaNoAbismo(point angulo, point pontos)
    signal apertou(real x, real y)
    signal teclou()
}
""",
    "TelaRemontada": """import QtQuick
Item { property real vao; property bool noLugar; property real corte; property real sobe }
""",
}

# Toda cena com `when: windowShown` ganha o `passar(ms)`. As animações, as pausas de 0,2 a 0,8 s e a guarda dos rascunhos
# contam no relógio da janela, que atrasa quando o computador está ocupado; o `wait` conta no relógio da parede, e quem o
# usava via, por sorte, a tela de antes ou de depois. O `passar` espera nos dois relógios.
# E o `assentar(item, ms)`: larguras, quebras de linha e lugares só ficam prontos no quadro seguinte à mudança. Quem mede o
# lugar das coisas espera a janela do `item` terminar de se arrumar, e não só um tempo.
# E o `quadros(item, n)`: o que o programa faz aos poucos, um pedaço por quadro (as linhas de uma lista), só se conta em
# quadros: o relógio da janela anda mesmo quando o quadro demora.
# A cena que já tem uma função com um destes nomes fica com a dela.
AJUDAS = {"passar": """
    Timer { id: relogioDaBancada }
    function passar(ms) {
        const de = Date.now()
        relogioDaBancada.interval = ms
        relogioDaBancada.restart()
        tryVerify(() => !relogioDaBancada.running, 60000, "o relógio da janela parou")
        if (Date.now() - de < ms)
            wait(ms - (Date.now() - de))
    }
""", "assentar": """
    function assentar(item, ms) {
        wait(ms)
        verify(waitForPolish(item.Window.window, 20000), "a tela não terminou de se arrumar")
    }
""", "quadros": """
    function quadros(item, n) {
        for (let i = 0; i < n; ++i) {
            item.Window.window.update()
            verify(waitForRendering(item, 20000), "a janela não desenhou")
        }
    }
"""}
ERROS = re.compile(r"TypeError:|ReferenceError:|Binding loop detected|Cannot find member data|is not a type|Cannot assign")


def fontes(raiz):
    raiz = Path(raiz)
    f = {p.stem: p.read_text(encoding="utf-8") for p in sorted((raiz / "app/qml").glob("*.qml"))}
    f.update({p.stem: p.read_text(encoding="utf-8") for p in sorted((raiz / "app/base").glob("*.qml"))})
    return f


def montar(raiz, pasta, api=API, extras=None):
    """Escreve o módulo `rustinho` na pasta. `extras`: nome do tipo → QML a mais (telas de prova) ou no lugar."""
    # O que qualquer tela com consulta protegida espera do núcleo (ConferirConsulta.qml), para quem não o escreveu.
    for nome, linha in (("conferirConsultas", "signal conferirConsultas()"), ("comandoAtivo", "function comandoAtivo() { return false }")):
        if nome not in api:
            api = api.replace("QtObject {", "QtObject {\n    " + linha, 1)
    raiz, mod = Path(raiz).resolve(), Path(pasta) / "rustinho"
    mod.mkdir()
    todas = fontes(raiz)
    todas.update({"Api": api, "Sistema": SISTEMA, **TIPOS_DO_CPP})
    todas.update(extras or {})
    linhas = ["module rustinho"]
    for nome, texto in todas.items():
        texto = texto.replace("qrc:/qt/qml/rustinho/", (raiz / "app").as_uri() + "/")
        (mod / (nome + ".qml")).write_text(texto, encoding="utf-8")
        linhas.append(("singleton " if nome in UNICOS else "") + f"{nome} 1.0 {nome}.qml")
    (mod / "qmldir").write_text("\n".join(linhas) + "\n", encoding="utf-8")


def executar(cmd, env, parado, total=3000):
    """(código, saída). Sem código, o motivo de ter sido encerrado: `parado` segundos sem nenhuma linha nova.

    O tempo total não serve de limite para o que anda: no computador ocupado, um teste leva mais, e era interrompido no meio
    sem ter falhado. O que travou não escreve mais nada. O `total`, muito maior do que qualquer cena leva, só encerra a que
    escreve sem nunca acabar.
    """
    p = subprocess.Popen(cmd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    comeco = time.monotonic()
    linhas, ultima = [], [comeco]

    def ler():
        for linha in p.stdout:
            linhas.append(linha)
            ultima[0] = time.monotonic()
    leitor = threading.Thread(target=ler, daemon=True)
    leitor.start()
    parou = ""
    while not parou:
        try:
            p.wait(timeout=0.2)
            break
        except subprocess.TimeoutExpired:
            if time.monotonic() - ultima[0] > parado:
                parou = f"travou ({parado} s sem nenhuma linha nova)"
            elif time.monotonic() - comeco > total:
                parou = f"não acabou em {total} s"
    if parou:
        p.kill()
        p.wait()
    leitor.join(10)
    return parou or p.returncode, "".join(linhas)


def rodar(raiz, cena, api=API, extras=None, casos=(), desenho="software", escala="1", tempo=240, tolerar=(), total=3000):
    """Roda a cena e devolve 0 só se tudo passou e o QML não reclamou de nada. `tempo`: segundos sem nenhuma linha nova."""
    with TemporaryDirectory(prefix="rustinho-024-") as tmp:
        montar(raiz, tmp, api, extras)
        teste = Path(tmp) / "tst_024.qml"
        ajudas = "".join(texto for nome, texto in AJUDAS.items() if f"function {nome}(" not in cena)
        cena = cena.replace("when: windowShown\n", "when: windowShown\n" + ajudas, 1)
        teste.write_text(cena, encoding="utf-8")
        runner = os.environ.get("RUSTINHO_QMLTESTRUNNER", "/usr/lib/qt6/bin/qmltestrunner")
        codigo, saida = executar([runner, "-import", tmp, "-input", str(teste), *casos],
                                 dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND=desenho,
                                      QT_SCALE_FACTOR=escala, QML_DISABLE_DISK_CACHE="1"), tempo, total)
    print(saida, end="")
    if isinstance(codigo, str):
        print(f"REPROVADO: o programa de teste {codigo}")
        return 1
    # Morto por um sinal, o código é negativo, e o max() com as outras escalas o trocaria por zero.
    if codigo < 0:
        print(f"REPROVADO: o programa de teste caiu (sinal {-codigo})")
        return 1
    reclamou = [l for l in saida.splitlines() if ERROS.search(l) and not any(t in l for t in tolerar)]
    if codigo == 0 and reclamou:
        print("REPROVADO: o QML reclamou:\n  " + "\n  ".join(reclamou[:10]))
        return 1
    if codigo == 0 and not re.search(r"^Totals: \d+ passed, 0 failed, 0 skipped", saida, re.M):
        print("REPROVADO: resultado incompleto")
        return 1
    return codigo
