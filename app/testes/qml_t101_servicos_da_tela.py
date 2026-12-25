#!/usr/bin/env python3
"""T101 C1. Prova o singleton real com atendentes de teste e trechos reais do Main."""

import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

CASOS = [['atualizarEstado', '', 'false'], ['limparBuscaAntes', 'daSeta', 'false'], ['podeGerente', 'acao, consulta', 'false'], ['mesclarRascunho', 'base, anotado, atual', 'null'], ['guiar', 'campo, motivo, aoVoltar, textoSatisfeito', 'false'], ['guiaDestacar', 'item, rolagem, aoChegar, acesos', 'false'], ['concluirGuia', 'satisfeito', 'false'], ['iniciarValidacaoProgressiva', 'telaOrigem, obterPendencias', 'false'], ['ehReferenciaInconsistente', 'r', 'false'], ['oferecerReferencia', 'r, janelinha, aoVoltar, comMotivo', 'false'], ['janelinhaViva', 'p', 'false'], ['janelinhaFechando', 'p', 'false'], ['conferirToqueAgora', '', 'false'], ['abrir', 'tela, propriedades', 'undefined'], ['voltar', '', 'undefined'], ['retornar', 'daSeta', 'undefined'], ['substituir', 'tela, propriedades', 'undefined'], ['trocarPara', 'tela, propriedades', 'undefined'], ['abrirFuncao', 'item', 'undefined'], ['entrou', '', 'undefined'], ['trocarUsuario', 'aceitouPerda', 'undefined'], ['pedirSaida', 'tipo', 'undefined'], ['avisar', 'texto, tipo', 'undefined'], ['avisarVersoesConcorrentes', 'meus', 'undefined'], ['comGerente', 'acao, depois, desistiu', 'undefined'], ['comGerenteVarias', 'acoes, oQue, depois, desistiu', 'undefined'], ['chamarGerente', 'comando, dados, depois, chave', 'undefined'], ['chamarGerenteDemorado', 'comando, dados, texto, depois, chave', 'undefined'], ['confirmarSaidaTrabalhoDesativado', 'descricao, aoVoltar, alterado', 'undefined'], ['descartarTrabalhoDesativado', 'trabalhoId, descricao, depois', 'undefined'], ['retomarTrabalho', 'item', 'undefined'], ['retomarTrabalhoDesativado', 'item, motivo, depois', 'undefined'], ['escolherDoRascunho', 'conflitos, aoEscolher, aoDesistir', 'undefined'], ['confirmar', 'titulo, mensagem, textoBotao, funcao, tipo, enterConfirma', 'undefined'], ['confirmarComManter', 'titulo, mensagem, textoBotao, funcao, tipo, textoManter', 'undefined'], ['confirmarComOutro', 'titulo, mensagem, textoBotao, funcao, textoOutro, aoOutro, aoDesistir', 'undefined'], ['confirmarDescarteOuAnotar', 'titulo, mensagem, aoDescartar, anotar', 'undefined'], ['confirmarDescarteOuAnotarNaJanelinha', 'titulo, mensagem, janelinha, aoDescartar, anotar, noRascunhoDaTela', 'undefined'], ['rolarSuave', 'area, destinoY, opcoes', 'undefined'], ['rolarAteItem', 'area, item, folga, aoTerminar, aoAtualizar', 'undefined'], ['rolarAteIndice', 'lista, indice, modo, aoTerminar', 'undefined'], ['guiaAcender', 'acesos', 'undefined'], ['guiaIniciarRecargaLista', '', 'undefined'], ['guiaAtualizarRegistro', 'novoItem', 'undefined'], ['destacarAlvo', 'item, rolagem, aoChegar', 'undefined'], ['guiaOrientar', 'texto', 'undefined'], ['guiaFalhou', 'mensagem', 'undefined'], ['abandonarGuia', 'g', 'undefined'], ['reavaliarValidacaoProgressiva', 'telaOrigem, imediato', 'undefined'], ['encerrarValidacaoProgressiva', 'telaOrigem', 'undefined'], ['registrarJanelinha', 'p, aberta', 'undefined'], ['marcarFechando', 'p, fechando', 'undefined'], ['anotarToqueNoBotao', '', 'undefined'], ['registrarToqueNoBotao', 'botao', 'undefined'], ['lerCodigo', 'depois', 'undefined'], ['registrarQueda', 'ids', 'false'], ['limparAvisoQueda', '', 'undefined'], ['anotarFocoAdiado', 'nome', 'undefined']]
PROPRIEDADES = [['estado', 'var', '({})'], ['rascunhosDaQueda', 'var', '[]'], ['quedaConferida', 'bool', 'false'], ['guiaAtiva', 'var', 'null'], ['validacaoAtiva', 'var', 'null'], ['retornandoDeF11', 'bool', 'false'], ['movimentoAtivo', 'bool', 'false'], ['janelinhasAbertas', 'var', '[]'], ['fechandoParaGuia', 'bool', 'false'], ['janelinhasFechando', 'var', '[]'], ['descidaAnimando', 'bool', 'false'], ['descartandoCliqueNaLista', 'bool', 'false'], ['conferindoLinhaDoToque', 'bool', 'false'], ['descartandoCliqueNoMovimento', 'bool', 'false'], ['temJanelinhaAberta', 'bool', 'false'], ['textosDaTela', 'bool', 'false'], ['medirMovimento', 'bool', 'false'], ['activeFocusItem', 'Item', 'null']]
ROLAGENS = ['temRolagemPorItem', 'temRolagemSuave', 'temRolagemPorIndice']

QML = """
import QtQuick
import QtTest
import rustinho

TestCase {
    id: teste
    name: "T101ServicosDaTela"
    readonly property var casos: @CASOS_QML@
    readonly property var propriedades: @PROPRIEDADES_QML@
    readonly property var rolagens: @ROLAGENS_QML@
    property int callbacks: 0
    property int chamadasParciais: 0

    Item { id: campo }
    SignalSpy { id: foco; signalName: "activeFocusItemChanged" }
    SignalSpy { id: abertas; signalName: "janelinhasAbertasChanged" }

    QtObject {
        id: parcial
        function avisar(texto, tipo) {
            teste.chamadasParciais++
        }
        function chamarGerente(comando, dados, depois, chave) {
            teste.chamadasParciais++
            depois(dados)
        }
    }

    Item {
        id: falso
        @PROPRIEDADES_FALSO@
        property var retorno
        property var ultima
        property int chamadas: 0
        function receber(nome, args, receptor) {
            chamadas++
            ultima = { nome: nome, args: Array.from(args), receptor: receptor }
            return retorno
        }
        @FUNCOES_FALSO@
    }

    Component {
        id: leitor
        QtObject {
            @BINDINGS@
        }
    }

    Component {
        id: raiz
        Item {
            id: janela
            property bool abriuComServico: false
            property bool tinhaServicoAoMaximizar: false
            property bool textosDaTela: false
            property var estado: ({ origem: "Main" })
            property var rascunhosDaQueda: []
            property bool quedaConferida: false
            property int focosAdiados: 0
            property string ultimoFocoAdiado: ""
            property var passos: []
            onQuedaConferidaChanged: passos.push(["conferida", rascunhosDaQueda.length])
            onRascunhosDaQuedaChanged: passos.push(["ids", quedaConferida])
            function showMaximized() { tinhaServicoAoMaximizar = ServicosDaTela.estado === estado }
            function abrirBanco() { abriuComServico = ServicosDaTela.estado === estado }
            function anotarDesenho() {}
            function marcarDiagnostico(texto) {}
            @MAIN@
        }
    }

    function initTestCase() {
        verify(typeof ServicosDaTela !== "undefined", "T101_SINGLETON_AUSENTE")
        for (const nome of ["registrar", "desregistrar"].concat(casos.map(c => c[0])))
            verify(typeof ServicosDaTela[nome] === "function", "T101_FUNCAO_AUSENTE:" + nome)
    }

    function init() {
        callbacks = 0
        chamadasParciais = 0
        falso.chamadas = 0
        verify(!ServicosDaTela.disponivel)
    }

    function cleanup() {
        ServicosDaTela.desregistrar(falso)
        ServicosDaTela.desregistrar(parcial)
        foco.target = null
        abertas.target = null
        Api.tratarRespostaTrabalho = null
    }

    function callback() { callbacks++; return true }

    function argumentos(n) {
        return [campo, { aoTerminar: callback, aoAtualizar: callback }, callback,
                callback, "opcional", true, callback].slice(0, n)
    }

    function neutro(caso) {
        if (caso[2] === "false")
            return false
        if (caso[2] === "null")
            return null
        return undefined
    }

    function verificarPropriedadesNeutras(s) {
        for (const [nome, , esperado] of propriedades) {
            const v = s[nome]
            if (esperado === "({})")
                verify(v !== null && typeof v === "object" && Object.keys(v).length === 0, nome)
            else if (esperado === "[]")
                verify(Array.isArray(v) && v.length === 0, nome)
            else
                verify(v === (esperado === "false" ? false : null), nome)
        }
        for (const nome of rolagens)
            verify(s[nome] === false, nome)
    }

    function test_01_contrato() {
        const s = ServicosDaTela
        verificarPropriedadesNeutras(s)
        const geracao = s.geracao
        verify(s.registrar(null) === false)
        s.desregistrar(null)
        compare(s.geracao, geracao)
        for (const c of casos)
            verify(s[c[0]](...argumentos(c[1])) === neutro(c), c[0])
        compare(callbacks, 0)

        verify(s.registrar(parcial))
        verify(s.disponivel)
        verificarPropriedadesNeutras(s)
        for (const c of casos) {
            if (c[0] !== "avisar" && c[0] !== "chamarGerente")
                verify(s[c[0]](...argumentos(c[1])) === neutro(c), c[0])
        }
        wait(0)
        compare(chamadasParciais, 0, "nenhuma chamada anterior foi enfileirada")
        compare(callbacks, 0)
        verify(s.avisar("teste", "info") === undefined)
        const dados = { id: 7 }
        let recebido = null
        verify(s.chamarGerente("teste", dados, r => { recebido = r }) === undefined)
        verify(recebido === dados, "callback síncrono e resposta intacta")
        compare(chamadasParciais, 2)
        s.desregistrar(parcial)
        verificarPropriedadesNeutras(s)
    }

    function test_02_encaminhamento() {
        const s = ServicosDaTela
        verify(s.registrar(falso))
        const respostas = [true, false, null, undefined, { resultado: 12 }]
        let i = 0
        for (const [nome, n] of casos) {
            for (const quantidade of (n ? [n, n - 1] : [0])) {
                const args = argumentos(quantidade)
                falso.retorno = respostas[i % respostas.length]
                i++
                verify(s[nome](...args) === falso.retorno, nome + " retorno")
                compare(falso.chamadas, i, nome + " síncrono")
                compare(falso.ultima.nome, nome)
                verify(falso.ultima.receptor === falso, nome + " receptor")
                compare(falso.ultima.args.length, args.length, nome + " aridade")
                for (let j = 0; j < args.length; j++)
                    verify(falso.ultima.args[j] === args[j], nome + " argumento " + j)
            }
        }
        for (const nome of rolagens)
            verify(s[nome] === true, nome)
        compare(callbacks, 0)
        s.desregistrar(falso)
    }

    function test_03_reatividade() {
        const s = ServicosDaTela
        const tela = createTemporaryObject(leitor, teste)
        verify(tela !== null)
        verificarPropriedadesNeutras(tela)
        foco.target = s
        abertas.target = s
        verify(s.registrar(falso))
        foco.clear()
        abertas.clear()
        for (const [nome, tipo, neutro] of propriedades) {
            if (tipo === "bool")
                falso[nome] = true
            else if (tipo === "Item")
                falso[nome] = campo
            else
                falso[nome] = neutro === "[]" ? [campo] : { tela: campo }

            verify(tela[nome] === falso[nome], nome + " identidade e notificação")
        }
        compare(foco.count, 1)
        compare(abertas.count, 1)
        for (const nome of rolagens)
            verify(tela[nome] === true, nome)

        const geracao = s.geracao
        verify(s.registrar(falso))
        verify(!s.registrar(parcial))
        s.desregistrar(parcial)
        compare(s.geracao, geracao)
        Qt.callLater(() => {
            if (s.disponivel && s.geracao === geracao)
                s.avisar("ação da geração antiga")
        })
        s.desregistrar(falso)
        verificarPropriedadesNeutras(tela)
        verify(s.registrar(parcial))
        verify(s.geracao > geracao)
        falso.estado = { tela: null }
        verificarPropriedadesNeutras(tela)
        wait(0)
        compare(chamadasParciais, 0)
        s.desregistrar(parcial)
    }

    function test_05_declaracoes_do_main() {
        const main = @DECLARACOES_MAIN@
        const replica = @DECLARACOES_REPLICA@
        for (let i = 0; i < main.length; i++) {
            const mensagem = "T101_DECLARACAO_DIVERGENTE:" + main[i][0]
            verify(main[i][1].length === 1 && replica[i][1].length === 1, mensagem)
            compare(main[i][1][0], replica[i][1][0], mensagem)
        }
    }

    function test_04_main_e_gravacoes() {
        const s = ServicosDaTela
        const antes = s.geracao
        const primeiro = createTemporaryObject(raiz, teste)
        verify(primeiro !== null)
        verify(primeiro.tinhaServicoAoMaximizar && primeiro.abriuComServico,
               "T101_MAIN_SEM_REGISTRO")
        compare(s.geracao, antes + 1)
        compare(primeiro.passos, [["ids", false]], "atribuição inicial de rascunhosDaQueda")
        primeiro.passos = []
        const ids = ["a", "b"]
        verify(s.registrarQueda(ids) === true)
        verify(primeiro.rascunhosDaQueda === ids && s.rascunhosDaQueda === ids)
        verify(s.quedaConferida)
        compare(primeiro.passos, [["conferida", 0], ["ids", true]])
        verify(s.limparAvisoQueda() === undefined)
        compare(s.rascunhosDaQueda.length, 0)
        verify(s.quedaConferida)
        verify(s.anotarFocoAdiado("busca") === undefined)
        s.anotarFocoAdiado("nome")
        compare(primeiro.focosAdiados, 2)
        compare(primeiro.ultimoFocoAdiado, "nome")

        s.desregistrar(primeiro)
        const segundo = createTemporaryObject(raiz, teste)
        verify(segundo !== null && segundo.abriuComServico)
        const geracao = s.geracao
        primeiro.destroy()
        wait(0)
        compare(s.geracao, geracao)
        verify(s.estado === segundo.estado)
        segundo.destroy()
        tryCompare(s, "disponivel", false)
        compare(s.geracao, geracao + 1, "o desregistro veio do handler do Main")
        verificarPropriedadesNeutras(s)
    }
}
"""


def runner():
    candidatos = [
        os.environ.get("RUSTINHO_QMLTESTRUNNER"),
        str(Path(os.environ["QT_ROOT_DIR"]) / "bin/qmltestrunner") if os.environ.get("QT_ROOT_DIR") else None,
        "/usr/lib/qt6/bin/qmltestrunner",
        shutil.which("qmltestrunner6"),
        shutil.which("qmltestrunner"),
    ]
    for c in candidatos:
        if c and os.access(c, os.X_OK):
            return c
    sys.exit("INCONCLUSIVO T101: falta qmltestrunner do Qt 6")


def bloco(main, prefixo, obrigatorio):
    padrao = r"^    " + prefixo + r" \{\n.*?^    \}\n"
    encontrados = re.findall(padrao, main, re.M | re.S)
    if len(encontrados) != 1 and (encontrados or obrigatorio):
        sys.exit("INCONCLUSIVO T101: bloco do Main ausente ou ambíguo: " + prefixo)
    return encontrados[0] if encontrados else ""


def declaracoes_do_main(texto):
    declaracoes = []
    for nome in ("rascunhosDaQueda", "quedaConferida", "focosAdiados", "ultimoFocoAdiado"):
        padrao = (r"^[ \t]*((?:(?:readonly|required|default)[ \t]+)*"
                  rf"property[ \t]+\w+[ \t]+{nome}\b[^\n]*)$")
        linhas = [linha.strip() for linha in re.findall(padrao, texto, re.M)]
        declaracoes.append((nome, linhas))
    return declaracoes


def main():
    raiz = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    fonte = raiz / "app/base/ServicosDaTela.qml"
    build = (raiz / "app/build.rs").read_text(encoding="utf-8")
    linha = '    qml.push(QmlFile::from("base/ServicosDaTela.qml").singleton(true));'
    registrado = build.splitlines().count(linha) == 1
    main_qml = (raiz / "app/qml/Main.qml").read_text(encoding="utf-8")
    blocos = [bloco(main_qml, r"Component\.onCompleted:", True)]
    blocos.append(bloco(main_qml, r"Component\.onDestruction:", registrado))
    for nome in ("registrarQueda", "limparAvisoQueda", "anotarFocoAdiado"):
        blocos.append(bloco(main_qml, rf"function {nome}\([^)]*\)", registrado))

    falso = [
        f'function {nome}({args}) {{ return receber("{nome}", arguments, this) }}'
        for nome, args, _ in CASOS
    ]
    import json
    qml = QML
    for marca, texto in {
        "@CASOS_QML@": json.dumps([[n, len(a.split(", ")) if a else 0, v] for n, a, v in CASOS]),
        "@PROPRIEDADES_QML@": json.dumps(PROPRIEDADES),
        "@ROLAGENS_QML@": json.dumps(ROLAGENS),
        "@PROPRIEDADES_FALSO@": "\n        ".join(
            f"property {tipo} {nome}: {valor}" for nome, tipo, valor in PROPRIEDADES
        ),
        "@FUNCOES_FALSO@": "\n        ".join(falso),
        "@BINDINGS@": "\n            ".join(
            f"readonly property var {nome}: ServicosDaTela.{nome}"
            for nome in [p[0] for p in PROPRIEDADES] + ROLAGENS
        ),
        "@MAIN@": "\n".join(blocos),
        "@DECLARACOES_MAIN@": json.dumps(declaracoes_do_main(main_qml)),
        "@DECLARACOES_REPLICA@": json.dumps(declaracoes_do_main(QML)),
    }.items():
        qml = qml.replace(marca, texto)

    with tempfile.TemporaryDirectory(prefix="rustinho-t101-") as tmp:
        pasta = Path(tmp)
        mod = pasta / "rustinho"
        mod.mkdir()
        qmldir = ["module rustinho", "singleton Api 1.0 Api.qml", "singleton Tema 1.0 Tema.qml"]
        # Apenas as dependências de inicialização do Main são simuladas.
        for nome, propriedade in (("Api", "var tratarRespostaTrabalho"), ("Tema", "bool simularCelular")):
            (mod / (nome + ".qml")).write_text(
                f"pragma Singleton\nimport QtQuick\nQtObject {{ property {propriedade} }}\n",
                encoding="utf-8",
            )
        if registrado and fonte.is_file():
            shutil.copyfile(fonte, mod / fonte.name)
            qmldir.append("singleton ServicosDaTela 1.0 ServicosDaTela.qml")
        (mod / "qmldir").write_text("\n".join(qmldir) + "\n", encoding="utf-8")
        teste = pasta / "tst_t101.qml"
        teste.write_text(qml, encoding="utf-8")
        return subprocess.run(
            [runner(), "-import", str(pasta), "-input", str(teste)],
            env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QML_DISABLE_DISK_CACHE="1"),
        ).returncode


if __name__ == "__main__":
    raise SystemExit(main())
