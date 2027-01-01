#!/usr/bin/env python3
import os
from pathlib import Path
import re
import shutil
import subprocess as sp
import sys
import tempfile

def campos(s, com_corpo=False):
    s = re.sub(r'"(?:\\.|[^"\\])*"|//[^\n]*|/\*.*?\*/',
               lambda m: m[0] if m[0][0] == '"' else ' ', s, flags=re.S)
    tipos = "Campo|AreaTexto|BuscaDaLista"
    if com_corpo:
        tipos += "|TextField|TextInput|TextEdit|TextArea|SearchField|ComboBox"
    for m in re.finditer(r'\b(' + tipos + r')\s*\{', s):
        nivel, topo = 1, []
        for t in re.finditer(r'"(?:\\.|[^"\\])*"|[{}]|[^"{}]+', s[m.end():]):
            v = t[0]
            nivel += (v == "{") - (v == "}")
            if not nivel:
                break
            if nivel == 1:
                topo.append(v)
        corpo = "".join(topo)
        ident = re.search(r'\bid\s*:\s*(\w+)', corpo)
        obj = re.search(r'\bobjectName:\s*"(\w+)"', corpo)
        nome = ident[1] if ident else "@" + obj[1] if obj else "?"
        valores = re.findall(r'\bcorretor\s*:\s*([^;\n]+)', corpo)
        yield (m[1], nome, valores, corpo) if com_corpo else (m[1], nome, valores)


def tabela(mapa):
    for linha in mapa.splitlines():
        tela, cmd, *ids = linha.split()
        for ident in ids:
            yield (tela, ident), cmd.replace("+", " ")


fixo = """AjusteEstoque quantidade motivo
BlocoDaSenha campoDaSenha
BuscaDaLista campo
CampoNumero campoNumero
ComissaoConfiguracoes inicio fim taxa excecao
DescartarPendencia motivo
EscolherPeca busca
EscolherUnidade sigla_ descricao
GiroDoEstoque busca
JanelaCodigoNovo senha
JanelaDaSaida senhaDela novaDela novaDela2 senha
JanelaEsqueciASenha nome codigo senhaNova senhaNova2
JanelaOfertasDePermissoes senha
LinhaAplicacao campoMontadora campoModelo campoMotor campoAnoInicio campoAnoFim
LinhaCarrinho quantidade preco desconto
LinhaEquivalente campoMarca campoCodigo
LinhaFornecedorPeca nome codigo
LinhaItemCompra fator
LinhaPreco lucro preco
LinhaRegraSt campoCest campoDe campoAte campoDescricao campoFonte campoDispositivo
LinhaVeiculo campoPlaca campoDescricao
MetasDre valor
PainelCheques numero banco quantidade bomPara
PendenciasDaImportacao busca nome codigo unidade barras
PerguntaMotivo campo
ResolverAli campo
SecaoBackup pasta hora dias senhaOutra
SecaoCheques busca filtroRepasse dMotivo
SecaoComissoes de ate vencimento
SecaoComprar dias busca
SecaoContas cNome cInicial mDescricao mValor mData tValor tData tDescricao real
SecaoEncomendas busca nCliente nTelefone nPeca nQtd nObs
SecaoFluxo de ate
SecaoIndicadores busca
SecaoNotasFiscais campoBusca confirmaProducao senhaTroca
SecaoPagar busca lDescricao lDocumento campoFornecedor lValor lParcelas lVencimento lCompetencia lObs pCredito pValor pJuros pDesconto pData pCheque pObs cDescricao cDocumento cValor cVencimento cCompetencia cObs nomeCat nova
SecaoParados dias busca
SecaoVendidos busca
TelaBoasVindas loja caixa nome senha senha2 senhaCopia
TelaCaixa trocoInicial valorMov motivoMov contado ~obs
TelaCompra freteExtra dataParcela ~observacoes protocoloConferido quandoConferido senhaConferencia motivoEstorno
TelaCompras busca
TelaConfiguracoes campoSenhaGerente loja caixa cnpjLoja enderecoLoja telefoneLoja atual nova nova2 nomeTabela lucroTabela lucroServico descontoPeca descontoServico validadeOrc multa jurosMes carencia ~rodapeVenda ~rodapeOrcamento ~rodapeOs syncEnderecos syncInterfaces codigoNovo nomeNovo @conviteGerado @codigoDesteCaixa conviteRecebido enderecoDaLoja filtroAuditoria ? ?
TelaDevolucao quantidade daEncomenda motivo buscaCliente vencimento
TelaDuplicatas nomeCaixaNovo
TelaEntrar senha senhaReparo
TelaEtiquetas busca quantidade ajusteX ajusteY
TelaFiscal senhaLiga
TelaInicio busca
TelaJuntar campoCodigo convite endereco
TelaOrcamentos busca
TelaOrdem placa veiculo km cliente telefone previsao ~defeito ~diagnostico ~observacoes descricaoServico qtdItem precoItem descontoItem desconto
TelaOrdens busca
TelaPainel de ate
TelaPeca nome codigo codigoBarras codigoOriginal marca categoria variacao unidade ncm cest anpCodigo anpDescricao ~servicoDescricao peso descontoMaximo comissao ~observacoes ofertaPreco ofertaAte campoCusto estoqueInicial estoqueMinimo local varAtual varNova varTaxa
TelaPecas busca
TelaPessoa nome documento codigo fantasia ie cep logradouro numero complemento bairro municipio celular telefone email limite diaVencimento ~observacoes
TelaPessoas busca
TelaRascunhos buscaRascunhos motivo
TelaReceber busca juros desconto valor campoCliente descricao valorDivida parcelas vencimento
TelaTrocas busca
TelaUsuarios nova repetida autor senhaDoCaixa atualJuncao nome senha senha2 senhaGerente
TelaVenda motivo
TelaVendas buscaVendas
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
SecaoPagar pagar_lancar lDescricao lObs
SecaoPagar pagar_pagar pObs
SecaoPagar pagar_alterar cDescricao cObs
SecaoPagar categoria_salvar nomeCat nova
TelaCaixa caixa_movimentar motivoMov
TelaCaixa caixa_fechar obs
TelaCompra compra_lancar observacoes
TelaCompra compra_estornar motivoEstorno
TelaConfiguracoes config_salvar loja caixa enderecoLoja nomeTabela
TelaConfiguracoes config_salvar+impressao_salvar rodapeVenda rodapeOrcamento rodapeOs
TelaDevolucao devolucao_gravar motivo
TelaOrdem os_salvar veiculo defeito diagnostico observacoes descricaoServico
TelaPeca produto_salvar nome marca categoria variacao observacoes local
TelaPeca produto_variacao_criar varAtual varNova
TelaPessoa pessoa_salvar nome fantasia logradouro complemento bairro municipio observacoes
TelaRascunhos * motivo
TelaReceber receber_lancar descricao
TelaUsuarios usuario_salvar nome
TelaVenda venda_cancelar motivo
TelaVender orcamento_salvar obsOrcamento"""
app = Path(sys.argv[1]) / "app"


# A lista fixa abaixo inclui também os seletores sem ícone de busca.
# A prova dinâmica usa os mesmos três caminhos de Campo, sem simular o Corretor.
buscas = set("""EscolherPeca.busca GiroDoEstoque.busca PendenciasDaImportacao.busca
SecaoCheques.busca SecaoCheques.filtroRepasse SecaoComprar.busca SecaoEncomendas.busca
SecaoIndicadores.busca SecaoPagar.busca SecaoParados.busca TelaCompras.busca
TelaConfiguracoes.filtroAuditoria TelaEtiquetas.busca TelaInicio.busca TelaOrcamentos.busca
TelaOrdens.busca TelaPecas.busca TelaPessoas.busca TelaReceber.busca TelaTrocas.busca
TelaVender.busca TelaRascunhos.buscaRascunhos TelaVendas.buscaVendas
LinhaFornecedorPeca.nome SecaoEncomendas.nCliente SecaoNotasFiscais.campoBusca
SecaoPagar.campoFornecedor TelaDevolucao.buscaCliente TelaOrdem.cliente TelaReceber.campoCliente
TelaVender.campoCliente""".split())


def conferir_buscas():
    encontradas, faltam = set(), []
    obrigatorias = buscas | {"BuscaDaLista.campo"}
    editores = {("Campo.entrada", "TextField"), ("AreaTexto.entrada", "TextArea"),
                ("TelaPendenciasXml.campoNome", "TextArea")}
    for f in sorted(f for pasta in ("qml", "base") for f in (app / pasta).rglob("*.qml")):
        if f.stem == "SecaoVendidos":  # TelaEstoque carrega GiroDoEstoque nos computadores.
            continue
        for tipo, nome, _, corpo in campos(f.read_text(), True):
            chave = f.stem + "." + nome
            # Um editor nativo novo pode criar uma barra que não herda Campo.
            # Só os editores internos e o nome da ficha XML são de edição livre.
            if tipo not in ("Campo", "AreaTexto", "BuscaDaLista"):
                if (chave, tipo) in editores:
                    continue
                if tipo == "TextEdit" and re.search(r'\breadOnly\s*:\s*true\b', corpo):
                    continue
                if tipo == "ComboBox" and not re.search(r'\beditable\s*:', corpo):
                    continue
                faltam.append(chave)
                continue
            barra = tipo == "BuscaDaLista" or re.search(
                r'\b(?:icone\s*:\s*"busca"|(?:colarCopiar|pesquisa)\s*:\s*true\b)', corpo)
            if f.stem == "SecaoNotasFiscais" and nome != "campoBusca" and (
                    barra or re.search(r'\b(?:icone|colarCopiar|pesquisa)\s*:', corpo)):
                sys.exit("T079_FISCAL " + chave)
            procura = re.search(r'busca|filtro|pesquisa|procura', nome, re.I) or re.search(
                r'\b(?:rotulo|dica)\s*:[^\n;]*"(?:buscar|filtrar|procurar)\b', corpo, re.I)
            if chave in obrigatorias or barra or procura:
                if tipo == "AreaTexto" or not barra or re.search(
                        r'\b(?:senha|sensivel|numerico|somenteLeitura)\s*:\s*true\b|\bconferir\s*:\s*"[^"]+"', corpo):
                    faltam.append(chave)
                encontradas.add(chave)
    if faltam or obrigatorias - encontradas:
        sys.exit("T079_BUSCA_SEM_CORRETOR " + str(sorted(set(faltam) | (obrigatorias - encontradas))))
    print("T079_BUSCAS_OK", len(encontradas - {"BuscaDaLista.campo"}))


def inventario():
    conferir_buscas()
    esperada = dict(tabela(mapa))
    peca = (app / "qml/TelaPeca.qml").read_text()
    bloco = peca.split("function camposFiscais()",1)[1].split("}",1)[0]
    fiscais = set(re.findall(r'\[(\w+),\s*"', bloco)) | {
        "servicoDescricao","anpDescricao","anpCodigo","ncm","cest","origem","csosn"}
    for tipo, nome, valores, corpo in campos(peca, True):
        barra = tipo == "BuscaDaLista" or re.search(
            r'\b(?:icone|colarCopiar|pesquisa)\s*:', corpo)
        if nome in fiscais and (barra or valores or ("TelaPeca",nome) in esperada):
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
        if (cmd === "nota_painel")
            return JSON.stringify({ok:true,dados:{painel:{ambiente:2,autorizadas:0,pendentes:0,rejeitadas:0,
                                    canceladas:0,semResposta:0,notas:[],total:0},liga:{ligado:false,podeMudar:false}}})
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
import QtQuick.Controls.Basic as Controles
import QtTest
import rustinho
Item {
    id: raiz
    width: 320
    height: 540
    onWidthChanged: if (Window.window) Window.window.width = width
    property int voltou: 0
    property int setas: 0
    Keys.onDownPressed: evento => { ++setas; evento.accepted = true }
    Keys.onUpPressed: evento => { ++setas; evento.accepted = true }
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
    Component { id: telaDeNotas; SecaoNotasFiscais { width: raiz.width; height: raiz.height } }
    Component { id: barraDaLista; BuscaDaLista { width:280 } }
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
    // O recado no pé da folha, com o salvar da Impressão que está na tela.
    Component {
        id: impressao
        Item {
            anchors.fill: parent
            readonly property bool semGerente: true
            property var secao
            property alias recado: rodapeVenda
            readonly property var imprimirDireto: ({checked:false})
            readonly property var imprimirLocal: ({checked:false})
            function carregarLivres() {}
            function campoChamado(nome) { return null }
            AreaTexto { id: rodapeVenda; width:300; y:80; @RODAPEVENDA@ }
            AreaTexto { id: rodapeOrcamento; width:300; y:200; @RODAPEORCAMENTO@ }
            AreaTexto { id: rodapeOs; width:300; y:320; @RODAPEOS@ }
@SALVAR_IMPRESSAO@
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
            return ["auto", "automóvel", "automação", "automático", "extra"].map((t,i) =>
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
        function test_mor15_teclas() {
            const evento={key:Qt.Key_Escape,modifiers:Qt.ShiftModifier}
            const chamadas=[]
            const corretor={tecla:(tecla,mods,sondar)=>{
                chamadas.push([tecla,mods,sondar])
                return sondar
            }}
            verify(PreferenciasCorretor.tratarTecla(corretor,evento,true))
            verify(!PreferenciasCorretor.tratarTecla(corretor,evento,false))
            compare(chamadas,[[Qt.Key_Escape,Qt.ShiftModifier,true],[Qt.Key_Escape,Qt.ShiftModifier,false]])
            verify(!PreferenciasCorretor.tratarTecla(null,evento,false))
            verify(!PreferenciasCorretor.tratarTecla({tecla:()=>{throw Error("simulado")}},evento,false))
        }
        function test_00_ponta() {
            const c = abrir(f)
            const ponta = findChild(c, "pontaCorretor")
            verify(ponta && ponta.visible && ponta.width >= 18, "T079_PONTA")
        }
        function test_balao_acompanha_a_rolagem() {
            const pagina = createTemporaryQmlObject(
                'import QtQuick; Flickable { width: 320; height: 360; contentHeight: 900; clip: true }', raiz)
            const local = createTemporaryObject(avulso, pagina.contentItem,
                                                {y: 290, corretor:"produto_salvar", rotulo:"Local na prateleira",
                                                 sugestoes:["Auto teste"]})
            const c = abrir(local)
            const lista = Array.from(local.data).find(item => item instanceof Controles.Popup)
            verify(!!lista && lista.visible, "lista de locais não abriu")
            const ponta = findChild(c,"pontaCorretor")
            const posicao = () => ponta.mapToItem(local,0,ponta.height).y
            const y = posicao()
            pagina.contentY = 65
            noLugar()
            verify(c.aberto && ponta.visible)
            fuzzyCompare(posicao(), y, 1)
            pagina.contentY = 430
            noLugar()
            tryVerify(() => !c.aberto && !ponta.visible, 1200, "sugestão ficou sem o campo")
            tryVerify(() => !lista.visible, 1200, "lista de locais ficou sem o campo")
            verify(!c.tecla(Qt.Key_Tab,Qt.NoModifier,false))
            compare(local.texto,"aut")
            pagina.contentY = 65
            noLugar()
            tryVerify(() => c.aberto && ponta.visible)
            fuzzyCompare(posicao(),y,1)
            keyClick(Qt.Key_Tab)
            verify(local.texto !== "aut")
        }
        function test_01_limite() {
            digitar(f,"au")
            Sistema.enviar(pedido("au"),[])
            const c = f.moduloCorretor.item
            verify(!c.aberto)
            keyClick(Qt.Key_T)
            Sistema.enviar(pedido("aut"),itens())
            tryCompare(c.opcoes,"count",4)
            verify(c.opcoes.itemAt(0).visible)
            verify(c.opcoes.itemAt(0).mapToItem(f,0,0).y < 0)
            noLugar()
            mouseClick(c.opcoes.itemAt(3))
            compare(f.texto,"automático")
        }
        function test_balaoSemDivisorias() {
            const c = abrir(f)
            for (let i = 1; i < c.opcoes.count; ++i)
                compare(c.opcoes.itemAt(i).border.width, 0, "divisória entre sugestões")
            const forma = findChild(c, "corpoDoBalao")
            verify(forma && forma.radius >= Math.min(22, forma.height / 2), "balão arredondado")
            const sombra = findChild(c, "sombraDoBalao")
            verify(sombra && sombra.visible && sombra.opacity > 0 && sombra.jeito.desce > 0)
            verify(findChild(c.opcoes.itemAt(0), "legenda0").font.weight >= Font.DemiBold)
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
        function oferecer(x, texto, cursor, sugestoes, palavra, erros) {
            x.entrada.forceActiveFocus()
            tryCompare(x.entrada, "activeFocus", true)
            x.texto = texto
            x.entrada.cursorPosition = 0
            Sistema.pedidos = []
            x.entrada.cursorPosition = cursor
            tryVerify(() => Sistema.pedidos.some(p => p.d.texto === texto && p.d.cursor === cursor))
            const pedido = Sistema.pedidos.filter(p => p.d.texto === texto && p.d.cursor === cursor).pop()
            Sistema.enviar(pedido, sugestoes, erros, palavra)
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
            compare(c.atual,3)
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
        function test_43_escComLegendaCortada() {
            a.corretor = "salvar"
            const longa = "automovel".repeat(240)
            const lista = [{texto:longa, inicio:4, fim:7, aprendida:true, chave:longa}]
            const c = oferecer(a, "Kit aut novo", 7, lista)
            const legenda = c.opcoes.itemAt(0).children[0]
            verify(!legenda.visible && legenda.contentHeight > legenda.height)
            verify(!c.opcoes.itemAt(0).visible && !findChild(c, "balaoCorretor").visible)
            compare(c.tecla(Qt.Key_Escape, Qt.NoModifier, true), false)
            verify(c.aberto)
            keyClick(Qt.Key_Escape)
            verify(!c.aberto && a.entrada.activeFocus)
            compare(raiz.voltou, 1)
            compare(a.texto, "Kit aut novo")
            compare(a.entrada.cursorPosition, 7)
            compare(chamadas("corretor_esquecer").length, 0)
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
        function porRotulo(item, rotulo) {
            if (item.rotulo === rotulo && item.entrada)
                return item
            for (const filho of item.children) {
                const encontrado = porRotulo(filho,rotulo)
                if (encontrado) return encontrado
            }
            return null
        }
        function test_notas_busca_sem_corrigir_numero_e_chave() {
            const largura = raiz.width
            raiz.width = 1190
            try {
                const notas = createTemporaryObject(telaDeNotas,raiz)
                verify(!!notas)
                const x = porRotulo(notas,"Procurar (número, nome ou chave)")
                verify(!!x)
                for (const t of ["12345","0".repeat(44)]) {
                    x.texto = ""
                    Sistema.pedidos = []
                    digitar(x,t)
                    tryCompare(notas,"texto",t)
                    wait(420)
                    compare(chamadas("nota_painel").pop().texto,t)
                    compare(Sistema.pedidos.filter(p => p.cmd === "corretor_sugerir").length,0)
                    verify(!x.moduloCorretor.item?.aberto)
                    compare(x.texto,t)
                    console.log("T079_NOTAS_SEM_CORRECAO",t.length)
                }
                verify(!!x.moduloCorretor.item, "T079_NOTAS_SEM_CORRETOR")
                x.texto = ""
                digitar(x,"rolam")
                const p = pedido("rolam")
                Sistema.enviar(p,[{texto:"rolamento",inicio:0,fim:5,aprendida:false}])
                tryVerify(() => x.moduloCorretor.item.aberto)
                compare(notas.texto,"rolam")
                noLugar()
                verify(x.moduloCorretor.item.aceitar(0))
                compare(notas.texto,"rolamento")
                compare(chamadas("nota_painel").pop().texto,"rolamento")
                console.log("T079_NOTAS_NOME_ACEITO")
            } finally { raiz.width = largura }
        }
        function test_busca_nao_aceita_outra_apos_reorganizar() {
            const x = createTemporaryObject(avulso,raiz,{y:180,icone:"busca"})
            const c = abrir(x)
            keyClick(Qt.Key_Right)
            const i = c.atual
            verify(c.escolhida && c.opcoes.itemAt(i).inteira)
            // A opção deixa de caber entre escolher e confirmar. Outra cabe no lugar dela.
            c.opcoes.itemAt(i).visible = false
            verify(!c.opcoes.itemAt(i).inteira)
            for (const k of [Qt.Key_Tab, Qt.Key_Up])
                verify(!c.tecla(k, Qt.NoModifier, false), "não aceitar a vizinha")
            compare(x.texto,"aut")
        }
        function test_edicao_da_busca_com_uma_sugestao() {
            const x = createTemporaryObject(avulso,raiz,{y:180,icone:"busca"})
            const c = x.moduloCorretor.item
            function mostrar(i) {
                x.entrada.cursorPosition = i
                Sistema.pedidos = []
                c.agendar(true)
                const p = pedido("rolam")
                Sistema.enviar(p,[{texto:"rolamento",inicio:0,fim:5,aprendida:false}])
                tryVerify(() => c.aberto && c.opcoes.count === 1)
                noLugar()
            }
            digitar(x,"rolam")
            mostrar(5)
            keyClick(Qt.Key_Left)
            compare(x.entrada.cursorPosition,4,"esquerda volta ao texto")
            keyClick(Qt.Key_Tab)
            compare(x.texto,"rolam")
            x.entrada.forceActiveFocus()
            mostrar(3)
            keyClick(Qt.Key_Right)
            compare(x.entrada.cursorPosition,4,"direita no meio edita o texto")
            compare(x.texto,"rolam")
            mostrar(5)
            keyClick(Qt.Key_Right)
            compare(x.texto,"rolam")
            keyClick(Qt.Key_Up)
            compare(x.texto,"rolamento","apenas a escolha explícita autoriza aceitar")
        }
        function test_setas_de_busca_preservam_lista() {
            for (const k of [Qt.Key_Up, Qt.Key_Down, Qt.Key_Tab]) {
                Sistema.pedidos = []
                const x = createTemporaryObject(avulso,raiz,{y:180,icone:"busca"})
                const c = abrir(x)
                const antes = raiz.setas
                if (k === Qt.Key_Tab)
                    verify(!c.tecla(k, Qt.NoModifier, false), "Tab sem escolha segue a navegação")
                else {
                    keyClick(k)
                    compare(raiz.setas, antes + 1, "a seta deve chegar à lista")
                }
                compare(x.texto,"aut")
                verify(!c.aberto)
                x.destroy()
            }
            Sistema.pedidos = []
            const x = createTemporaryObject(avulso,raiz,{y:180,icone:"busca"})
            const c = abrir(x)
            keyClick(Qt.Key_Right)
            const escolhida = c.lista[c.atual].texto
            compare(x.texto,"aut")
            keyClick(Qt.Key_Tab)
            compare(x.texto, escolhida, "Tab depois de escolha explícita aceita a sugestão")
        }
        function test_recusa_nao_consulta_por_tecla() {
            const x = createTemporaryObject(avulso,raiz,{y:180,icone:"busca"})
            PreferenciasCorretor.limpar()
            Sistema.recusas = 20
            x.entrada.forceActiveFocus()
            verify(!PreferenciasCorretor.pronta && !PreferenciasCorretor.ligado)
            const antes = chamadas("corretor_ler").length
            digitar(x,"1234567890123")
            x.texto = ""
            digitar(x,"rolam")
            compare(chamadas("corretor_ler").length,antes,"ler preferências na digitação")
            Sistema.recusas = 0
            f.entrada.forceActiveFocus()
            x.entrada.forceActiveFocus()
            tryCompare(PreferenciasCorretor,"pronta",true)
            compare(chamadas("corretor_ler").length,antes+1)
        }
        function test_buscas_compartilhadas() {
            for (const props of [{icone:"busca"}, {colarCopiar:true}, {pesquisa:true}]) {
                const x = createTemporaryObject(avulso,raiz,Object.assign({y:180},props))
                verify(x && x.moduloCorretor.item, "T079_BUSCA_CAMPO " + JSON.stringify(props))
                for (const t of ["pneum", "rolam", "paraf"]) {
                    x.texto = ""
                    Sistema.pedidos = []
                    digitar(x,t)
                    const p = pedido(t)
                    verify(p.d.pesquisa === true)
                    Sistema.enviar(p,[{texto:"sugerida",inicio:0,fim:t.length,aprendida:false}])
                    const c = x.moduloCorretor.item
                    tryVerify(() => c.aberto && c.opcoes.count === 1)
                    noLugar()
                    compare(x.texto,t, "só muda se a pessoa aceitar")
                    keyClick(Qt.Key_Down)
                    compare(x.texto,t)
                    verify(!c.aberto)
                }
                x.texto = ""
                abrir(x)
                const c = x.moduloCorretor.item
                verify(c.aceitar(0))
                compare(x.texto,"auto")
                x.texto = ""
                Sistema.pedidos = []
                digitar(x,"paraf")
                const atrasada = pedido("paraf")
                x.texto = "1234567890123"
                Sistema.enviar(atrasada,itens())
                wait(420)
                verify(!c.aberto)
                compare(Sistema.pedidos.length,1,"leitor não chama o corretor")
                compare(x.texto,"1234567890123")
                PreferenciasCorretor.ligado = false
                x.texto = ""
                digitar(x,"rolam")
                wait(420)
                compare(Sistema.pedidos.length,1)
                PreferenciasCorretor.ligado = true
                x.destroy()
            }
            compare(usos().length,0)
            for (const chave of ["senha","numerico","sensivel","somenteLeitura"]) {
                const p = {icone:"busca"}
                p[chave] = true
                const x = createTemporaryObject(avulso,raiz,p)
                compare(x.moduloCorretor.status,Loader.Null)
            }
        }

        function test_busca_da_lista() {
            const x = createTemporaryObject(barraDaLista,raiz,{y:180})
            verify(x && x.moduloCorretor.item, "T079_BUSCA_LISTA")
            let pesquisas = 0
            let aberturas = 0
            x.pesquisar.connect(() => ++pesquisas)
            x.abrirResultado.connect(() => ++aberturas)
            digitar(x,"rolam")
            tryVerify(() => pesquisas === 1)
            const p = pedido("rolam")
            Sistema.enviar(p,[{texto:"rolamento",inicio:0,fim:5,aprendida:false}])
            tryVerify(() => x.moduloCorretor.item.aberto)
            noLugar()
            verify(x.moduloCorretor.item.aceitar(0))
            tryVerify(() => pesquisas === 2)
            compare(x.texto,"rolamento")
            x.texto = ""
            Sistema.pedidos = []
            digitar(x,"1234567890123")
            keyClick(Qt.Key_Return)
            compare(pesquisas,3)
            compare(aberturas,0)
            wait(420)
            compare(Sistema.pedidos.length,0)
            keyClick(Qt.Key_Return)
            compare(aberturas,1)
        }
        function test_11_excluidos() {
            verify(!g.moduloCorretor.item && !a.moduloCorretor.item)
            for (const par of [["senha",true],["numerico",true],["sensivel",true],
                               ["somenteLeitura",true],["conferir","cpf"]]) {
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
                                if (largura === 860) {
                                    const ponta = findChild(c, "pontaCorretor")
                                    const sentido = ponta.mapToItem(raiz, ponta.width, 0).x - ponta.mapToItem(raiz, 0, 0).x
                                    if (texto === "zzzzzz qqqqqq autom") {
                                        const inicio = ponta.mapToItem(balao, ponta.width / 2, 0).x
                                        verify(inicio <= 22, "mesmo com espaço à direita o balão encobriu o início do campo " + nome)
                                    }
                                    if (texto === "autom") verify(sentido > 0, nome)
                                    if (texto.length > 50) verify(sentido < 0, "ponta precisa espelhar " + nome)
                                }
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
        function opcoesPara(textos, inicio) {
            const de = inicio || 0
            return textos.map(t => ({texto:t, inicio:de, fim:de + 3}))
        }
        function test_36_quartaOpcao() {
            for (const x of [f, a]) {
                x.corretor = "salvar"
                for (const como of ["Tab", "cima", "clique", "toque"]) {
                    const texto = "🚗 aut nova"
                    const lista = opcoesPara(["automóvel", "automático", "automação", "autor"], 3)
                    const c = oferecer(x, texto, 6, lista)
                    compare(c.opcoes.count, 4)
                    const quarta = c.opcoes.itemAt(3)
                    if (como === "toque") {
                        const dedo = touchEvent(quarta)
                        const px = quarta.width / 2, py = quarta.height / 2
                        dedo.press(0, quarta, px, py).commit()
                        wait(60)
                        dedo.release(0, quarta, px, py).commit()
                    } else if (como === "clique") {
                        mouseClick(quarta)
                    } else {
                        keyClick(Qt.Key_Left)
                        compare(c.atual, 3)
                        keyClick(Qt.Key_Right)
                        compare(c.atual, 0)
                        for (let i = 0; i < 3; ++i)
                            keyClick(Qt.Key_Right)
                        compare(c.atual, 3)
                        keyClick(como === "Tab" ? Qt.Key_Tab : Qt.Key_Up)
                    }
                    tryCompare(x, "texto", "🚗 autor nova", 2000, como)
                    compare(x.entrada.cursorPosition, 8)
                    verify(x.entrada.activeFocus && !c.aberto)
                }
            }
        }
        function test_37_pilula() {
            const antes = [raiz.width, f.width, f.x, f.y]
            const lista = opcoesPara(["automóvel", "automático", "automação", "autor"])
            try {
                raiz.width = 1000
                f.width = 180
                f.x = 0
                f.y = 180
                const c = oferecer(f, "aut", 3, lista)
                const b = findChild(c, "balaoCorretor")
                const corpo = findChild(c, "corpoDoBalao")
                const ponta = findChild(c, "pontaCorretor")
                const sombra = findChild(c, "sombraDoBalao")
                verify(corpo && ponta && sombra)
                compare(c.opcoes.count, 4)
                const largura = b.width
                for (const tema of ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]) {
                    Tema.tema = tema
                    tryCompare(sombra, "status", BorderImage.Ready)
                    compare(sombra.jeito.nome, Tema.sombraLeve.nome)
                    verify(sombra.opacity > 0 && sombra.y + sombra.height > corpo.height)
                    compare(corpo.radius, corpo.height / 2)
                    verify(Qt.colorEqual(corpo.color, Tema.selecao))
                    for (const direita of [false, true]) {
                        f.x = direita ? raiz.width - f.width : 0
                        for (const topo of [false, true]) {
                            f.y = topo ? 0 : raiz.height - f.height
                            noLugar()
                            const pos = b.mapToItem(raiz, 0, 0)
                            const alvo = f.entrada.mapToItem(raiz, f.entrada.cursorRectangle.x, f.entrada.cursorRectangle.y)
                            verify(pos.x >= 0 && pos.x + b.width <= raiz.width && pos.y >= 0 && pos.y + b.height <= raiz.height)
                            verify(topo ? pos.y >= alvo.y + f.entrada.cursorRectangle.height : pos.y + b.height <= alvo.y)
                            compare(ponta.direita, direita)
                            compare(ponta.y, topo ? 0 : b.height - ponta.height)
                            const pontaX = ponta.x + ponta.width / 2
                            verify(direita ? pontaX > b.width - 32 : pontaX < 32)
                            const foto = grabImage(b.parent)
                            const pontaY = topo ? 5 : b.height - 6
                            verify(Qt.colorEqual(foto.pixel(Math.round(pontaX) + (direita ? -3 : 3), pontaY), corpo.color),
                                   "Rabicho ausente ou na cor antiga em " + tema)
                            for (let i = 0; i < 4; ++i) {
                                const op = c.opcoes.itemAt(i), l = op.children[0]
                                compare(l.text, lista[i].texto)
                                compare(l.font.weight, Font.Bold)
                                verify(Qt.colorEqual(l.color, Tema.acao) && Tema.paletas.contraste(l.color, op.color) >= 4.5)
                                compare(l.lineCount, 1)
                                if (i > 0) {
                                    const p = op.mapToItem(b, 0, 0)
                                    compare(op.border.width, 0)
                                    for (let y = 6; y < op.height - 6; ++y)
                                        verify(Qt.colorEqual(foto.pixel(Math.round(p.x), p.y + y), corpo.color),
                                               "Divisória antes de " + l.text)
                                }
                            }
                        }
                    }
                }
                const menor = oferecer(f, "aut", 3, lista.slice(0, 1))
                compare(menor.opcoes.count, 1)
                verify(findChild(menor, "balaoCorretor").width < largura)
            } finally {
                raiz.width = antes[0]
                f.width = antes[1]
                f.x = antes[2]
                f.y = antes[3]
            }
        }
        function test_38_quatroNaEstreita() {
            const textos = ["Automóvel da oficina", "Automático revisado", "Automação industrial", "automovel".repeat(6)]
            const y = f.y
            try {
                f.y = 310
                const c = oferecer(f, "aut", 3, opcoesPara(textos))
                compare(c.opcoes.count, 4)
                let fim = 0
                for (let i = 0; i < 4; ++i) {
                    const op = c.opcoes.itemAt(i), l = op.children[0]
                    const p = op.mapToItem(raiz, 0, 0)
                    verify(p.x >= 0 && p.x + op.width <= raiz.width && p.y >= fim && p.y + op.height <= f.y)
                    fim = p.y + op.height
                    compare(l.text, textos[i])
                    verify(l.visible && !l.truncated && l.contentWidth <= l.width + 1 && l.contentHeight <= op.height)
                }
                verify(c.opcoes.itemAt(3).children[0].lineCount > 1)
                mouseClick(c.opcoes.itemAt(3))
                compare(f.texto, textos[3])
            } finally { f.y = y }
        }
        function test_39_alturaCurta() {
            const y = f.y
            try {
                f.y = 240
                const textos = ["A", "B", "C", "D"].map(t => "Automóvel para revisão da suspensão dianteira e traseira da oficina " + t)
                const c = oferecer(f, "aut", 3, opcoesPara(textos))
                const b = findChild(c, "balaoCorretor")
                compare(c.opcoes.count, 4)
                const p = b.mapToItem(raiz, 0, 0)
                verify(p.y >= 0 && p.y + b.height <= raiz.height)
                const r = f.entrada.cursorRectangle
                const topo = f.entrada.mapToItem(raiz, r.x, r.y).y
                verify(p.y + b.height <= topo || p.y >= topo + r.height)
                const visivel = op => op.mapToItem(b, 0, 0).y >= 0 && op.mapToItem(b, 0, op.height).y <= b.height
                verify(visivel(c.opcoes.itemAt(0)) && !visivel(c.opcoes.itemAt(3)))
                keyClick(Qt.Key_Left)
                tryVerify(() => visivel(c.opcoes.itemAt(3)))
                keyClick(Qt.Key_Tab)
                compare(f.texto, textos[3])
            } finally { f.y = y }
        }
        function test_46_campoCheio() {
            const maximo = f.maximo
            try {
                f.maximo = 11
                const c = oferecer(f, "🚗 flie end", 7, [{texto:"flier", inicio:3, fim:7}, {texto:"file", inicio:3, fim:7}])
                const d = pedido(f.texto).d
                compare(d.maximo, 11)
                compare(d.maiusculas, false)
                compare(c.opcoes.count, 1)
                keyClick(Qt.Key_Tab)
                compare(f.texto, "🚗 file end")
            } finally { f.maximo = maximo }
        }
        function test_40_quartaMaiusculaSemPerderOFim() {
            const maximo = f.maximo
            try {
                f.maiusculas = true
                f.maximo = 8
                const lista = opcoesPara(["auto", "aula", "außa", "aura"])
                const c = oferecer(f, "AUT FIM", 3, lista)
                compare(pedido(f.texto).d.maiusculas, true)
                compare(c.opcoes.count, 3)
                compare(c.opcoes.itemAt(2).modelData.texto, "aura")
                mouseClick(c.opcoes.itemAt(2))
                compare(f.texto, "AURA FIM")
            } finally { f.maiusculas = false; f.maximo = maximo }
        }
        function test_41_arrastoRecuperado() {
            const y = f.y
            try {
                f.y = 240
                const textos = ["A", "B", "C", "D"].map(t => "Automóvel para revisão da suspensão dianteira e traseira da oficina " + t)
                const c = oferecer(f, "Kit aut novo", 7, opcoesPara(textos, 4))
                const primeira = c.opcoes.itemAt(0), segunda = c.opcoes.itemAt(1)
                const topo = primeira.mapToItem(raiz, 0, 0).y
                const p = segunda.mapToItem(raiz, 100, 17)
                // Um único salto de uma opção mais 7 px, recuperado na soltura.
                mousePress(raiz, p.x, p.y)
                mouseMove(raiz, p.x, topo + 10, 10, Qt.LeftButton)
                mouseRelease(raiz, p.x, topo + 10, Qt.LeftButton, Qt.NoModifier, 100)
                compare(f.texto, "Kit aut novo")
                compare(c.atual, 1)
                compare(segunda.mapToItem(raiz, 0, 0).y, topo)
                keyClick(Qt.Key_Tab)
                compare(f.texto, "Kit " + textos[1] + " novo")
            } finally { f.y = y }
        }
        function test_42_legendaMaiorQueOEspaco() {
            const janela = raiz.Window.window
            const antes = [raiz.width, raiz.height, f.y, f.maximo]
            try {
                // O QQuickView acompanha o tamanho da raiz nas duas dimensões.
                raiz.width = 340
                raiz.height = 480
                f.y = 210
                f.maximo = 4096
                const texto = "Kit aut novo"
                const longa = "automovel".repeat(60)
                const c = oferecer(f, texto, 7, opcoesPara([longa, "automóvel"], 4))
                compare(janela.width, 340)
                compare(janela.height, 480)
                const op = c.opcoes.itemAt(0), l = op.children[0]
                const vista = op.parent.parent.parent
                compare(l.text, longa)
                verify(l.visible && !l.truncated && l.contentWidth <= l.width && l.contentHeight <= l.height)
                verify(l.mapToItem(vista, 0, 0).y >= 0 && l.mapToItem(vista, 0, l.height).y <= vista.height)
                keyClick(Qt.Key_Tab)
                compare(f.texto, "Kit " + longa + " novo")
                compare(f.entrada.cursorPosition, 4 + longa.length)

                // Mesmo com a menor letra, esta não cabe. A opção seguinte continua acessível.
                oferecer(f, texto, 7, opcoesPara([longa.repeat(4), "automóvel"], 4))
                const cortada = c.opcoes.itemAt(0)
                verify(cortada.children[0].contentHeight > vista.height)
                verify(!cortada.visible && !cortada.children[0].visible)
                compare(c.atual, 1)
                const segunda = c.opcoes.itemAt(1)
                verify(segunda.inteira)
                compare(segunda.y, 0)
                compare(vista.contentHeight, segunda.height)
                compare(c.aceitar(0), false)
                verify(c.aberto && f.entrada.activeFocus)
                compare(f.texto, texto)
                compare(f.entrada.cursorPosition, 7)
                keyClick(Qt.Key_Right)
                compare(c.atual, 1)
                keyClick(Qt.Key_Tab)
                compare(f.texto, "Kit automóvel novo")

                // Clique e toque no mesmo ponto da área que a opção cortada deixou livre.
                oferecer(f, texto, 7, opcoesPara([longa.repeat(4), "automóvel"], 4))
                mouseClick(vista, vista.width / 2, 12)
                compare(f.texto, "Kit automóvel novo")
                compare(f.entrada.cursorPosition, 13)
                verify(!c.aberto && f.entrada.activeFocus)

                oferecer(f, texto, 7, opcoesPara([longa.repeat(4), "automóvel"], 4))
                verify(!c.opcoes.itemAt(0).visible && c.opcoes.itemAt(1).inteira)
                const dedo = touchEvent(vista)
                const x = vista.width / 2
                dedo.press(0, vista, x, 12).commit()
                wait(60)
                dedo.release(0, vista, x, 12).commit()
                tryCompare(f, "texto", "Kit automóvel novo")
                compare(f.entrada.cursorPosition, 13)
                verify(!c.aberto && f.entrada.activeFocus)
            } finally {
                raiz.width = antes[0]
                raiz.height = antes[1]
                f.y = antes[2]
                f.maximo = antes[3]
            }
        }
        function test_44_pularCortadasNosDoisSentidos() {
            a.corretor = "salvar"
            const longa = "automovel".repeat(240)
            const lista = opcoesPara(["auto", longa, "automóvel", longa], 4)
            const c = oferecer(a, "Kit aut novo", 7, lista)
            compare(c.atual, 0)
            for (const [tecla, indice] of [[Qt.Key_Right, 2], [Qt.Key_Left, 0], [Qt.Key_Left, 2]]) {
                keyClick(tecla)
                compare(c.atual, indice)
                verify(c.opcoes.itemAt(indice).inteira)
                compare(a.entrada.cursorPosition, 7)
            }
            keyClick(Qt.Key_Up)
            compare(a.texto, "Kit automóvel novo")
        }
        function test_45_semOpcaoInteiraDevolveAsTeclas() {
            const longa = "automovel".repeat(240)
            const maximo = f.maximo
            try {
                f.maximo = 4096
                const c = oferecer(f, "Kit aut novo", 7, opcoesPara([longa], 4), {inicio:4, fim:7})
                compare(c.atual, -1)
                compare(c.palavra.inicio, 4)
                compare(c.sublinhadas.length, 0)
                verify(!findChild(c, "ondaCorretor").visible)
                for (const tecla of [Qt.Key_Tab, Qt.Key_Up, Qt.Key_Left, Qt.Key_Right])
                    compare(c.tecla(tecla, Qt.NoModifier, false), false)
                compare(f.texto, "Kit aut novo")
                compare(f.entrada.cursorPosition, 7)
                keyClick(Qt.Key_Tab)
                tryCompare(g.entrada, "activeFocus", true)
                compare(f.texto, "Kit aut novo")
            } finally { f.maximo = maximo }

            a.corretor = "salvar"
            const texto = "Kit\\naut novo"
            const c = oferecer(a, texto, 7, opcoesPara([longa], 4))
            compare(c.atual, -1)
            keyClick(Qt.Key_Up)
            verify(a.entrada.cursorPosition <= 3)
            compare(a.texto, texto)

            oferecer(a, texto, 3, opcoesPara([longa]), {inicio:0, fim:3}, [{inicio:4, fim:7}])
            compare(c.atual, -1)
            verify(!findChild(c, "balaoCorretor").visible)
            compare(c.palavra.fim, 3)
            compare(c.sublinhadas.length, 1)
            compare(c.sublinhadas[0].inicio, 4)
            compare(c.sublinhadas[0].fim, 7)
            verify(findChild(c, "ondaCorretor").visible)
            keyClick(Qt.Key_Down)
            verify(a.entrada.cursorPosition >= 4)
            compare(a.texto, texto)
        }
        // 29/12/2026: a Impressão grava sem o gerente, por um comando só dela. O corretor aprende com o recado do mesmo jeito.
        function test_47_recadoDaImpressao() {
            const t = createTemporaryObject(impressao, raiz)
            f.visible = g.visible = a.visible = false
            digitar(t.recado, "oba")
            Sistema.recusar = true
            t.salvarImpressao(() => {})
            compare(chamadas("impressao_salvar").length, 1)
            compare(usos(), [], "recusado, não aprende")
            Sistema.recusar = false
            t.salvarImpressao(() => {})
            compare(chamadas("impressao_salvar")[1].rodapeVenda, "oba")
            compare(usos().map(u => u.textos), [["oba"]], "T079_IMPRESSAO")
            t.salvarImpressao(() => {})
            compare(usos().length, 1, "salvar de novo sem mexer não conta outra vez")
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
    config = (app / "qml/TelaConfiguracoes.qml").read_text()
    s = s.replace("@SALVAR_IMPRESSAO@", "\n".join(
        re.search(r"^    function " + nome + r"\(.*?^    \}\n", config, re.M | re.S)[0]
        for nome in ("dadosDaImpressao", "salvarImpressao")))
    for tela, nome in (("SecaoPagar","nova"),("SecaoPagar","nomeCat"),("TelaOrdem","veiculo"),
                       ("TelaConfiguracoes","rodapeVenda"),("TelaConfiguracoes","rodapeOrcamento"),("TelaConfiguracoes","rodapeOs")):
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
                if f.name in ("Tema.qml", "Sombra.qml", "MolduraCampo.qml"):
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
