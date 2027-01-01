#!/usr/bin/env python3
import os
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory

import json
import re

# Ordem das declarações em cada fonte. Inclui também listas apenas informativas.
INVENTARIO = """
Campo:L CartaoAviso019:F ClassificarCategorias:F ConferirPrecos:F ConflitoCnpj:L Corretor:F DetalheEncomenda:F
EmissaoFiscal:F EscolherOpcao:F EscolherUnidade:F LinhaFornecedorPeca:L ListaBase:L Main:F MetasDre:F
MioloDaJanelinha:F MolduraDeAcesso:F ResumoDaVenda:F SecaoCheques:L SecaoDre:F SecaoIndicadores:F
SecaoNotasFiscais:F SecaoPagamentos:F SecaoPagar:FFFL SecaoResumo:F SecaoVendidos:L TelaCaixa:F
TelaCompra:F TelaCompras:F TelaConfiguracoes:F TelaDevolucao:F TelaDuplicatas:F TelaEstoque:F
TelaEtiquetas:FFF TelaFinanceiro:F TelaFiscal:F TelaInicio:F TelaOrdem:FF TelaOrdens:FF TelaPainel:F
TelaPeca:F TelaPecas:F TelaPendenciasXml:FFFL TelaPessoa:F TelaPessoas:F TelaRascunhos:F
TelaReceber:FFF TelaUsuarios:S TelaVender:FF VazioDaLista:F
"""

LINHA = """Item {
    width: bancada.width
    height: 84
    LinhaPessoa {
        width: parent.width / 2
        height: parent.height
        item: ({nome: "Teste", ativo: true})
        onAbrir: ++bancada.cliques
    }
    LinhaContaPagar {
        x: parent.width / 2
        width: x
        height: parent.height
        item: ({descricao: "Teste", situacao: "paga", vencimento: "", parcela: "1/1", valor: "1,00", saldo: "0,00", pago: "1,00"})
        onAbrir: ++bancada.cliques
        onPagar: ++bancada.cliques
    }
}"""


ROLAVEIS = set("Flickable ListView GridView TableView TreeView ScrollView PathView SwipeView Tumbler HorizontalHeaderView VerticalHeaderView".split())
AVISOS = {"Aviso", "Notificacao", "CartaoNotificacao", "CartaoAviso019"}
# A pílula do abismo (0.9.20, 023) é um aviso sem a ProtecaoAviso: arrastar em cima dela rola a lista dos avisos, e atrás dela
# não há tela nenhuma (o vão é preto). O arrasto, a roda e o clique dela são provados em qml_023_abismo.
AVISO_DO_ABISMO = {"PilulaDoAviso"}
# Têm "aviso" no nome e não são cartões que se arrastam: o aviso do Início é uma pílula do abismo (qml_023_abismo e qml_023_inicio).
SEM_CARTAO = {"AvisoDaEdicao", "ProtecaoAviso", "TextoErro", "AvisosInicio019", "AvisosDoInicio", "ConteudoDoAviso", "DestinosDosAvisos", "DetalhesDoAviso",
              "LuzDosAvisos"}
USOS = {
    "AvisosInicio019": ["CartaoAviso019"], "ContinuarInicio019": ["CartaoAviso019"], "RodapeTema019": ["CartaoAviso019"],
    "TelaInicio": ["PilulaDoAviso"], "Guia": ["Notificacao"],
    "Main": ["CartaoNotificacao", "Aviso"], "Abismo": ["PilulaDoAviso", "PilulaDoAviso"],
}
ACEITAM = set("AbstractButton Button CheckBox CheckDelegate ItemDelegate RadioButton RadioDelegate RoundButton Switch SwitchDelegate SwipeDelegate ToolButton MouseArea".split())
OBJETO = re.compile(r"\b(?:\w+\s*\.\s*)*([A-Z]\w*)\s*\{")
LITERAL = re.compile(r'''//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`''', re.S)
TEMPLATE = re.compile(r"\\.|`|\$\{", re.S)
INTERPOLACAO = re.compile(LITERAL.pattern + r"|[{}]|\w+", re.S)


def fim_template(fonte, pos, nomes):
    # A pilha alterna texto (zero) e expressão (profundidade das chaves).
    # Aspas, comentários e escapes não encerram a interpolação.
    pilha = [0]
    while pilha:
        padrao = INTERPOLACAO if pilha[-1] else TEMPLATE
        m = padrao.search(fonte, pos)
        if not m:
            raise ValueError("Template incompleto")
        pos = m.end()
        if not pilha[-1]:
            if m[0] == "`":
                pilha.pop()
            elif m[0] == "${":
                pilha[-1] = 1
        elif m[0] == "`":
            pilha.append(0)
        elif m[0] == "{":
            pilha[-1] += 1
        elif m[0] == "}":
            pilha[-1] -= 1
        elif m[0].isidentifier():
            nomes.append(m[0])
    return pos


def tokens(fonte, inicio=0, fim=None):
    while m := LITERAL.search(fonte, inicio, fim if fim is not None else len(fonte)):
        nomes = []
        inicio = fim_template(fonte, m.end(), nomes) if m[0] == "`" else m.end()
        yield m.start(), inicio, nomes


def limpar(fonte):
    s = list(fonte)
    for a, b, _ in tokens(fonte):
        s[a:b] = re.sub(r"[^\n]", " ", fonte[a:b])
    return "".join(s)


from functools import lru_cache
limpar = lru_cache(maxsize=256)(limpar)


# Não interpretar JavaScript para adivinhar o tipo em tempo de execução.
# Aceitar somente as fábricas e as expressões de Loader já inventariadas.
# O corretor (T079) carrega à parte: se o arquivo faltar ou quebrar, o campo continua aceitando o texto.
CORRETOR = {nome: f'setSource("Corretor.qml", {{alvo: {alvo}}})' for nome, alvo in (("AreaTexto", "area"), ("Campo", "campo"))}
CARREGADORES = {
    **{nome: [chamada] for nome, chamada in CORRETOR.items()},
    "/app/qml_android/LeitorCamera": ["sourceComponent: Item {"],
    # O motivo do botão desabilitado: a dica só existe com o mouse em cima dele.
    "Botao": ["sourceComponent: ToolTip {"],
    "Guia": ["sourceComponent: Notificacao {"],
    "Abismo": ["sourceComponent: PilulaDoAviso {"],
    # A TelaPartida (o abismo, 0.9.20) e, dentro dela, a lista dos avisos: os dois componentes são varridos abaixo.
    "Main": ['source: Tema.celular ? Qt.resolvedUrl("../qml_android/LeitorCamera.qml") : ""',
             "sourceComponent: telaDoAbismo", "sourceComponent: Abismo {"],
    "TelaPartida": ["sourceComponent: partida.GraphicsInfo.api === GraphicsInfo.Software ? porProcessador : comPlaca"],
    "TelaConfiguracoes": ['source: "TelaFiscal.qml"', 'source: "ComissaoConfiguracoes.qml"', 'sourceComponent: SecaoBackup { width: corpo.width }', 'source: "SecaoCorretor.qml"', 'source: "SecaoLaya.qml"'],
    # Um bloco de linhas da página: quem usa dá o delegate, e é lá que ele é conferido.
    "LinhasDaPagina": ["sourceComponent: ColumnLayout {"],
    "TelaEstoque": ['source: ({ comprar: "SecaoComprar.qml", encomendas: "SecaoEncomendas.qml", '
                    'vendidos: Qt.platform.os === "android" ? "SecaoVendidos.qml" : "GiroDoEstoque.qml", '
                    'parados: "SecaoParados.qml" })[tela.secao]'],
    # 024 T118: a janelinha da importação só é montada quando alguém a chama; ela é varrida como as outras.
    "TelaPecas": ["sourceComponent: ImportarCadastros {"],
    "TelaPessoas": ["sourceComponent: ImportarCadastros {"],
    # 024 T119: as janelinhas da aba das pendências, e o recado em cima da lista (ou dentro dela, na janela pequena).
    "PendenciasDaImportacao": ["sourceComponent: DescartarPendencia {", "sourceComponent: EscolherPeca {", "sourceComponent: EscolherUnidade {",
                               "sourceComponent: recados", "sourceComponent: recados", "sourceComponent: recados"],
    "TelaPendenciasXml": ['sourceComponent: tela.pagina === "novas" ? paginaNovas : tela.pagina === "escolhas" ? paginaEscolhas : tela.pagina === "fim" ? paginaFim : tela.pagina === "lote" ? paginaLote : paginaTriagem',
                          # A linha das Peças novas (T157): o problema, a decisão, os dados do XML nas duas formas, os botões dela e o
                          # rodapé só são criados na linha que os mostra.
                          # 025: a peça parecida que o Laya achou é o primeiro deles, com o botão "É esta".
                          "sourceComponent: Flow {",
                          "sourceComponent: DadoDaPeca {", "sourceComponent: Column {", "sourceComponent: Flow {", "sourceComponent: Row {",
                          "sourceComponent: Botao {", "sourceComponent: Botao {", "sourceComponent: Row {"],
}
for tela, secoes in {
    "TelaFinanceiro": "pagar:Pagar contas:Contas cheques:Cheques fluxo:Fluxo comissoes:Comissoes",
    "TelaPainel": "resumo:Resumo dre:Dre pecas:Indicadores clientes:Clientes fornecedores:Fornecedores pagamentos:Pagamentos",
}.items():
    pares = [p.split(":") for p in secoes.split()]
    CARREGADORES[tela] = ["source: ({ " + ", ".join(f'{k}: "Secao{v}.qml"' for k, v in pares) + " })[tela.secao]"]

# Main.trocarPara cria a tela de navegação. Todas as telas são varridas abaixo.
FABRICA = 'Qt.createComponent(Qt.resolvedUrl(tela + ".qml"), Component.PreferSynchronous)'
NOME_AVISO = re.compile(r"aviso|notifica|alert|banner|toast|snackbar|lembrete|mensagem|recado|warning|notification|erro|falha|error|atencao|atenção", re.I)
REVISADOS = {
    # O abismo de notificações (0.9.20, 023): as pílulas, a lista delas, as regras e o fio das bordas (qml_023_abismo).
    "Abismo": "Connections*2 id=aviso mensagem.Item objectName=abismoDosAvisos objectName=listaDosAvisos",
    "BordaDoAbismo": "",
    "FilaDoAbismo": "mensagem.QtObject",
    "PilulaDoAviso": "cor.Rectangle*2 id=fraseDoAviso mensagem.Flow mensagem.Item mensagem.Text*2 objectName=botaoDoAviso objectName=fraseDoAviso objectName=pilulaDoAviso objectName=segundoBotaoDoAviso",
    "EscolherFornecedorNota": "",
    "JanelaCodigoNovo": "Campo Nota TextoErro diagnostico.TextoErro mensagem.Nota objectName=erroDoCodigoNovo protegido.Nota",
    "JanelaEsqueciASenha": "Campo*4 Nota TextoErro diagnostico.TextoErro objectName=erroDoEsqueci",
    "LayaNaBusca": "",
    "MarcaLaya": "Image",
    "LimpezaNaPausa": "Connections",
    "SecaoLaya": "Faixa*2 Nota*4",
    "/app/base/Api": "Connections mensagem.QtObject",
    "/app/base/Paleta019": "",
    "/app/base/PreferenciasCorretor": "Connections",
    "/app/base/ServicosDaTela": "",
    "/app/base/Tema": "cor.QtObject corLiteral*3",
    "/app/qml_android/LeitorCamera": "Popup corLiteral id=aviso inicioAviso mensagem.Rectangle mensagem.Text",
    "/instalador/appimage/DependenciasDoAppImage": "",
    "AcaoInicio019": "",
    "AjusteEstoque": "Campo*2 Nota*2 diagnostico.Nota",
    "Aparencia": "Image mensagem.ColumnLayout",
    # 023: a frase do trabalho parado e os conteúdos dos avisos de Compras, com a lista e o embrulho deles.
    "AvisoDaEdicao": "Connections*2 id=aviso",
    "ArquivosNaoEntraram": "Nota*2",
    "ArquivosQueEsperam": "Nota",
    "ConteudoDoAviso": "",
    "JanelinhaDoConteudo": "Binding*2 Connections mensagem.Painel",
    "ListaDoConteudo": "",
    "NotasDeOutroCnpj": "Connections Nota",
    "TrabalhoParado": "",
    "AreaTexto": "TextArea cor.Rotulo cor.Text diagnostico.Text mensagem.Text protegido.Text",
    "ArrastoLista": "Binding*2 Connections*2",
    "Aviso": "Image id=aviso id=textoDoAviso id=tituloDoAviso inicioAviso*2 mensagem.ColumnLayout mensagem.SuperficieCartao mensagem.Text*4 objectName=cartaoDoAviso objectName=iconeDoAviso*2 objectName=tempoDoAviso objectName=textoDoAviso objectName=tituloDoAviso textoViaPropriedade*2",
    "AvisosInicio019": "",
    "Balao": "",
    "Botao": "ToolTip cor.Rectangle",
    "BotaoCartao": "",
    "Cabecalho": "Binding Popup",
    "CabecalhoLista": "cor.Rectangle",
    "Campo": "Connections Popup ScrollBar cor.Rotulo cor.Text diagnostico.Text mensagem.Text protegido.Text",
    "CampoNumero": "Campo",
    "CartaoAviso019": "cor.Rectangle corLiteral*2",
    "CartaoNotificacao": "Image cor.SuperficieCartao",
    "CartaoNumero": "",
    "Chip": "",
    "ClassificarCategorias": "Nota*4 ScrollBar Selecao TextoErro diagnostico.TextoErro mensagem.Nota*2 protegido.Nota*2",
    # Sistema.memorizou confirma a gravação assíncrona de cada edição. As outras conexões
    # acompanham o texto do campo, a saída confirmada da conta e o encerramento do programa.
    "BuscasDaTela": "Connections*4",
    "ConferirConsulta": "Binding Connections Instantiator",
    "ConferirPrecos": "Connections Nota*4 ScrollBar TextoErro mensagem.Painel mensagem.TextoErro",
    "BlocoDaSenha": "Campo Selecao",
    "ConflitoCnpj": "Faixa*4 Nota*5 ScrollBar cor.Faixa mensagem.Faixa mensagem.Nota protegido.Faixa protegido.Nota",
    "ContinuarInicio019": "",
    "CopiasDeTrabalho": "",
    "Corretor": "Connections*3 Popup cor.Canvas cor.Popup",
    "DescartarPendencia": "Campo Nota TextoErro diagnostico.TextoErro objectName=erroDoDescarte",
    "DetalheDre": "Nota*5 TextoErro diagnostico.TextoErro mensagem.Nota protegido.Nota",
    "Dialogo": "mensagem.MioloDaJanelinha mensagem.Painel mensagem.Text",
    "EmDia": "",
    "EmissaoFiscal": "Faixa*2 Nota*9 mensagem.Nota*2 protegido.Nota*2",
    "EscolhaDoRascunho": "Faixa Nota*3",
    "EscolherOpcao": "",
    "EscolherPeca": "Campo Nota*3 diagnostico.Nota mensagem.Nota protegido.Nota",
    "EscolherUnidade": "Campo*2 Nota",
    "EstadoVazio": "",
    "Etapas": "cor.Rectangle",
    "Faixa": "Nota",
    "FolgaDoFim": "",
    "GradeInicio019": "Connections",
    "GraficoBarras": "",
    "Guia": "Connections*4 corLiteral*2 id=notificacao mensagem.Item*2 mensagem.Loader mensagem.Notificacao",
    "Icone": "Connections",
    "IconeCirculo": "",
    "IconeFuncao": "",
    "ImportarCadastros": "Connections Nota*2 TextoErro cor.Nota diagnostico.TextoErro mensagem.Nota mensagem.Painel mensagem.Repeater mensagem.Text objectName=erroDaImportacao protegido.Nota protegido.Text",
    "JanelaDaSaida": "Campo*4 Nota*6 Selecao*2 TextoErro diagnostico.TextoErro inicioAviso mensagem.Nota*3 objectName=erroDaSaida protegido.Nota*3",
    "JanelaOfertasDePermissoes": "Campo TextoErro diagnostico.TextoErro objectName=erroDaOferta",
    "LembrancaDaTela": "Connections*2 mensagem.Item",
    "Linha": "",
    "LinhaAplicacao": "Campo*5 cor.LinhaBase",
    "LinhaBase": "cor.FocusScope",
    "LinhaCandidata": "",
    "LinhaCarrinho": "Campo*3 cor.Text diagnostico.Text mensagem.Text protegido.Text",
    "LinhaCompra": "",
    "LinhaContaPagar": "cor.LinhaBase",
    "LinhaDevedor": "cor.Text",
    "LinhaEquivalente": "Campo*2",
    "LinhaFluxo": "cor.ColunaDaLoja*2 cor.Rectangle",
    "LinhaImportar": "",
    "LinhaItemCompra": "Campo Faixa Nota*2 cor.Icone cor.Text*2",
    "LinhasDaPagina": "Connections",
    "LugarDaLista": "Connections*4",
    "TextoComFim": "",
    "LinhaPagamento": "",
    "LinhaParcela": "cor.Text cor.TextoEmPedacos",
    "LinhaPendencia": "",
    "LinhaPeca": "Balao*2",
    "LinhaPessoa": "cor.Coluna mensagem.Coluna*2 mensagem.Text",
    "LinhaPreco": "Campo*2",
    "LinhaRanking": "Nota*2",
    "LinhaRegraSt": "Campo*6 Selecao",
    "LinhaVeiculo": "Campo*2",
    "LinhaVenda": "",
    "LinhaRotuloValor": "",
    "LinkAcao": "",
    "ListaBase": "Connections ScrollBar",
    "Main": "Connections*12 Dialogo Nota*5 ScrollBar StackView diagnostico.Text*2 id=aviso id=avisos inicioAviso*2 mensagem.ApplicationWindow mensagem.TelaPartida",
    "Marcar": "",
    "MatrizQr": "",
    "MetasDre": "Campo Nota*4 ScrollBar Selecao*3 TextoErro diagnostico.TextoErro inicioAviso mensagem.Painel",
    "MenuDaLinha": "Instantiator cor.MenuItem",
    "MolduraCampo": "cor.Rectangle*2",
    "Movimento": "Connections",
    "Nota": "",
    "Notificacao": "DragHandler Image cor.Item mensagem.BotaoCartao*4 mensagem.Item mensagem.Rectangle mensagem.Repeater mensagem.Text*3 objectName=cartaoNotificacao",
    "Olho": "",
    "Painel": "Binding Connections Popup",
    "PainelCheques": "Campo*4 cor.Text diagnostico.Text mensagem.Text protegido.Text",
    "PapelDeParede": "Image",
    "MioloDaJanelinha": "Connections ScrollBar",
    "PedirGerente": "mensagem.Painel",
    "PendenciasDaImportacao": "Campo*5 Connections Nota TextoErro diagnostico.TextoErro id=recados mensagem.Item objectName=erroDasPendencias objectName=recadoDasPendencias",
    "PerguntaMotivo": "Campo Nota TextoErro diagnostico.TextoErro mensagem.Nota mensagem.Painel",
    "PilulaInicio019": "",
    "Pilulas": "",
    "Progresso": "",
    "PressaoLinha": "",
    "PrintDoCodigo": "Connections Nota",
    "ProtecaoAviso": "",
    "RascunhoDaTela": "",
    "ResolverAli": "Campo Selecao TextoErro",
    "RodapeTema019": "mensagem.CartaoAviso019",
    "Rotulo": "",
    "SecaoBackup": "Binding*2 Campo*4 Dialogo Faixa*7 Nota*19 Selecao TextEdit cor.Chip cor.Nota cor.Rectangle cor.Text*2 diagnostico.Nota diagnostico.Repeater id=restauracaoInterrompida inicioAviso mensagem.ColumnLayout mensagem.Faixa*4 mensagem.Nota*7 mensagem.Repeater mensagem.Text objectName=faixaRestauracaoInterrompida protegido.Faixa*4 protegido.Nota*6 protegido.Text",
    "SecaoCheques": "Campo*3 Nota*11 ScrollBar Selecao TextoErro*4 cor.CartaoNumero cor.ColunaDaLoja cor.Nota cor.Rectangle diagnostico.TextoErro*4 mensagem.FocusScope mensagem.Painel",
    "SecaoClientes": "",
    "SecaoComissoes": "Campo*3 Nota*6 TextoErro*2 cor.Rectangle diagnostico.TextoErro*2",
    "SecaoComprar": "Campo*2 Nota",
    "SecaoContas": "Campo*9 Nota*8 Selecao*3 TextoErro*4 cor.ColunaDaLoja cor.LinhaBase diagnostico.TextoErro*4 mensagem.FocusScope",
    "SecaoCorretor": "Connections Faixa*2 Nota*2 mensagem.ColunasConfig",
    "SecaoDre": "Faixa*7 Nota ScrollBar cor.Celula*3 mensagem.Apoio*5 mensagem.Repeater protegido.Apoio*5",
    "SecaoEncomendas": "Campo*6 Nota TextoErro cor.Control diagnostico.TextoErro mensagem.CartaoNumero mensagem.ListaDoEstoque",
    "SecaoFluxo": "Campo*2 Nota*4 TextoErro cor.CartaoNumero*2 cor.Nota diagnostico.TextoErro mensagem.Nota*2 protegido.Nota*2",
    "SecaoFornecedores": "",
    "SecaoIndicadores": "Campo Faixa*3 Nota*2 ScrollBar mensagem.Apoio protegido.Apoio",
    "SecaoNotasFiscais": "Campo*3 Faixa Nota*4 Selecao*3 TextEdit cor.Rectangle id=mensagemSefaz mensagem.Botao*2 mensagem.Nota mensagem.Rectangle*2 mensagem.TextEdit protegido.Botao protegido.Nota protegido.Rectangle*2",
    "SecaoPagamentos": "Faixa Nota*2 ScrollBar",
    "SecaoPagar": "Campo*24 Connections Nota*13 ScrollBar*4 Selecao*3 TextoErro*4 cor.CartaoNumero*2 cor.Nota diagnostico.TextoErro*4 id=aviso id=avisosCredito inicioAviso mensagem.Column mensagem.Flickable mensagem.FocusScope mensagem.Nota*2 mensagem.Painel mensagem.Rectangle objectName=avisoCreditoFornecedor objectName=avisoPagamento protegido.Nota",
    "SecaoParados": "Campo*2 Nota",
    "SecaoResumo": "Faixa*7 Nota ScrollBar cor.LinhaRotuloValor cor.Numero*3 id=atencaoResumo inicioAviso*2 mensagem.Apoio*2 mensagem.Numero*2 mensagem.Repeater protegido.Apoio*2 protegido.Numero*2",
    "SecaoVendidos": "Campo Nota ScrollBar cor.Chip cor.Text",
    "SeguirFoco": "Connections*2",
    "Selecao": "ComboBox Popup cor.Rotulo cor.Text diagnostico.Text mensagem.Text protegido.Text",
    "SeparadorDeBloco": "",
    "Seta": "",
    "TelaBoasVindas": "Campo*6 Nota*4 Selecao mensagem.Nota protegido.Nota",
    "TelaCaixa": "Campo*4 Connections*3 Faixa*3 Nota*7 ScrollBar Selecao*2 cor.Nota cor.Rotulo id=avisoDaEdicao mensagem.Nota mensagem.Rotulo protegido.Nota",
    "TelaCompra": "Campo*6 Faixa*5 Nota*14 ScrollBar Selecao TextEdit*3 cor.Nota*2 cor.Rotulo id=avisoDaEdicao id=avisoTopo inicioAviso mensagem.FocusScope mensagem.Nota*3 mensagem.Rotulo mensagem.Text objectName=avisoDoEstorno protegido.Nota*3",
    "TelaCompras": "Campo Faixa*3 Nota inicioAviso mensagem.FocusScope",
    "SaidasDeGerente": "",
    "TelaConfiguracoes": "Campo*29 Connections Faixa*24 Image*2 Nota*37 ScrollBar Selecao*2 TextEdit cor.Celula cor.Nota*2 cor.Rectangle*2 cor.Rotulo cor.Text*7 diagnostico.Celula diagnostico.Text id=avisoDaEdicao inicioAviso*4 mensagem.Celula mensagem.Faixa mensagem.FocusScope mensagem.Linha mensagem.Nota*9 mensagem.Rotulo mensagem.Text*6 objectName=avisoSaidas objectName=recadosConfig protegido.Celula protegido.Faixa protegido.Nota*9 protegido.Text*6",
    "TelaDevolucao": "Binding*2 Campo*5 Connections Faixa*5 Nota*13 ScrollBar TextoErro cor.Nota cor.Rotulo id=avisoDaEdicao mensagem.FocusScope mensagem.Nota mensagem.Rotulo mensagem.TextoErro protegido.Nota",
    "TelaEntrar": "Campo*2 Nota*4 cor.SuperficieCartao inicioAviso mensagem.FocusScope mensagem.Nota",
    "TelaEstoque": "ScrollBar",
    "TelaEtiquetas": "Campo*4 Faixa*5 Nota*7 ScrollBar*3 Selecao TextoErro cor.Chip cor.Faixa cor.Rotulo id=avisoDaEdicao inicioAviso*2 mensagem.Faixa mensagem.FocusScope mensagem.Rotulo mensagem.Text protegido.Faixa protegido.Text",
    "TelaFinanceiro": "Binding Connections*2 ScrollBar",
    "TelaFiscal": "Campo Faixa*9 Nota*11 ScrollBar Selecao*2 cor.Faixa*2 cor.Text inicioAviso mensagem.Faixa*6 mensagem.FocusScope mensagem.Nota*4 protegido.Faixa*6 protegido.Nota*4",
    "TelaInicio": "Binding Campo Nota*2 ScrollBar ToolTip id=avisos inicioAviso mensagem.Botao mensagem.FocusScope objectName=avisosDoInicio objectName=avisosSemAbismo objectName=luzDosAvisos",
    "AvisosDoInicio": "Connections*2 mensagem.Item objectName=janelinhaDoAviso",
    "DestinosDosAvisos": "mensagem.QtObject",
    "DetalhesDoAviso": "mensagem.ConteudoDoAviso mensagem.Repeater mensagem.Text objectName=detalhesDoAviso",
    "LuzDosAvisos": "inicioAviso*2",
    "TelaJuntar": "Campo*3 Nota*6 cor.Nota cor.Text diagnostico.Nota diagnostico.Text inicioAviso mensagem.Nota*2 mensagem.Text protegido.Nota*2 protegido.Text",
    "TelaOrcamentos": "BuscaDaLista",
    "TelaOrdem": "Binding Campo*11 Faixa*8 Nota*8 ScrollBar*2 Selecao TextoErro*3 cor.Dado*2 cor.Nota cor.Rotulo*2 cor.Text diagnostico.Dado diagnostico.TextoErro*3 id=avisoDaEdicao id=previa.aviso mensagem.FocusScope mensagem.Nota mensagem.Rotulo*2 protegido.Nota",
    "TelaOrdens": "BuscaDaLista ScrollBar cor.Apoio*2 cor.Dado diagnostico.EstadoVazio id=aviso id=avisos inicioAviso mensagem.ColumnLayout mensagem.Dado mensagem.Flickable mensagem.LinkAcao mensagem.RowLayout protegido.Dado",
    "TelaPainel": "Campo*2 Connections*2 Faixa Nota*2 ScrollBar Selecao*2 id=lembrete mensagem.FocusScope objectName=lembreteDoResultado",
    "TelaPeca": "Balao Campo*24 Connections*2 Faixa Nota*26 ScrollBar Selecao*7 cor.Nota*2 cor.Rotulo*2 cor.Text*2 id=avisoDaEdicao id=avisoPrincipal id=avisoTabelas inicioAviso mensagem.Balao mensagem.FocusScope mensagem.Nota*6 mensagem.Painel mensagem.Rotulo*2 mensagem.SuperficieCartao mensagem.Text protegido.Balao protegido.Nota*5 protegido.Rotulo*2 protegido.SuperficieCartao protegido.Text",
    "TelaPartida": "Connections",
    "TelaPecas": "Campo inicioAviso",
    "TelaPendenciasXml": "Faixa*3 Nota*20 ScrollBar*4 Selecao TextArea cor.DadoDaPeca cor.DadoXml cor.Monte cor.Nota*2 cor.Rotulo diagnostico.FocusScope diagnostico.Nota id=avisoDaEdicao inicioAviso*2 mensagem.DadoDaPeca mensagem.FocusScope mensagem.Item mensagem.Nota*8 mensagem.Rotulo objectName=avisoDescarte objectName=avisoRestaurado objectName=erroEscolha protegido.DadoDaPeca protegido.Item protegido.Nota*8",
    "TelaPessoa": "Campo*16 Faixa*7 Nota*6 ScrollBar Selecao cor.Nota cor.Rotulo*2 cor.Text id=avisoDaEdicao inicioAviso*9 mensagem.FocusScope mensagem.Rotulo*2 mensagem.Text protegido.Text",
    "TelaPessoas": "BuscaDaLista",
    "TelaRascunhos": "Campo Faixa*3 Nota*5 ScrollBar cor.LinhaBase cor.Nota cor.Text mensagem.Nota protegido.Nota",
    "TelaReceber": "Campo*9 Nota*7 ScrollBar*3 cor.Rotulo cor.Text*3 cor.TextoEmPedacos cor.Titulo diagnostico.Text*3 id=avisoDaEdicao mensagem.FocusScope mensagem.Nota mensagem.Painel mensagem.Rotulo mensagem.Text*3 objectName=avisoLimiteDesconto protegido.Nota protegido.Rotulo protegido.Text*3",
    "TelaTrocas": "BuscaDaLista Faixa Nota*5 mensagem.FocusScope",
    "TelaUsuarios": "Campo*9 Connections Faixa*3 Nota*24 Selecao*3 TextoErro*3 cor.Nota diagnostico.TextoErro*3 id=aviso id=avisoDuplicatas inicioAviso*4 mensagem.Botao mensagem.Chip mensagem.FocusScope mensagem.LinhaBase mensagem.Nota*12 objectName=avisoCargoPendente objectName=avisoCopiaAnterior objectName=avisoDoCodigoDaJuncao protegido.Nota*12",
    "TelaVenda": "Campo Nota id=aviso mensagem.Item*2 protegido.Item",
    "TelaVender": "Campo*8 Faixa*2 Nota*9 ScrollBar Selecao*3 cor.Rectangle cor.Rotulo cor.Text*5 diagnostico.Text*2 id=avisoDaEdicao mensagem.FocusScope mensagem.Linha mensagem.Nota*2 mensagem.Painel mensagem.Repeater mensagem.Rotulo mensagem.Text*5 protegido.Nota*2 protegido.Text*5",
    "TextoErro": "cor.Text",
    "Titulo": "",
    "TopoComSeta": "Nota",
    "TravaRolagem": "Binding",
    "Sombra": "",
    "SuperficieCartao": "",
    "VazioDaLista": "",
    "MudarDeLugar": "",
    "TextoEmPedacos": "",
    "BuscaDaLista": "Campo",
    "ComissaoConfiguracoes": "Campo*4 Faixa*4 Nota*10 Selecao",
    "ConsultaComissoes": "",
    "DesfazerLoteXml": "",
    "DevolucoesRanking": "Nota*2",
    "LinhaPessoaPainel": "Nota*2 cor.Celula cor.Nota",
    "ListaDoEstoque": "",
    "PainelDePessoas": "Nota*2 id=avisoVazio mensagem.Column objectName=mensagemVaziaDoPainel",
    "PeriodoFinanceiro": "",
    "TelaDuplicatas": "Binding Campo Dialogo Faixa*2 Nota*10 ScrollBar cor.Text*3 mensagem.Faixa*2 mensagem.FocusScope mensagem.Nota*7 mensagem.Text*7 protegido.Faixa*2 protegido.Nota*7 protegido.Text*7",
    "CaixaResumo": "Faixa*4 Nota*5",
    "CaixasAnteriores": "Faixa Nota",
    "ColunaDaLoja": "",
    "ColunasConfig": "",
    "DetalheEncomenda": "ScrollBar TextEdit",
    "FiltrosPecas": "",
    "GiroDoEstoque": "Campo Nota cor.ColunaDaLoja",
    "LinhaFornecedorPeca": "Campo*2 Nota*3 ScrollBar cor.Rectangle mensagem.Nota mensagem.Rectangle protegido.Nota",
    "ListaDaConta": "",
    "MolduraDeAcesso": "Image Nota*2 ScrollBar",
    "PagamentosRecebidos": "Nota*3",
    "PecasDaVenda": "",
    "QuadroDaLoja": "",
    "RankingPainel": "",
    "ResultadosBalcao": "cor.Text",
    "ResumoDaVenda": "Faixa*5 Nota ScrollBar",
    "VendasDoCaixa": "Nota",
    "VistasPainel": "",
}
LOCAIS = {'TelaOrdens': 1, 'LinhaFornecedorPeca': 1, 'AreaTexto': 1, 'Campo': 1, 'ClassificarCategorias': 2, 'DetalheDre': 1, 'EscolherPeca': 1,
          'ConflitoCnpj': 2, 'EmissaoFiscal': 2, 'ImportarCadastros': 2, 'JanelaCodigoNovo': 1, 'JanelaDaSaida': 3, 'LinhaCarrinho': 1, 'PainelCheques': 1,
          'SecaoBackup': 11, 'SecaoPagar': 1, 'SecaoDre': 5, 'SecaoFluxo': 2, 'SecaoIndicadores': 1, 'SecaoNotasFiscais': 4,
          'SecaoResumo': 4, 'Selecao': 1, 'TelaBoasVindas': 1, 'TelaCaixa': 1, 'TelaCompra': 3, 'TelaDevolucao': 1,
          'TelaConfiguracoes': 17, 'TelaDuplicatas': 16, 'TelaEtiquetas': 2, 'TelaFiscal': 10,
          'TelaJuntar': 3, 'TelaOrdem': 1, 'TelaPeca': 10, 'TelaPendenciasXml': 10,
          'TelaPessoa': 1, 'TelaRascunhos': 1, 'TelaReceber': 5,
          'TelaUsuarios': 12, 'TelaVenda': 1, 'TelaVender': 7, 'TextoErro': 1}


# Nota e Faixa também servem para instruções, títulos e seções de
# formulário. Rosa pode ser seleção e vermelho pode ser saldo. Catalogar
# essas ocorrências sem impedir o arrasto das linhas de dados comuns.
from collections import Counter

SUPERFICIES = set("""
Faixa Nota TextoErro Balao Campo BuscaDaLista Selecao Image ComboBox Dialogo Popup ToolTip Instantiator
TextArea TextEdit ScrollBar Slider SpinBox Switch Binding Connections
DragHandler WheelHandler PinchHandler StackView
""".split())
COR_AVISO = re.compile(
    r"\b(?:Tema|[pP]aleta\w*)\s*\.\s*(?:atencao|erro|rosa|vermelho|amarelo|dourado|perigo|"
    r"critico|bordaAtencao|bordaCritico|roxoVermelho|roxoDourado|selecao|cabecalho)\w*")
TEM_TEXTO = re.compile(r"\b(?:(?:text|texto|titulo|rotulo|subtitulo)\s*:|(?:Text|TextoEmPedacos|Label|Nota|Rotulo|Titulo)\s*\{)")


# Compare os canais em vez de manter uma lista de hexadecimais.
# Cobre inclusive os rosas muito claros e tons de vinho.
def avermelhada(r, g, b):
    return (r > g and r >= b) or (r == g and r > b)


def cor_literal(valor):
    if re.fullmatch(r"#[\da-f]+", valor, re.I):
        rgb = valor[3:] if len(valor) == 9 else valor[1:]  # #AARRGGBB
        if len(rgb) in (3, 6, 9, 12):
            n = len(rgb) // 3
            return avermelhada(*(int(rgb[i:i+n], 16) for i in range(0, len(rgb), n)))
    return valor.lower() in {
        "orange", "yellow", "red", "darkred", "indianred", "orangered", "palevioletred", "mediumvioletred",
        "pink", "deeppink", "hotpink", "lightpink", "lightcoral", "coral", "crimson",
        "tomato", "salmon", "lightsalmon", "darksalmon", "maroon", "firebrick", "brown",
        "mistyrose", "lavenderblush", "rosybrown", "magenta", "fuchsia", "snow",
    }


# Declarações de texto/cor, incluindo ternários, chamadas e blocos JS.
# Valores vindos apenas de dados (por exemplo tela.motivo) exigem revisão.
TEXTO_AVISO = re.compile(
    r"\b(?:aten[cç][aã]o|falhas?|falhou|erros?|avisos?|cuidado|preencha|imposs[ií]vel|"
    r"proibid[oa]s?|recusad[oa]s?|negad[oa]s?|n[aã]o\s+(?:(?:foi|[eé])\s+poss[ií]vel|"
    r"pode|deu|consegui(?:mos)?)|sem\s+permiss[aã]o)\b"
    r"|\binv[aá]lid[oa]s?\b|[⚠❗]", re.I)
CAMPO_TEXTO = re.compile(r"\b(?:text|texto|titulo|rotulo|subtitulo|nota|mensagem|displayText)\s*:")
COR_TEMA = re.compile(r"\b(?:Tema|Theme|Paleta\w*|palette)\s*\.\s*\w*(?:erro|falha|aten[cç][aã]o|alert|"
                      r"warning|danger|critico|perigo|vermelh|rosa|red\b|pink|cuidado|urgente|laranja|amarelo)\w*", re.I)
RGB = re.compile(r"\bQt\s*\.\s*(rgba|hsla|hsva)\s*\(\s*(\d*\.?\d+)\s*,\s*(\d*\.?\d+)\s*,\s*(\d*\.?\d+)\s*,")
ATRIBUTO_COR = re.compile(r"\b(?:\w*color|cor\w*|palette\s*\.\s*\w+|color\s+\w+)\s*:", re.I)
FIM_EXPRESSAO = re.compile(r"\?\?|\?\.|[?:;{}]|\n[ \t]*(?:(?:readonly\s+)?property\b|function\b|[\w.]+\s*(?=[:{]))")


def sem_console(fonte, s):
    # Os delimitadores dentro de literais e comentários já estão ocultos.
    for chamada in re.finditer(r"\bconsole\s*\.\s*\w+\s*\(", s):
        nivel = 1
        for m in re.compile(r"[()]").finditer(s, chamada.end()):
            nivel += 1 if m[0] == "(" else -1
            if not nivel:
                a, b = chamada.start(), m.end()
                branco = " " * (b - a)
                fonte = fonte[:a] + branco + fonte[b:]
                s = s[:a] + branco + s[b:]
                break
    return fonte, s


def fim_valor(s, inicio):
    bloco = re.compile(r"\s*\{").match(s, inicio)
    if bloco:
        return fim_bloco(s, bloco.end())
    # Enquanto faltar o ramo falso, um identificador seguido de dois
    # pontos pode ser o ramo verdadeiro, mesmo numa linha só dele.
    pendentes = 0
    for m in FIM_EXPRESSAO.finditer(s, inicio):
        if m[0] == "?":
            pendentes += 1
        elif m[0] == ":":
            pendentes = max(0, pendentes - 1)
        elif m[0] in ("??", "?."):
            continue
        elif not pendentes or not m[0].startswith("\n"):
            return m.start()
    return len(s)


def literais(fonte, s, sinais):
    # Preserve a posição dos literais mesmo quando ocupam a linha toda.
    codigo = list(s)
    for a, b, _ in tokens(fonte):
        if fonte[a] != "/":
            codigo[a:b] = "@" * (b - a)
    s = "".join(codigo)
    propriedades = set()
    for m in re.finditer(r"\bproperty\s+string\s+(\w+)\s*:", s):
        fim = fim_valor(s, m.end())
        if any(fonte[a] != "/" and TEXTO_AVISO.search(fonte[a+1:b-1])
               for a, b, _ in tokens(fonte, m.end(), fim)):
            propriedades.add(m[1])
    for campo, chave, sinal in ((CAMPO_TEXTO, "inicioAviso", TEXTO_AVISO.search),
                                (ATRIBUTO_COR, "corLiteral", cor_literal)):
        for m in campo.finditer(s):
            inicio = m.end()
            fim = fim_valor(s, inicio)
            nomes = re.findall(r"\b\w+\b", s[inicio:fim])
            for a, b, interpolados in tokens(fonte, inicio, fim):
                nomes.extend(interpolados)
                if fonte[a] != "/" and sinal(fonte[a+1:b-1].strip()):
                    sinais[chave] += 1
            if campo is CAMPO_TEXTO:
                for nome in nomes:
                    if nome in propriedades:
                        sinais["textoViaPropriedade"] += 1
    for m in RGB.finditer(s):
        x, y, z = map(float, m.groups()[1:])
        if (avermelhada(x, y, z) if m[1] == "rgba" else (x <= 1/6 or x >= 5/6) and y > 0):
            sinais["corLiteral"] += 1


def catalogo(fonte, s):
    fonte, s = sem_console(fonte, s)
    sinais = Counter()
    literais(fonte, s, sinais)
    for m in re.finditer(r"\b(id|objectName)\s*:", s):
        # Ler o literal original só na posição de uma declaração real.
        valor = re.match(r"""(?:\s|//[^\n]*\n|/\*.*?\*/)*(?:(["'`])(.*?)\1|([\w.]+))""",
                         fonte[m.end():], re.S)
        if valor:
            nome = valor[2] if valor[1] else valor[3]
            if NOME_AVISO.search(nome):
                sinais[m[1] + "=" + nome] += 1
    # A cor pertence ao objeto mais interno. O texto pode estar em
    # qualquer descendente, inclusive ao lado de botões ou dentro de layouts.
    pilha = []
    objetos = []
    for m in OBJETO.finditer(s):
        tipo = m[1]
        if tipo in SUPERFICIES:
            sinais[tipo] += 1
        while pilha and m.start() >= pilha[-1][1]:
            pilha.pop()
        fim = fim_bloco(s, m.end())
        if pilha:
            pilha[-1][2].append((m.start(), fim + 1))
        pilha.append((m, fim, []))
        objetos.append(pilha[-1])
    for m, fim, filhos in objetos:
        bloco = s[m.end():fim]
        inicio = m.end()
        partes = []
        for a, b in filhos:
            partes.append(s[inicio:a])
            inicio = b
        direto = " ".join(partes + [s[inicio:fim]])
        if COR_TEMA.search(direto) or (TEM_TEXTO.search(bloco) and COR_AVISO.search(direto)):
            sinais["cor." + m[1]] += 1
        if re.search(r"\b(?:text|texto|titulo|subtitulo)\s*:[^;\n{}]*\b\w*(?:erro|falha|atencao)\w*", direto, re.I):
            sinais["diagnostico." + m[1]] += 1
        if not TEM_TEXTO.search(bloco):
            continue
        if re.search(r"\b\w*(?:aviso|alerta|mensagem)\w*\b", direto, re.I):
            sinais["mensagem." + m[1]] += 1
        if re.search(r"\behAviso\s*:\s*true\b", direto):
            sinais["protegido." + m[1]] += 1
    return " ".join(k if n == 1 else f"{k}*{n}" for k, n in sorted(sinais.items()))
MOUSE = {"ArrastoLista": 1, "CartaoAviso019": 1, "Corretor": 1, "AcaoInicio019": 1, "PilulaInicio019": 1, "Botao": 1, "Painel": 2, "Selecao": 1, "Campo": 4,
         "TelaPendenciasXml": 1, "Main": 4, "CartaoNotificacao": 1, "Notificacao": 1, "Aviso": 1,
         "TelaPartida": 1, "MenuDaLinha": 1, "EmDia": 1, "Abismo": 2, "PilulaDoAviso": 1}
# Abismo: o fundo Preto que dispensa o aviso e a área que segura por 0,3 s o clique dado enquanto as pílulas trocam de lugar. PilulaDoAviso: o clique que dispensa
# (test_clique_duplo_dispensa_uma_so e test_muitos_erros_e_arrastar_nao_dispensa, em qml_023_abismo).
# EmDia: a que segura por 0,4 s o clique na lista que acabou de se pôr em dia; a roda passa (qml_listas_em_dia, test_em_dia).
# MenuDaLinha: a que segura o segundo clique depois de uma ação dele; a roda e o arrasto da lista passam (qml_024_listas,
# test_rolar_logo_depois_do_menu).
# LinhaBase: o botão direito, que abre o menu da linha; ele não arrasta a lista.
TOQUES = {"Aviso": 1, "Notificacao": 1, "Painel": 2, "Olho": 1, "Main": 1, "LinhaBase": 1}


def fontes_produto(raiz):
    fontes = {}
    for p in raiz.rglob("*.qml"):
        rel = p.relative_to(raiz)
        # A compilação no GitHub deixa cópias do QML em target/cxxqt.
        # O inventário já confere os arquivos de origem, uma vez cada.
        if rel.parts[0] in ("android", "target"):
            continue
        nome = rel.with_suffix("").as_posix()
        if nome.startswith("app/qml/"):
            nome = nome[len("app/qml/"):]
        else:
            nome = "/" + nome
        fontes[nome] = p.read_text(encoding="utf-8")
    return fontes


def fim_bloco(s, inicio):
    nivel = 1
    for m in re.compile("[{}]").finditer(s, inicio):
        nivel += 1 if m[0] == "{" else -1
        if not nivel:
            return m.start()
    raise ValueError("Bloco incompleto")


@lru_cache(maxsize=256)
def conferir_cargas(nome, fonte, s):
    fabricas = [fonte[m.start():m.start() + len(FABRICA)]
                for m in re.finditer(r"\bQt\s*\.\s*create(?:Component|QmlObject)\b", s)]
    if (fabricas != ([FABRICA] if nome == "Main" else [])
            or re.search(r"\bQt\s*\[|\.\s*source(?:Component)?\s*=(?!=)", s)):
        raise ValueError(f"Fábrica ou fonte dinâmica fora do inventário em {nome}")
    corretor = CORRETOR.get(nome)
    chamadas = [fonte[m.start():m.start() + len(corretor or "")] for m in re.finditer(r"\bsetSource\s*\(", s)]
    if chamadas != ([corretor] if corretor else []):
        raise ValueError(f"Fábrica ou fonte dinâmica fora do inventário em {nome}")
    cargas = []
    for m in re.finditer(r"\bLoader\s*\{", s):
        fim = fim_bloco(s, m.end())
        if corretor and corretor in fonte[m.end():fim]:
            if re.findall(r"\bsource(?:Component)?\s*[:=]\s*(\S*)", fonte[m.end():fim]) != ['""']:
                raise ValueError(f"Fonte dinâmica fora do inventário em {nome}")
            cargas.append(corretor)
            continue
        props = list(re.compile(r"\bsource(?:Component)?\s*:").finditer(s, m.end(), fim))
        if len(props) != 1:
            raise ValueError(f"Loader sem origem única em {nome}")
        ini = props[0].start()
        # Nas tabelas, a expressão termina no índice. Nos ternários,
        # as linhas de continuação começam por dois pontos.
        linhas = fonte[ini:fim].splitlines()
        expr = linhas[0]
        for linha in linhas[1:]:
            if not (linha.lstrip().startswith(":") or ("({" in expr and "})" not in expr)):
                break
            expr += " " + linha
        cargas.append(" ".join(expr.split()))
    if cargas != CARREGADORES.get(nome, []):
        raise ValueError(f"Loader fora do inventário em {nome}: {cargas}")


@lru_cache(maxsize=256)
def conferir_sinais(nome, fonte, s):
    sinais = catalogo(fonte, s)
    if sinais != REVISADOS.get(nome):
        raise ValueError(f"Rever avisos e controles em {nome}: {sinais}")
    # O marcador comum de aviso local é 'readonly property bool ehAviso: true'.
    # O papel acessível pode estar no contêiner e o alvo no cartão que se move.
    tipo = nome.split("/")[-1]
    if NOME_AVISO.search(tipo) and nome not in AVISOS | AVISO_DO_ABISMO | SEM_CARTAO:
        raise ValueError(f"Componente de aviso sem inventário: {nome}")
    for filho in re.findall(r"\bcomponent\s+(\w+)\s*:", s):
        if NOME_AVISO.search(filho) and (nome, filho) != ("Notificacao", "BotaoNotificacao"):
            raise ValueError(f"Aviso local fora do inventário: {filho}")
    locais = list(re.finditer(r"\b(?:ehAviso|eAviso|isAviso|isAlert|ehAlerta|avisoProtegido)\s*:", s))
    if len(locais) != LOCAIS.get(nome, 0):
        raise ValueError(f"Avisos locais divergentes em {nome}")
    alertas = list(re.finditer(r"\bAccessible\s*\.\s*AlertMessage\b", s))
    if len(alertas) != int(nome in AVISOS | AVISO_DO_ABISMO | {"Main"}):
        raise ValueError(f"Papéis de alerta divergentes em {nome}")
    if nome == "Main" and not re.search(r"linhas\.push\(\s*\+\s*Accessible\.AlertMessage\)", s):
        raise ValueError("Esperada somente a constante de diagnóstico do Main")
    atencao = list(re.finditer(r"\bcolor\s*:\s*Tema\.atencao\b", s))
    # Agora atencao é tinta. Só a nota já marcada e protegida do relógio usa essa cor diretamente.
    if nome == "TelaRascunhos" and len(atencao) == 1 and re.search(
            r"\bNota\s*\{\s*visible: !!tela\.trabalhos\?\.relogioRecuado\s+readonly property bool ehAviso: true\s+"
            r"ProtecaoAviso\s*\{\s*\}\s*text:\s*$", s[:atencao[0].start()]):
        atencao = []
    if atencao:
        raise ValueError(f"Faixa de atenção fora do inventário em {nome}")
    protecoes = list(re.finditer(r"\bProtecaoAviso\s*\{", s))
    if len(protecoes) != len(locais) + len(atencao) + int(nome in AVISOS):
        raise ValueError(f"Proteção de aviso divergente em {nome}")
    if protecoes:
        def pai(pos):
            nivel = 0
            for i in range(pos - 1, -1, -1):
                if s[i] == "}":
                    nivel += 1
                elif s[i] == "{":
                    if not nivel:
                        return i
                    nivel -= 1
            raise ValueError(f"Sem contêiner em {nome}")

        sinais = locais + atencao
        if nome in AVISOS:
            if pai(alertas[0].start()) != OBJETO.search(s).end() - 1:
                raise ValueError(f"Papel de alerta fora da raiz em {nome}")
            if nome == "Notificacao":
                sinais.append(re.search(r'\bobjectName\s*:\s*"cartaoNotificacao"', fonte))
            else:
                sinais.extend(alertas)
        if not all(sinais) or sorted(pai(m.start()) for m in sinais) != [pai(p.start()) for p in protecoes]:
            raise ValueError(f"ProtecaoAviso fora do alvo em {nome}")


@lru_cache(maxsize=256)
def conferir_pressoes(nome, s):
    # A guarda da lista externa precisa existir. A trava local não deve
    # atingir ancestrais por padrão. Um aviso inativo não retém o gesto.
    obrigatorios = {
        "ArrastoLista": (r"\bTravaRolagem\s+externas\s*:\s*TravaRolagem\s*\{\s*ancestrais\s*:\s*true\b",),
        "TravaRolagem": (r"\bproperty\s+bool\s+ancestrais\s*:\s*false\b",),
        "ProtecaoAviso": (r"\bz\s*:\s*1\b", r"\bpressao\.active\s*&&\s*parent\.visible\s*&&\s*parent\.enabled\b"),
    }
    if any(not re.search(padrao, s) for padrao in obrigatorios.get(nome, ())):
        raise ValueError(f"Rever trava de rolagem em {nome}")
    if len(re.findall(r"\bMouseArea\s*\{", s)) != MOUSE.get(nome, 0):
        raise ValueError(f"MouseArea fora do inventário em {nome}")
    sem_guarda = 0
    for m in re.finditer(r"\bTapHandler\s*\{", s):
        bloco = s[m.end():fim_bloco(s, m.end())]
        pressao = re.search(r"PressaoLinha\s*\{\s*id\s*:\s*(\w+)\s*\}\s*$", s[max(0, m.start()-160):m.start()])
        if not pressao or not re.search(r"\b" + pressao[1] + r"\.clique\s*\(", bloco):
            sem_guarda += 1
    if sem_guarda != TOQUES.get(nome, 0):
        raise ValueError(f"TapHandler sem guarda em {nome}")
    # Por id, função ou expressão, a raiz do delegado não fica explícita.
    # As LinhasDaPagina só repassam o delegate de quem usa, que é conferido na tela dele.
    repassa = [r"\s*null\b", r"\s*lista\.delegate\b"] if nome == "LinhasDaPagina" else []
    for m in re.finditer(r"\bdelegate\s*:", s):
        if repassa and re.match(repassa[0], s[m.end():]):
            repassa.pop(0)
        elif not re.match(r"\s*(?:\w+\s*\.\s*)*[A-Z]\w*\s*\{", s[m.end():]):
            raise ValueError(f"Delegado indireto fora do inventário em {nome}")


def conferir_tipos(fontes):
    bases = {}
    codigos = {nome: limpar(s) for nome, s in fontes.items()}
    for nome, s in codigos.items():
        raiz = OBJETO.search(s)
        if raiz:
            bases[nome.split("/")[-1]] = raiz[1]
        for filho, base in re.findall(r"\bcomponent\s+(\w+)\s*:\s*(?:\w+\.)*(\w+)\s*\{", s):
            bases[filho] = base

    def deriva(tipo, grupo):
        vistos = set()
        while tipo and tipo not in vistos:
            if tipo in grupo:
                return True
            vistos.add(tipo)
            tipo = bases.get(tipo)
        return False

    for nome, s in codigos.items():
        conferir_cargas(nome, fontes[nome], s)
        conferir_sinais(nome, fontes[nome], s)
        conferir_pressoes(nome, s)
        avisos = []
        for m in OBJETO.finditer(s):
            tipo = m[1]
            if deriva(tipo, {"Loader"}) and tipo != "Loader":
                raise ValueError(f"Loader derivado em {nome}")
            # O menu da linha (024) tem a altura das ações e nunca rola (qml_024_listas, test_menu).
            if (deriva(tipo, {"TabBar", "Menu", "ComboBox", "HeaderView"})
                    and (nome, tipo) not in {("Selecao", "ComboBox"), ("MenuDaLinha", "Menu"), ("ListaBase", "MenuDaLinha")}):
                raise ValueError(f"Controle rolável sem inventário em {nome}: {tipo}")
            # O miolo das janelinhas (024) rola com o ArrastoLista dele, provado no próprio arquivo (INVENTARIO). A ListaBase
            # (024) também já o traz: a prova é a dela, no inventário. A ListaInteira do assistente de XML não rola: quem rola é a
            # página, também com o dedo e a roda em cima dela (qml_024_assistente, test_arrastar_em_cima_da_lista).
            if (deriva(tipo, ROLAVEIS)
                    and tipo not in {"ListView", "Flickable", "ScrollView", "GridView", "MioloDaJanelinha", "ListaBase"}
                    # As duas listas especializadas e as listas locais herdam o arrasto da ListaBase.
                    and not (tipo in {"ListaDaConta", "RankingPainel"} and bases[tipo] == "ListaBase")
                    and not (nome in {"SecaoDre", "TelaPendenciasXml"} and tipo in {"Lista", "ListaInteira"}
                             and bases[tipo] == "ListaBase")
                    and (nome, tipo) not in {("SecaoEncomendas", "DetalheEncomenda"), ("TelaVenda", "ResumoDaVenda")}):
                raise ValueError(f"Rolável sem prova em {nome}: {tipo}")
            if deriva(tipo, AVISOS) or (tipo not in SEM_CARTAO | {"BotaoNotificacao"}
                    and NOME_AVISO.search(tipo)):
                avisos.append(tipo)
        if avisos != USOS.get(nome, []):
            raise ValueError(f"Avisos divergentes em {nome}: {avisos}")
        # Resolva também raízes de delegados em arquivos separados e tipos inline.
        for m in re.finditer(r"\bdelegate\s*:\s*(?:Component\s*\{\s*)?(?:\w+\s*\.\s*)*(\w+)\s*\{", s):
            tipo = m[1]
            # O Binding de sigilo não cria uma linha nem recebe eventos do ponteiro.
            if nome == "ConferirConsulta" and tipo == "Binding" and re.search(
                r'\bdelegate\s*:\s*Binding\s*\{\s*required property var modelData\s+target:\s*modelData\s+'
                r'property:\s*"opacity"\s+value:\s*0\s+when:\s*acesso.running && !!Api.consultasSuspensas '
                r'&& modelData !== Api.painelDoAperto\s*\}', fontes[nome][m.start():]):
                continue
            if tipo in {"Botao", "Marcar", "BotaoDecisao"} or (nome, tipo) == ("MenuDaLinha", "MenuItem"):
                continue
            permitidas = {"Item", "Rectangle", "Text", "GridLayout", "RowLayout", "ColumnLayout",
                          "Row", "Loader", "AbstractButton", "ItemDelegate", "LinhaBase"}
            # A linha das encomendas é um Control: só ele diz por que o foco chegou (qml_k2_encomendas). O mouse e o toque
            # ficam no conteúdo dele: com um TapHandler ou HoverHandler próprio, o Control segura a pressão. O test_k2
            # arrasta a lista pela própria linha, com o mouse e com o toque.
            if nome == "SecaoEncomendas":
                permitidas.add("Control")
            if tipo == "LinkAcao" and nome in {"TelaConfiguracoes", "TelaOrdem"}:
                gesto = "arrastoCarro" if nome == "TelaOrdem" else "arrastoDaPagina"
                if not re.match(r"\s*PointHandler\s*\{\s*onGrabChanged: \(t, p\) => " + gesto
                                + r"\.observar\(t, p\)\s*\}", s[m.end():]):
                    raise ValueError(f"LinkAcao sem observador da página em {nome}")
                permitidas.add(tipo)
            if not deriva(tipo, permitidas) or (tipo not in permitidas and deriva(tipo, ACEITAM)):
                raise ValueError(f"Raiz do delegado sem prova em {nome}: {tipo}")
            raiz = codigos.get(tipo, "")
            # A pílula do Início (019) guarda a pressão na MouseArea; cada uma avisa a lista, como nas opções.
            observada = tipo == "PilulaInicio019" and all(
                len(re.findall(r"\bMouseArea\s*\{", codigos[n])) == 1
                and re.search(r"\bMouseArea\s*\{\s*PointHandler\s*\{\s*onGrabChanged:[^}]*\.observar\(", codigos[n])
                for n in (tipo, "AcaoInicio019"))
            # A compra repete campos de data no próprio formulário, sem seleção de linha.
            # Só esse Repeater pode usar o Campo, cujas áreas de mouse são conferidas em MOUSE.
            data_da_parcela = (nome == "TelaCompra" and tipo == "Campo"
                               and re.search(r"\bRepeater\s*\{\s*id:\s*datasPendentes\s+"
                                             r"model:\s*tela\.rascunho\s*\?\s*\(tela\.compra\.semVencimento"
                                             r"\s*\|\|\s*\[\]\)\s*:\s*\[\]\s*$", s[:m.start()]))
            valor_da_forma = (nome == "TelaVender" and tipo == "Campo"
                              and re.search(r"\bRepeater\s*\{\s*id: repFormas\s+model: tela\.formas\s*$", s[:m.start()]))
            if tipo not in AVISOS | AVISO_DO_ABISMO and not (observada or data_da_parcela or valor_da_forma) and re.search(r"\bMouseArea\s*\{", raiz):
                raise ValueError(f"Delegado contém MouseArea em {nome}: {tipo}")
            if deriva(tipo, ACEITAM) and tipo not in {"ItemDelegate", "AbstractButton", "LinkAcao"}:
                raise ValueError(f"Delegado aceita a pressão em {nome}: {tipo}")
            if tipo in {"ItemDelegate", "AbstractButton", "LinkAcao"} and nome != "Selecao":
                if not re.match(r"\s*PointHandler\s*\{\s*onGrabChanged:[^}]*\.observar\(", s[m.end():]):
                    raise ValueError(f"Delegado sem observador em {nome}")
    return codigos


def inventario(fontes):
    encontrados = {}
    provas = []
    for nome, codigo in sorted(conferir_tipos(fontes).items()):
        tipos = list(re.finditer(r"\b(Flickable|ListView|GridView|ScrollView)\s*\{", codigo))
        # A lista do abismo não é das telas: a roda chega pela TelaPartida e o arrasto é o do Flickable (qml_023_abismo).
        if not tipos or nome == "Abismo":
            continue
        encontrados[nome] = "".join(m[1][0] for m in tipos)
        for numero, m in enumerate(tipos, 1):
            # Reutilize o tipo, a instalação do comportamento e as propriedades
            # de rolagem da fonte. Substitua dados, dimensões e delegados.
            ind = re.match(" *", codigo[codigo.rfind("\n", 0, m.start()) + 1:])[0]
            corpo = codigo[m.end():fim_bloco(codigo, m.end())]
            # Aceita propriedades antes da guarda, mas nunca a guarda de uma lista filha.
            guardas = [g for g in re.finditer(r"\bArrastoLista\s*\{(?: id: \w+ )?\}", corpo)
                       if corpo.count("{", 0, g.start()) == corpo.count("}", 0, g.start())]
            if len(guardas) != 1:
                raise ValueError(f"Sem ArrastoLista em {nome} #{numero}")
            fonte_qml = "import QtQuick\nimport QtQuick.Controls.Basic\nimport rustinho\n"
            fonte_qml += m[0] + "\n" + guardas[0][0] + "\nid: bancada\nproperty int cliques: 0\nwidth: parent.width\nheight: 360\n"
            props = re.findall("^" + ind + r"    ((?:boundsBehavior|clip|contentWidth|interactive|spacing|ScrollBar.vertical): .+)$", corpo, re.M)
            lista = m[1] == "ListView"
            espaco = 6
            for prop in props:
                if prop.startswith("spacing:"):
                    if lista and prop[9:].isdigit():
                        espaco = int(prop[9:]) or 6
                elif prop.endswith("{") or "rolagem." in prop or "tela.telaRolavel" in prop:
                    continue
                else:
                    fonte_qml += prop.replace("pagina.interactive", "bancada.interactive") + "\n"
            linha = LINHA
            corpo = re.sub(r"MouseArea \{ anchors.fill: parent \}\s+ProtecaoAviso \{\}", "", corpo)
            opcao = re.search(r"(?:delegate: (AbstractButton|ItemDelegate)|(MouseArea)) \{\s*(PointHandler \{[^\n]+\})", corpo)
            if re.search(r"delegate: (AbstractButton|ItemDelegate) \{|MouseArea \{", corpo) and not opcao:
                raise ValueError(f"Pressão da opção sem observador em {nome}")
            if opcao:
                tipo = opcao[1] or opcao[2]
                linha = linha.replace("LinhaContaPagar {", tipo + " {\n        " + opcao[3])
                linha = linha[:linha.index('item: ({descricao:')] + "onClicked: ++bancada.cliques\n    }\n}"
            if lista:
                fonte_qml += f"cacheBuffer: 0\nspacing: {espaco}\nmodel: 20\ndelegate: " + linha
            else:
                # Na coluna de prova, mantenha as duas alturas e o deslocamento da grade original.
                if altura := re.search(r"readonly property real alturaSemTopo: (\w+)\.implicitHeight .+", corpo):
                    fonte_qml += altura[0] + "\n" + re.search(r"contentHeight: .+", corpo)[0] + "\n"
                    topo = re.search(r"y: rolagem\.clip .+", corpo)[0].replace("rolagem.", "bancada.")
                    fonte_qml += f"Column {{ id: {altura[1]}; {topo}; "
                else:
                    fonte_qml += "contentHeight: 1800\nColumn { "
                fonte_qml += "spacing: 6; Repeater { model: 20; delegate: " + linha + " } }"
            provas.append(dict(nome=nome + str(numero), fonte=fonte_qml + "\n}", espaco=espaco))
    esperado = dict(par.split(":") for par in INVENTARIO.split())
    if encontrados != esperado:
        raise ValueError(f"Inventário divergente: {encontrados}")
    return provas


CASOS_CELULAR = os.environ.get("RUSTINHO_CASOS_CELULAR") == "1"
MODOS = ("Pc", "Cel") if CASOS_CELULAR else ("Pc",)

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
    Rectangle { anchors.fill: parent; z: -2; color: Tema.fundo }
    Loader { id: tela; width: parent.width; height: parent.height; z: -1 }
    // A trave agora é da lista. Monte os dois delegados na mesma ListaBase usada nas telas.
    ListaBase {
        id: listaDeFoco
        anchors.fill: parent
        visible: model > 0
        model: 0
        z: 16
        property var pedido: ({})
        property bool carrinho: false
        delegate: carrinho ? focoCarrinho : focoCompra
        Component { id: focoCarrinho; LinhaCarrinho { width: listaDeFoco.width; item: listaDeFoco.pedido } }
        Component { id: focoCompra; LinhaCompra { width: listaDeFoco.width; item: listaDeFoco.pedido } }
    }
    ApplicationWindow {
        visible: false
        palette.window: Tema.fundo
        property var estado: ({})
        function podeGerente() { return true }
        function avisar() {}
        Loader { id: configuracoes; width: 1200; height: 760 }
    }
    Paleta019 { id: tabela }
    EscolherOpcao { id: opcoes }
    EscolherUnidade { id: unidades }
    Rectangle {
        id: rotulos
        visible: false
        palette.window: color
        z: 25
        width: 360
        height: 365
        Selecao { id: estadoTeste; width: 300; rotulo: "Estado" }
        AreaTexto { id: anotacao; width: 300; y: 85; rotulo: "Observações" }
        Selecao { id: mecanicoTeste; width: 300; y: 240; rotulo: "Mecânico" }
    }
    LinhaItemCompra {
        id: amostraCompra
        width: parent.width
        z: 20
        visible: false
        item: ({ordem: 1, descricao: "Filtro", fator: "1", acao: "ignorar"})
    }
    Rectangle {
        id: amostra
        visible: false
        z: 20
        width: 140
        height: 124
        color: Tema.fundo
        Faixa { id: corpo; x: 10; y: 10; width: 120; height: 70 }
    }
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
        Seta { id: seta; x: 290; y: 50 }
        Campo { id: campo; objectName: "campo"; y: 115; width: 260; dica: "Exemplo" }
        Campo { id: fixo; objectName: "fixo"; x: 280; y: 115; width: 260; somenteLeitura: true; dica: "Exemplo" }
        Campo { id: busca; objectName: "busca"; y: 170; width: 260; icone: "busca"; dica: "Buscar" }
    }
    Painel { id: painel }
    Aparencia { id: seletor; y: 250; width: parent.width }

    Component { id: suporte; Item {} }
    Component {
        id: aninhado
        Flickable {
            contentHeight: 1500
            Flickable {
                objectName: "dentro"
                width: 320
                height: 330
                contentHeight: 1200
                Notificacao { width: 310; objectName: "aviso" }
            }
        }
    }
    ApplicationWindow {
        id: janelaK2
        function voltar() {}
        function rolarSuave(lista, y) { lista.contentY = y }
        function podeGerente() { return true }
        property var rascunhosDaQueda: []
        function limparAvisoQueda() { rascunhosDaQueda = [] }
        property bool quedaConferida: true
        property int retomadas: 0
        property int confirmacoes: 0
        property int validacoes: 0
        property int guias: 0
        property string textoConfirmado: ""
        property var aceitarFiscal: null
        property var loteFiscal: null
        function chamarGerente(cmd, dados, fim) {
            if (cmd === "fiscal_automatico")
                loteFiscal = dados
        }
        function confirmar(titulo, mensagem, botao, aceitar) {
            if (titulo === "Apagar Peça?") ++confirmacoes
            if (botao === "Passar para automático") aceitarFiscal = aceitar
            textoConfirmado = mensagem || ""
        }
        function iniciarValidacaoProgressiva(tela, obter) { ++validacoes; return true }
        function guiar(destino) { if (destino === "requisito:loja.uf_cnpj") ++guias }
        property string ultimaTela: ""
        function retomarTrabalho(item) { ++retomadas }
        function abrir(nome) { ultimaTela = nome || ""; ++aberturas }
        property int aberturas: 0
        function rolarAteIndice(l, i, como) { l.positionViewAtIndex(i, como) }
        property var estado: ({})
        function abrirFuncao(f) {}
        function avisar() {}
        width: Tema.largura
        height: Tema.simularCelular ? 780 : 760
        visible: k2.status === Loader.Ready
        property bool descartandoCliqueNaLista: Api.pediu && trava
        property bool trava: false
        Loader {
            id: k2
            x: Tema.simularCelular ? 0 : 32
            width: parent.width - 2 * x
            height: parent.height - y
        }
        Guia { id: guiaK2; titulo: "Aviso de prova" }
    }

    TestCase {
        name: "Tema019"
        when: windowShown
        readonly property var modosCelular: @MODOS_CELULAR@

        function casosReais(nomes) {
            const casos = []
            for (const nome of nomes)
                for (const celular of modosCelular)
                    for (const toque of [false, true])
                        casos.push({nome, toque, celular, tag: nome + (celular ? "Cel" : "Pc") + (toque ? "T" : "M")})
            return casos
        }
        // O Qt junta os movimentos do dedo e só os entrega no quadro seguinte. Com o computador ocupado o quadro demora, e quem
        // lia depois de um tempo certo lia o lugar de antes do último movimento.
        function quadro(item) {
            item.Window.window.update()
            verify(waitForRendering(item, 20000), "a janela não desenhou")
        }
        // Larguras, quebras de linha e o lugar da lista também só ficam prontos no quadro seguinte à mudança. Quem mede ou
        // começa o gesto antes disso pega a tela pela metade: o cabeçalho já alto, e a lista ainda no lugar antigo.
        function arrumada(item) {
            verify(waitForPolish(item.Window.window, 20000), "a tela não terminou de se arrumar")
        }
        // A lista volta ao alto dela, e os botões da linha vão para o lugar, um quadro depois da arrumação: só está pronta
        // para o gesto quando fica igual por três quadros seguidos. Leva 4 quadros; a que ainda anda depois de 12 está errada.
        function assentada(l) {
            let antes = "", iguais = 0
            for (let i = 0; i < 12 && iguais < 3; ++i) {
                quadro(l)
                arrumada(l)
                const agora = [l.contentY, l.originY, l.contentHeight, l.width, l.height].join()
                iguais = agora === antes ? iguais + 1 : 0
                antes = agora
            }
            compare(iguais, 3, "a lista não parou de se arrumar")
        }
        // Arremessa a lista e deixa correr `ms`, no mesmo relógio do arremesso (o da janela). O gesto do teste começa com ela
        // ainda correndo (e com o alvo à vista): se o computador parou por tempo bastante para o arremesso acabar, ele
        // recomeça do mesmo lugar, antes de o gesto existir.
        Timer { id: relogio }
        function arremessar(l, velocidade, ms, aVista = null) {
            const de = l.contentY
            for (let i = 0; i < 30; ++i) {
                l.cancelFlick()
                l.contentY = de
                l.flick(0, velocidade)
                if (!ms)
                    return
                relogio.interval = ms
                relogio.restart()
                while (l.flicking && (relogio.running || l.contentY === de || (aVista && !aVista())))
                    wait(1)
                if (l.flicking)
                    return
            }
            fail("a lista não corre, ou o alvo não chega à vista")
        }
        function montar(d, nome = "") {
            verify(ServicosDaTela.registrar(janelaK2))
            Tema.simularCelular = !!d.celular
            Tema.largura = d.celular ? 360 : 1280
            Tema.altura = janelaK2.height
            janelaK2.aberturas = 0
            k2.y = 0
            if (nome)
                k2.source = "rustinho/" + nome + ".qml"
            else
                k2.sourceComponent = suporte
            compare(k2.status, Loader.Ready)
            return k2.item
        }
        function modal(d, nome) {
            const base = montar(d)
            const c = Qt.createComponent("rustinho/" + nome + ".qml")
            compare(c.status, Component.Ready)
            return createTemporaryObject(c, base)
        }
        function notaTeste() {
            return {arquivo: "teste.xml", lojaNome: "Loja", lojaDocumento: "111", destinatarioNome: "Outra",
                    destinatarioDocumento: "222", emitenteNome: "Teste", emitenteDocumento: "333", numero: "42",
                    emissao: "Hoje", total: "10,00", itens: Array(5).fill({codigo: "1", descricao: "Peça",
                    quantidade: "1", unidade: "un", total: "2,00"})}
        }
        function conflito(d, longa = false) {
            const c = createTemporaryQmlObject("import rustinho; JanelinhaDoConteudo { property alias conferindo: nota.conferindo;"
                + " function mostrar(n) { nota.mostrar(n); open() } ConflitoCnpj { id: nota } }", montar(d))
            Tema.altura = 440
            // A janelinha pergunta a altura ao Painel (024 T071), e não mais ao Tema.
            c.alturaLivre = 440
            const nota = notaTeste()
            if (longa)
                nota.itens = Array(40).fill(nota.itens[0])
            else if (d.nome === "nota" && d.celular)
                // Na largura estreita, cinco linhas com a fonte da loja já rolam por dentro (256 em 240).
                nota.itens = nota.itens.slice(0, 4)
            c.mostrar(nota)
            c.conferindo = true
            tryCompare(c, "opened", true)
            wait(150)
            return c
        }
        function imovel(d, l, a, botao = false) {
            verify(a && a.visible && a.width > 0 && a.height > 0)
            const p = a.mapToItem(l, botao ? a.width / 2 : 12, botao ? a.height / 2 : Math.min(20, a.height / 2))
            const w = l.Window.window.contentItem
            verify(w.contains(l.mapToItem(w, p)))
            const y = l.contentY
            let mudou = 0, clicou = 0
            l.contentYChanged.connect(() => ++mudou)
            if (botao)
                a.clicked.connect(() => ++clicou)
            arrastar(l, l, p.x, p.y, d.toque, [30, 60, 90, 120])
            console.log("AVISO_REAL", d.tag, a.objectName, l.contentY - y, mudou, clicou)
            compare(l.contentY, y, "AVISO_REAL " + d.tag)
            compare(mudou, 0)
            compare(clicou, 0)
            verify(l.interactive)
        }
        // 023: o assunto da janelinha do CNPJ é texto dela, e não mais um cartão de aviso: o arrasto que começa nele rola.
        function test_cnpj_data() { return casosReais(["cnpj"]) }
        function test_cnpj(d) {
            const c = conflito(d)
            const l = procurar(c.contentItem, i => i instanceof Flickable)
            verify(l.contentHeight - l.height >= 120)
            const a = findChild(c.contentItem, "faixaConflitoCnpj")
            verify(a.text.includes("A nota não foi importada"))
            const p = a.mapToItem(l, 12, 10)
            arrastar(l, l, p.x, p.y, d.toque, [30, 60, 90])
            verify(l.contentY > 40, "O_TEXTO_NAO_ROLA " + l.contentY)
            verify(c.opened)
            c.close()
        }
        function test_interna_data() { return casosReais(["nota", "clientes", "parcelas"]) }
        function dados18(n) {
            const it = []
            for (let i = 0; i < n; ++i)
                it.push({posicao: String(i + 1), nome: "Cliente " + i, compras: 3, ultima: "hoje", devendo: false, total: "10,00", devedor: false})
            return {totalComCliente: "1", clientes: n, novos: 0, ticket: "1", parteComCliente: "", itens: it}
        }
        function test_quadros_data() {
            return [{tag: "Compra", nome: "TelaCompras", largura: 1366, altura: 768},
                    {tag: "Vales", nome: "TelaTrocas", largura: 340, altura: 480},
                    {tag: "OS", nome: "TelaOrdem", largura: 340, altura: 480}]
        }
        function test_quadros(d) {
            const base = montar({celular: false})
            Tema.largura = d.largura
            Tema.altura = d.altura
            const t = createTemporaryObject(Qt.createComponent("rustinho/" + d.nome + ".qml"),
                                            base, {width: d.largura, height: d.altura})
            verify(t)
            if (d.tag === "Compra") {
                t.itens = [{id: "1", fornecedor: "Teste", itens: 3, situacao: "lancada"}]
                const l = findChild(t, "listaDeCompras")
                tryVerify(() => l.count === 1 && l.itemAtIndex(0) && l.height > 0)
                assentada(l)
                compare(l.height, l.itemAtIndex(0).height + Tema.margem)
                compare(l.parent.height - l.y - l.height, Tema.raioCartao)
                verify(l.atYEnd && l.atYBeginning)
            } else if (d.tag === "Vales") {
                t.secao = "vales"
                t.buscou = true
                const l = findChild(t, "listaDeVales")
                const vazio = procurar(t, i => i.visible && i instanceof VazioDaLista)
                verify(vazio)
                const area = procurar(vazio, i => i instanceof Flickable)
                tryVerify(() => area && area.contentHeight > area.height && area.height > 0)
                compare(area.height, l.height)
                verify(area.clip && area.interactive)
                const titulo = findChild(area, "tituloDoVazio")
                verify(titulo.mapToItem(area, 0, 0).y >= 0)
                area.contentY = area.contentHeight - area.height
                tryVerify(() => area.atYEnd)
            } else {
                t.parte = "pecas"
                t.itens = Array(40).fill({tipo: "servico", descricao: "Serviço de teste", quantidade: "1", preco: "10,00"})
                const l = findChild(t, "listaDeItensDaOs")
                tryVerify(() => l.visible && l.count === 40 && l.itemAtIndex(0))
                assentada(l)
                l.positionViewAtEnd()
                tryVerify(() => l.atYEnd && !!l.itemAtIndex(39))
                const item = l.itemAtIndex(39)
                verify(item.mapToItem(l, 0, 0).y >= -1)
                verify(item.mapToItem(l, 0, item.height).y <= l.height - Tema.margem + 1)
                const desc = findChild(item, "descricaoDoItemDaOs")
                const total = findChild(item, "totalDoItemDaOs")
                const lixeira = findChild(item, "lixeiraDoItemDaOs")
                verify(desc.width >= 150 && total.width >= 80 && lixeira.visible)
                verify(desc.mapToItem(total, desc.width, 0).x <= 1 && total.mapToItem(lixeira, total.width, 0).x <= 1)
                terminarCriacao(l)
            }
            t.destroy()
            wait(40)
        }

        function test_pessoasPainel_data() {
            const casos = []
            for (const grupo of ["Clientes", "Fornecedores"])
                for (const n of [0, 1, 30])
                    casos.push({tag: grupo + n, grupo, n})
            return casos
        }
        function test_pessoasPainel(d) {
            // T011. Exercitar também uma área menor que os 145 px da foto de 340 × 480.
            const base = montar({celular: false})
            const sec = createTemporaryObject(Qt.createComponent("rustinho/Secao" + d.grupo + ".qml"),
                                              base, {width: 960, height: 440})
            verify(sec)
            const dados = dados18(d.n)
            for (const i of dados.itens)
                Object.assign(i, {parte: 0.5, ticket: "1", notas: 1, pecas: 1, cidade: "Cidade"})
            sec.dados = Object.assign(dados, {notas: d.n, fornecedores: d.n, resultados: true, total: "1"})
            const lista = findChild(sec, "listaDe" + d.grupo + "DoPainel")
            tryCompare(lista, "count", d.n)
            waitForRendering(sec)
            const topo = lista.mapToItem(sec, 0, 0).y
            verify(topo > 0)
            Tema.largura = 340
            Tema.altura = 480
            sec.width = 312
            sec.height = 134
            tryCompare(lista, "width", 312)
            waitForRendering(sec)
            tryVerify(() => lista.height >= 64, 1200, "precisa caber uma linha inteira")
            tryVerify(() => lista.contentHeight > lista.height)
            lista.positionViewAtBeginning()
            waitForRendering(sec)
            const cartoes = findChild(sec, "numerosDoPainel")
            verify(cartoes)
            tryVerify(() => Math.abs(cartoes.mapToItem(lista, 0, 0).y) <= 1)
            if (d.n)
                lista.positionViewAtEnd()
            else
                lista.flick(0, -2000)
            tryVerify(() => !lista.moving && lista.atYEnd, 2000)
            verify(cartoes.mapToItem(lista, 0, cartoes.height).y <= 1, "cartões cobrem o fim da lista")
            const fim = lista.footerItem.mapToItem(lista, 0, lista.footerItem.height)
            fuzzyCompare(fim.y, lista.height, 1)
            if (d.n) {
                lista.positionViewAtIndex(d.n - 1, ListView.Contain)
                tryVerify(() => !!lista.itemAtIndex(d.n - 1))
                const item = lista.itemAtIndex(d.n - 1)
                const y = item.mapToItem(lista, 0, 0).y
                verify(y >= -1 && y + item.height <= lista.height + 1)
            } else {
                const vazio = findChild(sec, "mensagemVaziaDoPainel")
                verify(vazio && vazio.visible)
                verify(vazio.mapToItem(cartoes, 0, 0).y >= cartoes.height)
                // O vazio agora é o primeiro filho do rodapé, antes da nota e da folga.
                const abaixo = lista.footerItem.children.find(i => i.visible && i !== vazio && i.height > 0)
                verify(abaixo && vazio.parent === lista.footerItem)
                verify(vazio.mapToItem(abaixo, 0, vazio.height).y <= 1)
                // Se o texto for mais alto que a lista, as duas pontas precisam
                // passar pelo visor. Se couber, deve ser possível vê-lo inteiro.
                const finalTexto = vazio.mapToItem(lista, 0, vazio.height).y
                verify(finalTexto > 0 && finalTexto <= lista.height + 1)
                lista.contentY += vazio.mapToItem(lista, 0, 0).y
                lista.returnToBounds()
                tryVerify(() => vazio.mapToItem(lista, 0, 0).y >= -1
                             && vazio.mapToItem(lista, 0, Math.min(vazio.height, lista.height)).y <= lista.height + 1)
            }
            Tema.largura = 1280
            Tema.altura = 760
            sec.width = 960
            sec.height = 440
            tryCompare(lista, "width", 960)
            waitForRendering(sec)
            fuzzyCompare(lista.mapToItem(sec, 0, 0).y, topo, 1)
            compare(lista.count, d.n)
        }
        function test_p18_data() {
            const r = []
            for (const n of [1, 3, 30])
                for (const toque of [false, true])
                    for (const passos of [[31], [250], [40, 80, 120, 160]])
                        r.push({tag: "n" + n + (toque ? "T" : "M") + passos.join("_"), n, toque, passos})
            return r
        }
        function painel18(n) {
            const f = Qt.createQmlObject(`import QtQuick
import QtQuick.Layouts
import rustinho
Flickable {
            id: fora
            property alias conteudo: conteudo
            width: 720; height: 700
            clip: true
            contentHeight: 1200
            contentWidth: width
            ArrastoLista {}
            ColumnLayout {
                id: corpo
                width: fora.width - 20
                height: 1200
                Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 60; color: "#ddd" }
                Loader {
                    id: conteudo
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.preferredHeight: Math.max(360, item ? item.implicitHeight : 360)
                    source: "rustinho/SecaoClientes.qml"
                }
            }
        }`, montar({celular: false}))
            tryCompare(f.conteudo, "status", Loader.Ready)
            const sec = f.conteudo.item
            sec.dados = dados18(n)
            const lista = findChild(sec, "listaDeClientesDoPainel")
            esperarLista(lista)
            return f
        }
        function test_p18(d) {
            const f = painel18(d.n)
            const lista = findChild(f, "listaDeClientesDoPainel")
            const p = f.mapFromItem(lista, lista.width / 2, 20)
            verify(f.contains(p))
            const cabe = lista.contentHeight <= lista.height
            compare(cabe, d.n < 30)
            arrastar(f, f, p.x, p.y, d.toque, d.passos)
            const esp = d.passos[d.passos.length - 1]
            console.log("P18", d.tag, f.contentY, lista.contentY)
            compare(lista.contentY, cabe ? 0 : esp)
            compare(f.contentY, cabe ? esp : 0)
        }
        function test_mudarJanelaDoArrasto() {
            const inicial = tela.Window.window
            const anterior = inicial.contentItem
            const outra = Qt.createQmlObject('import QtQuick; import QtQuick.Controls.Basic;'
                    + ' ApplicationWindow { width: 320; height: 300 }', tela)
            const f = Qt.createQmlObject('import QtQuick; import rustinho; Flickable { z: 1000; width: 180; height: 160;'
                    + ' contentHeight: 500; property alias gesto: arrasto; ArrastoLista { id: arrasto } }', anterior)
            function rolar(janela, etapa) {
                janela.requestActivate()
                tryVerify(() => janela.active && f.visible && f.interactive)
                quadro(f)
                f.contentY = 0
                const medidas = arrastar(f, f, 90, 140, false, [10, 36, 60, 90])
                verify(f.contentY > 0, etapa + " " + medidas.join(", "))
            }
            try {
                tryCompare(f.gesto, "area", f)
                const parada = Array.from(f.gesto.retomada.data).find(i => i.pressionada !== undefined)
                verify(!!parada)
                // Só o item de conteúdo identifica o destino. O gesto não guarda a janela do programa.
                compare(parada.conteudoAtual, anterior)
                rolar(inicial, "antes da troca")
                f.gesto.contato = true
                parada.protegida = true
                parada.transferida = true
                f.parent = outra.contentItem
                // ApplicationWindow tem uma área de cliente dentro da raiz nativa do Qt.
                const novaRaiz = outra.contentItem.Window.contentItem
                verify(!!novaRaiz && novaRaiz !== anterior)
                tryCompare(parada, "conteudoAtual", novaRaiz)
                compare(f.gesto.contato, false)
                compare(parada.protegida, false)
                compare(parada.transferida, false)
                outra.show()
                rolar(outra, "na segunda janela")
                f.gesto.contato = true
                f.parent = null
                tryCompare(parada, "conteudoAtual", null)
                compare(f.gesto.contato, false)
                f.parent = anterior
                tryCompare(parada, "conteudoAtual", anterior)
                rolar(inicial, "de volta à janela inicial")
            } finally {
                f.destroy()
                outra.close()
                outra.destroy()
            }
        }
        function test_retomada_data() {
            const casos = [{tag: "H1", botao: true, ocultar: true}]
            for (const d of test_parar_data()) {
                for (const ms of [0, 20])
                    casos.push({tag: d.tag + "_" + ms, botao: d.botao, toque: d.toque, ms})
                if (d.botao) {
                    casos.push({tag: "botao" + d.tag, botao: true, toque: d.toque, protegido: true, ms: 0})
                    casos.push({tag: "aviso" + d.tag, botao: true, toque: d.toque, aviso: true})
                }
            }
            return casos
        }
        function test_retomada(d) { test_parar(d) }
        function test_st_data() { return casosReais(["ST", "tituloST", "pecaST"]) }
        function test_st(d) { test_ncm(d) }
        function test_parar_data() {
            return [{tag: "N1M"}, {tag: "N1T", toque: true}, {tag: "B1M", botao: true},
                    {tag: "B1T", botao: true, toque: true}]
        }
        function test_parar(d) {
            const f = d.botao ? Qt.createQmlObject(`import QtQuick
import QtQuick.Controls.Basic
import rustinho
Flickable {
    id: fora
    property int cliques: 0
    property int toques: 0
    property bool proteger: false
    contentHeight: 1200
    contentWidth: width
    clip: true
    ArrastoLista {}
    ListView {
        id: lista
        objectName: "interna"
        y: 60
        width: fora.width
        height: 500
        clip: true
        ArrastoLista {}
        boundsBehavior: Flickable.StopAtBounds
        model: 30
        spacing: 6
        delegate: Rectangle {
            width: lista.width
            height: 64
            Rectangle {
                x: 280
                width: 150
                height: 64
                ProtecaoAviso {}
            }
            Button {
                objectName: "bt"
                ProtecaoAviso { visible: fora.proteger }
                x: 100
                y: 12
                width: 120
                height: 40
                text: "Pagar"
                onClicked: ++fora.cliques
            }
            TapHandler { onTapped: ++fora.toques }
        }
    }
}`, montar(d)) : painel18(30)
            f.width = 700
            f.height = 600
            if (d.protegido) f.proteger = true
            const l = findChild(f, d.botao ? "interna" : "listaDeClientesDoPainel")
            esperarLista(l)
            wait(200)
            function alvo() {
                return procurar(l, i => {
                    if (d.botao ? i.objectName !== "bt" : !String(i.text).startsWith("Cliente "))
                        return false
                    const p = i.mapToItem(l, i.width / 2, i.height / 2)
                    return p.y > 12 && p.y < l.height - 12 && f.contains(l.mapToItem(f, p))
                })
            }
            const campo = Qt.createQmlObject('import QtQuick; TextInput { text: "foco"; y: 350; width: 60 }', l.contentItem)
            campo.forceActiveFocus()
            campo.selectAll()
            verify(campo.activeFocus)
            compare(campo.selectedText, "foco")
            l.contentY = 300
            arremessar(l, -2400, 40)
            const a = alvo()
            verify(l.flicking && a)
            const p = a.mapToItem(f, a.width / 2, a.height / 2)
            if (d.aviso) {
                const inicio = l.contentY
                let mudancas = 0
                l.contentYChanged.connect(() => ++mudancas)
                arrastar(l, f, 330, p.y, d.toque, [40, 80, 120, 160])
                console.log("AVISO_K", d.tag, Math.round(l.contentY - inicio), f.contentY, mudancas)
                compare(mudancas, 0)
                compare(l.contentY, inicio)
                compare(f.contentY, 0)
                verify(l.interactive && f.interactive && !l.flicking)
                compare(l.pressDelay, 0)
                compare(f.cliques + f.toques, 0)
                return
            }
            const seq = d.toque ? touchEvent(f) : null
            if (seq) seq.press(0, f, p.x, p.y).commit()
            else mousePress(f, p.x, p.y, Qt.LeftButton)
            wait(60)
            if (d.ocultar) {
                janelaK2.hide()
                wait(100)
                const flags = janelaK2.flags
                const anterior = janelaK2.transientParent
                if (d.inativa) {
                    janelaK2.transientParent = null
                    const outra = Window.window
                    outra.requestActivate()
                    tryVerify(() => outra.active)
                    janelaK2.flags = Qt.ToolTip
                }
                janelaK2.show()
                if (!d.inativa) {
                    janelaK2.requestActivate()
                    tryVerify(() => janelaK2.active)
                }
                wait(100)
                const ativa = janelaK2.active
                const livre = f.interactive
                const atraso = l.pressDelay
                mousePress(f, p.x, p.y, Qt.LeftButton, Qt.NoModifier, 0)
                mouseRelease(f, p.x, p.y, Qt.LeftButton, Qt.NoModifier, 0)
                wait(100)
                if (d.inativa) {
                    janelaK2.flags = flags
                    janelaK2.transientParent = anterior
                    janelaK2.requestActivate()
                    tryVerify(() => janelaK2.active)
                }
                compare(ativa, !d.inativa)
                console.log(d.inativa ? "INATIVA_L" : "H1_K", livre, atraso, f.cliques)
                verify(livre)
                compare(atraso, 0)
                compare(f.cliques, 1)
                return
            }
            if (seq) seq.release(0, f, p.x, p.y).commit()
            else mouseRelease(f, p.x, p.y, Qt.LeftButton)
            // wait(0) também processa eventos. Para zero, não ceda ao laço.
            const ms = d.ms === undefined ? 400 : d.ms
            if (ms) wait(ms)
            const cliques = d.botao ? f.cliques : janelaK2.aberturas
            console.log("PARAR", d.tag, cliques, f.contentY, l.contentY, l.moving, l.flicking, f.interactive)
            compare(cliques, 0)
            if (d.botao) compare(f.toques, 0)
            compare(f.contentY, 0)
            verify(!l.moving && !l.flicking && f.interactive && l.interactive)
            verify(campo.activeFocus)
            compare(campo.selectedText, "foco")
            compare(l.pressDelay, 0)
            if (ms || seq) {
                ativar(d, alvo())
            } else {
                mousePress(f, p.x, p.y, Qt.LeftButton, Qt.NoModifier, 0)
                mouseRelease(f, p.x, p.y, Qt.LeftButton, Qt.NoModifier, 0)
                wait(100)
            }
            console.log("SEGUINTE_K", d.tag, d.botao ? f.cliques : janelaK2.aberturas)
            compare(d.botao ? f.cliques : janelaK2.aberturas, 1)
        }
        function medirFaixa(d, f, a, esperado, distancia = 160) {
            verify(a && a.visible && a.width > 0 && a.height > 0, d.tag)
            const y = a.mapToItem(f.contentItem, 0, 0).y
            const fim = f.originY + f.contentHeight - f.height
            const etiquetas = f.objectName === "listaDeEtiquetas"
            if (!etiquetas) {
                // As duas linhas de pílulas podem deixar menos de 208 px para a rolagem.
                // Mantenha o alvo dentro da área e o percurso original de 160 px.
                const posicao = Math.min(200, f.height - 16)
                f.contentY = Math.max(f.originY, Math.min(y - posicao, fim - distancia))
            }
            wait(90)
            const p = a.mapToItem(f, Math.min(12, a.width / 2), Math.min(8, a.height / 2))
            verify(f.contentY + distancia <= fim + 0.01, d.tag)
            // A faixa de Etiquetas fica abaixo da lista e recebe a
            // pressão na janela, sem reposicionar o conteúdo.
            if (!etiquetas)
                verify(f.contains(p), d.tag + " " + p)
            const inicio = f.contentY
            let mudancas = 0
            function contar() { ++mudancas }
            f.contentYChanged.connect(contar)
            const passos = [1, 2, 3, 4].map(n => n * distancia / 4)
            // Em Etiquetas o status do rascunho pode mudar a posição
            // da lista durante o gesto. Mantenha o percurso na janela.
            const alvo = f.Window.window.contentItem
            const ponto = f.mapToItem(alvo, p)
            if (etiquetas) verify(alvo.contains(ponto), d.tag + " " + ponto)
            arrastar(f, alvo, Math.round(ponto.x), Math.round(ponto.y), d.toque, passos)
            f.contentYChanged.disconnect(contar)
            console.log("FAIXA_J", d.tag, f.contentY - inicio, "mudancas", mudancas)
            compare(f.contentY - inicio, esperado)
            if (!esperado)
                compare(mudancas, 0)
        }
        function test_backup_data() {
            return casosReais(["titulo", "senha", "explicacao", "aberto", "semSenha", "provisorio"])
        }
        function test_backup(d) {
            const t = montar(d, "TelaConfiguracoes")
            // Em duas colunas a página pode caber inteira. Em uma há os 160 px do gesto.
            if (!d.celular) Tema.largura = 1024
            t.completo = true
            t.secao = "backup"
            t.verBackup = true
            wait(250)
            const b = procurar(t, i => i.pedirSenhaDe !== undefined && i.carregar !== undefined)
            verify(b)
            const trancado = ["titulo", "senha", "explicacao"].includes(d.nome)
            b.b = {temSenha: trancado, lista: [], ocupado: false, nuvem: false, situacao: {erro: ""},
                   drive: false, driveNaVersao: false, rclone: false, protecao: {nivel: "normal"}}
            wait(250)
            const f = procurar(t, i => i instanceof Flickable && i.clip && i.contentHeight > i.height + 160)
            verify(f)
            const inicio = {titulo: "Proteção", aberto: "Proteção", senha: "A proteção é a senha",
                            explicacao: "Os backups saem", semSenha: "ainda sem trancar",
                            provisorio: "Os backups ficam"}[d.nome]
            const protecao = procurar(f, i => i.objectName === "protecaoBackup")
            const a = procurar(protecao, i => i.visible && String(i.text).startsWith(inicio))
            medirFaixa(d, f, a, ["titulo", "aberto", "explicacao"].includes(d.nome) ? 160 : 0)
        }
        function test_com14() {
            const t = montar({}, "TelaFiscal")
            const e = procurar(t, i=>i instanceof EmissaoFiscal)
            verify(!!e)
            verify(e.transferencias !== undefined)
            const serie = {modelo:65,serie:7,ultimos:[41,86],pendentes:1}
            e.transferencias = {series:[serie],destinos:[{nome:"Caixa 2",dispositivo:"b"}]}
            const botao = ()=>procurar(e,i=>i.text==="Transferir para Caixa 2")
            tryVerify(()=>!!botao())
            verify(!botao().enabled)
            e.transferencias = {series:[Object.assign({},serie,{pendentes:0})],destinos:e.transferencias.destinos}
            tryVerify(()=>botao().enabled)
            janelaK2.textoConfirmado = ""
            botao().clicked()
            for (const valor of ["Caixa 2","41","86","série 7"])
                verify(janelaK2.textoConfirmado.includes(valor))
        }
        function test_tel18() {
            const t = montar({}, "TelaFiscal")
            t.dados = {uf:"SP",data:"2026-01-01",regras:[],regrasPuladas:[],semNcm:[],semCest:[],
                       substituto:[],aDefinir:[],totalPecas:3,monofasicas:0,monofasicoVale:true,
                       conflitos:["500","102","500"].map((s,i)=>({id:String(i),nome:"Teste",
                           codigo:String(i),sugerido:s,cest:"0000001",csosn:"900"}))}
            t.corrigirTodas()
            const msg=janelaK2.textoConfirmado
            verify(msg.includes("500 — 2 peças") && msg.includes("102 — 1 peça"), msg)
            compare(msg.split("500").length,2)
            t.dados = Object.assign({}, t.dados, {conflitos:[]})
            janelaK2.aceitarFiscal()
            compare(janelaK2.loteFiscal.ids, ["0","1","2"])
            verify(Array.isArray(janelaK2.loteFiscal.conferidos))
            compare(janelaK2.loteFiscal.conferidos.map(p=>p.sugerido), ["500","102","500"])
            compare(janelaK2.loteFiscal.conferidos[1].cest, "0000001")
            janelaK2.textoConfirmado = ""
            t.corrigirTodas()
            compare(janelaK2.textoConfirmado,"")
        }
        function test_ncm_data() { return casosReais(["NCM", "pecaNcm", "tituloNcm"]) }
        function test_ncm(d) {
            const t = montar(d, "TelaFiscal")
            t.dadosDaLoja = {satisfeito: true, falta: ""}
            t.dados = {uf: "SP", data: "2026-01-01", totalPecas: 50, regras: [], regrasPuladas: [],
                       semNcm: Array(35).fill({id: "1", nome: "Peça para NCM", codigo: "A"}),
                       semCest: [], substituto: [],
                       aDefinir: d.nome.endsWith("ST") ? [{id: "2", nome: "Peça para ST", codigo: "B"}] : [],
                       monofasicas: 0, monofasicoVale: true, conflitos: []}
            wait(250)
            const f = procurar(t, i => i instanceof Flickable && i.clip && i.contentHeight > i.height + 300)
            verify(f)
            const texto = {NCM: "pendência: a nota fiscal não sai sem NCM", pecaNcm: "Peça para NCM",
                           tituloNcm: "Peças sem NCM", tituloST: "Peças com o CSOSN a definir", pecaST: "Peça para ST",
                           ST: "sem regra de ST para elas (sem estado, sem CEST ou sem regra para o CEST): escolha com o contador"}[d.nome]
            const a = procurar(f, i => i.text === texto && i.visible)
            medirFaixa(d, f, a, ["NCM", "ST"].includes(d.nome) ? 0 : 160)
        }
        function test_lote_data() { return casosReais(["lote"]) }
        function test_lote(d) {
            const t = montar(d, "TelaPendenciasXml")
            wait(300)
            t.lotes = [{id: "L1", tipo: "importar", itens: 40, usuario: "Ana",
                        quando: "2026-12-19T10:00:00", estado: "feito"}]
            t.itensDoLote = Array(40).fill({descricao: "Item", fornecedor: "F", codigoFornecedor: "1",
                                           acao: "descartar", caminho: [], resultado: ""})
            t.textoDoLote = ({L1: "Não deu para desfazer este lote. Nada foi mudado."})
            t.loteAberto = "L1"
            t.pagina = "lote"
            ++t.versao
            wait(400)
            const l = findChild(t, "listaLotes")
            verify(l && l.headerItem)
            const a = findChild(l.headerItem, "textoDoLote")
            verify(a && a.text.startsWith("Não deu"))
            medirFaixa(d, l, a, 0, 120)
        }
        function test_restricoes_data() {
            return casosReais(["atraso", "gerente", "esgotada", "pecas", "pessoas", "autorizacao", "faixaLivre", "recente"])
        }
        function test_restricoes(d) {
            const xml = d.nome === "autorizacao"
            const cfg = ["gerente","atraso","recente"].includes(d.nome)
            const t = montar(d, xml ? "TelaPendenciasXml" : cfg ? "TelaConfiguracoes" : "TelaDuplicatas")
            if (cfg) t.completo = true
            k2.y = janelaK2.height - (xml ? 600 : 450)
            if (xml) {
                t.estado = "pronto"
                t.pagina = "fim"
                t.destravadas = 2
                t.destravadasProntas = 1
                t.cadastradas = 8
                t.precoAberto = 8
                t.listaPrecoAberto = Array(8).fill({nome: "Peça", codigo: "A"})
                t.verPrecoAberto = true
            } else if (d.nome === "gerente") {
                t.secao = "gerente"
                t.gerente = {usuarios: [{nome: "Gerente", gerente: true, travado: true}],
                             acoes: Array(20).fill({nome: "Ação", soGerente: true})}
            } else if (d.nome === "atraso" || d.nome === "recente") {
                t.secao = "caixas"
                t.sync = {pendencias: 1, atrasadas: d.nome === "recente" ? 0 : 1, quebradas: 1, pares: [], interfacesIgnoradas: []}
            } else {
                const item = {nome: "Cadastro", codigo: "ABC", caixa: "1", conflito: false}
                t.codigos = {proximoCodigo: d.nome === "faixaLivre" ? "C01-0001" : "",
                             bloqueio: d.nome === "esgotada" ? {texto:"Caixa não confirmado",podeConfirmar:false,podeRegistrar:false} : null,
                             pendentes: 0, pendentesDeste: 0, pessoasPendentes: 0,
                             esperando: [item], pessoasEsperando: Array(12).fill(item), repetidos: [],
                             pessoasRepetidas: [], cruzadas: [], juntadas: [], restantes: 10}
            }
            wait(300)
            const inicio = {gerente: "Quem tem conta de gerente", esgotada: "Caixa não confirmado",
                            atraso: "1 registro espera", recente: "1 registro espera", pecas: "Confira estes códigos",
                            pessoas: "Confira os clientes e fornecedores",
                            autorizacao: "1 nota já tem todas as peças", faixaLivre: "Próximo código deste caixa"}[d.nome]
            const a = procurar(t, i => i.visible && String(i.text).startsWith(inicio))
            verify(a, d.tag)
            let f = a.parent
            while (f && !(f instanceof Flickable))
                f = f.parent
            verify(f && f.contentHeight > f.height + 160, d.tag)
            if (d.nome === "recente") f.contentHeight += 320
            medirFaixa(d, f, a, d.nome === "recente" ? 160 : 0)
        }
        function test_externa_data() {
            const casos = []
            for (const nome of ["clientes", "listaDeComissoes"])
                for (const toque of [false, true])
                    for (const ms of [0, 40, 150])
                        casos.push({nome, toque, ms, celular: false, tag: nome + (toque ? "T" : "M") + ms})
            return casos
        }
        function test_externa(d) {
            if (d.nome !== "clientes") {
                test_financeiro(d)
                return
            }
            const f = painel18(30)
            f.width = 700
            f.height = 600
            wait(200)
            testarRetomada(d, f, findChild(f, "listaDeClientesDoPainel"))
        }
        function test_cliqueInterna_data() {
            const casos = []
            for (const d of test_externa_data().filter(x => x.ms === 0))
                for (const espera of [1, 600, 2500])
                    casos.push(Object.assign({}, d, {espera, tag: d.tag + "_" + espera}))
            return casos
        }
        function test_cliqueInterna(d) { test_externa(d) }
        function test_cnpjInercia_data() {
            return test_externa_data().filter(d => d.nome === "clientes")
                .map(d => Object.assign({}, d, {nome: "nota", tag: d.tag.replace("clientes", "nota")}))
        }
        function test_cnpjInercia(d) {
            const par = montarInterna(d, true)
            try {
                esperarLista(par.dentro)
                testarRetomada(d, par.fora, par.dentro, par.c)
            } finally {
                par.c.close()
            }
        }
        function test_salto_data() {
            return test_externa_data().concat(test_cliqueInterna_data(), test_cnpjInercia_data())
                .map(d => Object.assign({}, d, {unico: true, tag: "salto_" + d.tag}))
        }
        function test_salto(d) {
            if (d.nome === "nota") test_cnpjInercia(d)
            else test_externa(d)
        }
        function test_receberInercia_data() {
            const casos = []
            for (const nome of ["clientes", "parcelas"])
                for (const toque of [false, true])
                    for (const unico of [false, true])
                        for (const espera of [1, 60, 600, 2500])
                            casos.push({nome, toque, espera, unico, ms: 0, receber: true,
                                tag: nome + (toque ? "T" : "M") + (unico ? "1_" : "4_") + espera})
            return casos
        }
        function test_receberInercia(d) {
            const par = montarInterna(d, true)
            k2.y = 330
            esperarLista(par.dentro)
            tryVerify(() => par.dentro.visible && par.dentro.itemAtIndex(1) !== null)
            wait(200)
            testarRetomada(d, par.fora, par.dentro)
        }
        function testarRetomada(d, f, l, dialogo = null) {
            const nota = d.nome === "nota"
            const pos = l.mapToItem(f.contentItem, 0, 0).y
            // O botão de consulta da equipe aumentou o cabeçalho da comissão.
            // Manter a linha à vista já no primeiro quadro, com espaço para o arrasto.
            const sobra = d.receber ? 60 : nota ? 185 : d.nome === "listaDeComissoes" && !d.ms ? 180 : 260
            f.contentY = Math.max(f.originY, Math.min(pos - 50, f.originY + f.contentHeight - f.height - sobra))
            wait(40)
            const linha = nota || d.receber ? l.itemAtIndex(d.nome === "parcelas" ? 0 : 1) : null
            const ponto = () => linha ? linha.mapToItem(f, linha.width * 0.35, Math.min(30, linha.height / 2))
                                      : l.mapToItem(f, l.width * 0.35, d.nome === "clientes" ? 220 : 35)
            arremessar(f, -800, d.ms, () => f.contains(ponto()))
            const p = ponto()
            verify(f.flicking && f.contains(p) && l.contains(f.mapToItem(l, p)), d.tag + " " + p)
            const inicio = l.contentY
            const seq = d.toque ? touchEvent(f) : null
            if (seq) seq.press(0, f, p.x, p.y).commit()
            else mousePress(f, p.x, p.y)
            const antes = f.contentY
            let mudou = 0
            function contar() { ++mudou }
            f.contentYChanged.connect(contar)
            for (const dy of (d.unico ? [160] : [40, 80, 120, 160])) {
                wait(20)
                if (seq) seq.move(0, f, p.x, p.y - dy).commit()
                else mouseMove(f, p.x, p.y - dy, 1, Qt.LeftButton)
            }
            wait(50)
            quadro(f)
            const externa = f.contentY - antes
            const interna = l.contentY - inicio
            wait(130)
            if (seq) seq.release(0, f, p.x, p.y - 160).commit()
            else mouseRelease(f, p.x, p.y - 160)
            const espera = d.espera === undefined ? 60 : d.espera
            wait(espera)
            f.contentYChanged.disconnect(contar)
            console.log("EXTERNA_L", d.tag, externa, interna, mudou, f.contentY - antes, l.contentY - inicio, f.interactive)
            verify(f.interactive && l.interactive)
            compare(janelaK2.aberturas, 0)
            function mascara(lista) {
                for (const i of lista.contentItem.data)
                    if (i && i.paradaDoMouse)
                        return i.paradaDoMouse.visible
                fail("Sem ArrastoLista")
            }
            const livre = !mascara(f) && !mascara(l) && !f.pressDelay && !l.pressDelay
            const deslizando = l.flicking
            const finalExterna = f.contentY
            const finalInterna = l.contentY
            let cliques = 0
            if (nota || d.receber) {
                // As linhas da nota são só para leitura. Conte a pressão e a
                // soltura numa linha visível, sob a própria máscara da lista.
                let alvo = null
                for (let i = 0; i < l.count && !alvo; ++i) {
                    const item = l.itemAtIndex(i)
                    if (!item) continue
                    const centro = item.mapToItem(l, item.width * 0.35, item.height / 2)
                    if (centro.y > 10 && centro.y < l.height - 10 && f.contains(l.mapToItem(f, centro)))
                        alvo = item
                }
                verify(alvo, d.tag)
                if (nota) {
                    const sonda = Qt.createQmlObject("import QtQuick; MouseArea { anchors.fill: parent }", alvo)
                    sonda.clicked.connect(() => ++cliques)
                } else if (d.nome === "clientes") {
                    alvo.abrir.connect(() => ++cliques)
                } else {
                    verify(alvo instanceof LinhaParcela && alvo.abrirVenda, "a linha não é a parcela")
                    alvo.abrirVenda.connect(() => ++cliques)
                }
                ativar(d, alvo, 0.35)
            } else {
                const cliente = d.nome === "clientes"
                const alvo = procurar(l, i => {
                    if (!i.visible || (cliente ? !String(i.text).startsWith("Cliente ")
                                              : !(i instanceof Botao) || i.text !== "Fechar"))
                        return false
                    const centro = i.mapToItem(l, i.width / 2, i.height / 2)
                    return l.contains(centro) && f.contains(l.mapToItem(f, centro))
                })
                verify(alvo, d.tag)
                if (!cliente)
                    alvo.clicked.connect(() => ++cliques)
                ativar(d, alvo)
                if (cliente) cliques = janelaK2.aberturas
            }
            console.log("CLIQUE_M", d.tag, espera, livre, deslizando, cliques)
            compare(cliques, 1)
            compare(externa, 0)
            compare(interna, 160)
            compare(mudou, 0)
            compare(finalExterna, antes)
            compare(finalInterna - inicio, 160)
            verify(livre)
            terminarCriacao(l)
            if (nota) {
                ativar(d, procurar(dialogo.contentItem, i => i instanceof Botao && i.text === "Esconder os itens"))
                compare(dialogo.conferindo, false)
            }
        }
        function test_inativa() {
            test_parar({tag: "inativa", botao: true, ocultar: true, inativa: true})
        }
        function test_dreAvisos_data() {
            return casosReais(["classificar", "mes", "comMes"])
        }
        function test_dreAvisos(d) {
            const classificar = d.nome === "classificar"
            const aviso = d.nome !== "comMes"
            const c = modal(d, classificar ? "ClassificarCategorias" : "DetalheDre")
            if (classificar) {
                c.explicacao = true
                c.c = {nota: "", grupos: [], confirmada: false,
                       categorias: Array.from({length: 30}, (_, i) => ({
                           nome: "Categoria " + i, ativo: true, id: String(i), tipo: "receita"
                       }))}
            } else {
                c.d = {nome: "Receitas", quantidade: 40, total: "40,00",
                       itens: Array(40).fill({descricao: "Venda", categoria: "Peças",
                           data: "Hoje", valor: "1,00", semCompetencia: aviso})}
            }
            c.open()
            try {
                tryCompare(c, "opened", true)
                wait(200)
                const f = procurar(c.contentItem, i => i instanceof Flickable)
                const item = classificar ? f : f.itemAtIndex(1)
                const a = procurar(item, i => i.visible && String(i.text).includes(
                    classificar ? "resultado incompleto" : aviso ? "Foi usado o mês do vencimento." : "Peças"))
                medirFaixa(d, f, a, aviso ? 0 : 160)
                terminarCriacao(f)
            } finally {
                c.close()
            }
        }
        function itensEtiquetas(n) {
            return Array(n).fill({quantidade: 1, etiqueta: {
                produtoId: "A", nome: "Peça A", codigo: "1", textoBarras: "1", preco: "10,00", barras: "101"}})
        }
        function lerBloqueada(tela) {
            const busca = procurar(tela, i => i instanceof Campo && i.camera)
            verify(busca)
            busca.texto = "leitor019"
            busca.confirmado()
            compare(busca.texto, "")
            compare(tela.bloqueadas.length, 1)
            compare(tela.bloqueadas[0].etiqueta.produtoId, "bloqueada019")
        }
        function alturaVisivel(item) {
            let y = item.mapToItem(null, 0, 0).y
            let fim = y + item.height
            for (let pai = item.parent; pai; pai = pai.parent) {
                if (!pai.clip && pai.parent) continue
                const topo = pai.mapToItem(null, 0, 0).y
                y = Math.max(y, topo)
                fim = Math.min(fim, topo + pai.height)
            }
            return Math.max(0, fim - y)
        }
        function conferirBloqueadas(d, tela, lista) {
            const faixa = procurar(tela, i => i instanceof Faixa && i.titulo === "Não saem agora")
            verify(faixa && faixa.visible && faixa.height > 0 && faixa.width > 0)
            const visivel = alturaVisivel(faixa)
            console.log("ETIQ_N", d.tag, lista.count, tela.bloqueadas.length, visivel, faixa.height, tela.height)
            compare(visivel, faixa.height)
            verify(faixa.height <= tela.height * 0.45)
            verify(faixa.mapToItem(lista, 0, 0).y >= lista.height)
            const titulo = procurar(faixa, i => i instanceof Rotulo && i.text === faixa.titulo)
            verify(titulo && titulo.visible && alturaVisivel(titulo) === titulo.height)
        }
        function test_etiquetasLeitor_data() {
            return modosCelular.map(celular => ({tag: celular ? "cel" : "pc", celular}))
        }
        function test_etiquetasLeitor(d) {
            const t = montar(d, "TelaEtiquetas")
            const l = findChild(t, "listaDeEtiquetas")
            t.itens = itensEtiquetas(8)
            esperarLista(l)
            lerBloqueada(t)
            wait(300)
            conferirBloqueadas(d, t, l)
            const motivo = procurar(t, i => i.text === "Código em disputa")
            verify(motivo && motivo.visible && alturaVisivel(motivo) === motivo.height)
            terminarCriacao(l)
        }
        function test_etiquetasVazia_data() { return test_etiquetasLeitor_data() }
        function test_etiquetasVazia(d) {
            const t = montar(d, "TelaEtiquetas")
            const l = findChild(t, "listaDeEtiquetas")
            lerBloqueada(t)
            wait(300)
            const pergunta = procurar(t, i => i.text === "Quais peças?")
            console.log("PERGUNTA_N", d.tag, !!pergunta && pergunta.visible)
            verify(pergunta && pergunta.visible && alturaVisivel(pergunta) === pergunta.height)
            conferirBloqueadas(d, t, l)
            t.itens = itensEtiquetas(48)
            t.bloqueadas = Array(8).fill(t.bloqueadas[0])
            wait(300)
            conferirBloqueadas(d, t, l)
            const antes = l.contentY
            l.contentY += 400
            wait(150)
            compare(l.contentY - antes, 400)
            conferirBloqueadas(d, t, l)
            terminarCriacao(l)
        }
        function test_pendencia_data() {
            return casosReais(["caixa", "tituloCaixa", "aprovado", "detalhe", "retirado", "aprovar",
                               "diferencas", "tituloDiferencas", "escolha", "codigos", "tituloCodigos",
                               "semFaixa", "bloqueio", "pecas", "pessoas", "juncao",
                               "cest", "tituloCest", "mono", "tituloMono", "vigente",
                               "etiquetas", "tituloEtiquetas", "motivo", "semPrevia", "guardarFolha", "atualizarFolha"])
        }
        function test_pendencia(d) {
            const nome = d.nome
            const titulo = nome.startsWith("titulo")
            const esperado = titulo || nome === "aprovado" || nome === "vigente" ? 160 : 0
            const fiscal = {cest: "o NCM está na lista oficial", tituloCest: "Peças sem CEST: a analisar",
                            mono: "a marca fica só como histórico", vigente: "vale até 31/12/2026",
                            tituloMono: "PIS/Cofins monofásico"}
            const erroFolha = nome === "guardarFolha" || nome === "atualizarFolha"
            const etiquetas = {etiquetas: "1 peça", tituloEtiquetas: "Não saem agora", motivo: "Código em disputa",
                                semPrevia: "Não deu para conferir esta peça.",
                                guardarFolha: "Não deu para guardar a folha. Use Esc ou a seta para tentar de novo. Você também pode desfazer a alteração.",
                                atualizarFolha: "Não deu para atualizar a folha. Use Esc ou a seta para tentar de novo."}
            const caixas = {caixa: "Não aprovado", tituloCaixa: "Segurança dos caixas",
                            aprovado: "Aprovado", detalhe: "Para trocar dados com os caixas atualizados",
                            retirado: "Este caixa foi retirado", aprovar: "Nenhum outro computador"}
            const duplicatas = {diferencas: "6 para ver", tituloDiferencas: "Diferenças entre caixas",
                                escolha: "Quando dois caixas mexem", codigos: "2 para ver", tituloCodigos: "Códigos das peças",
                                semFaixa: "Próximo código deste caixa", bloqueio: "Caixa não confirmado",
                                pecas: "1 peça está com código a definir", pessoas: "1 cliente ou fornecedor está",
                                juncao: "Junção em disputa"}
            let tela, lista
            if (fiscal[nome]) {
                tela = montar(d, "TelaFiscal")
                tela.dadosDaLoja = {satisfeito: true, falta: ""}
                const pecas = Array(35).fill({id: "1", nome: "Peça de teste", codigo: "A"})
                tela.dados = {uf: "SP", data: "2026-01-01", totalPecas: 50, regras: [], regrasPuladas: [],
                              semNcm: pecas, semCest: pecas, aDefinir: [], substituto: [],
                              monofasicas: 1, monofasicoVale: nome === "vigente", conflitos: []}
            } else if (etiquetas[nome]) {
                tela = montar(d, "TelaEtiquetas")
                lista = findChild(tela, "listaDeEtiquetas")
                if (erroFolha) {
                    tela.inicio = 2
                    verify(!tela.rascunhoFalhou)
                    Api.falhaEtiquetas = "lembranca_guardar"
                    tela.inicio = nome === "atualizarFolha" ? 1 : 3
                    verify(tela.rascunhoFalhou)
                }
                tela.itens = itensEtiquetas(48)
                esperarLista(lista)
                lerBloqueada(tela)
                if (nome === "semPrevia") {
                    Api.falhaEtiquetas = "etiqueta_previa"
                    tela.reconferirBloqueadas()
                    Api.falhaEtiquetas = ""
                }
            } else if (caixas[nome]) {
                tela = montar(d, "TelaConfiguracoes")
                tela.completo = true
                tela.secao = "caixas"
                tela.sync = {pendencias: 0, atrasadas: 0, quebradas: 0, pares: [], interfacesIgnoradas: [],
                             p4: {aprovado: nome === "aprovado", retirado: nome === "retirado",
                                  temRaiz: true, antigos: [], caixas: []}}
            } else {
                tela = montar(d, "TelaDuplicatas")
                tela.conflitos = Array.from({length:6}, (_,i)=>({id:String(i),oQue: "Peça", quando: "Ontem", texto: "Dados diferentes",
                                               resolvido: "", podeUsar: false, campos: []}))
                tela.codigos = {proximoCodigo: "C01-0001", repetidos: [], cruzadas: [], esperando: [], pessoasEsperando: [],
                                pessoasRepetidas: [], pendentes: 1, pendentesDeste: 1, pessoasPendentes: 1,
                                juntadas: [{nome: "X", paraNome: "Y", disputa: true, circulo: false}],
                                bloqueio: {texto: "Caixa não confirmado", podeConfirmar: false, podeRegistrar: false}}
            }
            wait(400)
            const texto = fiscal[nome] || caixas[nome] || duplicatas[nome] || etiquetas[nome]
            const a = procurar(tela, i => i.visible && (!titulo || i instanceof Rotulo) && typeof i.text === "string"
                               && (nome === "mono" || nome === "vigente" ? i.text.includes(texto) : i.text.startsWith(texto)))
            verify(a, texto)
            if (!lista) {
                lista = a.parent
                while (lista && !(lista instanceof Flickable))
                    lista = lista.parent
            }
            verify(lista && lista.interactive)
            // Reserve curso após as notas no fim da página também na janela larga.
            if (["mono", "vigente", "pessoas", "juncao", "aprovado"].includes(nome))
                lista.contentHeight += 320
            if (erroFolha) {
                verify(a instanceof TextoErro && a.ehAviso)
                compare(a.text, texto)
                compare(alturaVisivel(a), a.height)
            }
            // O erro da folha fica logo abaixo do cabeçalho. Mantenha o gesto dentro da janela.
            const distancia = erroFolha ? 48 : caixas[nome] && !esperado ? 80 : 160
            if (etiquetas[nome]) {
                compare(lista.count, 48)
                verify(lista.contentHeight > lista.height + 2000)
            }
            medirFaixa(d, lista, a, esperado, distancia)
            if (etiquetas[nome]) {
                terminarCriacao(lista)
                conferirBloqueadas(d, tela, lista)
                // Fora da lista, só medir zero não detecta a remoção da proteção.
                if (!titulo)
                    verify(procurar(a, i => i instanceof ProtecaoAviso && i.visible), d.tag)
                if (nome === "semPrevia") {
                    const botao = texto => procurar(tela, i => i instanceof Botao && i.visible && i.text === texto)
                    verify(!botao("Ver duplicatas") && !botao("Abrir a peça") && !!botao("Tirar"))
                    ativar(d, botao("Tentar de novo"))
                    compare(tela.bloqueadas[0].etiqueta.bloqueio, "Código em disputa")
                    verify(!!botao("Ver duplicatas") && !!botao("Abrir a peça") && !botao("Tentar de novo"))
                    compare(janelaK2.aberturas, 0)
                }
            }
        }
        function test_painel_data() {
            return casosReais(["lucro", "rotuloLucro", "resultado", "rotuloResultado", "normal",
                               "incompleto", "semDados", "completo", "pendenciaDre", "substituto",
                               "tituloSubstituto", "drive", "tituloDrive", "conectado"])
                .filter(d => !d.celular || !["drive", "tituloDrive", "conectado"].includes(d.nome))
        }
        function test_painel(d) {
            const n = d.nome
            const alvos = {
                lucro: "incompleto · falta custo", rotuloLucro: "Lucro bruto do mês", resultado: "incompleto: veja as pendências",
                rotuloResultado: "Resultado gerencial estimado", normal: "completo com os dados registrados",
                incompleto: "Incompleto: 1 pendência(s). Resultado estimado.",
                semDados: "Sem lançamentos no período: não é um resultado zero comprovado.",
                completo: "Completo com os dados registrados (estimado; não é a DRE contábil).",
                pendenciaDre: "Falta custo", substituto: "valem só na NF-e para empresa contribuinte",
                tituloSubstituto: "Peças com CSOSN de substituto (201, 202, 203)",
                drive: "indisponível nesta Beta", tituloDrive: "Google Drive", conectado: "conectado · pasta “Rustinho Backup”"
            }
            let t
            if (["lucro", "rotuloLucro", "resultado", "rotuloResultado", "normal"].includes(n)) {
                t = montar(d, "SecaoResumo")
                if (["resultado", "rotuloResultado", "normal"].includes(n)) t.mostrar("evolucao")
                const soma = {total: "1,00", vendas: 1, ticket: "1,00"}
                t.r = {resultados: true, hoje: soma, mes: soma, ano: soma, lucroMes: "1,00", semCusto: 1,
                       formas: [], porDia: [], porHora: [], porMes: [], maisVendidos: [], vendedores: []}
                t.dre = {estado: n === "normal" ? "completo" : "incompleto", avisos: [], despesas: "1,00",
                         resultado: "1,00", ticket: "1,00", devolucoes: "0,00"}
            } else if (["substituto", "tituloSubstituto"].includes(n)) {
                t = montar(d, "TelaFiscal")
                t.dadosDaLoja = {satisfeito: true, falta: ""}
                t.dados = {uf: "SP", data: "2026-01-01", totalPecas: 1, regras: [], regrasPuladas: [],
                           semNcm: [], semCest: [], substituto: [{id: "1", nome: "Freio", codigo: "A"}],
                           aDefinir: [], monofasicas: 0, monofasicoVale: true, conflitos: []}
            } else if (["drive", "tituloDrive", "conectado"].includes(n)) {
                t = montar(d, "TelaConfiguracoes")
                t.completo = true
                t.secao = "backup"
                t.verBackup = true
                wait(300)
                const b = procurar(t, i => i.pedirSenhaDe !== undefined && i.carregar !== undefined)
                verify(b)
                b.b = {temSenha: true, lista: [], ocupado: false, nuvem: false, situacao: {erro: ""},
                       drive: n === "conectado", driveNaVersao: n === "conectado", rclone: true, protecao: {nivel: "normal"}}
            } else {
                t = montar(d, "SecaoDre")
                if (n !== "semDados") t.mostrar("calculo")
                const estado = n === "semDados" ? "sem_dados" : n === "completo" ? "completo" : "incompleto"
                t.d = {estado, estadoTexto: n === "pendenciaDre" ? alvos.incompleto : alvos[n],
                       periodo: {rotulo: "Mês"}, base: "Lançamentos", linhas: [], comercial: {}, avisos: [],
                       pendencias: estado === "incompleto" ? [{codigo: "sem_custo", texto: "Falta custo"}] : [],
                       comparacao: {rotulo: "Mês passado"}, variacoes: [], margemBruta: "", resultadoComparavel: false}
            }
            wait(320)
            const a = procurar(t, i => i.visible && i.text === alvos[n])
            verify(a, n)
            let f = a.parent
            while (f && !(f instanceof Flickable))
                f = f.parent
            verify(f && f.interactive)
            f.contentHeight = Math.max(f.contentHeight, f.height) + 340
            const aviso = ["lucro", "resultado", "incompleto", "semDados", "pendenciaDre", "substituto", "drive"].includes(n)
            medirFaixa(d, f, a, aviso ? 0 : 160)
        }
        function test_m13_data() { return [{tag: "mouse"}, {tag: "toque", toque: true}] }
        function test_m13(d) {
            const f = painel18(30)
            const l = findChild(f, "listaDeClientesDoPainel")
            f.width = 700
            f.height = 600
            wait(300)
            const p = l.mapToItem(f, l.width / 2, 20)
            verify(f.contains(p))
            const seq = d.toque ? touchEvent(f) : null
            function pressionar() {
                if (seq) seq.press(0, f, p.x, p.y).commit()
                else mousePress(f, p.x, p.y, Qt.LeftButton)
            }
            function mover(y, atraso) {
                wait(atraso)
                if (seq) seq.move(0, f, p.x, p.y - y).commit()
                else mouseMove(f, p.x, p.y - y, 1, Qt.LeftButton)
                // Um movimento por quadro: juntos, o arrasto começaria já no fim, sem andar nada.
                if (seq) quadro(f)
            }
            function soltar(y) {
                if (seq) seq.release(0, f, p.x, p.y - y).commit()
                else mouseRelease(f, p.x, p.y - y, Qt.LeftButton)
            }
            // A velocidade inferida dos eventos de teste depende da última
            // sequência de toque. Inicie o arremesso nativo do M13 com
            // velocidade fixa e pressione novamente durante a inércia.
            l.contentY = 300
            // O gesto anda 160: perto do fim da lista ele não teria para onde ir.
            arremessar(l, -2400, 40, () => l.contentY + 160 < l.contentHeight - l.height)
            const antes = l.contentY
            console.log("ARREMESSO", d.tag, antes, l.flicking, f.contentY, p, l.contentHeight, l.height)
            verify(l.flicking)
            compare(f.contentY, 0)
            let mudou = 0
            f.contentYChanged.connect(() => ++mudou)
            pressionar()
            wait(30)
            const livre = f.interactive
            for (const y of [40, 80, 120, 160])
                mover(y, 20)
            wait(30)
            quadro(f)
            const durante = l.contentY
            soltar(160)
            tryCompare(l, "moving", false)
            tryCompare(f, "moving", false)
            console.log("M13", d.tag, "externa", f.contentY, "livre", livre, "interna", antes, durante, l.contentY)
            compare(f.contentY, 0)
            compare(mudou, 0)
            verify(f.interactive && l.interactive)
            if (!d.toque)
                verify(!livre)
            fuzzyCompare(durante - antes, 160, 0.01)
        }
        function test_longa_data() {
            const casos = []
            for (const d of casosReais(["clientes", "parcelas", "nota"]))
                for (const n of [4, 80, 20, 1])
                    casos.push({nome: d.nome, toque: d.toque, celular: d.celular, n, tag: d.tag + n})
            return casos
        }
        // Com o cabeçalho preso, a área das seções recorta o início do conteúdo.
        // Meça a parte que dá para ver e tocar, inclusive depois de redimensionar.
        function topoDoFinanceiro(fora, secao) {
            let topo = 0
            for (let a = secao.parent; a && a !== fora.contentItem; a = a.parent)
                if (a.clip) topo = Math.max(topo, a.mapToItem(fora, 0, 0).y)
            return topo
        }
        function testarExclusiva(d, fora, dentro, n, limite = false, topo = 0) {
            tryVerify(() => dentro.visible && dentro.interactive && dentro.itemAtIndex(0) !== null)
            wait(100)
            const y = dentro.mapToItem(fora.contentItem, 0, 0).y
            verify(fora.interactive && fora.contentHeight > fora.height && dentro.contentHeight > dentro.height + 250)
            const maximo = fora.contentHeight - fora.height
            // Deixe espaço para flagrar até um pequeno avanço da externa.
            fora.contentY = Math.min(maximo - 20, y - topo - (d.nome === "nota" ? 20 : 10))
            // Meça a partir da última linha criada. A estimativa da ListView muda com a altura dos clientes.
            if (limite) {
                if (d.nome === "clientes") {
                    terminarCriacao(dentro)
                    assentada(dentro)
                }
                dentro.positionViewAtEnd()
                dentro.forceLayout()
                dentro.positionViewAtEnd()
                tryVerify(() => dentro.atYEnd && !!dentro.itemAtIndex(dentro.count - 1))
                assentada(dentro)
            }
            const fim = dentro.contentY
            dentro.contentY = limite ? fim - 50 : dentro.originY
            wait(60)
            const antes = fora.contentY
            const inicio = dentro.contentY
            if (limite) {
                compare(fim - inicio, 50, d.tag)
                const pe = dentro.footerItem
                if (pe) fuzzyCompare(pe.mapToItem(dentro, 0, pe.height).y, dentro.height + 50, 1, d.tag)
            }
            const p = dentro.mapToItem(fora, dentro.width * 0.35, limite ? 20 : dentro.itemAtIndex(0).height / 2)
            verify(p.y >= topo && fora.contains(p) && dentro.contains(dentro.mapFromItem(fora, p)),
                   d.tag + " " + p + " externa " + fora.width + "x" + fora.height
                   + " interna " + dentro.width + "x" + dentro.height + " topo " + y
                   + " início " + antes + " fim " + maximo)
            const esperado = n === 1 ? 250 : 160
            const passos = Array.from({length: n}, (_, k) => (k + 1) * esperado / n)
            let mudou = 0
            function contar() { ++mudou }
            fora.contentYChanged.connect(contar)
            arrastar(dentro, fora, p.x, p.y, d.toque, passos)
            fora.contentYChanged.disconnect(contar)
            console.log("EXCLUSIVA", d.tag, "externa", fora.contentY - antes, "interna", dentro.contentY - inicio, "mudancas", mudou)
            if (limite) console.log("LIMITE", inicio, fim, dentro.contentY, dentro.originY, dentro.contentHeight, dentro.height, dentro.footerItem?.y, dentro.atYEnd)
            compare(dentro.contentY - inicio, limite ? 50 : esperado, d.tag)
            if (limite) verify(dentro.atYEnd, d.tag)
            compare(fora.contentY, antes, d.tag)
            compare(mudou, 0)
            verify(fora.interactive && dentro.interactive)
            compare(janelaK2.aberturas, 0)
            terminarCriacao(dentro)
        }
        function test_longa(d) {
            const par = montarInterna(d, true)
            testarExclusiva(d, par.fora, par.dentro, d.n)
            if (par.c)
                par.c.close()
        }
        function test_limite_data() { return casosReais(["clientes", "parcelas", "nota"]) }
        function test_limite(d) {
            const par = montarInterna(d, true)
            testarExclusiva(d, par.fora, par.dentro, 4, true)
            if (par.c)
                par.c.close()
        }
        function test_financeiro_data() {
            const casos = casosReais(["listaAPagar", "listaDeContas", "listaDoExtrato", "listaDeCheques",
                                      "listaDoRealizado", "listaDoPrevisto", "listaDeComissoes"])
            for (const largura of [960, 360, 340, 560])
                casos.push({nome:"listaDoPrevisto", tag:"previstoJanela" + largura,
                            largura, altura:largura === 340 ? 480 : largura === 560 ? 561 : 420,
                            celular:false, toque:false})
            return casos
        }
        function conferirDia(d, fora, lista, secao, indice = 0) {
            lista.positionViewAtIndex(indice, ListView.Beginning)
            wait(80)
            const dia = lista.itemAtIndex(indice)
            const topo = dia.mapToItem(lista,0,0).y
            verify(topo >= -1 && topo + dia.height <= lista.height + 1,
                   d.tag + " dia " + indice + " em " + topo + " com " + dia.height + " de " + lista.height)
            const periodo = "qui · " + (indice ? "02/01/2026" : "01/01/2026")
            const quantias = ["+ " + Tema.valor("12.345,67"), "− " + Tema.valor("23.456,78"),
                              "R$ " + Tema.valor("34.567,89")]
            const textos = dia.compacta ? [periodo, quantias[0] + " · " + quantias[1] + " · Saldo " + quantias[2]]
                                        : [periodo, ...quantias]
            const campos = textos.map(s => textoEm(dia,t => t === s))
            const vistos = []
            for (const campo of campos) {
                const p = campo.mapToItem(dia, 0, 0)
                verify(campo.visible && !campo.truncated && campo.contentWidth <= campo.width + 1
                       && p.x >= 0 && p.x + campo.width <= dia.width + 1
                       && p.y >= 0 && p.y + campo.height <= dia.height + 1,
                       d.tag + " " + campo.text + " " + p + " " + campo.contentWidth + "/" + campo.width + " dia " + dia.width)
                const r = Qt.rect(p.x,p.y,campo.width,campo.height)
                for (const a of vistos)
                    verify(r.x >= a.x+a.width || a.x >= r.x+r.width || r.y >= a.y+a.height || a.y >= r.y+r.height,
                           "sobreposição " + d.tag)
                vistos.push(r)
            }
            const previsto = procurar(secao, i => i instanceof CartaoNumero && i.rotulo === "Saldo previsto")
            verify(previsto && previsto.visible)
            const atraso = "Fora da previsão · R$ " + Tema.valor("234,56") + " vencidos no A pagar e R$ "
                         + Tema.valor("123,45") + " vencidos a receber."
            for (const alvo of [textoEm(previsto,t=>t === "Saldo previsto"), textoEm(previsto,t=>t === quantias[2]),
                                textoEm(secao,t=>t === atraso), dia, textoEm(secao,t=>t.startsWith("Começa com o saldo"))]) {
                const y = alvo.mapToItem(fora.contentItem,0,0).y
                const recorte = topoDoFinanceiro(fora, secao)
                fora.contentY = Math.max(0,Math.min(y - recorte,fora.contentHeight - fora.height))
                wait(50)
                const p = alvo.mapToItem(fora,0,0)
                verify(alvo.visible && !alvo.truncated && p.x >= 0 && p.y >= recorte - 1
                       && p.x + alvo.width <= fora.width + 1 && p.y + alvo.height <= fora.height + 1,
                       d.tag + " " + (alvo.text || "dia") + " " + p + " " + alvo.width + "x" + alvo.height)
            }
        }
        function test_financeiro(d) {
            janelaK2.estado = {usuario: {id: "prova"}}
            const tela = montar(d, "TelaFinanceiro")
            // A janela baixa alterna as partes do fluxo.
            if (d.celular && (d.nome === "listaDoRealizado" || d.nome === "listaDoPrevisto"))
                Tema.largura = 960
            if (d.largura)
                Tema.largura = d.largura
            Tema.altura = d.altura || 420
            k2.y = janelaK2.height - (d.altura || 260)
            const fora = findChild(tela, "rolagemDoFinanceiro")
            const secoes = {listaAPagar: "pagar", listaDeContas: "contas", listaDoExtrato: "contas",
                            listaDeCheques: "cheques", listaDoRealizado: "fluxo", listaDoPrevisto: "fluxo",
                            listaDeComissoes: "comissoes"}
            tela.secao = secoes[d.nome]
            const loader = procurar(fora, x => x instanceof Loader && x.source.toString().includes("Secao"))
            tryCompare(loader, "status", Loader.Ready)
            const secao = loader.item
            if (d.nome === "listaDoExtrato")
                secao.parte = "extrato"
            if (d.nome === "listaDoPrevisto")
                secao.parte = "frente"
            if (d.ms !== undefined) {
                secao.consulta = secao.estado()
                secao.erro = ""
                secao.dados = Object.assign({podeFechar: true, fechamentos: [], vendedores: []}, secao.consulta)
            }
            const lista = findChild(secao, d.nome)
            verify(lista)
            if (d.largura) {
                secao.erro = ""
                secao.fluxo = {entradas:"12.345,67", saidas:"23.456,78", resultado:"-11.111,11", saldoHoje:"45.679,00",
                               saldoPrevisto:"34.567,89", atrasadoReceber:"123,45", atrasadoPagar:"234,56", realizado:[],
                               previsto:Array.from({length:30}, () => ({data:"01/01/2026",diaSemana:"qui",entradas:"12.345,67",
                                   saidas:"23.456,78", saldo:"34.567,89", barraEntrada:0.5, barraSaida:1, detalhes:["Cheques"]}))}
            } else lista.model = Array.from({length: 40}, (_, i) => ({
                id: String(i), nome: "Teste", nomeSituacao: "Aberta", descricao: "Conta", pago: "0,00", parcela: "1", documento: "",
                fornecedor: "", categoria: "", vencimento: "Hoje", saldo: "1,00", valor: "1,00", situacao: "aberta",
                cliente: "Ana", numero: "1", banco: "", bomPara: "Hoje", emitente: "", observacoes: "", conta: "",
                situacaoEm: "", data: "01/01", vendas: 1, vendido: "1,00", comissao: "1,00", diaSemana: "seg",
                entradas: "0,00", saidas: "0,00", barraEntrada: 0, barraSaida: 0, estornavel: false, estornado: false
            }))
            esperarLista(lista)
            if (d.nome === "listaDoPrevisto")
                verify(lista.height >= lista.itemAtIndex(0).height,
                       d.tag + " altura " + lista.height + ", dia " + lista.itemAtIndex(0).height)
            if (d.largura) {
                const oculto = Tema.oculto
                try {
                    Tema.oculto = false
                    wait(80)
                    conferirDia(d, fora, lista, secao)
                    if (d.largura === 340) {
                        const dias = secao.fluxo.previsto.slice()
                        dias[0] = Object.assign({},dias[0],{entradas:"0,00", barraEntrada:0, detalhes:[]})
                        dias[1] = Object.assign({},dias[1],{data:"02/01/2026"})
                        secao.fluxo = Object.assign({},secao.fluxo,{previsto:dias})
                        esperarLista(lista)
                        for (const [largura, esconder] of [[340,false],[340,true],[960,true],[960,false],[340,false]]) {
                            Tema.largura = largura
                            Tema.oculto = esconder
                            wait(100)
                            conferirDia(d, fora, lista, secao, 1)
                        }
                        lista.positionViewAtBeginning()
                    }
                } finally {
                    Tema.oculto = oculto
                }
            }
            if (d.ms !== undefined)
                testarRetomada(d, fora, lista)
            else
                testarExclusiva(d, fora, lista, 4, false, topoDoFinanceiro(fora, secao))
        }
        // A barra da lista de dentro move a lista no sentido do puxão, mesmo
        // com a tela de fora ainda deslizando (reprovação da min5n).
        function test_barraInterna_data() {
            const casos = []
            for (const nome of ["clientes", "parcelas", "nota", "sinteticaV", "sinteticaH"])
                for (const inercia of [true, false])
                    for (const toque of [false, true])
                        for (const meio of [false, true])
                            casos.push({nome, toque, inercia, meio, ms: 40, celular: false,
                                        tag: nome + (toque ? "T" : "M") + (inercia ? "_inercia" : "_parada") + (meio ? "_meio" : "")})
            return casos
        }
        function barraSintetica() {
            return Qt.createQmlObject(`import QtQuick
import QtQuick.Controls.Basic
import rustinho
Flickable {
            id: fora
            property alias dentro: dentro
            width: 700; height: 500
            clip: true
            contentWidth: width
            contentHeight: 1600
            ArrastoLista {}
            Flickable {
                id: dentro
                ArrastoLista {}
                x: 20; y: 300
                width: 500; height: 300
                clip: true
                contentWidth: 2000
                contentHeight: 2000
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AlwaysOn }
                ScrollBar.horizontal: ScrollBar { policy: ScrollBar.AlwaysOn }
                Grid {
                    columns: 20
                    Repeater {
                        model: 400
                        Rectangle { width: 100; height: 100; color: index % 2 ? "#ccc" : "#eee" }
                    }
                }
            }
        }`, montar({celular: false}))
        }
        function test_barraInterna(d) {
            let f, l, par = null
            const sintetica = d.nome.startsWith("sintetica")
            if (sintetica) {
                f = barraSintetica()
                l = f.dentro
                wait(200)
            } else {
                par = montarInterna(d, true)
                f = par.fora
                l = par.dentro
                if (d.nome !== "nota") {
                    k2.y = 330
                    wait(100)
                }
                esperarLista(l)
            }
            wait(200)
            const pos = l.mapToItem(f.contentItem, 0, 0).y
            f.contentY = Math.max(f.originY, Math.min(pos - 50, f.originY + f.contentHeight - f.height - (!d.inercia ? 0 : d.nome === "nota" ? 185 : 260)))
            if (d.meio)
                l.contentY = l.originY + (l.contentHeight - l.height) / 3
            if (sintetica)
                l.contentX = 300
            wait(300)
            const barras = [d.nome === "sinteticaH" ? l.ScrollBar.horizontal : l.ScrollBar.vertical]
            for (const barra of barras) {
                const vertical = barra === l.ScrollBar.vertical
                verify(barra && barra.visible && barra.width > 0 && barra.height > 0, d.tag + " barra")
                const ini = barra.position * (vertical ? barra.height : barra.width)
                        + Math.min(10, barra.size * (vertical ? barra.height : barra.width) / 2)
                const ponto = () => vertical ? barra.mapToItem(f, barra.width / 2, ini) : barra.mapToItem(f, ini, barra.height / 2)
                if (d.inercia) {
                    arremessar(f, -800, d.ms, () => f.contains(ponto()))
                    verify(f.flicking, d.tag + " inércia")
                }
                const p = ponto()
                verify(f.contains(p), d.tag + " fora " + p)
                const y0 = l.contentY, x0 = l.contentX
                function anda() { return vertical ? l.contentY - y0 : l.contentX - x0 }
                function cruza() { return vertical ? l.contentX - x0 : l.contentY - y0 }
                const seq = d.toque ? touchEvent(f) : null
                if (seq) seq.press(0, f, p.x, p.y).commit()
                else mousePress(f, p.x, p.y)
                // Na horizontal o puxão tem também um componente vertical maior.
                const passos = vertical ? [[0, 15], [0, 30], [0, 45]] : [[15, 20], [30, 40], [45, 60]]
                const trilha = []
                let ultimo = p
                for (const s of passos) {
                    wait(30)
                    ultimo = Qt.point(p.x + s[0], p.y + s[1])
                    if (seq) seq.move(0, f, ultimo.x, ultimo.y).commit()
                    else mouseMove(f, ultimo.x, ultimo.y, 1, Qt.LeftButton)
                    wait(30)
                    quadro(f)
                    trilha.push(Math.round(anda()))
                }
                wait(300)
                const segurando = Math.round(anda())
                const desvio = Math.round(cruza())
                if (seq) seq.release(0, f, ultimo.x, ultimo.y).commit()
                else mouseRelease(f, ultimo.x, ultimo.y)
                wait(600)
                const solto = Math.round(anda())
                console.log("BARRA_INTERNA", d.tag, vertical ? "V" : "H", trilha, segurando, solto, "cruza", desvio, Math.round(cruza()))
                for (let i = 0; i < trilha.length; ++i)
                    verify(trilha[i] > 0 && (i === 0 || trilha[i] >= trilha[i - 1]), d.tag + " trilha " + trilha)
                verify(segurando > 0 && Math.abs(solto - segurando) <= 1, d.tag + " " + segurando + " → " + solto)
                verify(Math.abs(desvio) <= 1 && Math.abs(Math.round(cruza())) <= 1, d.tag + " eixo cruzado " + desvio)
                wait(200)
            }
            if (par && par.c) par.c.close()
            if (sintetica) f.destroy()
        }
        function esperarLista(l) {
            tryVerify(() => l.itemAtIndex(0) !== null)
            wait(100)
        }
        function montarInterna(d, longa) {
            let fora, dentro, c
            if (d.nome === "nota") {
                c = conflito(d, longa)
                fora = procurar(c.contentItem, i => i instanceof Flickable)
                dentro = procurar(fora, i => i instanceof ListView)
            } else {
                const t = montar(d, "TelaReceber")
                k2.y = janelaK2.height - 210
                t.painel = {total: "1", vencido: "0", venceHoje: "1", vence7Dias: "1",
                            clientes: [{clienteId: "A", nome: "Ana", vencido: "0,00", parcelas: 1, emAberto: "1,00"}]}
                if (d.nome === "parcelas" || !d.celular)
                    t.conta = {nome: "Ana", telefone: "123", documento: "", recebimentos: [],
                               situacao: {limite: 0, vencido: "0,00", emAberto: "1,00"},
                               parcelas: [{id: "1", situacao: "aberta", descricao: "Peça", parcela: "1",
                                           manual: false, juros: "", vencimento: "Hoje", pago: "0,00", valor: "1,00", emAberto: "1,00"}]}
                fora = findChild(t, "rolagemDaTelaReceber")
                dentro = findChild(t, d.nome === "clientes" ? "listaDeClientes" : "listaDeParcelas")
                if (longa) {
                    esperarLista(dentro)
                    verify(!dentro.interactive && dentro.contentHeight <= dentro.height)
                    if (d.nome === "clientes")
                        t.painel = Object.assign({}, t.painel, {clientes: Array(40).fill(t.painel.clientes[0])})
                    else
                        t.conta = Object.assign({}, t.conta, {parcelas: Array(40).fill(t.conta.parcelas[0])})
                }
            }
            return {fora, dentro, c}
        }
        function test_interna(d) {
            const par = montarInterna(d, false)
            const fora = par.fora, dentro = par.dentro, c = par.c
            tryVerify(() => dentro.visible && dentro.itemAtIndex(0) !== null)
            wait(100)
            const item = dentro.itemAtIndex(0)
            let cliques = 0
            const linha = item
            verify(d.nome !== "parcelas" || linha.abrirVenda, "a linha não é a parcela")
            if (linha.abrir)
                linha.abrir.connect(() => ++cliques)
            if (linha.abrirVenda)
                linha.abrirVenda.connect(() => ++cliques)
            console.log("GEO",d.tag,fora.height,fora.contentHeight,dentro.height,dentro.contentHeight,item.height,dentro.mapToItem(fora,0,0))
            verify(dentro.contentHeight <= dentro.height, "A lista curta já rola sozinha " + d.tag)
            const fim = fora.contentHeight - fora.height
            verify(fim >= 250 && fora.interactive)
            for (const vao of (c ? [false, true] : [false])) {
                for (const passos of [[31], [125], [250], [40, 80, 120, 160]]) {
                    const inicio = Math.min(fim, item.mapToItem(fora.contentItem, 0, 0).y - 10)
                    fora.contentY = inicio
                    wait(30)
                    const p = item.mapToItem(fora, item.width * 0.35, vao ? item.height + 2 : item.height / 2)
                    verify(fora.contains(p), "ponto " + p)
                    const x = dentro.contentY
                    arrastar(fora, fora, p.x, p.y, d.toque, passos.map(n => -n))
                    const esperado = passos[passos.length - 1]
                    console.log("INTERNA", d.tag, vao, esperado, inicio - fora.contentY)
                    compare(inicio - fora.contentY, esperado, "INTERNA " + d.tag)
                    compare(dentro.contentY, x)
                    verify(dentro.contentHeight <= dentro.height)
                    compare(cliques + janelaK2.aberturas, 0)
                }
            }
            if (c)
                c.close()
        }
        function test_faixas_data() {
            // 023: o resumo da importação saiu da tela (vai ao abismo), e as listas foram para as janelinhas (qml_023_faixas).
            return casosReais(["faixaPendenciasXml", "faixaEsperandoImportar", "faixaNaoEntraram",
                               "faixaNotasDeOutroCnpj", "faixaConferencia"])
        }
        function arrastarLinha(d, l, a) {
            let cliques = 0
            if (a.abrir)
                a.abrir.connect(() => ++cliques)
            if (a.clicked)
                a.clicked.connect(() => ++cliques)
            for (const passos of [[250], [40, 80, 120, 160]]) {
                l.contentY = 0
                wait(30)
                const p = a.mapToItem(l, a.width / 4, a.height / 2)
                verify(a.visible && l.contains(p) && l.contentHeight - l.height > 250)
                arrastar(l, l, p.x, p.y, d.toque, passos)
                compare(l.contentY, passos[passos.length - 1], d.tag)
                compare(cliques + janelaK2.aberturas, 0)
            }
        }
        function test_faixas(d) {
            const pecas = d.nome === "faixaPendenciasXml"
            const t = montar(d, pecas ? "TelaPecas" : "TelaCompras")
            const l = findChild(t, pecas ? "listaDePecas" : "listaDeCompras")
            if (pecas) {
                for (let i = 0; i < 40; ++i)
                    l.model.append({id: "p" + i, nome: "Peça", ativo: true})
                t.pendenciasXml = 2
            } else {
                t.itens = Array(40).fill({id: "1", fornecedor: "Teste", itens: 3, situacao: "lancada"})
                switch (d.nome) {
                case "faixaEsperandoImportar": t.pendentes = ["um.xml"]; break
                case "faixaNaoEntraram": t.errosImportacao = Array(50).fill("um.xml"); break
                case "faixaNotasDeOutroCnpj": t.naoImportadas = Array(25).fill(notaTeste()); break
                case "faixaConferencia": t.filtro = "aguardando_autorizacao"; break
                }
            }
            wait(180)
            const a = findChild(t, d.nome)
            verify(a && a.visible && l.visible && l.height > 0 && l.contentHeight - l.height >= 250)
            imovel(d, l, a)
            const botao = procurar(a, i => i instanceof Botao && i.visible)
            verify(botao !== null)
            imovel(d, l, botao, true)
            verify(!procurar(a, i => i instanceof ListView), "a lista voltou para a tela")
            arrastarLinha(d, l, l.itemAtIndex(0))
        }
        function test_opcoes_data() { return casosReais(["opcoes"]) }
        function test_opcoes(d) {
            const c = modal(d, "EscolherOpcao")
            let escolhas = 0
            c.escolhida.connect(() => ++escolhas)
            c.abrir(Array(180).fill("Uma opção"), 0)
            tryCompare(c, "opened", true)
            wait(150)
            const l = c.contentItem
            const conferirRecorte = rola => {
                assentada(l)
                const primeiro = findChild(l, "opcao_0")
                const ultimo = findChild(l, "opcao_" + (c.opcoes.length - 1))
                const topo = primeiro.mapToItem(l.contentItem, 0, 0).y
                compare(l.contentHeight > l.height + 0.5, rola)
                compare(l.clip, rola)
                compare(topo, rola ? Tema.sombraEscolha.desfoque - Tema.sombraEscolha.desce : 0)
                compare(l.contentHeight, ultimo.mapToItem(l.contentItem, 0, ultimo.height).y + Tema.alturaSombraCartao)
                compare(l.alturaSemTopo, l.contentHeight - topo)
            }
            conferirRecorte(true)
            const a = findChild(c.contentItem, "opcao_0")
            arrastarLinha(d, c.contentItem, a)
            compare(escolhas, 0)
            verify(c.opened)
            c.opcoes = ["Uma opção"]
            conferirRecorte(false)
            c.close()
        }
        function test_principal_data() { return casosReais(["seguro"]) }
        function test_principal(d) {
            Tema.simularCelular = d.celular
            const c = Qt.createComponent("rustinho/Main.qml")
            compare(c.status, Component.Ready, c.errorString())
            // O menu abre: sem isto, o Início avisa que as funções não abriram (024) e o aviso entra na fila deste teste.
            Api.menuAbre = true
            const w = createTemporaryObject(c, null)
            verify(w)
            w.showNormal()
            wait(60)
            w.width = d.celular ? 360 : 1280
            w.height = d.celular ? 780 : 760
            Api.esperaTerminou()
            // Os cartões do alto são a reserva: só existem quando o abismo não tem como abrir (qml_023_faixas confere o outro caso).
            w.abismoLigado = false
            w.estado = {modoSeguro: true, usuario: {id: "1", nome: "Ana"}}
            verify(w.trocarPara("TelaInicio"))
            const t = findChild(w.contentItem, "telaInicio")
            t.menu = {todos: Array(64).fill({id: "p", icone: "caixa", titulo: "Teste", disponivel: true})}
            const l = procurar(t, i => i instanceof Flickable && i.clip && i.ScrollBar.vertical)
            wait(300)
            verify(l && l.visible && l.height > 0 && l.contentHeight > l.height + 250)
            imovel(d, l, findChild(w.contentItem, "faixaModoSeguro"))
            imovel(d, l, findChild(w.contentItem, "botaoRestaurarBackupModoSeguro"), true)
            w.avisar("Mensagem", "erro")
            wait(300)
            const aviso = findChild(w.contentItem, "cartaoDoAviso")
            imovel(d, l, aviso)
            verify(aviso.ativo)
            mouseClick(aviso, 12, 20)
            tryCompare(aviso, "ativo", false)
            w.visible = false
            Api.menuAbre = false
            tela.Window.window.requestActivate()
        }
        function test_pressoes_data() {
            return ["01", "10", "012", "021", "102", "120", "201", "210"].map(tag => ({tag}))
        }
        function test_pressoes(d) {
            const base = montar(d), ids = d.tag.split("").map(Number)
            const l = Qt.createQmlObject('import QtQuick; import rustinho; Flickable { ArrastoLista {} width: 400; height: 450; contentHeight: 1800; boundsBehavior: Flickable.StopAtBounds }', base)
            const c = Qt.createComponent("rustinho/Notificacao.qml")
            const cartoes = ids.map((_, i) => c.createObject(l.contentItem, {width: 380, y: i * 120,
                aviso: {id: String(i), titulo: "Aviso " + i, funcao: "f", minimizado: i > 0}}))
            wait(250)
            verify(l.interactive && l.contentHeight > l.height + 500)
            const seq = touchEvent(l)
            const pontos = ids.map((_, i) => {
                const a = cartoes[i]
                verify(a && a.visible)
                const p = a.mapToItem(l, 12, 20)
                verify(l.contains(p))
                seq.press(i, l, p.x, p.y).commit()
                return p
            })
            const estados = [l.interactive]
            for (const i of ids) {
                seq.release(i, l, pontos[i].x, pontos[i].y).commit()
                wait(40)
                estados.push(l.interactive)
            }
            compare(l.contentY, 0)
            const pos = []
            for (const toque of [true, false]) {
                arrastar(l, l, 200, l.height - 35, toque, [40, 80, 120, 160])
                pos.push(l.contentY)
            }
            mouseWheel(l, 200, 200, 0, -120)
            wait(200)
            console.log("PRESSOES", d.tag, estados, pos, l.contentY)
            compare(estados, ids.map(() => false).concat(true), "PRESSOES " + d.tag)
            compare(pos, [160, 320])
            verify(l.contentY > 320)
        }
        function test_ciclo_data() {
            return ["destruir", "ocultar", "desabilitar", "dispensar", "expressao", "falso"].map(tag => ({tag}))
        }
        function test_ciclo(d) {
            const base = montar(d)
            const l = Qt.createQmlObject('import QtQuick; Flickable { property bool ligar: true; interactive: ligar; width: 400; height: 450; contentHeight: 1800 }', base)
            const c = Qt.createComponent("rustinho/Notificacao.qml")
            const a = c.createObject(l.contentItem, {width: 380, aviso: {titulo: "A"}})
            const b = c.createObject(l.contentItem, {width: 380, y: 150, aviso: {titulo: "B", minimizado: true}})
            let saiu = 0
            a.esconder.connect(() => ++saiu)
            l.ligar = d.tag !== "falso"
            wait(250)
            const seq = touchEvent(l)
            seq.press(0, l, 200, 20).commit()
            seq.press(1, l, 12, 170).commit()
            wait(30)
            compare(l.interactive, false)
            if (d.tag === "destruir")
                a.destroy()
            if (d.tag === "ocultar")
                a.visible = false
            if (d.tag === "desabilitar")
                a.enabled = false
            if (d.tag === "expressao")
                l.ligar = false
            const dx = d.tag === "dispensar" ? 220 : 0
            if (dx)
                for (const x of [160, 120, 80, 40, -20]) {
                    seq.move(0, l, x, 20).commit()
                    wait(30)
                }
            wait(80)
            seq.release(0, l, 200 - dx, 20).commit()
            wait(dx ? 550 : 50)
            const durante = l.interactive
            seq.release(1, l, 12, 170).commit()
            wait(50)
            compare(durante, false)
            compare(saiu, dx ? 1 : 0)
            compare(l.interactive, l.ligar)
            l.ligar = !l.ligar
            compare(l.interactive, l.ligar)
            l.ligar = !l.ligar
            compare(l.interactive, l.ligar)
            compare(l.contentY, 0)
        }
        function test_pagamentosLista_data() { return casosReais(["pagamentos"]) }
        function test_pagamentosLista(d) {
            const t = montar(d, "TelaReceber")
            k2.y = janelaK2.height - 320
            const l = findChild(t, "listaDeParcelas")
            const f = findChild(t, "rolagemDaTelaReceber")
            t.conta = {nome: "Pessoa", telefone: "123", documento: "",
                       situacao: {limite: 0, vencido: "0,00", emAberto: "1,00"},
                       parcelas: Array(16).fill({id: "1", descricao: "Peça", situacao: "aberta", manual: false,
                           juros: "", vencimento: "Hoje", parcela: "1", pago: "0,00", valor: "1,00", emAberto: "1,00"}),
                       recebimentos: [{quando: "Hoje", forma: "Dinheiro", caixa: "A", numero: 2, valor: "1,00",
                                       estornado: false, estornavel: true}]}
            wait(150)
            f.contentY = f.contentHeight - f.height
            const y = f.contentY
            verify(l.interactive && l.footerItem.visible && l.footerItem.height > 0)
            compare(l.count, 16)
            verify(l.itemAtIndex(0) instanceof LinhaParcela)
            const a = l.itemAtIndex(0)
            verify(f.contains(a.mapToItem(f, 50, 24)))
            arrastarLinha(d, l, a)
            compare(f.contentY, y)
            compare(t.marcadas.length, 0)
            // A consulta dos recebimentos agora tem a própria lista e o próprio arrasto.
            const link = procurar(t, i => i.visible && i.text === "Ver pagamentos" && i instanceof LinkAcao)
            verify(link)
            ativar(d, link)
            const pagas = findChild(t, "listaDePagamentos")
            tryVerify(() => pagas.visible && !l.visible && pagas.count === 1)
            compare(pagas.model[0].forma, "Dinheiro")
            t.conta = Object.assign({}, t.conta, {recebimentos: Array(16).fill(pagas.model[0])})
            tryVerify(() => pagas.count === 16 && pagas.interactive && !!pagas.itemAtIndex(0))
            f.contentY = f.contentHeight - f.height
            wait(150)
            const posicao = f.contentY
            const pagamento = pagas.itemAtIndex(0)
            verify(f.contains(pagamento.mapToItem(f, 50, 24)))
            arrastarLinha(d, pagas, pagamento)
            compare(f.contentY, posicao)
            compare(t.marcadas.length, 0)
        }
        function test_campoReal() {
            for (const tipo of ["Esc", "teclado", "mouse", "toque"]) {
                campo.sugestoes = ["Marca de teste", "Marca dois"]
                campo.entrada.forceActiveFocus()
                campo.entrada.text = "Mar"
                campo.filtrar()
                wait(100)
                const item = procurar(campo.Window.window.contentItem, i => i instanceof ItemDelegate && i.text === "Marca de teste")
                verify(item && item.visible)
                if (tipo === "mouse" || tipo === "toque") {
                    if (tipo === "mouse")
                        mouseClick(item, 24, 16)
                    else {
                        const seq = touchEvent(item)
                        seq.press(0, item, 24, 16).commit()
                        seq.release(0, item, 24, 16).commit()
                    }
                } else if (tipo === "teclado") {
                    keyClick(Qt.Key_Down)
                    keyClick(Qt.Key_Return)
                } else {
                    keyClick(Qt.Key_Escape)
                }
                tryVerify(() => !item.visible)
                compare(campo.entrada.text, tipo === "Esc" ? "Mar" : "Marca de teste")
            }
        }
        function test_ficha() {
            const t = montar({celular: false}, "TelaUsuarios")
            k2.y = 280
            const u = {id: "2", nome: "Ana", ativo: true, gerente: false, comissao: "0,00"}
            t.usuarios = Array(32).fill(u)
            const lista = findChild(t, "listaDeUsuarios")
            wait(100)
            arrastarLinha({tag: "usuarios", toque: false}, lista, lista.itemAtIndex(0))
            compare(t.editando, null)
            t.editar(u)
            wait(200)
            const s = findChild(t, "rolagemDaFicha")
            const l = s.contentItem
            const nome = procurar(s, i => i instanceof Campo && i.rotulo === "Nome")
            verify(nome && nome.entrada.activeFocus)
            verify(l.contentHeight > l.height)
            mouseWheel(s, s.width / 2, 30, 0, -120)
            tryVerify(() => l.contentY > 0)
            verify(nome.entrada.activeFocus)
        }
        function test_p4_data() { return casosReais(["linha", "vao", "fora"]) }
        function test_p4(d) {
            const base = montar(d)
            const f = Qt.createQmlObject('import QtQuick; import rustinho; Flickable {'
                + 'width: parent.width; height: 400; contentHeight: 1500; clip: true; property int cliques: 0;'
                + 'id: externa; ArrastoLista {} ListView { y: 100; width: parent.width; height: contentHeight;'
                + 'interactive: true; model: 6; spacing: 6; ArrastoLista {}'
                + 'delegate: LinhaPessoa { width: ListView.view.width; height: 64;'
                + 'item: ({nome: "Teste", ativo: true}); onAbrir: ++externa.cliques } } }', base)
            wait(150)
            const y = d.nome === "linha" ? 132 : d.nome === "vao" ? 167 : 50
            for (const passos of [[31], [125], [187], [250], [40, 80, 120, 160]]) {
                f.contentY = 0
                wait(30)
                arrastar(f, f, 150, y, d.toque, passos)
                compare(f.contentY, passos[passos.length - 1], "P4 " + d.tag)
                compare(f.cliques, 0)
            }
        }
        function test_irma_data() { return casosReais(["CartaoNotificacao", "Aviso"]) }
        function test_irma(d) {
            const l = abrirLista({celular: d.celular, trava: false})
            const base = k2.item
            const c = Qt.createComponent("rustinho/" + d.nome + ".qml")
            const a = createTemporaryObject(c, base, {z: 2000})
            const y = l.mapToItem(base, 0, 50).y
            if (d.nome === "Aviso") {
                a.topo = y
                a.mostrar("Mensagem", "erro")
            } else {
                a.width = 280
                a.height = 80
                a.x = (base.width - a.width) / 2
                a.y = y
                a.texto = "Mensagem"
            }
            wait(220)
            verify(l.contains(a.mapToItem(l, 12, 20)))
            imovel(d, l, a)
        }
        function ativar(d, b, fracao = 0.5) {
            verify(b && b.visible && b.enabled && b.width > 0 && b.height > 0)
            const x = b.width * fracao, y = b.height / 2
            if (d.toque) {
                const seq = touchEvent(b)
                seq.press(0, b, x, y).commit()
                wait(50)
                seq.release(0, b, x, y).commit()
            } else {
                mouseClick(b, x, y)
            }
            wait(100)
        }
        function test_pecaAvisada_data() {
            return casosReais(["codigoAviso", "notaJuntada", "notaApagada", "fiscal", "oferta"])
        }
        function test_pecaAvisada(d) {
            const t = montar(d, "TelaPeca")
            k2.y = 80
            const apagada = d.nome === "notaApagada"
            t.ficha = {id: "1", nome: "Peça", codigo: "789", codigoAviso: "O código também leva a outra peça",
                       juntadaCom: "Peça nova", apagada, unidade: "un", fornecedores: [],
                       historico: Array(8).fill({quando: "2026-01-01", descricao: "Cadastro", detalhes: []}),
                       ofertaPreco: "5", ofertaValendo: false}
            t.tributacao = {alerta: "Conferir a tributação"}
            if (d.nome === "fiscal" || d.nome === "oferta")
                t.mudarVista(d.nome === "fiscal" ? "fiscal" : "precos")
            if (d.nome === "oferta")
                procurar(t, i => i.text === "Em oferta" && i.checked !== undefined).checked = true
            t.carregando = false
            wait(200)
            const l = findChild(t, "rolagemDaFicha")
            verify(l)
            // Com a ficha dividida, nem toda vista tem mais 160 px para o gesto.
            l.contentHeight = Math.max(l.contentHeight, l.height) + 320
            const a = d.nome === "codigoAviso" ? procurar(l, i => i.text === t.ficha.codigoAviso) :
                      d.nome === "fiscal" ? procurar(l, i => i.text === t.tributacao.alerta) :
                      d.nome === "oferta" ? procurar(l, i => String(i.text).startsWith("Esta oferta já venceu")) :
                      findChild(t, d.nome)
            verify(a && a.visible, d.nome)
            const y = a.mapToItem(l.contentItem, 0, 0).y
            l.contentY = Math.max(0, Math.min(y - 155, l.contentHeight - l.height - 120))
            wait(40)
            verify(l.contains(a.mapToItem(l, 12, 8)))
            imovel(d, l, a)
            compare(janelaK2.aberturas, 0)
            if (apagada || d.nome === "codigoAviso") {
                const inicio = l.contentY
                arrastar(l, l, l.width - 22, 4, d.toque, [40, 80, 120, 160])
                compare(l.contentY - inicio, 160)
            }
            // As notas são textos. O cabeçalho da peça apagada não oferece edição.
            const etiqueta = procurar(t, i => i.text === "Etiqueta" && i.clicked !== undefined)
            verify(etiqueta)
            compare(etiqueta.visible, !apagada)
            l.contentY = 0
            if (!apagada) {
                ativar(d, etiqueta)
                compare(janelaK2.aberturas, 1)
                compare(janelaK2.ultimaTela, "TelaEtiquetas")
                janelaK2.confirmacoes = 0
                ativar(d, findChild(t, "botaoApagarPeca"))
                compare(janelaK2.confirmacoes, 1)
                janelaK2.validacoes = 0
                ativar(d, procurar(t, i => i.text === "Salvar" && i.clicked !== undefined))
                compare(janelaK2.validacoes, 1)
            } else {
                verify(!findChild(t, "campoCodigoBarras").enabled)
                if (!d.celular) {
                    const topo = findChild(t, "cabecalhoDaTela")
                    let voltou = 0
                    topo.voltar.connect(() => ++voltou)
                    ativar(d, findChild(topo, "setaDeRetorno"))
                    compare(voltou, 1)
                }
            }
            compare(l.contentY, 0)
        }
        function test_validacao_data() { return casosReais(["AreaTexto", "Campo", "Selecao", "TextoErro"]) }
        function test_validacao(d) {
            const f = Qt.createQmlObject("import QtQuick; import rustinho; Flickable {"
                      + "width: parent.width; height: 420; clip: true; contentHeight: 1400; ArrastoLista {}"
                      + d.nome + " { width: 280; y: 110; "
                      + (d.nome === "TextoErro" ? "text" : "erro") + ": 'Confira o valor' } }", montar(d))
            wait(150)
            const a = procurar(f, i => i.text === "Confira o valor")
            verify(a && f.contains(a.mapToItem(f, 12, 8)))
            imovel(d, f, a)
        }
        function test_fiscalDados_data() { return casosReais(["fiscal"]) }
        function test_fiscalDados(d) {
            const t = montar(d, "TelaFiscal")
            t.dadosDaLoja = {satisfeito: false, falta: "Falta o CNPJ"}
            t.dados = {uf: "SP", data: "2026-01-01", totalPecas: 50, regras: [], regrasPuladas: [],
                       semNcm: [], semCest: [], substituto: [], aDefinir: [], monofasicas: 0, monofasicoVale: true,
                       conflitos: Array(30).fill({id: "1", nome: "Peça da lista", codigo: "A", csosn: "500", sugerido: "102"})}
            wait(300)
            const l = procurar(t, i => i instanceof Flickable && i.clip && i.contentHeight > i.height + 300)
            verify(l)
            const b = procurar(l, i => i.text === "Ir para Loja" && i.clicked !== undefined)
            janelaK2.guias = 0
            imovel(d, l, b, true)
            compare(janelaK2.guias, 0)
            ativar(d, b)
            compare(janelaK2.guias, 1)
            const linha = procurar(l, i => i.text === "Peça da lista")
            verify(linha)
            l.contentY = linha.mapToItem(l.contentItem, 0, 0).y - 220
            wait(60)
            const y = l.contentY
            const p = linha.mapToItem(l, 12, 8)
            verify(l.contains(p) && y + 160 <= l.contentHeight - l.height)
            arrastar(l, l, p.x, p.y, d.toque, [40, 80, 120, 160])
            compare(l.contentY - y, 160)
            compare(janelaK2.aberturas, 0)
        }
        function test_fixo_data() { return casosReais(["venda", "avisoRestaurado", "avisoDescarte"]) }
        function test_fixo(d) {
            const venda = d.nome === "venda"
            const t = montar(d, venda ? "TelaVenda" : "TelaPendenciasXml")
            if (venda) {
                t.v = {situacao: "cancelada", numero: "1", vendedor: "Ana", tipo: "venda", criadoEm: "2025-04-01",
                       subtotal: "1", desconto: "0,00", troco: "0,00", total: "1", pagamentos: [], parcelas: [], cheques: [], observacoes: "",
                       itens: Array(40).fill({codigo: "1", descricao: "Peça", quantidade: "1", unidade: "un", preco: "1", total: "1"})}
            } else {
                tryCompare(t, "estado", "falha")
                t.pagina = "novas"
                t.estado = "pronto"
                const ids = Array.from({length: 30}, (_, i) => "a" + i)
                const nomes = {}
                for (const id of ids)
                    nomes[id] = "Peça " + id
                t.ordemNovas = ids
                t.nomes = nomes
                t.descartes = {a0: true}
                t.montarJanela(0)
                t.avisoRestaurado = "Seu rascunho foi restaurado"
            }
            wait(300)
            const l = venda ? procurar(t, i => i instanceof ListView && i.visible) : findChild(t, "listaNovas")
            const a = venda ? procurar(t, i => i.ehAviso === true) : findChild(t, d.nome)
            verify(a && a.visible && l && l.visible && l.height > 0 && l.contentHeight > l.height + 200)
            imovel(d, l, a)
            compare(janelaK2.aberturas, 0)
        }
        function test_faixaLocal_data() {
            return casosReais(["TelaRascunhos", "avisoTopo", "avisoConferencia"])
        }
        function test_faixaLocal(d) {
            const compra = d.nome.startsWith("aviso")
            const t = montar(d, compra ? "TelaCompra" : d.nome)
            if (compra) {
                t.compra = {numero: "1", situacao: "lancada", avisoDestinatario: "Confira o documento",
                            assinaturaTexto: "Assinatura", autorizacaoTexto: "Autorizada", autorizacao: "autorizada",
                            chave: "", duplicatas: [], fornecedorDocumento: "", fornecedorCidade: "", natureza: "",
                            totalProdutos: "1", frete: "0", ipi: "0", icmsSt: "0", desconto: "0", freteExtra: "0",
                            observacoes: "", atualizarPrecos: false, gerarPagar: false, fornecedor: "Loja", total: "1", emissao: "Hoje", pendentes: 0,
                            itens: Array(24).fill({descricao: "Teste", codigoFornecedor: "1", quantidade: "1",
                                ordem: "1", fator: "1", unidade: "un", valor: "1", total: "1", nome: "Teste", acao: "ignorar"})}
            } else {
                t.trabalhos = Object.assign({}, t.trabalhos, {relogioRecuado: true, meus:
                    Array(20).fill({tipoNome: "Teste", titulo: "Ficha", atualizadoEm: "Hoje", situacao: "aberto"})})
            }
            wait(250)
            arrumada(t)
            const topo = d.nome === "avisoTopo"
            if (d.nome === "avisoConferencia") {
                t.mudarParte("nota")
                wait(250)
            }
            const texto = topo ? "Confira o documento" : compra ? "A nota não traz parcelas." : "Confira a data e a hora"
            const a = procurar(t, i => i.visible && typeof i.text === "string" && i.text.startsWith(texto))
            verify(a && a.ehAviso, d.tag)
            // O aviso do destinatário ficou fixo acima da lista. Os demais rolam na própria página.
            let l = topo ? findChild(t, "itensDaCompra") : a.parent
            while (l && !(l instanceof Flickable)) l = l.parent
            verify(l && l.visible && l.clip && l.interactive)
            if (topo) {
                verify(l.contentHeight > l.height + 160 && a.mapToItem(l, 0, a.height).y <= 0)
            } else {
                if (compra) l.contentHeight = Math.max(l.height, l.contentHeight) + 320
                l.contentY = Math.max(0, a.mapToItem(l.contentItem, 0, 0).y - 80)
                wait(100)
                verify(l.contains(a.mapToItem(l, 12, 12)) && l.contentHeight - l.height - l.contentY >= 120)
            }
            assentada(l)
            imovel(d, l, a)
        }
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
        function dadosFiscais() {
            const regra = { uf:"SP", situacao:"vigente", inicioInformado:true, vigenteDe:"2026-01-01",
                cestInicio:"01", comSt:true, descricao:"Autopeças", fonte:"Exemplo de conferência", origem:"loja" }
            return {uf:"SP", data:"2026-12-20", totalPecas:2, conflitos:[], substituto:[], aDefinir:[],
                    semNcm:[], semCest:[], monofasicas:0, monofasicoVale:true, regrasPuladas:[],
                    regras:[regra, Object.assign({}, regra, {cestInicio:"02", comSt:false, descricao:"Acessórios"})]}
        }

        function itemCompra(ordem, acao) {
            return {ordem:ordem, descricao:ordem === 1 ? "Filtro de óleo" : "Pastilha de freio",
                    codigoFornecedor:"F00" + ordem, acao:acao, quantidade:2, unidade:"UN", quantidadePecas:2,
                    fator:"1", valorUnitario:"24,00", valorProdutos:"48,00", custoUnitario:"24,00",
                    peca:acao !== "ligar" ? null : {id:"1", codigo:"P002", nome:"Pastilha de freio", unidade:"UN",
                         baixarPreco:false, custoBaixou:true, custoAtual:"26,00", precoAtual:"42,00", precoNovo:"42,00", precoSeBaixar:"39,00"}}
        }

        function test_cartoes_data() { return test_cores_data() }
        function test_cartoes(d) {
            Tema.tema = d.tag
            const pal = tabela.modos[d.tag.replace("_", "-")]
            verify(!!pal.cartao && !!pal.cartaoDestaque, "C019_PISO " + d.tag)
            if (!Tema.escuro)
                compare(String(Tema.cartao), Tema.roxo ? "#fffefe" : "#fdfdfd")
            for (const base of [Tema.fundo, Tema.pergaminho]) {
                amostra.color = base
                amostra.visible = true
                try {
                    for (const c of [Tema.cartao, Tema.cartaoDestaque, Tema.cartaoEscolha]) {
                        corpo.color = c
                        wait(30)
                        const foto = grabImage(amostra)
                        const meio = foto.pixel(70,40)
                        const fora = foto.pixel(70,116)
                        const sombra = foto.pixel(70,80)
                        const r = Math.max(tabela.contraste(meio,fora), tabela.contraste(meio,sombra))
                        verify(Qt.colorEqual(meio,c) && Qt.colorEqual(fora,base) && r >= 1.20,
                               "C019_PISO " + d.tag + " " + meio + "/" + fora + "/" + sombra + " " + r)
                    }
                } finally {
                    amostra.visible = false
                }
            }
        }

        function test_sombra_data() { return test_cores_data() }
        function test_sombra(d) {
            Tema.tema = d.tag
            amostra.visible = true
            try {
                amostra.color = Tema.fundo
                corpo.color = Tema.cartao
                wait(40)
                const foto = grabImage(amostra)
                const perfil = []
                // 024: a sombra larga termina 28 abaixo do cartão (desce 6, desfoque 22).
                for (let y = 80; y <= 108; ++y)
                    perfil.push(String(foto.pixel(70,y)))
                console.log("SOMBRA", d.tag, perfil.join(" "))
                verify(new Set(perfil).size >= 5 && perfil[0] !== perfil[4] && perfil[4] !== perfil[11]
                       && Qt.colorEqual(foto.pixel(70,108),Tema.fundo), "C019_SOMBRA " + perfil)
            } finally {
                amostra.visible = false
            }
        }
        // A tela pinta em 256 níveis por cor. Na Cerejeira clara, a sombra roxa que se apaga sobre o creme arredonda cada canal
        // num ponto diferente, e perto do fim da barra das Peças novas e da barra das Escolhas uma cor volta 1 nível (de
        // #f8e4e6 para #f8e3e6, medido nos dois Qt). É a única folga, e só nesses dois rodapés: em todos os outros, e nos
        // outros três modos, a sombra só enfraquece.
        function folgaDaPenumbra(caso) {
            return Tema.tema === "cerejeira" && (caso === "barraNovas" || caso === "barraEscolhas") ? 1.01 : 0
        }
        function soEnfraquece(perfil, fundo, caso) {
            const resto = perfil.map(c => tabela.contraste(c, fundo)), folga = folgaDaPenumbra(caso)
            const longe = perfil.map(c => ["r", "g", "b"].map(k => Math.abs(c[k] - Qt.color(fundo)[k]) * 255))
            const arredondou = i => folga > 0 && [0, 1, 2].every(k => longe[i][k] <= Math.min(...longe.slice(0, i).map(l => l[k])) + folga)
            return resto.every((r, i) => !i || r <= resto[i - 1] + 0.006 || arredondou(i))
        }
        // O piso usa pixels da superfície e da sombra que realmente chegou à tela.
        function medirBordaExterna(cartao, fundo, caso) {
            const janela = tela.Window.window.contentItem
            const base = cartao.mapToItem(janela, cartao.width / 2, cartao.height)
            const x = Math.floor(base.x), y = Math.ceil(base.y - 0.01)
            const foto = grabImage(janela)
            verify(x >= 0 && x < foto.width && y >= 8 && y + 8 < foto.height,
                   "C019_FOLGA " + caso + " y=" + y + " janela=" + foto.height)
            const dentro = foto.pixel(x, y - 8)
            // 024: a sombra larga termina 28 abaixo do cartão; mede-se até onde ela se apaga no fundo.
            const alcance = Tema.sombraCartao.desce + Tema.sombraCartao.desfoque
            const perfil = []
            for (let i = 0; i <= alcance && y + i < foto.height; ++i)
                perfil.push(foto.pixel(x, y + i))
            const razao = Math.max(tabela.contraste(dentro, fundo), tabela.contraste(dentro, perfil[0]))
            console.log("C019_BORDA", Tema.tema, caso, razao.toFixed(4), perfil.map(String).join(" "))
            if (caso === "peDaVenda") {
                // O total usa o degradê do destaque. A amostra fica a oito pixels do fim.
                verify(cartao.emDestaque && Qt.colorEqual(cartao.color, Tema.destaqueInicio))
                const fracao = (base.y - (y - 8 + 0.5)) / cartao.height
                for (const k of ["r","g","b"]) {
                    const tom = Tema.destaqueFim[k] + (Tema.destaqueInicio[k] - Tema.destaqueFim[k]) * fracao
                    verify(Math.abs(tom - dentro[k]) * 255 <= 1, "C019_DEGRADE " + caso + " " + dentro)
                }
            } else {
                verify(Qt.colorEqual(dentro, cartao.color), "C019_SUPERFICIE " + caso)
            }
            verify(razao >= 1.20, "C019_PAI " + caso + " " + razao)
            // Ela só enfraquece, e no fim já não se distingue do fundo. No rodapé, quem a corta é o fim da janela.
            const resto = perfil.map(c => tabela.contraste(c, fundo))
            verify(new Set(perfil.map(String)).size >= 5 && soEnfraquece(perfil, fundo, caso)
                   && resto[8] < resto[0]
                   && (perfil.length > alcance ? resto[alcance] <= 1.035 : y + perfil.length === foto.height),
                   "C019_PENUMBRA " + caso + " " + perfil)
        }

        // A sombra medida na barra das Peças novas da Cerejeira: só ali, e só por 1 nível, uma cor pode voltar.
        function test_penumbra() {
            const medida = ("#ecd1d7 #ecd2d8 #edd2d8 #eed4da #efd6db #efd7dc #f1d8de #f1d9de #f2dbdf #f3dce0 #f4dde1 #f4dde1 #f5dfe3 "
                + "#f6e0e4 #f6e1e4 #f7e2e5 #f8e4e6 #f9e4e6 #f8e3e6 #f9e4e7 #f9e5e8 #fae6e9 #fae6e8 #fbe7e9 #fae7e9 #fbe8ea").split(" ")
            const doisNiveis = medida.map((c, i) => i === 18 ? "#f7e2e5" : c)
            const serve = (cores, caso) => soEnfraquece(cores.map(c => Qt.color(c)), "#fbe8ea", caso)
            for (const d of test_cores_data()) {
                Tema.tema = d.tag
                for (const caso of ["barraNovas", "barraEscolhas"]) {
                    compare(serve(medida, caso), d.tag === "cerejeira", "C019_FOLGA_SO_ALI " + d.tag + " " + caso)
                    verify(!serve(doisNiveis, caso), "C019_FOLGA_DE_1 " + d.tag + " " + caso)
                }
                for (const caso of ["Nova OS", "peDaVenda", "peDaVendaEstreita", "opcao repouso"])
                    verify(!serve(medida, caso), "C019_FOLGA_SO_ALI " + d.tag + " " + caso)
            }
        }
        function test_sombraDosTotais_data() { return test_cores_data() }
        function test_sombraDosTotais(d) {
            Tema.tema = d.tag
            const larguraAnterior = Tema.largura, alturaAnterior = Tema.altura
            Tema.largura = tela.width
            Tema.altura = tela.height
            tela.z = 15
            try {
                const ordem = abrir("TelaOrdem")
                ordem.parte = "pecas"
                const pagina = findChild(ordem, "rolagemDaOrdem")
                tryVerify(() => pagina && pagina.height > 0)
                const pe = findChild(ordem, "peDaOs")
                tryVerify(() => !!pe && pe.visible)
                // O Desconto é liso e fica na borda externa também na grade de duas colunas.
                const grupo = findChild(pe, "cartaoDosTotaisDaOs")
                const carta = procurar(grupo, i => i instanceof Faixa && !i.emDestaque)
                verify(!!carta)
                waitForRendering(pagina)
                pagina.contentY = Math.max(0, pagina.contentHeight - pagina.height)
                wait(100)
                medirBordaExterna(carta, Tema.fundo, "Nova OS")
            } finally {
                tela.source = ""
                tela.z = -1
                Tema.largura = larguraAnterior
                Tema.altura = alturaAnterior
            }
        }

        function test_sombraOutrosRodapes_data() {
            const casos = []
            for (const d of test_cores_data())
                for (const nome of ["peDaVenda", "peDaVendaEstreita", "barraNovas", "barraEscolhas"])
                    casos.push({tag:d.tag+"_"+nome, modo:d.tag, nome:nome})
            return casos
        }
        function test_sombraOutrosRodapes(d) {
            const larguraAnterior = Tema.largura
            const venda = d.nome.startsWith("peDaVenda")
            Tema.tema = d.modo
            Tema.largura = d.nome === "peDaVendaEstreita" ? 620 : 1200
            tela.z = 15
            Api.xmlVazio = true
            try {
                const item = abrir(venda ? "TelaVender" : "TelaPendenciasXml")
                if (!venda) {
                    tryCompare(item, "estado", "vazio")
                    item.tri = {porFornecedor:{},porMotivo:{codigo_original:1},itens:[{destino:"escolha",motivo:"codigo_original",pendenciaId:"1",candidatos:[]}],
                                contagem:{certezas:0,novas:0,escolhas:1,gerente:0}}
                    item.pagina = d.nome === "barraNovas" ? "novas" : "escolhas"
                    item.estado = "pronto"
                }
                wait(100)
                // Na janela baixa, o pé da venda é o cartão do total, que fica preso embaixo do que rola.
                const preso = d.nome === "peDaVenda" ? findChild(item,"peDaVendaPreso") : null
                const nome = preso && preso.visible ? "peDaVendaPreso" : d.nome
                const pe = findChild(item,nome)
                verify(!!pe && pe.visible,"C019_RODAPE " + d.nome)
                const carta = findChild(pe,nome+"Cartao") || pe
                medirBordaExterna(carta,Tema.fundo,d.nome)
            } finally {
                Api.xmlVazio = false
                tela.source = ""
                tela.z = -1
                Tema.largura = larguraAnterior
            }
        }

        function test_sombraDosSeletores_data() {
            const casos = []
            for (const d of test_cores_data())
                for (const tipo of ["opcao", "unidade", "substituta"])
                    casos.push({tag:d.tag + "_" + tipo, modo:d.tag, tipo:tipo})
            return casos
        }
        function test_sombraDosSeletores(d) {
            Tema.tema = d.modo
            const popupUnidade = d.tipo !== "opcao"
            const janela = tela.Window.window.contentItem
            let popup = opcoes
            let botao
            let pressionado = false
            try {
                if (popupUnidade) {
                    unidades.lista = ["UN","KG","CX"].map(s => ({sigla:s,descricao:s,linha:1,fracionada:false}))
                    unidades.atual = "UN"
                    unidades.open()
                    tryCompare(unidades, "opened", true)
                    popup = unidades
                    if (d.tipo === "substituta") {
                        popup = findChild(unidades, "apagarUnidade")
                        popup.abrirCom("CX", 1)
                        popup.substituta = "UN"
                    }
                } else {
                    opcoes.abrir(["SP","RJ"], 0)
                }
                tryCompare(popup, "opened", true)
                const conteudo = popup.contentItem
                const normal = {opcao:"opcao_1", unidade:"unidade_KG", substituta:"substituta_KG"}
                const atual = {opcao:"opcao_0", unidade:"unidade_UN", substituta:"substituta_UN"}
                botao = findChild(conteudo, normal[d.tipo])
                const selecionado = findChild(conteudo, atual[d.tipo])
                verify(!!botao && !!selecionado && selecionado.ativa)
                if (d.tipo === "unidade")
                    verify(botao.height >= botao.implicitContentHeight + botao.topPadding + botao.bottomPadding)
                conteudo.forceActiveFocus()
                mouseMove(janela, 2, 2)
                tryCompare(botao, "hovered", false)
                wait(60)
                mouseMove(botao, botao.width / 2, botao.height / 2)
                tryCompare(botao, "hovered", true)
                wait(60)
                medirBordaExterna(botao.background, popup.cor, d.tipo + " hover")
                mouseMove(janela, 2, 2)
                tryCompare(botao, "hovered", false)
                wait(60)
                medirBordaExterna(botao.background, popup.cor, d.tipo + " repouso")
                medirBordaExterna(selecionado.background, popup.cor, d.tipo + " selecionado")
                mouseMove(botao, botao.width / 2, botao.height / 2)
                mousePress(botao, botao.width / 2, botao.height / 2)
                pressionado = true
                tryCompare(botao, "down", true)
                wait(60)
                medirBordaExterna(botao.background, popup.cor, d.tipo + " pressionado")
            } finally {
                if (pressionado)
                    mouseRelease(janela, 2, 2)
                popup.close()
                if (popupUnidade)
                    unidades.close()
                mouseMove(janela, 2, 2)
                wait(140)
            }
        }

        function test_semBorda_data() { return test_cores_data() }
        function test_semBorda(d) {
            Tema.tema = d.tag
            const falhas = []
            for (const nome of ["Faixa", "CartaoNumero", "PilulaInicio019", "CartaoNotificacao", "PainelCheques"]) {
                // Na pílula do Início o anel de foco fica por fora (test_foco confere os dois).
                const pilula = nome === "PilulaInicio019", c = pilula ? abrir(nome).superficie : abrir(nome)
                if (c.border.width !== 0 || c.gradient || c.color.a !== 1
                        || Qt.colorEqual(c.color, Tema.azul) || Qt.colorEqual(c.color, Tema.verde)
                        || !pilula && c.focoDoCartao === undefined)
                    falhas.push(nome)
                tela.source = ""
            }
            const b = abrir("BotaoCartao")
            for (const principal of [true, false]) {
                b.principal = principal
                if (b.background.border.width !== 0 || tabela.contraste(b.corTexto, b.background.color) < 4.5)
                    falhas.push("BotaoCartao " + principal)
            }
            if (seta.background.border.width !== 0)
                falhas.push("Seta")
            verify(!falhas.length, "C019_GUARDA " + d.tag + " " + falhas.join(", "))
        }

        function test_rotulos_data() { return test_cores_data() }
        function test_rotulos(d) {
            Tema.tema = d.tag
            for (const base of [Tema.cartao, Tema.rosa, Tema.azul, Tema.cartaoDestaque || Tema.amarelo]) {
                rotulos.color = base
                for (const nome of ["Estado", "Observações", "Mecânico"]) {
                    const r = textoEm(rotulos, s => s === nome)
                    const c = tabela.contraste(r.color,base)
                    verify(Qt.colorEqual(r.parent.superficie,base) && c >= 4.5, "C019_ROTULO " + nome + " " + c)
                }
            }
        }

        function test_compra_data() { return test_cores_data() }
        function test_compra(d) {
            Tema.tema = d.tag
            amostraCompra.visible = true
            try {
                for (const [n,acao] of [[1,""],[2,"ligar"],[3,"ligar"],[4,"ignorar"]]) {
                    amostraCompra.item = itemCompra(n,acao)
                    wait(35)
                    const caixa = procurar(amostraCompra, p => p instanceof Faixa && p.dentroDeLinha && p.implicitHeight > 30 && p.radius === Tema.raioCartao)
                    verify(!!caixa && caixa.visible, "decisão")
                    const filho = procurar(caixa, p => p !== caixa && p.implicitHeight > 30 && p.radius === Tema.raioCampo && p.color !== undefined
                                          && p.width > caixa.width * 0.6)
                    const foto = grabImage(amostraCompra)
                    function medirPar(p, q) {
                        const pt = p.mapToItem(amostraCompra,6,14)
                        const filho = foto.pixel(Math.round(pt.x),Math.round(pt.y))
                        const pai = foto.pixel(Math.round(pt.x)-16,Math.round(pt.y))
                        const r = tabela.contraste(filho,pai)
                        console.log("COMPRA",d.tag,n,filho,pai,r.toFixed(4))
                        verify(p.focoDoCartao !== undefined && Qt.colorEqual(p.color,filho)
                               && Qt.colorEqual(q === amostraCompra ? q.corDoFundo : q.color,pai) && r >= 1.2, "C019_COMPRA " + n + " " + r)
                    }
                    medirPar(caixa,amostraCompra)
                    if (acao === "ligar") {
                        verify(!!filho && filho.visible,"preço")
                        medirPar(filho,caixa)
                    }
                }
            } finally {
                amostraCompra.visible = false
            }
        }

        function test_fiscal_data() { return test_cores_data() }
        function test_fiscal(d) {
            Tema.tema = d.tag
            // TEL-30. Só nesta bancada o Fiscal abre avulso para medir as cores.
            // A entrada da loja é conferida em qml_024_configuracoes.py.
            const fiscal = abrir("TelaFiscal")
            compare(fiscal.embutida, false)
            fiscal.ufs = ["SP"]
            fiscal.preencher(dadosFiscais())
            wait(40)
            for (const inicio of ["01","02"]) {
                const reg = procurar(fiscal, i => i.modelData && i.modelData.cestInicio === inicio && i.color !== undefined)
                verify(!!reg && reg.visible, "regra " + inicio)
                let p = reg.parent
                while (p && p.titulo !== "Regras de substituição tributária")
                    p = p.parent
                verify(p && reg.focoDoCartao !== undefined && !reg.border.width && tabela.contraste(reg.color,p.color) >= 1.2
                       && Qt.colorEqual(reg.color,Tema.cartaoDestaque), "C019_FISCAL " + inicio)
            }
        }
        function focoCampo(alvo, fundo, nome) {
            wait(30)
            verify(fundo.border.width === 1 && !alvo.activeFocus, "C019_CAMPO " + nome)
            const janela = tela.Window.window.contentItem
            const sem = grabImage(janela)
            alvo.forceActiveFocus(Qt.TabFocusReason)
            wait(40)
            const com = grabImage(janela)
            verify(alvo.activeFocus && fundo.border.width === 2, "C019_CAMPO " + nome)
            let minimo = 100
            // A segunda fileira de pixels pertence só à borda com foco.
            for (let i=20; i<60; i++) {
                const p = fundo.mapToItem(janela,i,1)
                const x = Math.round(p.x), y = Math.round(p.y)
                minimo = Math.min(minimo,tabela.contraste(sem.pixel(x,y),com.pixel(x,y)))
            }
            console.log("CAMPO", Tema.tema, nome, minimo.toFixed(3))
            verify(minimo >= 3,"C019_CAMPO " + nome + " " + minimo)
        }
        function test_campos_data() { return test_cores_data() }
        function test_campos(d) {
            Tema.tema = d.tag
            rotulos.visible = true
            rotulos.color = Tema.cartao
            try {
                amostra.forceActiveFocus()
                const obs = procurar(anotacao, i => i.placeholderText !== undefined && i.background !== undefined)
                focoCampo(estadoTeste.combo,estadoTeste.combo.background,"Estado")
                focoCampo(obs,obs.background,"Observações")
                focoCampo(mecanicoTeste.combo,mecanicoTeste.combo.background,"Mecânico")
            } finally {
                rotulos.visible = false
            }
        }
        function test_sefaz_data() { return test_cores_data() }
        function test_sefaz(d) {
            Tema.tema = d.tag
            const notas = abrir("SecaoNotasFiscais")
            notas.abrir("1")
            try {
                wait(120)
                const campo = procurar(tela.Window.window.contentItem, i => i.readOnly && i.text === "100 - Uso autorizado")
                verify(!!campo && campo.visible, "mensagem")
                verify(campo.parent.border.width === 1 && Qt.colorEqual(campo.parent.border.color,Tema.bordaCampo),
                       "C019_SEFAZ " + d.tag)
                focoCampo(campo,campo.parent,"SEFAZ")
            } finally {
                tela.source = ""
            }
        }
        function test_foco_data() {
            const casos = []
            for (const d of test_cores_data())
                for (const nome of ["Seta","Opcao","Unidade","Substituta","LinhaCarrinho","LinhaCompra",
                                    "SecaoCheques","SecaoEncomendas","Vales","Feitas","PilulaInicio019","TelaEntrar",
                                    "TelaPendenciasXml","BotaoCartao"]) {
                    casos.push({tag:d.tag+"_"+nome, modo:d.tag, nome:nome})
                }
            return casos
        }
        function test_foco(d) {
            Tema.tema = d.modo
            const nome = d.nome
            const pedido = {id:"1", numero:1, situacao:"carteira", diasPara:2, nome:"Ana", cliente:"Ana",
                            cancelada:false, como:"Dinheiro", bomPara:"Hoje", nomeSituacao:"Aberta", nomePagamento:"Pago", temWhatsapp:false,
                            saldo:"1,00", valor:"1,00", descricao:"Filtro", caixa:"Loja", quantidade:1, unidade:"UN", quando:"19/12/2026 10:00"}
            let alvo, caixa, popup
            let lado = false
            const janela = tela.Window.window.contentItem
            tela.source = ""
            tela.z = 15
            Api.xmlVazio = true
            try {
                if (nome === "Seta") {
                    superficie.color = Tema.pergaminho
                    alvo = seta
                } else if (["Unidade","Substituta","Opcao"].includes(nome)) {
                    if (nome === "Opcao") {
                        popup = opcoes
                        popup.abrir(["SP","RJ"],0)
                    } else {
                        unidades.lista = ["UN","KG","CX"].map(s => ({sigla:s,descricao:s,linha:1,fracionada:false}))
                        popup = unidades
                        if (nome === "Substituta") {
                            unidades.open()
                            tryCompare(unidades,"opened",true)
                            popup = findChild(unidades,"apagarUnidade")
                            popup.abrirCom("CX",1)
                        } else {
                            popup.open()
                        }
                    }
                    tryCompare(popup,"opened",true)
                    alvo = findChild(popup.contentItem, nome === "Opcao" ? "opcao_1" :
                                     nome === "Unidade" ? "unidade_KG" : "substituta_KG")
                } else if (nome === "LinhaCarrinho" || nome === "LinhaCompra") {
                    listaDeFoco.carrinho = nome === "LinhaCarrinho"
                    listaDeFoco.pedido = pedido
                    listaDeFoco.model = 1
                    tryVerify(() => !!listaDeFoco.itemAtIndex(0))
                    alvo = listaDeFoco.itemAtIndex(0)
                    lado = true
                } else {
                    const x = abrir(["Vales","Feitas"].includes(nome) ? "TelaTrocas" : nome)
                    if (nome === "SecaoCheques" || nome === "SecaoEncomendas") {
                        x.painel = { cheques:[pedido], encomendas:[pedido], emCarteira:"0", bonsAteHoje:"0", proximos30Dias:"0", devolvidos:"0", aPedir:0, pedidas:0, chegaram:0 }
                        alvo = linhaDaLista(x,nome === "SecaoCheques" ? "listaDeCheques" : "listaDoEstoque",0)
                        lado = true
                    } else if (nome === "Vales" || nome === "Feitas") {
                        x.secao = nome.toLowerCase()
                        x.buscou = true
                        x[x.secao] = [pedido]
                        alvo = linhaDaLista(x,nome === "Vales" ? "listaDeVales" : "listaDeTrocasFeitas",0)
                        lado = true
                    } else if (nome === "TelaPendenciasXml") {
                        tryCompare(x,"estado","vazio")
                        wait(30)
                        x.tri = {porFornecedor:{},porMotivo:{codigo_original:1},itens:[{destino:"escolha",motivo:"codigo_original",pendenciaId:"1",candidatos:[]}],
                                 contagem:{certezas:0,novas:0,escolhas:1,gerente:0}}
                        x.pagina = "escolhas"
                        x.estado = "pronto"
                        wait(40)

                        tryVerify(() => !!findChild(x,"opcao1"),1500)
                        arrumada(x)
                        alvo = findChild(x,"opcao1")
                        for (let p = alvo.parent; p; p = p.parent)
                            if (p.contentY !== undefined) {
                                p.contentY = Math.min(p.contentHeight-p.height, alvo.mapToItem(p.contentItem,0,alvo.height).y - p.height + 10)
                                break
                            }
                    } else if (nome === "BotaoCartao") {
                        x.width = 180
                        x.height = 50
                        alvo = x
                    } else if (nome === "PilulaInicio019") {
                        x.item = {id:"pecas", titulo:"Peças", disponivel:true}
                        x.width = 210
                        x.height = x.implicitHeight
                        wait(40)
                        caixa = x.superficie
                        alvo = x
                    } else {
                        x.usuarios = [pedido, Object.assign({},pedido,{id:"2"})]
                        wait(40)
                        caixa = procurar(x,p => p.marcado !== undefined)
                        alvo = procurar(caixa,p => p.activeFocusOnTab && p.parent === caixa && p.width === caixa.width)
                    }
                }
                verify(!!alvo && alvo.visible && alvo.enabled, "alvo " + nome)
                caixa = caixa || alvo.background || alvo
                const anel = nome === "Seta" || nome === "BotaoCartao"
                // O anel da seta e o do botão também ficam por fora (024, T064 e T069): por dentro, na cor cheia, sumiria.
                const porFora = nome === "PilulaInicio019" || anel
                if (popup) popup.contentItem.forceActiveFocus()
                else amostra.forceActiveFocus()
                wait(45)
                verify(!alvo.activeFocus, "repouso")
                const lista = lado ? alvo.ListView.view : null
                const trave = lado ? findChild(lista, "traveDaLista") : null
                if (lado) {
                    lista.currentIndex = -1
                    tryVerify(() => trave && !trave.visible)
                }
                const sem = grabImage(janela)
                const repouso = lado ? 0 : caixa.border.width
                if (nome === "Opcao") {
                    findChild(popup.contentItem,"opcao_0").forceActiveFocus(Qt.TabFocusReason)
                    keyClick(Qt.Key_Right)
                } else alvo.forceActiveFocus(Qt.TabFocusReason)
                wait(45)
                verify(alvo.activeFocus,"teclado")
                if (lado) {
                    tryVerify(() => trave.visible && trave.linha === alvo && trave.y === alvo.y)
                    compare(trave.height, alvo.height)
                    compare(trave.width, Tema.medida.trave)
                    verify(trave.width >= 2 && Qt.colorEqual(trave.color,Tema.acao))
                    caixa = alvo
                }
                const com = grabImage(janela)
                const largura = Math.round(caixa.width)
                const altura = Math.round(caixa.height)
                const n = lado ? altura : largura
                const inicio = Math.round(n * (anel ? 0.44 : 0.30))
                let minimo = 100
                for (let i=inicio; i < n-inicio; ++i) {
                    const pt = caixa.mapToItem(janela,lado ? 1 : i, lado ? i : altura+(porFora ? 1 : -4))
                    const x = Math.floor(pt.x), y = Math.floor(pt.y)
                    verify(x>=0 && y>=0 && x<sem.width && y<sem.height, nome+" "+x+","+y)
                    minimo = Math.min(minimo,tabela.contraste(sem.pixel(x,y),com.pixel(x,y)))
                }
                console.log("FOCO",d.tag,largura,altura,minimo.toFixed(3))
                verify(n-2*inicio >= 4 && minimo >= 3 && (lado || (repouso === 0 && caixa.border.width === 0)),
                       "C019_FOCO " + d.tag + " " + minimo)
                if (anel) {
                    const volta = findChild(caixa, nome === "Seta" ? "anelDaSeta" : "anelDoBotao")
                    verify(volta && volta.visible && volta.border.width === 2, "C019_ANEL " + d.tag)
                }
            } finally {
                Api.xmlVazio = false
                if (popup) popup.close()
                unidades.close()
                if (listaDeFoco.visible) amostra.forceActiveFocus()
                listaDeFoco.model = 0
                tela.z = -1
                tela.source = ""
            }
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
                verify(texto.visible)
                resultados.push(sobreDoItem(texto.parent))
                verificarTexto(texto, "T019_CAIXA")
            }
            verify(!Qt.colorEqual(resultados[0], resultados[1]), "T019_CAIXA fundos alternados")
        }
        function test_receber_data() { return test_cores_data() }
        function test_receber(d) {
            Tema.tema = d.tag
            tela.source = "rustinho/TelaReceber.qml"
            compare(tela.status, Loader.Ready)
            tela.item.clienteId = "cliente-prova"
            tela.item.conta = { nome: "Cliente T019", telefone: "1234", documento: "", parcelas: [],
                               recebimentos: [], situacao: { limite: 0, vencido: "0,00", emAberto: "1,00" } }
            const nome = procurar(tela.item, i => i.visible && i.text === "Cliente T019" && i instanceof Titulo)
            verify(!!nome, "nome na conta")
            const nota = textoEm(nome.parent, t => t.startsWith("1234"))
            verify(nota.visible, "telefone na conta")
            verificarTexto(nome, "T019_RECEBER")
            verificarTexto(nota, "T019_RECEBER_NOTA")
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
                // O cargo passou do selo à segunda linha, sobre o fundo da própria linha.
                const rotulo = textoEm(linha, t => t === "Gerente ·")
                const opaco = linha.corDoFundo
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
        function test_inicio_data(alvos) {
            let casos = []
            for (const celular of modosCelular)
                for (const toque of [false, true])
                    // Os avisos do Início são pílulas do abismo, fora da área que rola (qml_023_inicio).
                    for (const alvo of alvos || ["cartao", "guia"])
                        casos.push({tag: alvo + (celular ? "Cel" : "Pc") + (toque ? "T" : "M"), celular, toque, alvo})
            return casos
        }
        function test_inicio(d) {
            Tema.simularCelular = d.celular
            Tema.largura = d.celular ? 360 : 1280
            k2.y = 0
            k2.source = "rustinho/TelaInicio.qml"
            compare(k2.status, Loader.Ready)
            const t = k2.item
            const l = procurar(t, i => i instanceof Flickable && i.clip && i.ScrollBar.vertical)
            verify(l !== null)
            const funcoes = []
            for (let i = 0; i < 48; ++i)
                funcoes.push({id: "f" + i, titulo: "Teste", disponivel: true, icone: "caixa"})
            t.menu = {todos: funcoes}
            wait(300)
            const card = d.alvo === "cartao"
            const guia = d.alvo === "guia"
            let alvo
            if (guia) {
                guiaK2.topo = l.mapToItem(guiaK2, 0, 0).y + 20
                guiaK2.estado = "pendente"
                wait(100)
                alvo = procurar(l.Overlay.overlay, i => i instanceof Notificacao)
            } else {
                alvo = procurar(l, i => i instanceof PilulaInicio019)
            }
            verify(alvo && alvo.visible)
            let cliques = 0
            if (card) {
                alvo.abrirPedido.connect(() => ++cliques)
                alvo.fixarPedido.connect(() => ++cliques)
            } else {
                alvo.abrir.connect(() => ++cliques)
                alvo.minimizar.connect(() => ++cliques)
                alvo.esconder.connect(() => ++cliques)
            }
            const p = alvo.mapToItem(l, card ? alvo.width / 2 : 12, alvo.height / 2)
            verify(l.contains(p) && l.contentHeight - l.height > 200 && l.interactive)
            compare(l.contentY, 0)
            let mudou = 0
            l.contentYChanged.connect(() => ++mudou)
            const m = arrastar(l, l, p.x, p.y, d.toque, [40, 80, 120, 160])
            console.log("INICIO", d.tag, l.contentY, m, mudou, cliques)
            compare(l.contentY, card ? 160 : 0, "MIN5F_INICIO " + d.tag)
            if (!card)
                compare(mudou, 0)
            compare(cliques, 0)
            verify(l.interactive)
        }

        function test_aninhado_data() {
            return test_inicio_data(["faixa", "acao", "mini"])
        }
        function test_aninhado(d) {
            Tema.simularCelular = d.celular
            Tema.largura = d.celular ? 360 : 1280
            k2.y = 300
            k2.sourceComponent = aninhado
            const fora = k2.item
            const l = findChild(fora, "dentro")
            const n = findChild(l, "aviso")
            n.aviso = {titulo: "Teste", acao: "Ir", minimizado: d.alvo === "mini"}
            wait(250)
            const b = procurar(n, i => i.visible && i.text === "Ir" && i.clicked !== undefined)
            const p = d.alvo === "acao" ? b.mapToItem(l, b.width / 2, b.height / 2) : Qt.point(12, 34)
            let mudou = 0
            let cliques = 0
            fora.contentYChanged.connect(() => ++mudou)
            l.contentYChanged.connect(() => ++mudou)
            n.abrir.connect(() => ++cliques)
            n.minimizar.connect(() => ++cliques)
            for (const passos of [[40, 80, 120, 160], [250]]) {
                arrastar(l, l, p.x, p.y, d.toque, passos)
                compare(mudou, 0)
                compare(cliques, 0)
                verify(fora.interactive && l.interactive)
            }
            arrastar(l, l, p.x, p.y, d.toque, [])
            compare(cliques, 1)
        }

        function test_listas_data() {
            const casos = []
            for (const lista of @LISTAS@)
                for (const celular of modosCelular)
                    for (const toque of [false, true])
                        casos.push({tag: lista.nome + (celular ? "Cel" : "Pc") + (toque ? "T" : "M"),
                                    lista, celular, toque})
            return casos
        }
        function test_listas(d) {
            Tema.simularCelular = d.celular
            Tema.largura = d.celular ? 360 : 1280
            k2.y = 300
            k2.sourceComponent = suporte
            const b = Qt.createQmlObject(d.lista.fonte, k2.item, d.tag + ".qml")
            const l = b instanceof Flickable ? b : b.contentItem
            wait(20)
            verify(l.visible && l.contentHeight - l.height >= 500)
            compare(l.synchronousDrag, true)
            let topo = 0
            if (d.lista.nome === "EscolherOpcao1" || d.lista.nome === "EscolherUnidade1") {
                const altura = l.height
                compare(l.clip, true)
                topo = l.contentHeight - l.alturaSemTopo
                compare(topo, Tema.sombraEscolha.desfoque - Tema.sombraEscolha.desce)
                l.height = l.alturaSemTopo
                compare(l.clip, false)
                compare(l.contentHeight, l.height)
                l.height = altura
                compare(l.clip, true)
            }
            terminarCriacao(l)
            for (const o of ["linha", "cartao", "vao", "salto"]) {
                l.contentY = 0
                wait(5)
                const x = l.width * (o === "cartao" || o === "salto" ? 0.75 : 0.25)
                const y = topo + (o === "vao" ? 84 + Math.floor(d.lista.espaco / 2) : 35)
                const seq = d.toque ? touchEvent(l) : null
                const passos = o === "cartao" ? [40, 80, 120, 160] : [250]
                if (seq) {
                    seq.press(0, l, x, y).commit()
                    for (const dy of passos) {
                        seq.move(0, l, x, y - dy).commit()
                        wait(10)
                    }
                    wait(130)
                    seq.release(0, l, x, y - passos[passos.length - 1]).commit()
                } else {
                    mousePress(l, x, y, Qt.LeftButton, Qt.NoModifier, 1)
                    for (const dy of passos)
                        mouseMove(l, x, y - dy, 10, Qt.LeftButton)
                    mouseRelease(l, x, y - passos[passos.length - 1], Qt.LeftButton, Qt.NoModifier, 130)
                }
                wait(5)
                tryCompare(l, "moving", false)
                compare(l.contentY, o === "cartao" ? 160 : 250, "MIN5F_LISTA " + d.tag + " " + o)
                compare(b.cliques, 0)
            }
            terminarCriacao(l)
        }

        function test_k2_data() {
            const casos = []
            for (const celular of modosCelular)
                for (const toque of [false, true])
                    for (const primeiro of [1, 4, 6, 8])
                        for (const trava of [false, true]) {
                            const tag = (celular ? "cel" : "pc") + (toque ? "T" : "M") + primeiro + (trava ? "t" : "")
                            casos.push({tag, celular, toque, primeiro, trava})
                        }
            return casos
        }
        function abrirLista(d = {celular: false, trava: false}) {
            Tema.simularCelular = d.celular
            Tema.largura = d.celular ? 360 : 1280
            Api.pediu = false
            janelaK2.trava = d.trava
            k2.source = "rustinho/SecaoEncomendas.qml"
            compare(k2.status, Loader.Ready)
            const s = k2.item
            const l = findChild(s, "listaDoEstoque")
            tryCompare(l, "count", 16)
            // Só na bancada. A troca do modelo pode cancelar a incubação
            // de linhas fora da tela. Aguarde as linhas que já foram pedidas
            // antes de redimensionar e não antecipe outras durante a troca.
            terminarCriacao(l)
            l.cacheBuffer = 0
            l.forceLayout()
            tryVerify(() => l.itemAtIndex(0) !== null)
            wait(80)
            k2.y = (d.celular ? 342 : 358) - l.y
            wait(60)
            if (d.celular) {
                l.contentY = -36
                wait(60)
            }
            compare(l.itemAtIndex(0).e.id, "B")
            return l
        }

        function arrastar(l, alvo, x, y, toque, passos, horizontal = false, pressionou = null) {
            const seq = toque ? touchEvent(alvo) : null
            const inicio = l.contentY
            const medidas = []
            if (seq)
                seq.press(0, alvo, x, y).commit()
            else
                mousePress(alvo, x, y, Qt.LeftButton)
            if (pressionou)
                pressionou()
            let a = x
            let b = y
            for (const d of passos) {
                a = horizontal ? x - d : x
                b = horizontal ? y : y - d
                if (seq) {
                    wait(20)
                    seq.move(0, alvo, a, b).commit()
                } else {
                    mouseMove(alvo, a, b, 20, Qt.LeftButton)
                }
                if (seq) {
                    wait(20)
                    quadro(alvo)
                }
                medidas.push(l.contentY - inicio)
            }
            if (seq) {
                wait(160)
                seq.release(0, alvo, a, b).commit()
            } else {
                mouseRelease(alvo, a, b, Qt.LeftButton, Qt.NoModifier, 160)
            }
            wait(100)
            tryCompare(l, "moving", false)
            const distancia = l.contentY - inicio
            wait(100)
            compare(l.contentY - inicio, distancia)
            return medidas
        }

        function sobrepor(l, nome, x, y) {
            const c = Qt.createComponent("rustinho/" + nome + ".qml")
            compare(c.status, Component.Ready)
            const p = l.mapToItem(k2.item, x - 140, y - 30)
            const alvo = createTemporaryObject(c, k2.item, {x: p.x, y: p.y, width: 280, height: 60, z: 5})
            verify(alvo !== null)
            if (nome === "LinhaContaPagar")
                alvo.item = {descricao: "Conta de prova", situacao: "paga", vencimento: "", parcela: "1/1", valor: "1,00", saldo: "0,00", pago: "1,00"}
            if (nome === "Notificacao")
                alvo.aviso = {titulo: "Aviso de prova"}
            wait(100)
            verify(alvo.visible && alvo.contains(Qt.point(140, 30)))
            return alvo
        }

        function test_barra_data() {
            const casos = []
            for (const toque of [false, true])
                for (const duplo of [false, true])
                    for (const dy of [-80, 80])
                        casos.push({tag: (dy < 0 ? "subir" : "descer") + (duplo ? "Duplo" : "Real")
                                         + (toque ? "T" : "M"), toque, duplo, dy})
            return casos
        }
        function test_barra(d) {
            const l = abrirLista()
            const b = l.ScrollBar.vertical
            compare(l.contentY, 0)
            verify(b.visible && b.interactive && b.size < 1)
            // Teste também a entrega simultânea, sem substituir a barra real.
            if (d.duplo)
                l.contentItem.z = b.z + 1
            const x = Math.floor(b.width / 2)
            const y = Math.floor(b.topPadding + b.availableHeight * b.visualSize / 2)
            verify(y < b.topPadding + b.availableHeight * b.visualSize)
            mouseMove(b, x, y)
            wait(100)
            assentada(l)
            const seq = d.toque ? touchEvent(b) : null
            if (seq)
                seq.press(0, b, x, y).commit()
            else
                mousePress(b, x, y, Qt.LeftButton)
            verify(b.pressed)
            if (seq)
                seq.move(0, b, x, y + d.dy).commit()
            else
                mouseMove(b, x, y + d.dy, 40, Qt.LeftButton)
            wait(60)
            quadro(l)
            verify(b.pressed)
            const antes = l.contentY
            const esperado = Math.max(0, d.dy * l.contentHeight / b.availableHeight)
            if (seq)
                seq.release(0, b, x, y + d.dy).commit()
            else
                mouseRelease(b, x, y + d.dy, Qt.LeftButton)
            verify(!b.pressed)
            wait(120)
            console.log("BARRA", d.tag, antes, l.contentY, esperado)
            if (d.dy < 0)
                compare(antes, 0)
            else
                verify(antes > 0 && Math.abs(antes - esperado) < 0.01)
            compare(l.contentY, antes, "MIN5F_BARRA " + d.tag)
        }

        function test_aviso_data() {
            const casos = []
            for (const toque of [false, true])
                for (const modo of ["vertical", "dispensar", "clique", "acao", "curto"])
                    casos.push({tag: modo + (toque ? "T" : "M"), modo, toque})
            return casos
        }
        function test_aviso(d) {
            const l = abrirLista()
            const linha = l.itemAtIndex(0)
            const aviso = sobrepor(l, "Notificacao", 180, 30)
            const sonda = Qt.createQmlObject('import QtQuick; PointHandler { property int n: 0; onActiveChanged: if (active) ++n }', linha)
            let escondeu = 0
            let minimizou = 0
            let rolou = 0
            aviso.esconder.connect(() => ++escondeu)
            aviso.minimizar.connect(() => ++minimizou)
            l.contentYChanged.connect(() => ++rolou)
            if (d.modo === "acao") {
                aviso.aviso = {titulo: "Teste", acao: "Abrir"}
                let abriu = 0
                aviso.abrir.connect(() => ++abriu)
                wait(220)
                const b = procurar(aviso, i => i.visible && i.text === "Abrir" && i.clicked !== undefined)
                verify(b !== null)
                arrastar(l, b, b.width / 2, b.height / 2, d.toque, [])
                compare(abriu, 1)
                compare(minimizou, 0)
                compare(l.contentY, 0)
                return
            }
            const passos = d.modo === "clique" ? [] : d.modo === "curto" ? [20] : [40, 80, 120, 160]
            const m = arrastar(l, l, 180, 30, d.toque, passos, d.modo === "dispensar")
            console.log("AVISO", d.tag, "pressoes", sonda.n, "fim", l.contentY, "passos", m)
            if (d.modo === "dispensar")
                tryCompare(aviso, "saindo", true)
            compare(escondeu, d.modo === "dispensar" ? 1 : 0, "MIN5_ARRASTO")
            compare(minimizou, d.modo === "clique" ? 1 : 0)
            compare(sonda.n, 0, "MIN5F_AVISO " + d.tag)
            compare(rolou, 0)
            compare(l.contentY, 0)
            compare(k2.item.linhaEscolhida, "")
        }

        function test_controles_data() {
            const casos = []
            for (const toque of [false, true])
                for (const nome of ["clique", "retorno", "botao", "Campo", "Seta", "LinhaContaPagar"])
                    casos.push({tag: nome + (toque ? "T" : "M"), toque, nome})
            return casos
        }
        function test_controles(d) {
            const l = abrirLista()
            compare(l.contentY, 0)
            const linha = l.itemAtIndex(0)
            const cartao = d.nome === "LinhaContaPagar"
            let p = Qt.point(180, 30)
            let abriu = 0
            if (d.nome === "botao") {
                const b = procurar(linha, i => i.text === "Já pedi" && i.tipo !== undefined)
                verify(b && b.visible)
                p = b.mapToItem(l, b.width / 2, b.height / 2)
            } else if (cartao || d.nome === "Campo" || d.nome === "Seta") {
                const alvo = sobrepor(l, d.nome, p.x, p.y)
                if (cartao)
                    alvo.abrir.connect(() => ++abriu)
            }
            const passos = d.nome === "clique" ? [] : d.nome === "retorno" ? [160] : [40, 80, 120, 160]
            const m = arrastar(l, l, p.x, p.y, d.toque, passos, false, () => {
                if (d.nome === "retorno") {
                    l.contentY = 40
                    compare(l.contentY, 40)
                    l.contentY = 0
                }
            })
            console.log("CONTROLE", d.tag, l.contentY, m)
            compare(l.contentY, cartao ? 160 : 0, "MIN5F_CONTROLE " + d.tag)
            if (!cartao)
                verify(m.every(y => y === 0))
            compare(abriu, 0)
            compare(Api.pediu, false)
            compare(k2.item.linhaEscolhida, d.nome === "clique" ? "B" : "")
        }

        function test_guia() {
            guiaK2.estado = "pendente"
            try {
                test_k2({tag: "guia", celular: false, trava: true, primeiro: 8})
            } finally {
                guiaK2.estado = ""
            }
        }
        function test_vao_data() { return test_k2_data() }
        function test_vao(d) { gestoK2(d, "vao") }
        function test_cartao_data() { return test_k2_data() }
        function test_cartao(d) { gestoK2(d, "cartao") }
        function test_k2(d) { gestoK2(d, "linha") }
        function gestoK2(d, origem) {
            const l = abrirLista(d)
            const botao = procurar(l.itemAtIndex(0), i => i.text === "Já pedi" && i.tipo !== undefined)
            verify(botao !== null && botao.visible)
            mouseClick(botao)
            wait(180)
            compare(l.itemAtIndex(0).e.id, "A")
            compare(janelaK2.descartandoCliqueNaLista, d.trava)
            compare(janelaK2.width, d.celular ? 360 : 1280)
            compare(janelaK2.height, d.celular ? 780 : 760)
            const x = origem === "cartao" ? 180 : d.celular ? 40 : 8
            const vao = origem === "vao"
            // A lista de produção é contínua. Simule também o vão entre dois cartões.
            if (vao && l.spacing === 0) {
                l.spacing = 6
                l.forceLayout()
                assentada(l)
            }
            const y = l.itemAtIndex(2).y - l.contentY + (vao ? -l.spacing / 2 : 25)
            const q = l.contentItem.mapFromItem(l, x, y)
            compare(l.indexAt(q.x, q.y), vao ? -1 : 2)
            if (vao)
                compare(l.indexAt(q.x, q.y - l.spacing), 1)
            let cliques = 0
            if (origem === "cartao") {
                const c = sobrepor(l, "LinhaContaPagar", x, y)
                c.abrir.connect(() => ++cliques)
                c.pagar.connect(() => ++cliques)
            }
            const escolhida = k2.item.linhaEscolhida
            const inicio = l.contentY
            const passos = []
            for (let i = d.primeiro; i <= 8; ++i)
                passos.push(Math.floor(250 * i / 8))
            const m = arrastar(l, l, x, y, d.toque, passos)
            const distancia = l.contentY - inicio
            console.log("K2_FINAL", origem, d.tag, distancia, "passos", m)
            compare(distancia, 250, "MIN5F_K2 " + origem + " " + d.tag)
            compare(cliques, 0)
            compare(k2.item.linhaEscolhida, escolhida)
        }

        function terminarCriacao(l) {
            // Nas cenas pequenas, espere antes de redimensionar ou descarregar.
            // O ListView pode continuar incubando itens fora do recorte.
            if (!(l instanceof ListView))
                return
            l.forceLayout()
            if (l.cacheBuffer === 0) {
                // Só há linhas no recorte. Dê ao Qt um ciclo para concluir o layout.
                wait(20)
                l.forceLayout()
                return
            }
            // No meio da lista o Qt pode manter o início fora do cache até reposicionar.
            l.positionViewAtBeginning()
            l.cacheBuffer = Math.ceil(l.contentHeight + l.height)
            l.forceLayout()
            tryVerify(() => {
                for (let i = 0; i < l.count; ++i)
                    if (!l.itemAtIndex(i))
                        return false
                return true
            })
        }
        function esperarListas(item) {
            if (!item || !item.visible)
                return
            if (item instanceof ListView && item.count > 0 && item.height > 0)
                terminarCriacao(item)
            for (const filho of item.children)
                esperarListas(filho)
        }
        function cleanup() {
            Api.falhaEtiquetas = ""
            janelaK2.trava = false
            janelaK2.rascunhosDaQueda = []
            esperarListas(tela.item)
            Tema.altura = 760
            guiaK2.estado = ""
            guiaK2.topo = 0
            if (k2.item) {
                esperarListas(k2.item)
                k2.sourceComponent = null
                k2.source = ""
                tela.Window.window.requestActivate()
                tryVerify(() => tela.Window.window.active)
            }
            Tema.simularCelular = false
            Tema.largura = 1280
            ServicosDaTela.desregistrar(janelaK2)
            janelaK2.estado = {}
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
            if (item instanceof LinhaBase)
                return composto(item.corDoFundo, base)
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
            const hist = { abertoEm: "2026-12-19T10:00:00", abertoPor: "Ana", fechadoEm: "2026-12-19T18:00:00" }
            caixa.estado = { aberto: false, caixa: "Caixa 1", historico: [hist, hist] }
            caixa.noHistorico = true
            tryVerify(() => botoes(caixa).filter(b => b.text === "Imprimir" && b.visible).length === 2)
            const itens = botoes(caixa).filter(b => b.text === "Imprimir" && b.visible)
            compare(itens.length, 2)
            for (const btn of itens)
                verificarTexto(btn, "Imprimir")
        }

        function test_pagamentos_data() { return test_cores_data() }
        function test_pagamentos(d) {
            Tema.tema = d.tag
            const receber = abrir("TelaReceber")
            const pago = { quando: "19/12/2026 10:00", valor: "1,00", numero: 1, forma: "Dinheiro",
                           estornavel: true, estornado: false, motivoEstorno: "Teste" }
            receber.clienteId = "teste"
            receber.conta = { nome: "Ana", telefone: "", documento: "", parcelas: [],
                              recebimentos: [pago, Object.assign({}, pago, {estornado: true})],
                              situacao: { limite: 0, vencido: "0,00", emAberto: "1,00" } }
            receber.verPagamentos(true)
            const l = findChild(receber, "listaDePagamentos")
            compare(l.count, 2)
            tryVerify(() => l.visible && l.itemAtIndex(1) !== null)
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
            contas.parte = "extrato"
            for (const texto of ["Conta da loja", "Dinheiro · Saldo inicial R$ " + Tema.valor("2")]) {
                const campo = procurar(contas, i => i.visible && i.text === texto && i.color !== undefined)
                verify(!!campo, texto)
                verificarTexto(campo, texto)
            }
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


        function test_xml1_data() { return test_cores_data() }
        function test_xml1(d) {
            Tema.tema = d.tag
            const p = tabela.modos[d.tag.replace("_", "-")]
            const chips = {chipFeito: p.pronto, chipNovas: p.acao, chipEscolhas: p.atencao}
            const barras = ["barraFeito", "barraNovas", "barraEscolhas", "trilho"]
            for (const k of Object.keys(chips).concat(barras)) {
                compare(Tema[k].a, 1)
                verify(Qt.colorEqual(Tema[k], p[k]))
                if (chips[k]) verify(tabela.contraste(chips[k], p[k]) >= 3, k)
            }
            for (const f of [Tema.fundo, Tema.cartao, Tema.faixa(false), Tema.faixa(true)]) {
                for (const c of [Tema.tintaNo(f), Tema.tintaSuaveNo(f), Tema.apagadoNo(f), Tema.azulEscuroNo(f)])
                    medir(c, f, "XML1")
            }
            for (const c of [p.pronto, p.atencao])
                medir(c, p.painel, "XML1")
            const xml = abrir("TelaPendenciasXml")
            tryCompare(xml, "estado", "falha")
            xml.totalInicial = 1
            xml.fichas = {d:{ativo:false}, j:{ativo:true}, a:{ativo:false,juntadaCom:"j"}}
            xml.tri = {itens:["d","j","a"].map(id=>({destino:"escolha",motivo:"peca_desativada",candidatos:[id]})),
                       contagem:{novas:0,certezas:0,escolhas:3,gerente:0},porFornecedor:{},porMotivo:{peca_desativada:3}}
            xml.estado = "pronto"
            const frase = findChild(xml, "fraseTriagem")
            verify(frase.font.italic && frase.font.family === Tema.serifa)
            const conta = findChild(xml, "barraResolvidas")
            verify(conta.font.bold && conta.font.capitalization === Font.MixedCase)
            verify(Qt.colorEqual(conta.color, Tema.tintaNo(Tema.fundo)))
            tryVerify(() => findChild(xml,"motivo1"),2000)
            const motivos = xml.motivos()
            compare(motivos.length,2)
            compare(motivos[0].n,2)
            compare(motivos[0].dica,"confira qual peça usar")
            compare(motivos[1].dica,"reativar ou escolher outra")
            for (let i=0;i<2;i++) {
                const linha = findChild(xml,"motivo"+i)
                compare(linha.opacity,1)
                compare(linha.corDoFundo.a,1)
                compare(linha.corDoFundo,i===1 ? Tema.zebra : Tema.cartao)
                for (const k of ["nomeMotivo","dicaMotivo","totalMotivo"]) {
                    const txt=findChild(linha,k+i)
                    compare(txt.opacity,1)
                    medir(txt.color,linha.corDoFundo,k)
                }
            }
            Tema.oculto=true
            compare(xml.nomeDoFornecedor("12.34"),"••.••")
            Tema.oculto=false
            compare(xml.nomeDoFornecedor("12.34"),"12.34")
            // T156: a figura fica só no Início (01 §5); aqui, só o papel de parede de todas as telas.
            verify(!findChild(xml,"orbeDoTopo"))
        }

        function test_xml1_inteiro_data() {
            const dados = []
            for (const modo of test_cores_data())
                for (const [w,h] of [[340,480],[1280,800],[360,780]])
                    dados.push({tag:modo.tag+"-"+w+"x"+h, modo:modo.tag,w,h})
            return dados
        }
        function test_xml1_inteiro(d) {
            const w = Tema.largura, h = Tema.altura, oculto = Tema.oculto, modo = Tema.tema
            try {
                Tema.tema = d.modo
                Tema.largura = tela.width = d.w
                Tema.altura = tela.height = d.h
                const xml = abrir("TelaPendenciasXml")
                tryCompare(xml,"estado","falha")
                const nomes = ["A","DISTRIBUIDORA DE AUTOPECAS EXEMPLO LTDA".padEnd(40,"X"),"W".repeat(80)]
                xml.nomesFornecedor = {"11":nomes[0],"22":nomes[1],"33":nomes[2]}
                xml.fornecedoresIniciais = {"11":3,"22":2,"33":1}
                xml.tri = {contagem:{novas:5,escolhas:1,gerente:0,certezas:0},
                           porFornecedor:{"11":{novas:3,escolhas:0,gerente:0},"22":{novas:2,escolhas:0,gerente:0},"33":{novas:1,escolhas:0,gerente:0}},
                           porMotivo:{fornecedor_ambiguo:1},
                           itens:[{destino:"escolha",pendenciaId:"p",motivo:"fornecedor_ambiguo",candidatos:["a"]}]}
                xml.totalInicial = 6
                xml.estado = "pronto"
                wait(100)
                arrumada(xml)
                compare(xml.width,d.w)
                compare(xml.height,d.h)
                const item = k => findChild(xml,k)
                const painel = item("porFornecedor")
                verify(painel.visible)
                let fim = 0, altura = 0, cortes = []
                for (let i=0;i<3;i++) {
                    const l = item("linhaFornecedor"+i), t = item("nomeFornecedor"+i)
                    const r = item("trilho"+i), n = item("totalFornecedor"+i)
                    verify(l.visible && t.visible && n.visible && r.visible)
                    compare(t.text,nomes[i])
                    compare(n.text,String(3-i))
                    // A linha inteira abre, e não um botão dentro dela.
                    compare(l.width,item("listaFornecedores").width)
                    compare(t.text.length,[1,40,80][i])
                    const p = t.mapToItem(l,0,0), a = r.mapToItem(l,0,0), b = n.mapToItem(l,0,0)
                    verify(p.x>=0 && p.x+t.width<=a.x && a.x+r.width<=b.x && b.x+n.width<=l.width)
                    verify(l.y>=fim && l.mapToItem(painel,0,0).y+l.height<=painel.height+1)
                    fim=l.y+l.height
                    if (!i) { altura=l.height; compare(t.lineCount,1); verify(!t.truncated) }
                    console.log("XML1_MEDIDA",d.tag,i,t.width,t.implicitWidth,t.lineCount,l.height,t.truncated)
                    if (t.truncated) cortes.push(i)
                }
                verify(!cortes.length,"XML1_RETICENCIAS")
                for (let i=0;i<3;i++) {
                    const l=item("linhaFornecedor"+i), t=item("nomeFornecedor"+i)
                    compare(t.elide,Text.ElideNone)
                    verify(t.width>0 && t.contentWidth<=t.width+1 && t.contentHeight<=t.height+1)
                    verify(t.mapToItem(l,0,0).y>=0 && t.height+16<=l.height)
                    if (t.implicitWidth>t.width+1) verify(t.lineCount>1 && l.height>altura)
                    compare(l.corDoFundo,l.linhaAtual ? Tema.selecao : i%2===1 ? Tema.zebra : Tema.cartao)
                    if (i) compare(l.y,item("linhaFornecedor"+(i-1)).y+item("linhaFornecedor"+(i-1)).height)
                }
                for (const k of ["porFornecedor","porMotivo"]) compare(item(k).border.width,0)
                verify(item("tituloFornecedor").visible && item("tituloMotivo").visible)
                verify(item("olho").visible && !item("textoDoOlho"))
                medirDados(painel,nomes)
                xml.filtroFornecedor="33"
                wait(70)
                arrumada(xml)
                const filtro=item("filtroFornecedorAtivo")
                compare(item("textoDoFiltro").text,"Só "+nomes[2])
                verify(filtro.visible && filtro.width<=d.w && item("textoDoFiltro").contentHeight<=filtro.height)
                const todosOsItens=item("botaoVerTodos")
                verify(todosOsItens.visible && todosOsItens.mapToItem(xml,todosOsItens.width,0).x<=d.w)
                medirDados(filtro,[nomes[2]])
                const desc="D".repeat(80), nome="P".repeat(80), chave="7".repeat(44)
                xml.fichas={a:{nome,codigo:"ABC",ativo:true}}
                xml.dic={p:{descricao:desc,fornecedorDocumento:"33",codigoFornecedor:"Z".repeat(40),chaveNfe:chave}}
                xml.infoNovas={p:{nomeProposto:nome,noXml:desc,codigoOriginal:"C".repeat(40)}}
                xml.ordemNovas=["p"]
                xml.novasPorFornecedor=xml.tri.porFornecedor
                xml.montarJanela(0)
                Tema.oculto=false
                function medirDados(alvo,esperados) {
                    let textos=[],caixas=[]
                    function visitar(t) {
                        if (!t.visible) return
                        if (t.text && t.contentWidth!==undefined && t.font!==undefined && t.wrapMode!==undefined) {
                            const p=t.mapToItem(xml,0,0)
                            const v=[p.x,p.y,p.x+t.width,p.y+t.height]
                            verify(!t.truncated && t.contentWidth<=t.width+1 && t.contentHeight<=t.height+1 &&
                                   v[0]>=-1 && v[2]<=d.w+1,"XML1_DADOS "+t.text+" "+v+" "+t.contentWidth+"x"+t.contentHeight)
                            for (const u of caixas)
                                verify(u[2]<=v[0]+1 || v[2]<=u[0]+1 || u[3]<=v[1]+1 || v[3]<=u[1]+1,"XML1_COLISAO "+t.text+" "+u+" "+v)
                            caixas.push(v)
                            textos.push(t.text)
                        }
                        for (const f of t.children) visitar(f)
                    }
                    visitar(alvo)
                    for (const s of esperados) verify(textos.some(t=>t.includes(s)),"XML1_AUSENTE "+s)
                }
                xml.pagina="escolhas"
                wait(100)
                medirDados(item("veioNoXml").parent,[desc,nome,nomes[2],chave])
                Tema.oculto=true
                verify(!item("chaveDaNota").text.includes(chave))
                xml.pagina="novas"
                wait(140)
                const lista=item("listaNovas")
                const seletor=item("seletorFiltrosNovas")
                if (seletor.visible) medirDados(seletor,[nomes[2]])
                verify(lista.height>=100)
                medirDados(lista.itemAtIndex(0),[nome,desc,nomes[2],"C".repeat(40)])
                const campoNome=item("nomeLinha0")
                verify(campoNome.background.border.width>0)
                verify(campoNome.contentHeight+campoNome.topPadding+campoNome.bottomPadding<=campoNome.height+1)
                xml.loteAberto="abc"
                xml.itensDoLote=[{descricao:desc,fornecedor:nomes[2],codigoFornecedor:"C",produtoNome:nome}]
                xml.pagina="lote"
                wait(80)
                medirDados(item("listaLotes").itemAtIndex(0),[desc,nomes[2],nome])
                xml.precoAberto=1
                xml.verPrecoAberto=true
                xml.listaPrecoAberto=[{codigo:"X",nome}]
                xml.pagina="fim"
                wait(80)
                medirDados(item("destravou"),[nome])
                // A peça nova que ficou sem preço (sem lucro sugerido, ou sem custo): a tela não promete preço pronto.
                for (const n of [1, 8]) {
                    xml.cadastradas=xml.precoAberto=n
                    const nota=item("novasSemPreco"), dito=nota ? nota.text : ""
                    verify(nota && nota.visible && dito.startsWith(n===1 ? "1 peça nova ainda não tem preço de revenda."
                                                                         : "8 peças novas ainda não têm preço de revenda."),
                           "XML5A_TEXTO "+dito)
                    compare(item("botaoPrecoAberto").text,"Ver as peças sem preço →")
                }
                xml.precoAberto=0
                verify(!item("novasSemPreco").visible && !item("botaoPrecoAberto").visible,"XML5A_SEM_NOVAS")
            } finally {
                tela.source=""
                Tema.oculto=oculto
                Tema.tema=modo
                Tema.largura=w
                Tema.altura=h
                tela.width=Qt.binding(()=>tela.parent.width)
                tela.height=Qt.binding(()=>tela.parent.height)
            }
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
                          entrada: true, estornado: false, estornavel: false, valor: "1,00", saldo: "12" }
            contas.extrato = { linhas: [mov, Object.assign({}, mov, {estornado: true, motivoEstorno: "Teste"})] }
            contas.parte = "extrato"
            const linha = linhaDaLista(contas, "listaDoExtrato", 1)
            assentada(linha.ListView.view)
            const valor = (linha.ListView.view.empilhar ? "+ R$ " : "+ ") + Tema.valor("1,00")
            for (const trecho of [valor, "19/12/2026", "Entrada", "Estornado · Teste"]) {
                const campo = procurar(linha, i => i.visible && i.text && i.text.includes(trecho) && i.color !== undefined)
                verify(!!campo, trecho)
                verificarTexto(campo, "T019_ESTORNADO " + trecho)
            }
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
            trocas.buscou = true
            const vale = { id: "1", numero: "1", cliente: "Ana", saldo: "1,00", valor: "1,00",
                           vendaNumero: "45", quando: "19/12/2026 10:00", caixa: "Caixa" }
            trocas.vales = [vale, Object.assign({}, vale, {id: "2", numero: "2"})]
            const a = linhaDaLista(trocas, "listaDeVales", 0)
            const b = linhaDaLista(trocas, "listaDeVales", 1)
            a.ListView.view.currentIndex = -1
            assentada(a.ListView.view)
            verify(!Qt.colorEqual(a.corDoFundo, b.corDoFundo), "T019_VALES")
            for (const linha of [a, b]) {
                const numero = (trocas.compacta ? "Vale " : "") + linha.v.numero
                for (const trecho of [numero, "Ana", "da venda 45", "19/12/2026", "R$ " + Tema.valor("1,00")]) {
                    const campo = procurar(linha, i => i.visible && i.text === trecho && i.color !== undefined)
                    verify(!!campo, trecho)
                    verificarTexto(campo, "T019_VALES " + trecho)
                }
            }
        }


        function test_inativo_data() { return test_cores_data() }
        function test_inativo(d) {
            Tema.tema = d.tag
            const linha = abrir("LinhaPessoa")
            Tema.largura = 340
            linha.width = 340
            linha.item = {nome: "Nome de pessoa muito comprido ".repeat(8), ativo: false}
            const estado = procurar(linha, i => i.text === "(inativo)")
            verify(estado !== null, "MIN5_INATIVO: estado separado do nome elidido")
            tryVerify(() => estado.visible && estado.width >= estado.implicitWidth)
            verify(estado.mapToItem(linha, estado.width, 0).x <= linha.width)
            for (const atual of [false, true]) {
                linha.atual = atual
                medir(estado.color, linha.color, "MIN5_INATIVO")
            }
            linha.item = {nome: linha.item.nome, ativo: true}
            tryVerify(() => !estado.visible)
        }

        function test_notificacao_data() { return test_cores_data() }
        function test_notificacao(d) {
            Tema.tema = d.tag
            const aviso = abrir("Notificacao")
            aviso.width = 460
            aviso.aviso = {titulo: "Título de prova", texto: "Corpo de prova"}
            const cartao = findChild(aviso, "cartaoNotificacao")
            verify(cartao !== null)
            cartao.x = -aviso.width * 0.45
            const titulo = textoEm(aviso, t => t === "Título de prova")
            const corpo = textoEm(aviso, t => t === "Corpo de prova")
            for (const fundo of [aviso.fixaFundoInicio, aviso.fixaFundoMeio, aviso.fixaFundoFim]) {
                const camada = Qt.rgba(fundo.r, fundo.g, fundo.b, cartao.opacity)
                const compostoFundo = composto(camada, Tema.fundo)
                for (const tinta of [titulo.color, corpo.color, aviso.fixaAtraso]) {
                    const camadaTinta = Qt.rgba(tinta.r, tinta.g, tinta.b, cartao.opacity)
                    medir(composto(camadaTinta, Tema.fundo), compostoFundo, "MIN5_ARRASTO")
                }
            }
            compare(cartao.opacity, 1, "MIN5_ARRASTO")
        }

        function test_pendencias_data() {
            const casos = []
            for (const d of test_cores_data())
                for (const p of ["novas", "lote"])
                    casos.push({tag: d.tag + "_" + p, modo: d.tag, pagina: p})
            return casos
        }
        function test_pendencias(d) {
            Tema.tema = d.modo
            const xml = abrir("TelaPendenciasXml")
            tryCompare(xml, "estado", "falha")
            xml.pagina = d.pagina
            xml.estado = "pronto"
            if (d.pagina === "novas") {
                xml.ordemNovas = ["a", "b"]
                xml.nomes = {a: "Peça A", b: "Peça B"}
                xml.montarJanela(0)
            } else {
                xml.lotes = [{id: "a", itens: 1}, {id: "b", itens: 2}]
            }
            const nome = d.pagina === "novas" ? "listaNovas" : "listaLotes"
            const a = linhaDaLista(xml, nome, 0)
            const b = linhaDaLista(xml, nome, 1)
            // A linha das Peças novas é a LinhaBase (024): quem a pinta é a tinta dela.
            const cor = linha => d.pagina === "novas" ? linha.corDoFundo : linha.color
            verify(!Qt.colorEqual(cor(a), cor(b)), "MIN5_ZEBRA " + nome)
            for (const linha of [a, b]) {
                compare(cor(linha).a, 1)
                const texto = d.pagina === "novas"
                    ? findChild(linha, "nomeLinha" + linha.posicao)
                    : findChild(linha, "lote" + linha.index)
                verify(texto !== null, nome)
                if (d.pagina === "novas")
                    medir(texto.color, texto.background.color, "MIN5_ZEBRA " + nome)
                else
                    verificarTexto(texto, "MIN5_ZEBRA " + nome)
            }
        }

        function test_abrir_lote_data() {
            const dados = []
            for (const tipo of ["novas", "escolhas"])
                for (const largura of [340, 800, 1280])
                    dados.push({tag:tipo + "-" + largura, tipo, largura})
            return dados
        }
        function test_abrir_lote(d) {
            const xml = montar({}, "TelaPendenciasXml")
            Tema.largura = d.largura
            tryCompare(janelaK2, "width", d.largura)
            tryCompare(xml, "estado", "falha")
            xml.pagina = "lote"
            xml.estado = "pronto"
            xml.lotes = [{id:"l1", tipo:d.tipo, estado:"feito", itens:2, usuario:"Teste", quando:"2026-01-02T12:00:00"}]
            const linha = linhaDaLista(xml, "listaLotes", 0)
            assentada(findChild(xml, "listaLotes"))
            const b = findChild(linha, "lote0")
            tryVerify(() => b && b.visible && b.width >= 42 && b.height >= 42, 1200,
                      "O lote precisa de área para o clique")
            compare(b.width, linha.width - 2 * Tema.margem)
            mouseClick(b)
            tryCompare(xml, "loteAberto", "l1", 1300)
            tryVerify(() => findChild(xml, "botaoDesfazerLote").visible)
        }

        function test_tab_cadastro_loja() {
            const inicio = montar({}, "TelaBoasVindas")
            const pagina = procurar(inicio, i => i instanceof Flickable)
            janelaK2.requestActivate()
            tryVerify(() => janelaK2.active)
            const campo = titulo => procurar(inicio, i => i.rotulo === titulo && !!i.entrada)
            campo("Nome da loja").entrada.forceActiveFocus(Qt.TabFocusReason)
            arrumada(inicio)
            tryVerify(() => campo("Nome da loja").entrada.activeFocus)
            for (const titulo of ["Nome deste computador", "Seu nome", "Senha", "Repita a senha"]) {
                const alvo = campo(titulo)
                verify(!!alvo, titulo)
                keyClick(Qt.Key_Tab)
                tryVerify(() => alvo.entrada.activeFocus, 900, titulo)
                arrumada(inicio)
                const y = alvo.mapToItem(pagina, 0, 0).y
                verify(y >= 0 && y + alvo.height <= pagina.height,
                       titulo + " cortado " + y + " + " + alvo.height + " em " + pagina.height)
            }
        }

        function test_cartao_indisponivel_data() { return test_cores_data() }
        function test_cartao_indisponivel(d) {
            Tema.tema = d.tag
            const cartao = abrir("PilulaInicio019")
            cartao.item = {id: "notas", titulo: "Notas fiscais", disponivel: false}
            for (const i of [0, 1]) {
                cartao.cheia = i === 1
                compare(cartao.opacity, 1)
                if (!cartao.cheia)
                    compare(cartao.superficie.color, Tema.cartao)
                for (const texto of ["Notas fiscais", "em breve"]) {
                    const legenda = textoEm(cartao, t => t === texto)
                    verify(legenda.visible, "MIN5_CARTAO " + texto)
                    verificarTexto(legenda, "MIN5_CARTAO " + texto)
                }
            }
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
            const opcoes = seletor.children[0].children.filter(i => i instanceof AbstractButton)
            verify(opcoes.every(i => i.visible && i.enabled))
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
""".replace("@MODOS_CELULAR@", json.dumps([modo == "Cel" for modo in MODOS]))

API = """pragma Singleton
import QtQuick
import rustinho
QtObject {
    signal esperaComecou(string texto)
    signal esperaTerminou()
    signal gravou()
    signal trabalhoMudou(string mensagem)
    signal sessaoEncerrada(string motivo)
    signal conferirConsultas()
    function comandoAtivo() { return false }
    property var tratarRespostaTrabalho
    property var painelDoAperto: null
    function esquecer(canal) {}
    function consultar() {}
    property bool recusar: false
    property string falhaEtiquetas: ""
    property string temaAoGravar
    property string comando
    property var vendaProva
    // 019 contraste: os testes de sombra e foco abrem Pendências XML vazias; os da rolagem esperam a falha.
    property bool xmlVazio: false
    property bool menuAbre: false
    function novaChave() { return "prova" }
    property bool pediu: false
    function gravar(c, d) {
        if (c !== "encomenda_pedir" || d.id !== "B")
            return { ok: false }
        pediu = true
        gravou()
        return { ok: true }
    }
    function encomendas() {
        const a = []
        for (let i = 0; i < 16; ++i) {
            const id = i < 2 ? ((i === 0) !== pediu ? "B" : "A") : "P" + i
            a.push({id: id, situacao: !pediu && i === 0 ? "aberta" : "pedida",
                    quantidade: "1", descricao: "Encomenda " + id, nomeSituacao: "Pedido",
                    nomePagamento: "Pendente", temWhatsapp: false, numero: i, cliente: "Cliente"})
        }
        return {ok: true, dados: {encomendas: a, aPedir: pediu ? 0 : 1, pedidas: pediu ? 16 : 15, chegaram: 0}}
    }
    function chamar(cmd, dados) {
        if (falhaEtiquetas && cmd === falhaEtiquetas)
            return {ok: false, erro: "Prova"}
        if (cmd === "lembranca_ler" && dados.tela === "TelaEtiquetas")
            return {ok: true, dados: {de: "u", estado: null}}
        if (cmd === "lembranca_guardar" && dados.tela === "TelaEtiquetas")
            return {ok: true, dados: {guardado: dados.estado !== null, apagado: dados.estado === null}}
        if (cmd === "produto_por_codigo" && dados.texto === "leitor019")
            return {ok: true, dados: {id: "bloqueada019"}}
        if (cmd === "produto_abrir" && dados.id === "1")
            return {ok: true, dados: {id: "1", nome: "Peça", unidade: "un", estoque: "0"}}
        if (cmd === "etiqueta_previa" && dados.id === "bloqueada019")
            return {ok: true, dados: {produtoId: dados.id, nome: "Peça X", bloqueio: "Código em disputa"}}
        if (menuAbre && cmd === "menu")
            return {ok: true, dados: {todos: []}}
        if (cmd === "encomendas_painel")
            return encomendas()
        if (xmlVazio && cmd === "xml_triagem")
            return {ok:true,dados:{porFornecedor:{},porMotivo:{},itens:[],contagem:{novas:0,escolhas:0,certezas:0,gerente:0}}}
        if (xmlVazio && (cmd === "xml_pendencias_listar" || cmd === "xml_lote_listar"))
            return {ok:true,dados:[]}
        if (xmlVazio && cmd === "xml_pendencias_pagina")
            return {ok:true,dados:{itens:[]}}
        if (cmd === "nota_detalhe")
            return {ok:true,dados:{cstat:"100",motivo:"Uso autorizado",explicacao:"Nota",nota:{modelo:65,numero:1,estado:"autorizada"},
                                    eventos:[], chave:"", protocolo:"", xmlNome:"", pedeConsulta:false, podeDescartar:false}}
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

# Cada processo tem sua própria cena e janela. Não separe as quatro
# combinações de uma lista nem repita casos para completar uma parte.
# Os tipos feitos em C++ (app/cpp/tela_partida.h) que a TelaPartida usa, sem fazer nada: o abismo abre e tira a altura dele da
# tela, mas a imagem não se parte (de verdade, só em qml_023_abismo).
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


PARTES = (
    "pendencia etiquetasLeitor etiquetasVazia barraInterna",
    "painel backup ncm tel18 com14 lote st dreAvisos",
    "externa cliqueInterna cnpjInercia salto inativa mudarJanelaDoArrasto parar retomada m13 p18 pessoasPainel inicio",
    "longa limite interna cnpj receberInercia",
    "faixas opcoes principal pressoes ciclo pagamentosLista campoReal ficha irma",
    "pecaAvisada validacao fiscalDados fixo faixaLocal restricoes",
    "aninhado barra aviso controles guia vao k2 quadros",
    "financeiro p4 cartao cores caixa receber gerente sugestao historico pagamentos extrato fluxo convite pares "
    "extrato_estornado item_devolvido vales inativo notificacao pendencias abrir_lote tab_cadastro_loja cartao_indisponivel gravacao",
    # 019 contraste: os testes dos cartões e das sombras.
    "campos cartoes compra fiscal foco rotulos sefaz semBorda penumbra sombra sombraDosSeletores sombraDosTotais sombraOutrosRodapes",
    # O assistente de XML nos quatro modos, com nomes longos.
    "xml1 xml1_inteiro",
)


def partes(listas):
    alocadas = [nome for grupo in PARTES for nome in grupo.split()]
    funcoes = re.findall(r"function\s+test_(\w+)(?<!_data)\s*\(", CENA)
    if sorted(alocadas + ["listas"]) != sorted(funcoes):
        raise SystemExit("Rever a divisão dos testes de T019")
    for i, grupo in enumerate(PARTES):
        filtros = ["Tema019::test_" + nome for nome in grupo.split()]
        yield (i + 1, filtros + ["Tema019::test_listas"], listas[i::len(PARTES)])


def conferir_parte(log, filtros, selecao):
    # O total do Qt inclui initTestCase e cleanupTestCase. Confira também
    # cada função pedida e as duas entradas de cada lista em cada modo pedido.
    total = re.search(rb"^Totals: (\d+) passed, 0 failed, 0 skipped, 0 blacklisted,", log, re.M)
    casos = re.findall(rb"^PASS\s+: .*::(test_\w+\(.*\))\r?$", log, re.M)
    funcoes = {caso.split(b"(", 1)[0] for caso in casos}
    matriz = {f"test_listas({lista['nome']}{modo}{entrada})".encode()
              for lista in selecao for modo in MODOS for entrada in "MT"}
    return (total and int(total[1]) == len(casos) + 2
            and funcoes == {f.split("::")[-1].encode() for f in filtros}
            and matriz == {c for c in casos if c.startswith(b"test_listas(")})


raiz = Path(sys.argv[1])
with TemporaryDirectory(prefix="t019-qml-") as pasta:
    pasta = Path(pasta)
    mod = pasta / "rustinho"
    mod.mkdir()
    qmldir = ["module rustinho", "singleton Tema 1.0 Tema.qml", "singleton Api 1.0 Api.qml"]
    for nome in ("Tema", "Paleta019"):
        arq = nome + ".qml"
        # Medir as telas com as mesmas fontes do programa, inclusive fora do executável.
        (mod / arq).write_text((raiz / "app/base" / arq).read_text(encoding="utf-8").replace(
            "qrc:/qt/qml/rustinho/", (raiz / "app").resolve().as_uri() + "/"), encoding="utf-8")
    qmldir.append("Paleta019 1.0 Paleta019.qml")
    shutil.copyfile(raiz / "app/base/ServicosDaTela.qml", mod / "ServicosDaTela.qml")
    qmldir.append("singleton ServicosDaTela 1.0 ServicosDaTela.qml")
    for fonte in (raiz / "app/qml").glob("*.qml"):
        # As imagens (a marca do cabeçalho e a sombra dos cartões) vêm da pasta do projeto.
        (mod / fonte.name).write_text(fonte.read_text(encoding="utf-8").replace(
            "qrc:/qt/qml/rustinho/", (raiz / "app").resolve().as_uri() + "/"), encoding="utf-8")
        qmldir.append(f"{fonte.stem} 1.0 {fonte.name}")
    (mod / "Sistema.qml").write_text(SISTEMA, encoding="utf-8")
    qmldir.append("singleton Sistema 1.0 Sistema.qml")
    for nome, codigo in TIPOS_DO_CPP.items():
        (mod / f"{nome}.qml").write_text(codigo, encoding="utf-8")
        qmldir.append(f"{nome} 1.0 {nome}.qml")
    (mod / "qmldir").write_text("\n".join(qmldir) + "\n", encoding="utf-8")
    (mod / "Api.qml").write_text(API, encoding="utf-8")

    if os.environ.get("RUSTINHO_T019_AMOSTRA_PC") == "1":
        CENA = CENA.replace("    width: 720\n    height: 540", "    width: 1024\n    height: 768", 1)

    def executar_parte(trabalho):
        numero, filtros, selecao = trabalho
        teste = pasta / f"tst_tema019_{numero}.qml"
        teste.write_text(CENA.replace("@LISTAS@", json.dumps(selecao)), encoding="utf-8")
        inicio = time.monotonic()
        try:
            r = subprocess.run([os.environ["RUSTINHO_QMLTESTRUNNER"], "-import", str(pasta),
                                "-input", str(teste), *filtros],
                               env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software",
                                        **({"QV4_FORCE_INTERPRETER": "1"} if numero == 9 else {})),
                               stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                               timeout=600 if dividir else None)
        except subprocess.TimeoutExpired as erro:
            return 124, (erro.stdout or b"") + f"\nParte {numero} excedeu 600 s\n".encode()
        log = r.stdout
        if dividir:
            log += f"\nParte {numero}/{len(PARTES)} em {time.monotonic() - inicio:.2f} s\n".encode()
        if r.returncode:
            return r.returncode, log
        if (b"being created at engine destruction" in log or b"Binding loop detected" in log
                or b"TypeError:" in log or b"Cannot find member data" in log or b"ReferenceError:" in log
                or b"Cannot load font:" in log or b"Cannot open:" in log or b"Unable to assign" in log):
            return 1, log + b"\nErro QML ou criacao pendente\n"
        if dividir and not conferir_parte(log, filtros, selecao):
            return 1, log + b"\nResultado incompleto\n"
        return 0, log

    parte = int(sys.argv[3]) if sys.argv[2:3] == ["--parte"] else None
    dividir = sys.argv[2:] == ["--partes"] or parte is not None
    listas = []
    if dividir or not sys.argv[2:] or any("test_listas" in arg for arg in sys.argv[2:]):
        listas = inventario(fontes_produto(raiz))
    if dividir:
        trabalhos = list(partes(listas))
        if parte is not None:
            if not 1 <= parte <= len(trabalhos):
                raise SystemExit("Parte inexistente")
            trabalhos = [trabalhos[parte - 1]]
        with ThreadPoolExecutor(max_workers=min(2, len(trabalhos))) as pool:
            resultados = list(pool.map(executar_parte, trabalhos))
    else:
        resultados = [executar_parte((1, sys.argv[2:], listas))]
    codigo = 0
    casos = []
    for retorno, log in resultados:
        sys.stdout.buffer.write(log)
        codigo = codigo or retorno
        if dividir:
            casos.extend(re.findall(rb"^PASS\s+: .*::(test_\w+\(.*\))\r?$", log, re.M))
    if dividir and parte is None and not codigo:
        print(f"T019 em {len(PARTES)} partes, {len(casos)} casos funcionais, {len(set(casos))} distintos")
        if len(set(casos)) != len(casos):
            raise SystemExit("Casos repetidos na divisão de T019")
raise SystemExit(codigo)
