#!/usr/bin/env python3
import os
from pathlib import Path
import re
import shutil
import subprocess as sp
import sys
import tempfile

def campos(s):
    s = re.sub(r'"(?:\\.|[^"\\])*"|//[^\n]*|/\*.*?\*/',
               lambda m: m[0] if m[0][0] == '"' else ' ', s, flags=re.S)
    for m in re.finditer(r'\b(Campo|AreaTexto)\s*\{', s):
        nivel, topo = 1, []
        for t in re.finditer(r'"(?:\\.|[^"\\])*"|[{}]|[^"{}]+', s[m.end():]):
            v = t[0]
            nivel += (v == "{") - (v == "}")
            if not nivel:
                break
            if nivel == 1:
                topo.append(v)
        corpo = "".join(topo)
        ident = re.search(r'\bid:\s*(\w+)', corpo)
        obj = re.search(r'\bobjectName:\s*"(\w+)"', corpo)
        nome = ident[1] if ident else "@" + obj[1] if obj else "?"
        valores = re.findall(r'\bcorretor\s*:\s*([^;\n]+)', corpo)
        yield m[1], nome, valores


def tabela(mapa):
    for linha in mapa.splitlines():
        tela, cmd, *ids = linha.split()
        for ident in ids:
            yield (tela, ident), cmd.replace("+", " ")


fixo = """AjusteEstoque quantidade motivo
BlocoDaSenha campoDaSenha
CampoNumero campoNumero
DescartarPendencia motivo
EscolherPeca busca
EscolherUnidade sigla_ descricao
JanelaDaSaida senhaDela novaDela novaDela2 senha operador operador2
JanelaOfertasDePermissoes senha
LinhaAplicacao campoMontadora campoModelo campoMotor campoAnoInicio campoAnoFim
LinhaCarrinho quantidade preco desconto
LinhaEquivalente campoMarca campoCodigo
LinhaItemCompra fator
LinhaPreco lucro preco
LinhaRegraSt campoCest campoDe campoAte campoDescricao campoFonte campoDispositivo
LinhaVeiculo campoPlaca campoDescricao
MetasDre valor
PainelCheques numero banco quantidade bomPara
PendenciasDaImportacao busca nome codigo unidade barras
PerguntaMotivo campo
SecaoBackup pasta hora dias senhaOutra
SecaoCheques busca dMotivo
SecaoComissoes de ate vencimento
SecaoComprar busca dias
SecaoContas cNome cInicial mDescricao mValor mData tValor tData tDescricao real
SecaoEncomendas busca nCliente nTelefone nPeca nQtd nObs
SecaoFluxo de ate
SecaoIndicadores busca
SecaoNotasFiscais campoBusca confirmaProducao senhaTroca
SecaoPagar busca lDescricao lDocumento campoFornecedor lValor lParcelas lVencimento lCompetencia pValor pJuros pDesconto pData pCheque cDescricao cDocumento cValor cVencimento cCompetencia cObs nomeCat nova
SecaoParados busca dias
SecaoVendidos busca
TelaBoasVindas loja caixa nome senha senha2 senhaCopia
TelaCaixa trocoInicial valorMov motivoMov contado ~obs
TelaCompra freteExtra ~observacoes protocoloConferido quandoConferido senhaConferencia motivoEstorno
TelaCompras busca
TelaConfiguracoes campoSenhaGerente loja caixa cnpjLoja enderecoLoja telefoneLoja atual nova nova2 nomeTabela lucroTabela lucroServico validadeOrc multa jurosMes carencia ~rodapeVenda ~rodapeOrcamento ~rodapeOs syncEnderecos syncInterfaces codigoNovo nomeNovo @conviteGerado @codigoDesteCaixa conviteRecebido enderecoDaLoja nomeCaixaNovo filtroAuditoria
TelaDevolucao quantidade motivo
TelaEntrar senha
TelaEtiquetas busca @campoQuantidadeEtiqueta ajusteX ajusteY
TelaFiscal senhaLiga
TelaInicio busca
TelaJuntar campoCodigo convite endereco
TelaOrcamentos busca
TelaOrdem placa veiculo km cliente telefone ~defeito ~diagnostico previsao ~observacoes descricaoServico qtdItem precoItem ? desconto
TelaOrdens busca
TelaPainel de ate
TelaPeca nome codigo codigoBarras codigoOriginal marca unidade categoria variacao peso descontoMaximo comissao ~observacoes campoCusto ofertaPreco ofertaAte estoqueInicial estoqueMinimo local campoCodigoFornecedor ncm cest anpCodigo anpDescricao ~servicoDescricao varAtual varNova
TelaPecas busca
TelaPessoa documento nome codigo fantasia ie cep logradouro numero complemento bairro municipio celular telefone email limite diaVencimento ~observacoes
TelaPessoas busca
TelaReceber busca juros desconto valor campoCliente descricao valorDivida parcelas vencimento
TelaTrocas busca
TelaUsuarios nome comissao senha senha2 senhaGerente
TelaVenda motivo
TelaVender busca campoCliente descontoTotal campoVale valor campoParcelas campoVencimento validade ~obsOrcamento"""
mapa = """AjusteEstoque estoque_ajustar motivo
EscolherUnidade unidade_salvar descricao
LinhaAplicacao produto_salvar campoMontadora campoModelo campoMotor
LinhaEquivalente produto_salvar campoMarca
LinhaRegraSt fiscal_regra_salvar campoDescricao campoFonte campoDispositivo
LinhaVeiculo pessoa_salvar campoDescricao
PainelCheques venda_concluir+receber_baixar banco
PerguntaMotivo * campo
SecaoCheques cheque_devolver dMotivo
SecaoContas conta_loja_salvar cNome
SecaoContas movimento_lancar mDescricao
SecaoContas transferir tDescricao
SecaoEncomendas encomenda_criar nPeca nObs
SecaoPagar pagar_lancar lDescricao
SecaoPagar pagar_alterar cDescricao cObs
SecaoPagar categoria_salvar nomeCat nova
TelaCaixa caixa_movimentar motivoMov
TelaCaixa caixa_fechar obs
TelaCompra compra_lancar observacoes
TelaCompra compra_estornar motivoEstorno
TelaConfiguracoes config_salvar loja caixa enderecoLoja nomeTabela rodapeVenda rodapeOrcamento rodapeOs
TelaDevolucao devolucao_gravar motivo
TelaOrdem os_salvar veiculo defeito diagnostico observacoes descricaoServico
TelaPeca produto_salvar nome marca categoria variacao observacoes local
TelaPeca produto_variacao_criar varAtual varNova
TelaPessoa pessoa_salvar nome fantasia logradouro complemento bairro municipio observacoes
TelaReceber receber_lancar descricao
TelaUsuarios usuario_salvar nome
TelaVenda venda_cancelar motivo
TelaVender orcamento_salvar obsOrcamento"""
app = Path(sys.argv[1]) / "app"


def inventario():
    esperada = dict(tabela(mapa))
    peca = (app / "qml/TelaPeca.qml").read_text()
    bloco = peca.split("function camposFiscais()",1)[1].split("}",1)[0]
    fiscais = set(re.findall(r'\[(\w+),\s*"', bloco)) | {
        "servicoDescricao","anpDescricao","anpCodigo","ncm","cest","origem","csosn"}
    for _, nome, valores in campos(peca):
        if nome in fiscais and (valores or ("TelaPeca",nome) in esperada):
            sys.exit("T079_FISCAL " + nome)
    linhas = []
    erros = []
    for f in sorted((app / "qml").rglob("*.qml")):
        ids = []
        for tipo, nome, valores in campos(f.read_text()):
            ids.append(("~" if tipo == "AreaTexto" else "") + nome)
            cmd = esperada.pop((f.stem, nome), None)
            if valores != (['"' + cmd + '"'] if cmd else []):
                erros.append((f.name, nome, valores, cmd))
        if ids:
            linhas.append(" ".join([f.stem] + ids))
    if linhas != fixo.splitlines() or erros or esperada:
        sys.exit("T079_INVENTARIO " + str((erros, esperada, set(linhas) ^ set(fixo.splitlines()))))
    if "corretor" in (app / "base/Api.qml").read_text().lower():
        sys.exit("Api conhece o corretor")
    print("T079_INVENTARIO_OK")


SISTEMA = """pragma Singleton
import QtQuick
QtObject {
    signal terminou(int pedido, string resposta)
    signal consultado(string canal, int pedido, string resposta)
    property var pedidos: []
    property var chamadas: []
    property int seq: 0
    property bool falhar: false
    property bool recusar: false
    property bool ligado: true
    property int recusas: 0
    property bool invalida: false
    function chamar(cmd, json) {
        const d = JSON.parse(json)
        chamadas.push({cmd: cmd, d: d})
        if (cmd === "corretor_ler" && recusas > 0) {
            --recusas
            return JSON.stringify({ok:false,erro:"ocupado"})
        }
        if (cmd === "corretor_ler" && invalida)
            return JSON.stringify({ok:true,dados:{ligado:"nao"}})
        if (cmd === "corretor_ler")
            return JSON.stringify({ok:true, dados:{ligado:ligado, ptBr:true, enUs:true, aprendidas:[]}})
        if (cmd === "corretor_aprender" && falhar) {
            falhar = false
            throw Error("aprendizado interrompido")
        }
        return JSON.stringify({ok:!recusar, erro:"recusado", dados:{id:"resposta", aprendidas:[]}})
    }
    function chamar_demorado(cmd, json) { return ++seq }
    function consultar(canal, cmd, json) {
        pedidos.push({canal:canal, n:++seq, cmd:cmd, d:JSON.parse(json)})
        return seq
    }
    function enviar(p, lista, erros, palavra) {
        consultado(p.canal, p.n, JSON.stringify({ok:true, dados:{
            ligado:true, sugestoes:lista || [], erradas:erros || [], palavra:palavra || null}}))
    }
}
"""

BASE = """import QtQuick
import QtTest
import rustinho
Item {
    id: raiz
    width: 320
    height: 540
    property int voltou: 0
    property int gravacoes: 0
    property bool quebrar: false
    Keys.onEscapePressed: evento => { ++voltou; evento.accepted = true }
    Connections {
        target: Api
        ignoreUnknownSignals: true
        function onGravou() { ++raiz.gravacoes }
        function onGravouRegistro(comando, documento) {
            if (raiz.quebrar) throw Error("ouvinte T079")
        }
    }
    Campo { id: f; y:100; width:304 }
    Campo { id: g; y:200; width:304 }
    AreaTexto { id: a; y:310; width:304 }
    Component { id: avulso; Campo { width:240 } }
    Component {
        id: registro
        Item {
            id: tela
            anchors.fill: parent
            property string osId: "17"
            property var modelData: ({id:"42"})
            property alias nova: nova
            property alias nomeCat: nomeCat
            property alias veiculo: veiculo
            property bool carro: true
            Campo { id: nova; width:300; y:80; @NOVA@ }
            Campo { id: nomeCat; width:300; y:180; @NOMECAT@ }
            Item {
                visible: tela.carro
                Campo { id: veiculo; width:300; y:280; @VEICULO@ }
            }
        }
    }
    TestCase {
        name: "Grafia"
        when: windowShown
        function init() {
            verify(f.corretor !== undefined, "T079_SEM_MODULO")
            raiz.voltou = raiz.gravacoes = 0
            raiz.quebrar = Sistema.falhar = Sistema.recusar = false
            for (const x of [f,g,a]) {
                x.corretor = ""
                x.visible = true
                x.texto = ""
            }
            if ("valorEnviado" in f) {
                f.valorEnviado = d => d.nome
                g.valorEnviado = d => d.motivo
                a.valorEnviado = d => d.obs
            }
            f.corretor = "salvar outro"
            f.entrada.forceActiveFocus()
            tryCompare(f.entrada, "activeFocus", true)
            wait(5)
            Sistema.chamadas = []
            Sistema.pedidos = []
        }
        function cleanup() {
            raiz.quebrar = false
            Tema.tema = "dely"
            Sistema.ligado = true
            Sistema.recusas = 0
            Sistema.invalida = false
            if (typeof PreferenciasCorretor !== "undefined") {
                PreferenciasCorretor.limpar()
                PreferenciasCorretor.iniciar()
            }
            if (f.corretor !== undefined) {
                f.corretor = g.corretor = a.corretor = ""
                wait(5)
            }
        }
        function chamadas(cmd) { return Sistema.chamadas.filter(x => x.cmd === cmd).map(x => x.d) }
        function usos() { return chamadas("corretor_aprender") }
        function digitar(x, texto) {
            x.entrada.forceActiveFocus()
            for (const letra of texto)
                keyClick(letra.toUpperCase().charCodeAt(0))
            compare(x.texto, texto)
        }
        function salvar() { verify(Api.gravar("salvar", {id:"p",nome:f.texto,motivo:g.texto,obs:a.texto}).ok) }
@CASOS@
    }
}
"""

CASOS = """
        function pedido(t) {
            tryVerify(() => Sistema.pedidos.some(p => p.d.texto === t))
            const p = Sistema.pedidos.filter(p => p.d.texto === t).pop()
            compare(p.cmd, "corretor_sugerir")
            return p
        }
        function itens() {
            return ["auto", "automóvel", "automação", "extra"].map((t,i) =>
                ({texto:t, inicio:0, fim:3, aprendida:i===0, chave:i===0 ? "auto" : null}))
        }
        // As palavras da lista só vão para o lugar no quadro seguinte: antes dele, ficam uma por cima da outra, e o clique na
        // primeira acertava a segunda.
        function noLugar() {
            wait(40)
            verify(waitForPolish(f.Window.window, 20000), "a lista de palavras não terminou de se arrumar")
        }
        function abrir(x) {
            digitar(x,"aut")
            const p = pedido("aut")
            compare(p.d.cursor,3)
            Sistema.enviar(p,itens())
            const c = x.moduloCorretor.item
            tryVerify(() => c.aberto && c.opcoes.count > 0)
            noLugar()
            return c
        }
        function test_00_ponta() {
            const c = abrir(f)
            const ponta = findChild(c, "pontaCorretor")
            verify(ponta && ponta.visible && ponta.width >= 18, "T079_PONTA")
        }
        function test_01_limite() {
            digitar(f,"au")
            Sistema.enviar(pedido("au"),[])
            const c = f.moduloCorretor.item
            verify(!c.aberto)
            keyClick(Qt.Key_T)
            Sistema.enviar(pedido("aut"),itens())
            tryCompare(c.opcoes,"count",3)
            verify(c.opcoes.itemAt(0).visible)
            verify(c.opcoes.itemAt(0).mapToItem(f,0,0).y < 0)
        }
        function test_02_tab() {
            abrir(f)
            keyClick(Qt.Key_Tab)
            compare(f.texto,"auto","T079_TAB")
            verify(f.entrada.activeFocus)
        }
        // A sugestão aceita chega à tela como texto da pessoa: é o `editado` que a leva ao rascunho e ao item.
        function test_28_aceitarAvisaATela() {
            for (const [x, como, maiusculas] of [[f,"Tab",false], [f,"clique",false], [f,"Tab",true],
                                                 [a,"Tab",false], [a,"clique",false]]) {
                const caso = " " + (x === f ? "Campo " : "AreaTexto ") + como + (maiusculas ? " maiúsculas" : "")
                const naTela = []
                const anotar = () => naTela.push(x.texto)
                x.texto = ""
                f.maiusculas = maiusculas
                x.corretor = "salvar"
                Sistema.chamadas = []
                Sistema.pedidos = []
                x.editado.connect(anotar)
                try {
                    x.entrada.forceActiveFocus()
                    for (const letra of "aut")
                        keyClick(letra.toUpperCase().charCodeAt(0))
                    compare(naTela.length, 3, "cada tecla avisa" + caso)
                    Sistema.enviar(pedido(x.texto), itens())
                    const c = x.moduloCorretor.item
                    tryVerify(() => c.aberto && c.opcoes.count > 0)
                    noLugar()
                    if (como === "Tab")
                        keyClick(Qt.Key_Tab)
                    else
                        mouseClick(c.opcoes.itemAt(0))
                    const certo = maiusculas ? "AUTO" : "auto"
                    compare(x.texto, certo, caso)
                    compare(naTela[naTela.length - 1], certo, "T079_ACEITA_NAO_CHEGA_A_TELA" + caso)
                    salvar()
                    compare(usos().length, 1, caso)
                    compare(usos()[0].textos, [certo], caso)
                } finally {
                    x.editado.disconnect(anotar)
                    f.maiusculas = false
                }
            }
        }
        // Volta 3 (revisão da volta 2): aceitar a sugestão não apaga o desfazer. Ctrl+Z devolve a palavra que a pessoa
        // escreveu (no campo de uma linha com um toque; no de várias linhas, que guarda apagar e escrever em dois
        // passos, com até dois), o que foi escrito antes continua no desfazer, e refazer volta à sugestão. A tela
        // recebe cada mudança.
        function test_32_desfazerDepoisDeAceitar() {
            for (const [x, como] of [[f,"Tab"], [f,"clique"], [a,"Tab"], [a,"clique"]]) {
                const caso = " " + (x === f ? "Campo " : "AreaTexto ") + como
                const naTela = []
                const anotar = () => naTela.push(x.texto)
                x.texto = ""
                x.corretor = "salvar"
                Sistema.chamadas = []
                Sistema.pedidos = []
                x.editado.connect(anotar)
                try {
                    digitar(x, "um aut")
                    Sistema.enviar(pedido("um aut"), [{texto:"auto", inicio:3, fim:6}, {texto:"autor", inicio:3, fim:6}])
                    const c = x.moduloCorretor.item
                    tryVerify(() => c.aberto && c.opcoes.count > 0)
                    noLugar()
                    if (como === "Tab")
                        keyClick(Qt.Key_Tab)
                    else
                        mouseClick(c.opcoes.itemAt(0))
                    compare(x.texto, "um auto", caso)
                    verify(x.entrada.canUndo, "T079_ACEITAR_APAGA_O_DESFAZER" + caso)
                    x.entrada.forceActiveFocus()
                    const passos = []
                    for (let i = 0; i < (x === f ? 1 : 2) && x.texto !== "um aut"; ++i) {
                        keyClick(Qt.Key_Z, Qt.ControlModifier)
                        passos.push(x.texto)
                    }
                    compare(x.texto, "um aut", "T079_DESFAZER_NAO_DEVOLVE_A_PALAVRA" + caso + " " + JSON.stringify(passos))
                    compare(naTela[naTela.length - 1], "um aut", "o desfeito chega à tela" + caso)
                    verify(x.entrada.canUndo, "o que foi escrito antes continua no desfazer" + caso)
                    keyClick(Qt.Key_Z, Qt.ControlModifier)
                    verify("um aut".startsWith(x.texto) && x.texto !== "um aut", "desfazer de novo volta ao que foi escrito antes" + caso + ": " + x.texto)
                    for (let i = 0; i < 3 && x.texto !== "um auto"; ++i)
                        x.entrada.redo()
                    compare(x.texto, "um auto", "refazer volta à sugestão" + caso)
                } finally {
                    x.editado.disconnect(anotar)
                }
            }
        }
        // Põe `texto` no campo, com o cursor na posição pedida, e deixa aberto o balão com as sugestões.
        function oferecer(x, texto, cursor, sugestoes) {
            x.entrada.forceActiveFocus()
            tryCompare(x.entrada, "activeFocus", true)
            x.texto = texto
            x.entrada.cursorPosition = 0
            Sistema.pedidos = []
            x.entrada.cursorPosition = cursor
            tryVerify(() => Sistema.pedidos.some(p => p.d.texto === texto && p.d.cursor === cursor))
            Sistema.enviar(Sistema.pedidos.filter(p => p.d.texto === texto && p.d.cursor === cursor).pop(), sugestoes)
            const c = x.moduloCorretor.item
            tryVerify(() => c.aberto && c.opcoes.count > 0)
            noLugar()
            return c
        }
        function aceitarCom(c, como) {
            if (como === "Tab")
                keyClick(Qt.Key_Tab)
            else
                mouseClick(c.opcoes.itemAt(0))
        }
        // O campo com lista própria (marca, categoria, local…) mostra as duas: aceitar a palavra do corretor fecha a
        // lista do campo, que senão ficaria aberta por cima do resto da tela.
        function test_33_aceitarFechaALista() {
            const lista = Array.from(f.resources).find(r => r && r.opened !== undefined && r.contentItem !== undefined)
            verify(lista, "a lista do campo")
            try {
                f.sugestoes = ["Autolite", "Autorama"]
                for (const como of ["Tab", "clique"]) {
                    f.texto = ""
                    Sistema.pedidos = []
                    digitar(f, "aut")
                    tryCompare(lista, "opened", true)
                    Sistema.enviar(pedido("aut"), itens())
                    const c = f.moduloCorretor.item
                    tryVerify(() => c.aberto && c.opcoes.count > 0)
                    noLugar()
                    compare(lista.opened, true, "as duas à vista antes de aceitar")
                    aceitarCom(c, como)
                    compare(f.texto, "auto")
                    tryCompare(lista, "visible", false, 1000, "T079_LISTA_FICA_ABERTA " + como)
                    wait(60)
                    compare(lista.visible, false, "T079_LISTA_VOLTA_A_ABRIR " + como)
                    verify(f.entrada.activeFocus, "o foco fica no campo")
                }
            } finally {
                f.sugestoes = []
            }
        }
        // Depois de aceitar, a pessoa continua a escrever no fim da palavra, mesmo com texto depois dela.
        function test_34_cursorNoFimDaPalavra() {
            for (const [x, como] of [[f,"Tab"], [f,"clique"], [a,"Tab"], [a,"clique"]]) {
                const caso = " " + (x === f ? "Campo " : "AreaTexto ") + como
                x.corretor = "salvar"
                // O cursor no meio da palavra: o fim dela é o único lugar certo.
                for (const cursor of [6, 5, 4]) {
                    const c = oferecer(x, "um aut novo", cursor, [{texto:"automação", inicio:3, fim:6}])
                    aceitarCom(c, como)
                    compare(x.texto, "um automação novo", caso)
                    compare(x.entrada.cursorPosition, 12, "T079_CURSOR_FORA_DO_FIM" + caso + " " + cursor)
                    x.entrada.forceActiveFocus()
                    keyClick(Qt.Key_X)
                    compare(x.texto, "um automaçãox novo", caso)
                }
            }
        }
        // A palavra sai e a sugestão entra em dois passos; a tela só fica sabendo do texto final, uma vez.
        function test_35_aceitarAvisaUmaVez() {
            for (const [x, como, maiusculas] of [[f,"Tab",false], [f,"clique",false], [f,"Tab",true],
                                                 [a,"Tab",false], [a,"clique",false]]) {
                const caso = " " + (x === f ? "Campo " : "AreaTexto ") + como + (maiusculas ? " maiúsculas" : "")
                const naTela = []
                const anotar = () => naTela.push(x.texto)
                x.corretor = "salvar"
                f.maiusculas = maiusculas
                try {
                    const c = oferecer(x, "um aut novo", 6, [{texto:"auto", inicio:3, fim:6}])
                    x.erro = "Confira este campo."
                    x.editado.connect(anotar)
                    aceitarCom(c, como)
                    wait(20)
                    const certo = maiusculas ? "UM AUTO NOVO" : "um auto novo"
                    compare(x.texto, certo, caso)
                    compare(naTela, [certo], "T079_AVISOS_AO_ACEITAR" + caso)
                    compare(x.erro, "", "o aviso do campo sai" + caso)
                    // E a próxima letra continua avisando.
                    x.entrada.forceActiveFocus()
                    keyClick(Qt.Key_X)
                    compare(naTela.length, 2, "T079_CAMPO_FICOU_MUDO" + caso)
                    compare(naTela[1], x.texto, caso)
                } finally {
                    x.editado.disconnect(anotar)
                    f.maiusculas = false
                    x.erro = ""
                }
            }
        }
        // Um dia inteiro de uso: no Qt 6.8.3 (o dos pacotes), a mesma chave que sai e volta muitas vezes num objeto
        // derruba o programa. Cada pausa da digitação, cada busca e cada gravação passam por aqui.
        function responder() {
            const p = Sistema.pedidos.pop()
            Sistema.consultado(p.canal, p.n, "{}")
        }
        function test_29_diaInteiroConsultas() {
            let respostas = 0
            const consultar = canal => Api.consultar(canal, "corretor_sugerir", {}, r => { ++respostas })
            for (let i = 0; i < 30; ++i) {
                consultar("tela" + i)
                if (i % 2)
                    responder()
                else
                    Api.esquecer("tela" + i)
            }
            compare(respostas, 15)
            for (let i = 0; i < 600; ++i) {
                consultar("tela25")
                responder()
            }
            compare(respostas, 615)
            compare(Object.keys(Api._consultas).length, 0)
        }
        function test_30_diaInteiroGravacoes() {
            const outros = []
            for (let i = 0; i < 30; ++i) {
                const x = createTemporaryObject(avulso, raiz, {corretor:"salvar", valorEnviado:d => d.nome, texto:"auto"})
                x.editado()
                outros.push(x)
            }
            f.texto = "auto"
            salvar()
            compare(usos().length, 30)
            const x = outros[25]
            for (let i = 0; i < 600; ++i) {
                x.editado()
                salvar()
            }
            compare(usos().length, 630)
            salvar()
            compare(usos().length, 630, "o que já foi aprendido não se repete")
        }
        function test_31_diaInteiroRascunhos() {
            const concluir = id => {
                Api.lembrarResumo({id:id, resumoSha256:"r"}, true)
                verify(Api.chamar("trabalho_concluir", {id:id}).ok)
                compare(Api._resumosTrabalho[id], undefined)
            }
            for (let i = 0; i < 30; ++i)
                concluir("rascunho" + i)
            for (let i = 0; i < 600; ++i)
                concluir("rascunho25")
        }
        function test_03_lados_cima() {
            const c = abrir(f)
            keyClick(Qt.Key_Left)
            compare(c.atual,2)
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Right)
            compare(f.entrada.cursorPosition,3)
            keyClick(Qt.Key_Up)
            compare(f.texto,"automóvel")
        }
        function test_04_baixo() {
            const c = abrir(f)
            keyClick(Qt.Key_Down)
            verify(!c.aberto,"T079_DOWN")
            compare(f.texto,"aut")
            keyClick(Qt.Key_Tab)
            tryCompare(g.entrada,"activeFocus",true)
            keyClick(Qt.Key_Escape)
            compare(raiz.voltou,1)
        }
        function test_05_clique() {
            const c = abrir(f)
            mouseClick(c.opcoes.itemAt(2))
            compare(f.texto,"automação")
        }
        function test_06_esc() {
            const c = abrir(f)
            keyClick(Qt.Key_Escape)
            compare(raiz.voltou,0)
            verify(!c.aberto)
            compare(chamadas("corretor_esquecer")[0].chave,"auto")
        }
        function test_07_dicionario() {
            abrir(f)
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Escape)
            compare(raiz.voltou,0)
            compare(chamadas("corretor_esquecer").length,0)
        }
        function test_08_atraso() {
            digitar(f,"aut")
            const antigo = pedido("aut")
            keyClick(Qt.Key_O)
            const novo = pedido("auto")
            Sistema.enviar(antigo,itens())
            verify(!f.moduloCorretor.item.aberto)
            g.entrada.forceActiveFocus()
            Sistema.enviar(novo,itens())
            verify(!f.moduloCorretor.item.aberto)
            tryVerify(() => Sistema.pedidos.some(p => p.d.cursor === null))
        }
        function test_09_onda() {
            f.texto = "Juvinho "
            const onda = findChild(f,"ondaCorretor")
            Sistema.enviar(pedido(f.texto),[],[{inicio:0,fim:7}])
            tryCompare(onda,"visible",true)
            wait(100)
            const img = grabImage(f)
            const tinta = onda.tinta
            const ini = f.entrada.positionToRectangle(0)
            const fim = f.entrada.positionToRectangle(7)
            const y0 = Math.floor(f.entrada.cursorRectangle.y + ini.height)
            let colunas = 0
            for (let x = Math.ceil(f.entrada.leftPadding + ini.x); x < f.entrada.leftPadding + fim.x; x++) {
                for (let y = y0-2; y <= y0+4 && y < img.height; y++) {
                    const p = img.pixel(x,y)
                    if (p.a > .55 && Math.abs(p.r-tinta.r)+Math.abs(p.g-tinta.g)+Math.abs(p.b-tinta.b) < .26) {
                        ++colunas
                        break
                    }
                }
            }
            verify(colunas > (fim.x-ini.x)*.45, "T079_PIXELS")
            const n = Sistema.pedidos.length
            Api.assuntoMudou("vocabulario")
            tryVerify(() => Sistema.pedidos.length > n)
            Sistema.enviar(pedido(f.texto),[])
            verify(!onda.visible)
        }
        function test_10_desligado() {
            abrir(f)
            PreferenciasCorretor.ligado = false
            try {
                verify(!f.moduloCorretor.item.aberto)
                Sistema.chamadas = []
                Sistema.pedidos = []
                keyClick(Qt.Key_O)
                salvar()
                wait(300)
                compare(Sistema.pedidos.length,0)
                compare(Sistema.chamadas.length,1)
                entrar()
                verify(PreferenciasCorretor.ligado)
                salvar()
                compare(usos().length,0)
            } finally { PreferenciasCorretor.ligado = true }
        }
        function test_11_excluidos() {
            verify(!g.moduloCorretor.item && !a.moduloCorretor.item)
            for (const par of [["senha",true],["numerico",true],["sensivel",true],
                               ["icone","busca"],["somenteLeitura",true],["conferir","cpf"]]) {
                const props = {corretor:"salvar"}
                props[par[0]] = par[1]
                const x = createTemporaryObject(avulso,raiz,props)
                compare(x.moduloCorretor.status,Loader.Null)
            }
            a.entrada.readOnly = true
            a.corretor = "salvar"
            compare(a.moduloCorretor.status,Loader.Null)
            a.corretor = ""
            a.entrada.readOnly = false
        }
        function test_12_gravar() {
            g.corretor = "salvar"
            g.texto = "sem editar"
            digitar(f,"abc")
            Api.chamar("salvar",{})
            Api.gravar("sal",{})
            Sistema.recusar = true
            verify(!Api.gravar("salvar",{}).ok)
            Sistema.recusar = false
            compare(usos().length,0)
            salvar()
            salvar()
            compare(usos().length,1)
            compare(usos()[0].documento,"salvar:p")
            compare(usos()[0].textos[0],"abc")
            verify(!usos()[0].chaveOperacao)
        }
        function test_13_visivel() {
            g.corretor = "*"
            digitar(g,"motivo")
            digitar(f,"abc")
            f.visible = false
            Api.gravar("outro",{nome:f.texto,motivo:g.texto})
            compare(usos().length,1)
            compare(usos()[0].documento,"outro:resposta")
            compare(usos()[0].textos[0],"motivo")
        }
        function test_14_demorado() {
            digitar(f,"abc")
            for (const id of ["velho",""]) {
                f.editado()
                const d = {id:id,chaveOperacao:"op",nome:f.texto}
                Api.chamarDemorado("outro",d,"",null)
                d.id = "mudou"
                d.nome = "outro"
                Sistema.terminou(Sistema.seq,JSON.stringify({ok:true,dados:null}))
                compare(usos().pop().documento,"outro:" + (id || "op"))
            }
        }
        function test_15_contencao() {
            raiz.quebrar = true
            g.corretor = "salvar"
            a.corretor = "salvar"
            const x = avulso.createObject(raiz,{corretor:"salvar"})
            digitar(x,"apagado")
            x.destroy()
            wait(30)
            digitar(f,"um")
            digitar(g,"dois")
            digitar(a,"tres")
            Sistema.falhar = true
            salvar()
            compare(raiz.gravacoes,1)
            compare(usos().length,3)
            compare(usos().map(u => u.textos[0]).sort().join(","),"dois,tres,um")
            verify(!Sistema.falhar)
        }
        function test_16_area() {
            a.corretor = "salvar"
            a.entrada.forceActiveFocus()
            const antes = "Óleo 🚗 "
            a.texto = antes + "Juvinho do Fus, ok"
            a.entrada.cursorPosition = antes.length + 14
            const p = pedido(a.texto)
            compare(p.d.cursor,22)
            Sistema.enviar(p,[{inicio:8,fim:22,texto:"Juvinho do Fusca"}])
            keyClick(Qt.Key_Tab)
            compare(a.texto,antes + "Juvinho do Fusca, ok")
            compare(a.entrada.cursorPosition,24)
            salvar()
            compare(usos()[0].textos[0],a.texto)
        }
        function entrar() {
            const painel = {opened:true,pedidoAperto:0}
            let ok = false
            Api.chamarAperto(painel,"entrar",{id:"Bia"},r => { ok = r.ok })
            Sistema.terminou(painel.pedidoAperto,JSON.stringify({ok:true}))
            verify(ok)
        }
        function test_17_categoria() {
            const t = createTemporaryObject(registro,raiz)
            digitar(t.nova,"juvinho")
            function marcar(id,nome) {
                verify(Api.gravar("categoria_salvar",{id:id,nome:nome,tipo:"despesa",ativo:false}).ok)
            }
            marcar("42","antiga")
            compare(usos().length,0,"T079_CATEGORIA")
            marcar("42","juvinho")
            compare(usos().length,0,"T079_ID")
            digitar(t.nomeCat,"antiga")
            marcar("43","antiga")
            compare(usos().length,0,"T079_LINHA")
            marcar("42","alterada")
            compare(usos().length,0,"T079_VALOR")
            marcar("42",t.nomeCat.texto)
            marcar("",t.nova.texto)
            compare(usos().length,2)
            compare(usos()[0].documento,"categoria_salvar:42")
            compare(usos()[1].documento,"categoria_salvar:resposta")
            compare(usos()[1].textos[0],"juvinho")
        }
        function test_18_aba() {
            const t = createTemporaryObject(registro,raiz)
            digitar(t.veiculo,"juvinho")
            t.carro = false
            verify(!t.veiculo.visible)
            Api.gravar("os_salvar",{id:t.osId,veiculo:t.veiculo.texto})
            compare(usos().length,1,"T079_ABA")
            compare(usos()[0].textos[0],"juvinho")
        }
        function test_19_documentos() {
            const t = createTemporaryObject(registro,raiz)
            function editar(cmd) {
                t.veiculo.texto = ""
                digitar(t.veiculo,"juvinho")
                verify(Api.gravar(cmd,{id:t.osId,veiculo:t.veiculo.texto}).ok)
            }
            function distintos() {
                return new Set(usos().filter(r => r.textos[0] === "juvinho").map(r => r.documento)).size
            }
            digitar(t.veiculo,"juvinho")
            verify(Api.chamar("trabalho_guardar", {id:"r",tipo:"os",alvoId:t.osId,
                   estado:{entrada:{id:t.osId,veiculo:t.veiculo.texto}},chaveOperacao:"op-r"}).ok)
            compare(usos().length,0,"T079_TRABALHO")
            editar("os_rascunho_salvar")
            compare(usos().length,0,"T079_RASCUNHO")
            editar("os_salvar")
            editar("os_salvar")
            compare(distintos(),1,"T079_DOCUMENTO")
            compare(usos()[0].documento,"os_salvar:17")
            t.osId = "18"
            editar("os_salvar")
            compare(distintos(),2)
            compare(usos().pop().documento,"os_salvar:18")
        }
        function test_20_sessao() {
            digitar(f,"velho")
            Sistema.ligado = false
            let ok = false
            Api.chamarDemorado("configurar_inicio",{},"", r => { ok = r.ok })
            Sistema.terminou(Sistema.seq,JSON.stringify({ok:true}))
            verify(ok && PreferenciasCorretor.pronta && !PreferenciasCorretor.ligado,"T079_INICIO")
            Api.chamar("sair",{})
            Sistema.ligado = true
            Sistema.recusas = 1
            entrar()
            verify(!PreferenciasCorretor.pronta && !PreferenciasCorretor.ligado,"T079_REPETIR")
            Sistema.invalida = true
            PreferenciasCorretor.iniciar()
            verify(!PreferenciasCorretor.pronta,"T079_INVALIDA")
            Sistema.invalida = false
            g.entrada.forceActiveFocus()
            f.entrada.forceActiveFocus()
            tryCompare(PreferenciasCorretor,"ligado",true)
            compare(chamadas("corretor_ler").length,4)
            salvar()
            compare(usos().length,0,"T079_SESSAO")
            keyClick(Qt.Key_A)
            salvar()
            compare(usos().length,1)
            Sistema.ligado = false
            entrar()
            verify(PreferenciasCorretor.pronta && !PreferenciasCorretor.ligado,"T079_ENTRAR")
        }
        function test_21_estreita() {
            const w = Tema.largura
            try {
                Tema.largura = raiz.width
                tryCompare(Tema._sans400,"status",FontLoader.Ready,5000,"T079_FONTE")
                compare(Tema.texto,"Source Sans 3","T079_FONTE")
                f.y = 300
                digitar(f,"aut")
                const textos = ["Automóveis antigos da oficina do Juvinho aguardando revisão da suspensão",
                                "Autorização para manutenção preventiva",
                                "Automático com transmissão revisada"]
                Sistema.enviar(pedido("aut"),textos.map(t => ({inicio:0,fim:3,texto:t})))
                const c = f.moduloCorretor.item
                tryCompare(c.opcoes,"count",3)
                wait(120)
                let base = 0
                for (let i=0; i<3; ++i) {
                    const op = c.opcoes.itemAt(i)
                    const l = op.children[0]
                    const p = op.mapToItem(raiz,0,0)
                    verify((i !== 0 || l.lineCount > 1) && l.visible && !l.truncated && l.text === textos[i] &&
                           l.contentWidth <= l.width+1 && l.contentHeight <= l.height+1,"T079_LEGIVEL")
                    verify(p.x >= 0 && p.x+op.width <= raiz.width && p.y >= base && p.y+op.height <= f.y,"T079_DENTRO")
                    base = p.y+op.height
                }
                mouseClick(c.opcoes.itemAt(2))
                compare(f.texto,textos[2])
            } finally { Tema.largura = w; f.y = 100 }
        }
        function test_22_captura() {
            digitar(f,"inicial")
            const d = {id:"a",nome:f.texto,chaveOperacao:"xyz"}
            Api.chamarDemorado("salvar",d,"",null)
            d.nome = "depois"
            f.texto = ""
            digitar(f,"depois")
            Sistema.terminou(Sistema.seq,JSON.stringify({ok:true}))
            compare(usos()[0].textos[0],"inicial","T079_CAPTURA")
            salvar()
            compare(usos()[1].textos[0],"depois")
        }

        // Contrato de vocabulario::sugerir: a palavra do cursor fica fora de erradas.
        function respostaAtual(x, texto) {
            x.corretor = "salvar"
            x.texto = ""
            Sistema.pedidos = []
            digitar(x, texto)
            tryVerify(() => x.moduloCorretor.item && Sistema.pedidos.some(p =>
                p.canal === x.moduloCorretor.item.canal && p.d.texto === texto && p.d.cursor === texto.length))
            const p = Sistema.pedidos.filter(p =>
                p.canal === x.moduloCorretor.item.canal && p.d.texto === texto && p.d.cursor === texto.length).pop()
            compare(p.d.cursor, texto.length)
            const inicio = texto.lastIndexOf("autom")
            const palavra = {inicio:inicio, fim:texto.length}
            const erradas = inicio ? [{inicio:0,fim:6},{inicio:7,fim:13}] : []
            const sugestoes = ["automóvel","automação"].map(t =>
                ({texto:t, inicio:inicio, fim:texto.length, aprendida:false, chave:null}))
            verify(erradas.every(e => e.fim <= palavra.inicio))
            Sistema.enviar(p, sugestoes, erradas, palavra)
            const c = x.moduloCorretor.item
            tryVerify(() => c.aberto && c.opcoes.count === 2)
            compare(c.erros.length, erradas.length)
            wait(100)
            return c
        }
        function test_23_pontaPalavra() {
            for (const tema of ["dely","cerejeira"]) {
                Tema.tema = tema
                for (const x of [f,a]) {
                    const c = respostaAtual(x, "zzzzzz qqqqqq autom")
                    const ponta = findChild(c, "pontaCorretor")
                    const e = x.entrada
                    const r = e.positionToRectangle(14)
                    const cr = e.positionToRectangle(e.cursorPosition)
                    const esperado = e.mapToItem(raiz, r.x + e.cursorRectangle.x - cr.x, 0).x
                    const atual = ponta.mapToItem(raiz, ponta.width/2, ponta.height).x
                    verify(Math.abs(atual-esperado) < 3, "T079_PONTA_PALAVRA")
                    console.log("T079_PONTA_OK", tema, x === f ? "Campo" : "AreaTexto", atual, esperado)
                }
            }
        }
        // Campo estreito e campo largo: a ponta alcanca a palavra mesmo alem dos 480 px do balao.
        function test_26_pontaCampoLargo() {
            const antes = {raiz: raiz.width, largura: Tema.largura, f: f.width, a: a.width}
            const texto = "zzzzzz qqqqqq " + "casa ".repeat(16) + "autom"
            try {
                for (const largura of [304, 900]) {
                    raiz.width = largura + 16
                    Tema.largura = raiz.width
                    f.width = largura
                    a.width = largura
                    for (const tema of ["dely","cerejeira"]) {
                        Tema.tema = tema
                        for (const x of [f,a]) {
                            const c = respostaAtual(x, texto)
                            const ponta = findChild(c, "pontaCorretor")
                            const balao = findChild(c, "balaoCorretor")
                            const e = x.entrada
                            const r = e.positionToRectangle(texto.lastIndexOf("autom"))
                            const cr = e.positionToRectangle(e.cursorPosition)
                            const esperado = e.mapToItem(raiz, r.x + e.cursorRectangle.x - cr.x, 0).x
                            const atual = ponta.mapToItem(raiz, ponta.width/2, ponta.height).x
                            const b = balao.mapToItem(raiz, 0, 0)
                            const nome = tema + " " + (x === f ? "Campo" : "AreaTexto") + " " + largura
                            verify(Math.abs(atual-esperado) < 3,
                                   "T079_PONTA_LARGO " + nome + " ponta=" + atual + " palavra=" + esperado)
                            verify(b.x >= 0 && b.x + balao.width <= raiz.width, "T079_PONTA_LARGO_DENTRO " + nome)
                            console.log("T079_PONTA_LARGO_OK", nome, atual, esperado)
                        }
                    }
                }
            } finally {
                raiz.width = antes.raiz
                Tema.largura = antes.largura
                f.width = antes.f
                a.width = antes.a
            }
        }
        // Nas bordas o balao nao sai do campo: comeca nele, e no campo largo termina nele.
        function test_27_balaoNasBordas() {
            const antes = {raiz: raiz.width, largura: Tema.largura, f: f.width, a: a.width, fx: f.x, ax: a.x}
            try {
                raiz.width = 1000
                Tema.largura = raiz.width
                f.x = 80
                a.x = 80
                for (const tema of ["dely","cerejeira"]) {
                    Tema.tema = tema
                    for (const largura of [150, 220, 300, 480, 860]) {
                        f.width = largura
                        a.width = largura
                        for (const x of [f,a]) {
                            for (const texto of ["autom", "zzzzzz qqqqqq autom", "zzzzzz qqqqqq " + "casa ".repeat(16) + "autom"]) {
                                const c = respostaAtual(x, texto)
                                const balao = findChild(c, "balaoCorretor")
                                const dx = balao.mapToItem(c, 0, 0).x
                                const nome = tema + " " + (x === f ? "Campo" : "AreaTexto") + " " + largura + " [" + texto.length + "] x=" + dx
                                verify(dx >= -0.5, "T079_BORDA_ESQUERDA " + nome)
                                verify(dx + balao.width <= Math.max(c.width, balao.width) + 0.5, "T079_BORDA_DIREITA " + nome)
                                if (texto === "autom")
                                    verify(Math.abs(dx) < 0.5, "T079_BORDA_INICIO " + nome)
                            }
                        }
                    }
                }
            } finally {
                raiz.width = antes.raiz
                Tema.largura = antes.largura
                f.width = antes.f
                a.width = antes.a
                f.x = antes.fx
                a.x = antes.ax
            }
        }
        function test_24_ondaPalavraAtual() {
            for (const tema of ["dely","cerejeira"]) {
                Tema.tema = tema
                for (const x of [f,a]) {
                    const c = respostaAtual(x, "autom")
                    compare(c.erros.length, 0)
                    const onda = findChild(c, "ondaCorretor")
                    verify(onda && onda.visible, "T079_ONDA_PALAVRA_ATUAL")
                    const img = grabImage(x)
                    const e = x.entrada
                    const ini = e.positionToRectangle(0)
                    const fim = e.positionToRectangle(5)
                    const cr = e.positionToRectangle(e.cursorPosition)
                    const dx = e.cursorRectangle.x - cr.x
                    const dy = e.cursorRectangle.y - cr.y
                    const tinta = onda.tinta
                    const y0 = Math.floor(ini.y + dy + ini.height + 1)
                    let colunas = 0
                    for (let px = Math.ceil(ini.x + dx); px < fim.x + dx; ++px) {
                        for (let py = y0-3; py <= y0+3 && py < img.height; ++py) {
                            const p = img.pixel(px,py)
                            if (p.a > .55 && Math.abs(p.r-tinta.r)+Math.abs(p.g-tinta.g)+Math.abs(p.b-tinta.b) < .26) {
                                ++colunas
                                break
                            }
                        }
                    }
                    verify(colunas > (fim.x-ini.x)*.45, "T079_ONDA_PIXELS")
                    console.log("T079_ONDA_OK", tema, x === f ? "Campo" : "AreaTexto", colunas)
                    keyClick(Qt.Key_Down)
                    tryCompare(onda, "visible", false)
                    tryVerify(() => Sistema.pedidos.some(p => p.canal === c.canal && p.d.texto === x.texto && p.d.cursor === null))
                    const semCursor = Sistema.pedidos.filter(p => p.canal === c.canal && p.d.texto === x.texto && p.d.cursor === null).pop()
                    Sistema.enviar(semCursor, [], [{inicio:0,fim:5}], null)
                    tryCompare(onda, "visible", true)
                }
            }
        }
        function test_25_selecaoVisual() {
            for (const tema of ["dely","cerejeira"]) {
                Tema.tema = tema
                for (const x of [f,a]) {
                    const c = respostaAtual(x, "autom")
                    const primeiro = c.opcoes.itemAt(0)
                    const segundo = c.opcoes.itemAt(1)
                    const cor0 = primeiro.color.toString()
                    const cor1 = segundo.color.toString()
                    keyClick(Qt.Key_Right)
                    compare(c.atual, 1)
                    wait(30)
                    verify(cor0 !== cor1 && primeiro.color.toString() === cor1
                           && segundo.color.toString() === cor0, "T079_SELECAO_VISUAL")
                    verify(segundo.border.width > primeiro.border.width, "T079_SELECAO_BORDA")
                    keyClick(Qt.Key_Left)
                    compare(c.atual, 0)
                    compare(primeiro.color.toString(), cor0)
                    keyClick(Qt.Key_Right)
                    keyClick(Qt.Key_Tab)
                    compare(x.texto, "automação", "T079_SELECAO_TAB")
                    console.log("T079_SELECAO_OK", tema, x === f ? "Campo" : "AreaTexto")
                }
            }
        }
"""

FALHA = """
        function test_1_campo() {
            digitar(f,"abc")
            keyClick(Qt.Key_Left)
            compare(f.entrada.cursorPosition,2)
            keyClick(Qt.Key_Right)
            compare(f.entrada.cursorPosition,3)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Up)
            keyClick(Qt.Key_Tab)
            tryCompare(g.entrada,"activeFocus",true)
        }
        function test_2_area() {
            a.corretor = "salvar"
            digitar(a,"abc")
            keyClick(Qt.Key_Left)
            compare(a.entrada.cursorPosition,2)
            keyClick(Qt.Key_Escape)
            compare(raiz.voltou,1)
        }
        function test_3_gravar() {
            digitar(f,"abc")
            keyClick(Qt.Key_Escape)
            compare(raiz.voltou,1)
            salvar()
            compare(raiz.gravacoes,1)
            compare(usos().length,0)
            compare(f.moduloCorretor.status,@STATUS@)
            verify(!findChild(f,"ondaCorretor"))
            if (f.moduloCorretor.item)
                verify(f.moduloCorretor.item.tentou)
            verify(!findChild(f,"balaoCorretor"))
        }
"""

QUEBRADO = """import QtQuick
import rustinho
Item {
    required property Item alvo
    property bool tentou: false
    function falha() { throw Error("quebra T079") }
    function tecla() { tentou = true; falha() }
    Component.onCompleted: falha()
    Connections { target: alvo; function onEditado() { falha() } }
    Connections { target: Api; function onGravouRegistro() { falha() } }
}
"""


def cena(casos):
    # Usar a ligação instalada no arquivo, inclusive na prova vermelha da v1.
    s = BASE.replace("@CASOS@", casos)
    for tela, nome in (("SecaoPagar","nova"),("SecaoPagar","nomeCat"),("TelaOrdem","veiculo")):
        t = (app / "qml" / (tela+".qml")).read_text()
        bloco = re.search(r"\bid: "+nome+r"\s*\n((?:\s*(?:corretor|valorEnviado|participa):[^\n]+\n)*)",t)
        s = s.replace("@"+nome.upper()+"@",bloco[1] if bloco else "")
    return s


def rodada(modo, casos, filtro):
    with tempfile.TemporaryDirectory() as tmp:
        pasta = Path(tmp)
        mod = pasta / "rustinho"
        mod.mkdir()
        linhas = ["module rustinho", "singleton Sistema 1.0 Sistema.qml"]
        (mod / "Sistema.qml").write_text(SISTEMA)
        for sub in ("base", "qml"):
            for f in (app / sub).glob("*.qml"):
                if f.name == "Tema.qml":
                    (mod / f.name).write_text(f.read_text().replace("qrc:/qt/qml/rustinho/",app.resolve().as_uri()+"/"))
                else:
                    shutil.copyfile(f, mod / f.name)
                singleton = "singleton " if f.read_text().startswith("pragma Singleton") else ""
                linhas.append(f"{singleton}{f.stem} 1.0 {f.name}")
        if modo != "normal":
            (mod / "Corretor.qml").write_text("import QtQuick\nItem {" if modo == "ausente" else QUEBRADO)
        (mod / "qmldir").write_text("\n".join(linhas) + "\n")
        q = pasta / "tst_grafia.qml"
        q.write_text(cena(casos))
        r = sp.run([os.environ["RUSTINHO_QMLTESTRUNNER"], "-import", tmp, "-input", q, *filtro],
                   stdout=sp.PIPE, stderr=sp.STDOUT, text=True, errors="replace",
                   env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software"))
        print(modo, r.stdout, flush=True)
        if r.returncode:
            sys.exit(1 if r.returncode == 1 and "FAIL!" in r.stdout and "Totals:" in r.stdout else 2)
        n = 3 if filtro else 2 + len(re.findall(r"\bfunction test_\w+\(", casos))
        if f"Totals: {n} passed, 0 failed, 0 skipped," not in r.stdout:
            sys.exit("T079 sem contagem " + modo)
        if modo == "normal" and re.search(r"TypeError|ReferenceError|Binding loop|is not a type", r.stdout):
            sys.exit("T079 erro de QML")
        print("T079_OK", modo, n)


if sys.argv[2:] == ["--inventario"]:
    inventario()
    sys.exit(0)
rodada("normal", CASOS, sys.argv[2:])
if not sys.argv[2:]:
    inventario()
    for modo, status in [("ausente","Error"), ("quebrado","Ready")]:
        rodada(modo, FALHA.replace("@STATUS@", "Loader." + status), [])
