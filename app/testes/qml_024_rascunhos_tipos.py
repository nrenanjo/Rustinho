#!/usr/bin/env python3
"""024 T001: em Rascunhos, cada tipo de trabalho mostra o nome e o desenho dele, sem um cobrir o outro.

Os tipos e os nomes saem do núcleo (`nucleo/src/recuperacao/mod.rs`): um tipo novo sem desenho na TelaRascunhos reprova
aqui. Abre a tela de verdade, larga e na largura do celular, com os meus rascunhos e os de quem foi desativado.

Uso: RUSTINHO_QMLTESTRUNNER=<qt>/bin/qmltestrunner python3 -I app/testes/qml_024_rascunhos_tipos.py [raiz] [opções]
"""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

NOVOS = {"importacao": "Importação de arquivos", "janelinha": "Anotação", "encomenda": "Encomenda", "financeiro": "Financeiro",
         "usuario": "Cadastro de usuário", "configuracoes": "Configurações"}
API = r'''pragma Singleton
import QtQuick
QtObject {
    property var trabalhos: []
    function chamar(comando, d) {
        if (comando !== "trabalho_listar")
            return { ok: false, erro: "Sem resposta de teste" }
        return { ok: true, dados: { meus: trabalhos, deOutroCaixa: [], relogioRecuado: false,
                 deUsuariosDesativados: trabalhos.map(t => Object.assign({ usuarioNome: "Bia" }, t)),
                 outrosAtivos: { usuariosComTrabalho: 0, totalTrabalhos: 0 } } }
    }
}
'''
CENA = r'''import QtQuick
import QtTest
import QtQuick.Controls.Basic
import rustinho

Item {
    readonly property var tipos: TIPOS
    ApplicationWindow {
        id: janela
        visible: true
        width: 1366
        height: 768
        color: Tema.fundo
        palette.window: color
        property var estado: ({ usuario: { id: "u", nome: "Ana" } })
        property var janelinhasAbertas: []
        function avisar(m) {}
        function avisarVersoesConcorrentes(m) {}
        function voltar() {}
        StackView { id: pilha; anchors.fill: parent }
        Component { id: rascunhos; TelaRascunhos {} }
    }
    TestCase {
        name: "RascunhosPorTipo"
        when: windowShown
        function initTestCase() { verify(ServicosDaTela.registrar(janela)) }
        function cleanupTestCase() { ServicosDaTela.desregistrar(janela) }
        function filhos(item, nome) {
            let achados = []
            for (const f of item.children) {
                if (f.objectName === nome)
                    achados.push(f)
                achados = achados.concat(filhos(f, nome))
            }
            return achados
        }
        function textos(item) {
            let achados = []
            for (const f of item.children) {
                if (f.visible && typeof f.text === "string" && f.font !== undefined && f.contentWidth > 0)
                    achados.push(f)
                achados = achados.concat(textos(f))
            }
            return achados
        }
        function test_cada_tipo_data() { return [{ tag: "computador", largura: 1366 }, { tag: "celular", largura: 340 }] }
        function test_cada_tipo(d) {
            janela.width = d.largura
            const lista = Object.keys(tipos).concat(["tipo_que_a_tela_nao_conhece"])
            Api.trabalhos = lista.map((t, i) => ({ id: "r" + i, tipo: t, tipoNome: tipos[t] || "Trabalho guardado", titulo: "Título " + i,
                                                   atualizadoTexto: "22/12 às 10:00", situacao: "aberto" }))
            const tela = pilha.push(rascunhos, {}, StackView.Immediate)
            wait(80)
            const icones = filhos(tela, "iconeDoRascunho")
            compare(icones.length, lista.length * 2, "um desenho por rascunho, nas duas listas")
            icones.forEach((icone, i) => {
                const tipo = lista[i % lista.length]
                // O ícone passou a morar num círculo dentro da LinhaBase.
                let linha = icone.parent
                while (linha && linha.modelData === undefined)
                    linha = linha.parent
                verify(linha)
                const desenho = icone.mapToItem(linha, 0, 0)
                verify(icone.visible && icone.width === 24 && icone.desenhos[icone.nome], tipo + " tem desenho: " + icone.nome)
                compare(icone.nome === "rascunho", tipos[tipo] === undefined, tipo + ": só o desconhecido usa o desenho dos Rascunhos")
                const nome = textos(linha).find(t => t.text.indexOf(tipos[tipo] || "Trabalho guardado") >= 0)
                verify(nome, tipo + " mostra o nome")
                for (const t of textos(linha)) {
                    const p = t.mapToItem(linha, 0, 0)
                    verify(p.x >= desenho.x + icone.width || p.y >= desenho.y + icone.height, tipo + ": o desenho não cobre " + t.text)
                }
                verify(desenho.y >= 0 && desenho.y + icone.height <= linha.height, tipo + ": o desenho cabe na linha")
            })
            // Tipos diferentes, desenhos diferentes: é isso que deixa achar num olhar.
            const usados = icones.slice(0, lista.length).map(i => i.nome)
            compare(new Set(usados).size, usados.length, "sem desenho repetido: " + usados)
            pilha.clear(StackView.Immediate)
        }
    }
}
'''


def tipos_do_nucleo(raiz):
    fonte = (raiz / "nucleo/src/recuperacao/mod.rs").read_text(encoding="utf-8")
    fonte = fonte.replace("TIPO_PENDENCIAS_XML,", '"pendencias_xml",').replace("TIPO_PENDENCIAS_XML =>", '"pendencias_xml" =>')
    lista = re.search(r"pub const TIPOS_VALIDOS: &\[&str\] = &\[(.*?)\n\];", fonte, re.S)[1]
    tipos = re.findall(r'^\s*"(\w+)",', lista, re.M)
    nomes = dict(re.findall(r'^\s*"(\w+)" => "([^"]+)",', re.search(r"pub fn nome_do_tipo.*?\n}", fonte, re.S)[0], re.M))
    return {t: nomes[t] for t in tipos}


def suite(raiz, tipos):
    fontes = {p.name: p.read_text(encoding="utf-8") for p in (raiz / "app/qml").glob("*.qml")}
    for nome in ("Tema", "Paleta019", "ServicosDaTela"):
        fontes[nome + ".qml"] = (raiz / "app/base" / (nome + ".qml")).read_text(encoding="utf-8")
    fontes["Api.qml"] = API
    fontes["Sistema.qml"] = "pragma Singleton\nimport QtQuick\nQtObject { }\n"
    modulo = ["module rustinho"]
    for arq in sorted(fontes):
        unico = "singleton " if arq[:-4] in ("Tema", "ServicosDaTela", "Api", "Sistema") else ""
        modulo.append(f"{unico}{arq[:-4]} 1.0 {arq}")
    fontes["qmldir"] = "\n".join(modulo) + "\n"
    cena = CENA.replace("TIPOS\n", "(" + json.dumps(tipos, ensure_ascii=False) + ")\n", 1)
    return {"tst_prova.qml": cena, **{"rustinho/" + k: v for k, v in fontes.items()}}


if __name__ == "__main__":
    args = sys.argv[1:]
    raiz = Path(args.pop(0)) if args and not args[0].startswith("-") else Path(__file__).resolve().parents[2]
    tipos = tipos_do_nucleo(raiz)
    faltam = {t: n for t, n in NOVOS.items() if tipos.get(t) != n}
    print("PASS   : o núcleo conhece os seis tipos novos" if not faltam else f"FAIL!  : o núcleo não conhece {faltam}")
    with TemporaryDirectory(prefix="024-rascunhos-") as tmp:
        pasta = Path(tmp)
        (pasta / "rustinho").mkdir()
        for nome, dados in suite(raiz, tipos).items():
            (pasta / nome).write_text(dados, encoding="utf-8")
        cmd = [os.environ["RUSTINHO_QMLTESTRUNNER"], "-import", tmp, "-input", str(pasta / "tst_prova.qml"), *args]
        saida = subprocess.call(cmd, env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software"))
    sys.exit(saida or (1 if faltam else 0))
