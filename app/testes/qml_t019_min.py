#!/usr/bin/env python3
import os
import shutil
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

CENA = """
import QtQuick
import QtTest
import QtQuick.Controls.Basic
import rustinho

Item {
    width: 720
    height: 540
    palette.window: Tema.fundo
    palette.highlight: Tema.azulEscuro
    palette.highlightedText: Tema.claro
    Loader { id: tela; width: parent.width; height: parent.height; z: -1 }
    ApplicationWindow {
        visible: false
        palette.window: Tema.fundo
        property var estado: ({})
        function podeGerente() { return true }
        function avisar() {}
        Loader { id: configuracoes; width: 1200; height: 760 }
    }
    Paleta019 { id: tabela }
    Rectangle {
        id: superficie
        width: parent.width
        height: 220
        color: Tema.pergaminho
        palette.window: color
        Titulo { id: titulo; text: "Título" }
        Nota { id: nota; y: 28; text: "Nota" }
        Rotulo { id: rotulo; y: 50; text: "Rótulo" }
        Botao { id: primario; y: 70; text: "Principal" }
        Seta { id: seta; x: 150; y: 70 }
        Campo { id: campo; objectName: "campo"; y: 115; width: 260; dica: "Exemplo" }
        Campo { id: fixo; objectName: "fixo"; x: 280; y: 115; width: 260; somenteLeitura: true; dica: "Exemplo" }
        Campo { id: busca; objectName: "busca"; y: 170; width: 260; icone: "busca"; dica: "Buscar" }
    }
    Painel { id: painel }
    Aparencia { id: seletor; y: 250; width: parent.width }

    TestCase {
        name: "Tema019"
        when: windowShown

        function test_cores_data() {
            return ["dely", "dely_noite", "cerejeira", "cerejeira_noite"].map(m => ({ tag: m }))
        }
        function contraste(a, b) {
            const x = tabela.luminancia(a) + 0.05
            const y = tabela.luminancia(b) + 0.05
            verify(Math.max(x, y) / Math.min(x, y) >= 4.5, "T019_CONTRASTE " + a + " / " + b)
        }
        function test_cores(d) {
            Tema.tema = d.tag
            const p = tabela.modos[d.tag.replace("_", "-")]
            verify(Qt.colorEqual(Tema.fundo, p.fundo), "T019_CORES " + d.tag)
            verify(Qt.colorEqual(Tema.pergaminho, p.painel), "Tema.pergaminho")
            verify(Qt.colorEqual(Tema.principal, p.acao), "Tema.principal")
            verify(Qt.colorEqual(Tema.foco, p.foco), "Tema.foco")
            verify(Qt.colorEqual(Tema.papel, p.campo), "Tema.papel")
            verify(Qt.colorEqual(Tema.buscaFundo, p.busca), "Tema.buscaFundo")
            verify(Qt.colorEqual(painel.cor, p.painel), "painel.cor")
            for (const sup of [p.fundo, p.painel, p.zebra, p.cabecalho, p.selecao]) {
                superficie.color = sup
                contraste(titulo.color, superficie.color)
                contraste(nota.color, superficie.color)
                contraste(rotulo.color, superficie.color)
                contraste(seta.cor, superficie.color)
                contraste(primario.corTexto, primario.background.color)
            }
            for (const item of [campo, fixo, busca]) {
                const caixa = findChild(item, item.objectName + "Caixa")
                verify(caixa !== null, "T019_CAIXA")
                compare(caixa.color, item.corDoCampo)
                contraste(item.entrada.color, caixa.color)
                contraste(item.entrada.placeholderTextColor, caixa.color)
                contraste(item.entrada.selectedTextColor, item.entrada.selectionColor)
            }
        }


        function procurar(item, predicado) {
            if (predicado(item))
                return item
            for (const filho of item.children) {
                const achado = procurar(filho, predicado)
                if (achado)
                    return achado
            }
            return null
        }
        function textoEm(item, busca) {
            const texto = procurar(item, i => i.text !== undefined && busca(i.text) && i.color !== undefined)
            verify(texto !== null, "T019_TEXTO")
            return texto
        }
        // Composição independente da implementada em Tema.
        function composto(cor, fundo) {
            return Qt.rgba(fundo.r + (cor.r - fundo.r) * cor.a,
                           fundo.g + (cor.g - fundo.g) * cor.a,
                           fundo.b + (cor.b - fundo.b) * cor.a, 1)
        }
        function medir(cor, fundo, caso) {
            const a = tabela.luminancia(cor) + 0.05
            const b = tabela.luminancia(fundo) + 0.05
            const razao = Math.max(a, b) / Math.min(a, b)
            verify(razao >= 4.5, caso + " " + Tema.tema + " " + razao.toFixed(3) + ":1")
        }
        function test_caixa_data() { return test_cores_data() }
        function test_caixa(d) {
            Tema.tema = d.tag
            tela.source = "rustinho/TelaCaixa.qml"
            compare(tela.status, Loader.Ready)
            const mov = { quando: "2026-12-19T10:00:00", tipo: "sangria", valor: "1,00", usuario: "Ana" }
            tela.item.estado = { aberto: true, caixa: "Caixa 1", historico: [], resumo: {
                sessao: { abertoEm: mov.quando, abertoPor: "Ana" }, porForma: [], recebidoPorForma: [],
                porUsuario: [], movimentos: [Object.assign({ motivo: "T019 Sangria 1" }, mov),
                                            Object.assign({ motivo: "T019 Sangria 2" }, mov)]
            } }
            const resultados = []
            for (const n of [1, 2]) {
                const texto = textoEm(tela.item, t => t.endsWith("T019 Sangria " + n + " · Ana"))
                const linha = texto.parent
                const faixa = linha.parent.parent
                resultados.push([texto.color, composto(linha.color, faixa.color)])
            }
            for (const [cor, fundo] of resultados)
                medir(cor, fundo, "T019_CAIXA")
        }
        function test_receber_data() { return test_cores_data() }
        function test_receber(d) {
            Tema.tema = d.tag
            tela.source = "rustinho/TelaReceber.qml"
            compare(tela.status, Loader.Ready)
            tela.item.clienteId = "cliente-prova"
            tela.item.conta = { nome: "Cliente T019", telefone: "1234", documento: "", parcelas: [],
                               recebimentos: [], situacao: { limite: 0, vencido: "0,00", emAberto: "1,00" } }
            const nome = textoEm(tela.item, t => t === "Cliente T019")
            const fundo = nome.parent.parent.parent.parent.color
            const base = composto(fundo, Tema.fundo)
            medir(nome.color, base, "T019_RECEBER")
            medir(textoEm(tela.item, t => t.startsWith("1234")).color, base, "T019_RECEBER_NOTA")
        }
        function test_gerente_data() { return test_cores_data() }
        function test_gerente(d) {
            Tema.tema = d.tag
            tela.source = "rustinho/TelaUsuarios.qml"
            compare(tela.status, Loader.Ready)
            const gerente = { id: "g1", nome: "Ana", ativo: true, gerente: true, comissao: "0,00" }
            tela.item.usuarios = [gerente]
            tela.item.editar(gerente)
            for (const ativo of [true, false]) {
                const u = Object.assign({}, gerente, { ativo: ativo })
                tela.item.usuarios = [u]
                tela.item.editando = u
                const lista = findChild(tela.item, "listaDeUsuarios")
                tryVerify(() => lista.itemAtIndex(0) !== null)
                const linha = lista.itemAtIndex(0)
                compare(linha.aberto, true)
                const rotulo = textoEm(linha, t => t === "Gerente")
                const chip = rotulo.parent
                const opaco = composto(chip.color, Tema.roxo ? Tema.papel : linha.color)
                const alfa = linha.opacity
                const fundo = composto(Qt.rgba(opaco.r, opaco.g, opaco.b, alfa), Tema.fundo)
                const cor = rotulo.color
                medir(composto(Qt.rgba(cor.r, cor.g, cor.b, alfa), Tema.fundo), fundo, "T019_GERENTE")
            }
        }
        function test_sugestao_data() { return test_cores_data() }
        function test_sugestao(d) {
            Tema.tema = d.tag
            campo.sugestoes = ["Marca T019"]
            campo.entrada.forceActiveFocus()
            campo.entrada.text = "Mar"
            campo.filtrar()
            verify(campo.entrada.activeFocus, "T019_FOCO")
            keyClick(Qt.Key_Down)
            const opcao = procurar(campo.Window.window.contentItem, i => i.highlighted === true && i.text === "Marca T019")
            verify(opcao !== null, "T019_OPCAO_DESTACADA")
            medir(opcao.contentItem.color, opcao.background.color, "T019_SUGESTAO")
        }
        function cleanup() {
            tela.source = ""
            configuracoes.source = ""
            campo.sugestoes = []
            campo.entrada.text = ""
            campo.filtrar()
        }


        function sobreDoItem(item) {
            if (!item)
                return Tema.fundo
            const base = sobreDoItem(item.parent)
            return item.radius !== undefined && item.color !== undefined
                   ? composto(item.color, base) : base
        }

        function verificarTexto(item, rotulo) {
            const base = sobreDoItem(item.parent)
            const botao = item.tipo !== undefined
            const fundo = botao ? composto(item.background.color, base) : base
            let alfa = 1
            for (let p = item; p; p = p.parent)
                alfa *= p.opacity
            const tinta = botao ? item.corTexto : item.color
            medir(composto(Qt.rgba(tinta.r, tinta.g, tinta.b, tinta.a * alfa), fundo),
                  fundo, "T019_SUPERFICIE " + rotulo)
        }

        function abrir(nome) {
            tela.source = "rustinho/" + nome + ".qml"
            compare(tela.status, Loader.Ready)
            return tela.item
        }

        function test_historico_data() { return test_cores_data() }
        function test_historico(d) {
            Tema.tema = d.tag
            const caixa = abrir("TelaCaixa")
            const hist = { abertoEm: "2026-12-19T10:00:00", abertoPor: "Ana" }
            caixa.estado = { aberto: false, caixa: "Caixa 1", historico: [hist, hist] }
            const itens = botoes(caixa).filter(b => b.text === "Imprimir" && b.visible)
            compare(itens.length, 2)
            for (const btn of itens)
                verificarTexto(btn, "Imprimir")
        }

        function test_pagamentos_data() { return test_cores_data() }
        function test_pagamentos(d) {
            Tema.tema = d.tag
            const receber = abrir("TelaReceber")
            const pago = { quando: "2026-12-19T10:00:00", valor: "1,00",
                           estornavel: true, estornado: false }
            receber.clienteId = "teste"
            receber.conta = { nome: "Ana", telefone: "", documento: "", parcelas: [],
                              recebimentos: [pago, Object.assign({}, pago, {estornado: true})],
                              situacao: { limite: 0, vencido: "0,00", emAberto: "1,00" } }
            const itens = botoes(receber).filter(b => b.text === "Recibo" && b.visible)
            compare(itens.length, 2)
            for (const btn of itens)
                verificarTexto(btn, "Recibo")
        }

        function test_extrato_data() { return test_cores_data() }
        function test_extrato(d) {
            Tema.tema = d.tag
            const contas = abrir("SecaoContas")
            contas.contas = [{ nome: "Conta da loja", ativo: true, id: "caixa-geral",
                               saldo: "12", saldoInicial: "2" }]
            for (const prefixo of ["Conta da loja", "Saldo inicial"])
                verificarTexto(textoEm(contas, t => t.startsWith(prefixo)), prefixo)
            const editar = botoes(contas).find(b => b.text === "Editar" && b.visible)
            verify(editar !== undefined)
            verificarTexto(editar, "Editar")
        }

        function test_fluxo_data() { return test_cores_data() }
        function test_fluxo(d) {
            Tema.tema = d.tag
            const fluxo = abrir("SecaoFluxo")
            verificarTexto(textoEm(fluxo, t => t.startsWith("Começa com o saldo")), "Fluxo")
        }

        function test_convite_data() { return test_cores_data() }
        function test_convite(d) {
            Tema.tema = d.tag
            configuracoes.source = "rustinho/TelaConfiguracoes.qml"
            compare(configuracoes.status, Loader.Ready)
            const config = configuracoes.item
            config.conviteGerado = { nome: "Outro caixa", convite: "T019", expiraEmTexto: "12:00", qr: "" }
            verificarTexto(textoEm(config, t => t.startsWith("Vale até")), "Convite")
        }

        function test_pares_data() { return test_cores_data() }
        function test_pares(d) {
            Tema.tema = d.tag
            const p = tabela.modos[d.tag.replace("_", "-")]
            const superficies = ["fundo", "painel", "campo", "zebra", "cabecalho", "selecao", "busca", "acao"]
                .map(k => Qt.lighter(p[k], 1))
            const velas = [0.16, 0.18, 0.25, 0.28, 0.3, 0.35, 0.4, 0.42, 0.45, 0.5, 0.55, 0.6, 0.75, 0.8].map(n => Tema.vela(n))
            const pares = velas.concat([Qt.rgba(0, 0, 0, 0), Tema.papel])
            for (const camada of pares)
                for (const par of [false, true])
                    superficies.push(Tema.faixa(par, camada, camada))
            for (const vela of velas)
                superficies.push(vela)
            superficies.push(Tema.chipAtual)
            for (const fundo of superficies) {
                verify(fundo.a === 1, "T019_SUPERFICIE opacidade " + d.tag + " " + fundo)
                for (const tinta of [Tema.tintaNo(fundo), Tema.tintaSuaveNo(fundo), Tema.apagadoNo(fundo)])
                    medir(tinta, fundo, "T019_SUPERFICIE papel")
            }
            for (const camada of [Qt.rgba(0, 0, 0, 0), Tema.sombra(0.07), Tema.sombra(0.13)])
                for (const fundo of superficies) {
                    const real = composto(camada, fundo)
                    medir(Tema.tintaNo(Tema.superficie(camada, fundo)), real, "T019_SUPERFICIE composta")
                }
            for (const fundo of [Tema.azul, Tema.pergaminho, Tema.papel, Tema.rosa, ...velas]) {
                medir(Tema.tinta, fundo, "T019_SUPERFICIE tinta direta")
                medir(Tema.tintaSuave, fundo, "T019_SUPERFICIE tinta suave direta")
            }
            for (const fundo of [Tema.principal, Tema.principalSobre, Tema.principalBaixo,
                                Tema.vermelho, Tema.perigoSobre, Tema.perigoBaixo, Tema.chipAtual])
                medir(Tema.tintaAtual, fundo, "T019_SUPERFICIE texto ativo")
            for (const fundo of [Tema.botao, Tema.botaoSobre, Tema.botaoBaixo])
                medir(Tema.tintaBotao, fundo, "T019_SUPERFICIE botão secundário")
            medir(Tema.buscaTexto, Tema.buscaFundo, "T019_SUPERFICIE busca")
            medir(Tema.buscaDica, Tema.buscaFundo, "T019_SUPERFICIE dica de busca")
        }


        function linhaDaLista(telaAberta, nome, indice) {
            const lista = findChild(telaAberta, nome)
            verify(lista !== null, nome)
            lista.forceLayout()
            tryVerify(() => lista.itemAtIndex(indice) !== null)
            return lista.itemAtIndex(indice)
        }

        function test_extrato_estornado_data() { return test_cores_data() }
        function test_extrato_estornado(d) {
            Tema.tema = d.tag
            const contas = abrir("SecaoContas")
            contas.contas = [{ id: "caixa-geral", nome: "Caixa", ativo: true, saldo: "12", saldoInicial: "2" }]
            const mov = { data: "19/12/2026", descricao: "Entrada", tipo: "Recebimento",
                          entrada: true, estornavel: false, valor: "1,00", saldo: "12" }
            contas.extrato = { linhas: [mov, Object.assign({}, mov, {estornado: true, motivoEstorno: "Teste"})] }
            const linha = linhaDaLista(contas, "listaDoExtrato", 1)
            for (const trecho of ["+ R$ 1,00", "19/12/2026", "Entrada", "ESTORNADO: Teste"])
                verificarTexto(textoEm(linha, t => t.includes(trecho)), "T019_ESTORNADO " + trecho)
        }

        function test_item_devolvido_data() { return test_cores_data() }
        function test_item_devolvido(d) {
            Tema.tema = d.tag
            const peca = { vendaItemId: "1", descricao: "Peça de prova", codigo: "001", vendido: "1",
                           unidade: "un", devolvido: "", valorUnitario: "1,00", pode: "1" }
            const devolvida = Object.assign({}, peca, {vendaItemId: "2", pode: "0", devolvido: "1"})
            Api.vendaProva = { numero: "1", situacao: "concluida", crediarioAberto: "0,00",
                               itens: [peca, devolvida] }
            const telaDevolucao = abrir("TelaDevolucao")
            const linha = linhaDaLista(telaDevolucao, "listaDaDevolucao", 1)
            for (const trecho of ["já voltou tudo", "Peça de prova", "cód. 001"])
                verificarTexto(textoEm(linha, t => t.includes(trecho)), "T019_DEVOLVIDO " + trecho)
        }

        function test_vales_data() { return test_cores_data() }
        function test_vales(d) {
            Tema.tema = d.tag
            const trocas = abrir("TelaTrocas")
            trocas.secao = "vales"
            const vale = { id: "1", numero: "1", cliente: "Ana", saldo: "1,00", valor: "1,00", caixa: "Caixa" }
            trocas.vales = [vale, Object.assign({}, vale, {id: "2", numero: "2"})]
            const a = linhaDaLista(trocas, "listaDeVales", 0)
            const b = linhaDaLista(trocas, "listaDeVales", 1)
            verify(!Qt.colorEqual(a.color, b.color), "T019_VALES")
            for (const linha of [a, b])
                for (const trecho of ["nº ", "Ana", "Caixa", "R$ 1,00"])
                    verificarTexto(textoEm(linha, t => t.includes(trecho)), "T019_VALES " + trecho)
        }

        function botoes(item) {
            let achados = []
            for (const filho of item.children) {
                if (filho.tipo !== undefined && filho.text)
                    achados.push(filho)
                achados = achados.concat(botoes(filho))
            }
            return achados
        }
        function test_gravacao() {
            Tema.tema = "dely"
            Tema.modoMovimento = "ligado"
            const opcoes = botoes(seletor)
            verify(opcoes.map(b => b.text).join("|") === "Dely|Dely noite|Cerejeira|Cerejeira noite",
                   "T019_OPCOES")
            Api.recusar = true
            mouseClick(opcoes[3])
            verify(Api.temaAoGravar === "dely" && Tema.tema === "dely", "T019_ORDEM")
            Api.recusar = false
            mouseClick(opcoes[3])
            compare(Api.comando, "aparencia_salvar")
            compare(Api.temaAoGravar, "dely")
            compare(Tema.tema, "cerejeira_noite")
            compare(Tema.modoMovimento, "ligado")
        }
    }
}
"""

API = """pragma Singleton
import QtQuick
import rustinho
QtObject {
    signal esperaComecou(string texto)
    signal esperaTerminou()
    signal gravou()
    property bool recusar: false
    property string temaAoGravar
    property string comando
    property var vendaProva
    function novaChave() { return "prova" }
    function chamar(cmd, dados) {
        if (cmd === "devolucao_venda")
            return { ok: true, dados: vendaProva }
        if (cmd === "devolucao_calcular")
            return { ok: true, dados: null }
        if (cmd === "usuarios_listar")
            return { ok: true, dados: [] }
        if (cmd !== "aparencia_salvar")
            return { ok: false, erro: "Prova" }
        comando = cmd
        temaAoGravar = Tema.tema
        return recusar ? {ok: false, erro: "Recusado"} : {ok: true, dados: dados}
    }
}
"""

raiz = Path(sys.argv[1])
with TemporaryDirectory(prefix="t019-qml-") as pasta:
    pasta = Path(pasta)
    mod = pasta / "rustinho"
    mod.mkdir()
    qmldir = ["module rustinho", "singleton Tema 1.0 Tema.qml", "singleton Api 1.0 Api.qml"]
    for nome in ("Tema", "Paleta019"):
        arq = nome + ".qml"
        shutil.copyfile(raiz / "app/base" / arq, mod / arq)
    qmldir.append("Paleta019 1.0 Paleta019.qml")
    shutil.copyfile(raiz / "app/base/ServicosDaTela.qml", mod / "ServicosDaTela.qml")
    qmldir.append("singleton ServicosDaTela 1.0 ServicosDaTela.qml")
    for fonte in (raiz / "app/qml").glob("*.qml"):
        shutil.copyfile(fonte, mod / fonte.name)
        qmldir.append(f"{fonte.stem} 1.0 {fonte.name}")
    (mod / "qmldir").write_text("\n".join(qmldir) + "\n", encoding="utf-8")
    (mod / "Api.qml").write_text(API, encoding="utf-8")
    teste = pasta / "tst_tema019.qml"
    teste.write_text(CENA, encoding="utf-8")
    r = subprocess.run([os.environ["RUSTINHO_QMLTESTRUNNER"], "-import", str(pasta),
                        "-input", str(teste), *sys.argv[2:]],
                       env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software"))
raise SystemExit(r.returncode)
