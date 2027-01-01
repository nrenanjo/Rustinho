#!/usr/bin/env python3
"""016 T121. Botão do olho no Início e no cabeçalho de Rascunhos.

Main, telas e botões reais. A bancada fornece um usuário fictício, o menu
e as permissões livres. Não precisa de banco, senha ou conexão.

RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_t121_inicio.py [raiz] [caso...]
"""
import json
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path.insert(0, str(AQUI))
import qml_024_inicio_novo as inicio  # noqa: E402


# Reutiliza a preparação da janela, as respostas de menu e a sessão de buscas
# das provas do Início. Os casos abaixo não substituem nenhum componente da tela.
BASE, MARCO, _ = inicio.CENA.partition("    // ---- busca ----")
if not MARCO or 'name: "InicioNovo024"' not in BASE:
    raise SystemExit("T121: conferir a preparação da bancada do Início")

CENA = BASE.replace('name: "InicioNovo024"', 'name: "InicioT121"') + """
    function tamanhos() {
        return [[1366,768], [1024,480], [760,480], [400,800], [340,480]]
            .map(([l,a]) => ({tag: l+"x"+a, l, a}))
    }
    function preparar(d) {
        Api.respostas.olho_privacidade = p => ({ok:true, dados:{
            protegidos:[], liberados:p.grupos || [], autorizado:false
        }})
        Tema.oculto = true
        tamanho(d.l, d.a)
        compare(w.width, d.l)
        compare(w.height, d.a)
    }
    function presente(raiz, nome) {
        const item = findChild(raiz, nome)
        verify(!!item && aVista(item) && item.width > 0 && item.height > 0, "T121_AUSENTE " + nome)
        verify(dentro(item, w.contentItem), "T121_FORA_DA_JANELA " + nome)
        return item
    }
    function separado(a, b) {
        const p = lugar(a), q = lugar(b)
        verify(p.x + a.width <= q.x + 0.5 || q.x + b.width <= p.x + 0.5 ||
               p.y + a.height <= q.y + 0.5 || q.y + b.height <= p.y + 0.5,
               "T121_SOBREPOSICAO " + (a.objectName || a) + " " + (b.objectName || b)
               + " em " + p + " e " + q)
    }
    function olhoDaTela(tela) {
        const olhos = todos(tela, i => i.objectName === "olho" && aVista(i))
        compare(olhos.length, 1, "T121_OLHO_UNICO " + tela.objectName)
        const o = olhos[0]
        verify(o.enabled && o.activeFocusOnTab && dentro(o, w.contentItem), "T121_OLHO_ACESSIVEL")
        compare(o.Accessible.role, Accessible.Button)
        compare(o.Accessible.name, "Mostrar valores")
        const pilula = presente(o, "pilulaDoOlho")
        compare(pilula.width, 88)
        compare(pilula.height, 44)
        return o
    }
    function usar(o) {
        mouseClick(o)
        compare(Tema.oculto, false, "T121_CLIQUE")
        compare(o.Accessible.name, "Esconder valores")
        o.Accessible.pressAction()
        compare(Tema.oculto, true, "T121_ACAO_ACESSIVEL")
        compare(o.Accessible.name, "Mostrar valores")
        compare(pedidos("olho_privacidade").map(p => p.operacao).join(), "abrir,fechar")
    }

    function test_senha_janela_baixa() {
        preparar({l:480, a:340})
        inicio()
        Tema.trocarOlho()
        w.liberarProtegidos()
        tryVerify(() => w.janelinhasAbertas.length === 1 && w.janelinhasAbertas[0].opened)
        const senha = w.janelinhasAbertas[0]
        compare(senha.acao, "olho")
        verify(senha.noVao && w.janelinhaDoVao === senha, "T121_SENHA_FORA_DO_VAO")
        tryVerify(() => w.telaPartida.vao > 0 && !w.telaPartida.movendo)
        verify(w.telaPartida.vao < w.height, "T121_SEM_ESPACO_PARA_A_TELA")
        const campoSenha = todos(senha.contentItem, i => i.senha === true && aVista(i))[0]
        const liberar = texto(senha.contentItem, "Liberar")
        verify(campoSenha && liberar && dentro(liberar, senha.background), "T121_BOTAO_SENHA")
        tryVerify(() => dentro(campoSenha, senha.background), 2000, "T121_CAMPO_SENHA")
        separado(campoSenha, liberar)
        senha.close()
        tryVerify(() => !w.temJanelinhaAberta && w.telaPartida.vao === 0)
        verify(Tema.protegidos && !Tema.oculto, "T121_CANCELAR_SEM_REVELAR")
        verify(!w.abismoServe, "T121_RESERVA_AVISOS")
        compare(w.folhaDoVao, null, "T121_VAO_CONSERVADO_SEM_PEDIDO")
        Tema.trocarOlho()
    }
    function test_senha_janela_baixa_sobre_pergunta() {
        preparar({l:480, a:340})
        inicio()
        let confirmou = false
        w.confirmar("Conferir", "Continuar?", "Continuar", () => confirmou = true)
        tryVerify(() => w.janelinhasAbertas.length === 1 && w.janelinhasAbertas[0].opened)
        const pergunta = w.janelinhasAbertas[0]
        tryVerify(() => pergunta.activeFocus)
        assentar(pergunta.contentItem, 40)
        const posicao = lugar(pergunta.background)
        const antes = foco()
        verify(!pergunta.noVao)
        Tema.trocarOlho()
        w.liberarProtegidos()
        tryVerify(() => w.janelinhasAbertas.length === 2 && w.telaPartida.vao > 0 && !w.telaPartida.movendo)
        compare(w.janelinhaDoVao.acao, "olho")
        verify(pergunta._esperaEmbaixo && !pergunta.activeFocus, "T121_PERGUNTA_ESPERA")
        keyClick(Qt.Key_Escape)
        tryVerify(() => w.janelinhasAbertas.length === 1 && w.telaPartida.vao === 0)
        verify(pergunta.opened && !pergunta.noVao && !pergunta._esperaEmbaixo, "T121_VOLTOU_AO_CARTAO")
        tryCompare(pergunta, "activeFocus", true)
        compare(lugar(pergunta.background), posicao, "T121_POSICAO_AO_FECHAR")
        assentar(pergunta.contentItem, 40)
        compare(foco(), antes, "T121_FOCO_ORIGINAL")
        compare(lugar(pergunta.background), posicao, "T121_POSICAO_ORIGINAL")
        verify(!confirmou && Tema.protegidos && !Tema.oculto, "T121_ESC_SO_SENHA")
        pergunta.close()
        Tema.trocarOlho()
    }
    function test_saida_recusada() {
        preparar({l:1024,a:680})
        inicio()
        Api.respostas.sair = {ok:false, erro:"Aguarde.", campo:"ocupado"}
        const usuario = w.estado.usuario.id
        Tema.trocarOlho()
        w.trocarUsuario(true)
        passar(300)
        verify(Tema.oculto)
        verify(!!t && t.visible && w.estado.usuario?.id === usuario, "T121_SAIDA_RECUSADA")
    }
    function test_comprar_sem_resultados() {
        preparar({l:1366, a:768})
        Api.respostas.estoque_sugestao = {ok:true, dados:{resultados:false,
            diasCompra:30, acabou:0, encomendas:[], itens:[]}}
        verify(w.trocarPara("TelaEstoque", {secao:"comprar"}))
        passar(250)
        compare(w.contextoOlho.tela, "estoque/comprar")
        compare(w.contextoOlho.grupos, [])
        Tema.trocarOlho()
        passar(150)
        const cartao = todos(w.contentItem, i => i.rotulo === "Custo estimado")[0]
        verify(!!cartao)
        verify(cartao.visible, "T121_SEM_CUSTO_EXPLICA")
        compare(cartao.valor, "—")
        compare(cartao.nota, "só o gerente")
        compare(cartao.prefixo, "")
        Tema.trocarOlho()
        verify(!cartao.visible)
    }
    function test_painel_sem_dados() {
        preparar({l:1024,a:680})
        Api.respostas.painel_resumo = {ok:false, erro:"Resumo não disponível."}
        verify(w.trocarPara("TelaPainel"))
        passar(300)
        compare(w.contextoOlho.tela, "painel/resumo")
        compare(w.contextoOlho.grupos, [], "T121_AUDITORIA_SEM_CONTEUDO")
    }
    function test_gaveta_oculta_na_lista() {
        preparar({l:1366,a:768})
        verify(w.trocarPara("TelaCaixa"))
        passar(300)
        const cx = todos(w.contentItem, i => i.noHistorico !== undefined)[0]
        verify(!!cx)
        cx.estado = {aberto:true, resumo:{sessao:{}, movimentos:[{comissao:true, valor:"1,00", quando:"2027-01-01"}]}}
        cx.parte = "resumo"
        compare(w.contextoOlho.grupos, ["comissao"])
        cx.noHistorico = true
        compare(w.contextoOlho.grupos, [], "T121_RESUMO_OCULTO")
        cx.noHistorico = false
        compare(w.contextoOlho.grupos, ["comissao"])
    }
    function test_filtro_pagar_ao_revelar() {
        preparar({l:1366,a:768})
        Api.respostas.pagar_formas = {ok:true,dados:{contas:[], categorias:[], formas:[]}}
        let leituras = 0
        Api.respostas.pagar_painel = () => {
            leituras++
            return {ok:true,dados:{parcelas:[], total:"0,00", vencido:"0,00", venceHoje:"0,00", vence7Dias:"0,00"}}
        }
        verify(w.trocarPara("TelaFinanceiro", {secao:"pagar"}))
        passar(300)
        const campo = todos(w.contentItem, i => i.dica === "Buscar conta, fornecedor, categoria ou número da nota")[0]
        verify(!!campo)
        campo.texto = "1234"
        compare(w.contextoOlho.grupos, ["financeiro"])
        const antes = leituras
        Tema.trocarOlho()
        passar(420)
        compare(leituras - antes, 1, "T121_RECONSULTA_UNICA")
        verify(!Tema.ocultarGrupo("financeiro"))
        Tema.trocarOlho()
        passar(420)
        compare(leituras - antes, 2)
        verify(Tema.ocultarGrupo("financeiro"))
    }
    function test_filtro_auditoria() {
        preparar({l:1366, a:768})
        verify(w.trocarPara("TelaConfiguracoes"))
        passar(200)
        const cfg = todos(w.contentItem, i => i.gruposHistorico !== undefined)[0]
        verify(!!cfg)
        cfg.secao = "historico"
        cfg.vista = "Quem fez o quê"
        cfg.auditoria = [
            {usuario:"Joana", caixa:"Teste", descricao:"Pagamento", acao:"pagar.pagar", detalhes:["Quitada em 4,50"]},
            {usuario:"Bia", caixa:"Teste", descricao:"Alteração", acao:"produto.editar", detalhes:["Custo: 12,00"]}
        ]
        const filtro = todos(cfg, i => i.dica === "Filtrar por usuário, caixa ou o que foi feito")[0]
        verify(!!filtro)
        tryCompare(cfg, "gruposHistorico", ["financeiro", "custos_ficha"])
        filtro.texto = "inexistente"
        passar(100)
        compare(cfg.gruposHistorico, [], "T121_HISTORICO_SEM_LINHAS")
        filtro.texto = "bia"
        tryCompare(cfg, "gruposHistorico", ["custos_ficha"])
        Tema.trocarOlho()
        passar(150)
        compare(w.contextoOlho.grupos, ["custos_ficha"])
        filtro.texto = "12,00"
        passar(150)
        compare(w.contextoOlho.grupos, ["custos_ficha"])
        Tema.trocarOlho()
        tryCompare(cfg, "gruposHistorico", [])
    }
    function test_auditoria_indisponivel() {
        preparar({l:1024, a:680})
        verify(w.trocarPara("TelaConfiguracoes"))
        passar(200)
        const cfg = todos(w.contentItem, i => i.gruposHistorico !== undefined)[0]
        cfg.config = {verLucro:true, tabelas:[{lucroPadrao:"25", lucroServico:"15"}]}
        cfg.secao = "vendas"
        compare(w.contextoOlho.grupos, ["resultados"])
        Tema.trocarOlho()
        Tema.gruposProtegidos = ["resultados"]
        Tema.revelarOlho(Tema.geracaoOlho)
        verify(!Tema.ocultarGrupo("resultados"))
        Api.respostas.olho_privacidade = () => ({ok:false, erro:"Não foi possível registrar a consulta."})
        w.conferirOlho(false)
        compare(pedidos("olho_privacidade").slice(-1)[0].operacao, "mostrar")
        verify(Tema.ocultarGrupo("resultados") && Tema.olhoParcial, "T121_FALHA_AUDITORIA")
        verify(!Tema.ocultarGrupo(""), "T121_COMUNS_CONTINUAM_VISIVEIS")
        Tema.trocarOlho()
        verify(Tema.oculto && !w.temJanelinhaAberta, "T121_FECHA_SEM_SENHA")
    }
    function test_revogacao_na_espera() {
        preparar({l:1024,a:680})
        inicio()
        Tema.trocarOlho()
        Tema.gruposProtegidos = ["financeiro"]
        Tema.gruposDaTela = ["financeiro"]
        Tema.gruposLiberados = ["financeiro"]
        Tema.revelarOlho(Tema.geracaoOlho)
        verify(!Tema.ocultarGrupo("financeiro"))
        Api.esperaComecou("Conferindo")
        verify(Tema.ocultarGrupo("financeiro"), "T121_REVALIDAR_ANTES_DE_MOSTRAR")
        verify(!Tema.oculto)
        Api.esperaTerminou()
        verify(Tema.ocultarGrupo("financeiro"), "não há acesso no contexto de retorno")
    }
    function test_resultado_em_vendas() {
        preparar({l:1366, a:768})
        verify(w.trocarPara("TelaConfiguracoes"))
        passar(200)
        const cfg = todos(w.contentItem, i => i.gruposHistorico !== undefined)[0]
        verify(!!cfg, "T121_CONFIGURACOES")
        cfg.config = {verLucro:true}
        cfg.secao = "vendas"
        compare(w.contextoOlho.grupos, ["resultados"], "T121_TABELAS")
        cfg.secao = "loja"
        compare(w.contextoOlho.grupos, [])
    }
    function test_inicio_data() { return tamanhos() }
    function test_inicio(d) {
        preparar(d)
        const tela = inicio()
        tela.agora = new Date(2031, 3, 8, 14, 0)
        assentar(tela, 40)
        const o = olhoDaTela(tela)
        const xml = presente(tela, "assistenteXmlInicio")
        compare(xml.text, "Assistente de XML")
        const enfeite = presente(tela, "enfeiteDoInicio")
        const busca = campo()
        verify(dentro(busca, w.contentItem) && busca.enabled && busca.height > 0, "T121_BUSCA")
        for (const outro of [xml, enfeite, busca, presente(tela, "lojaNoInicio"),
                             presente(tela, "saudacaoDoInicio"), presente(tela, "nomeNoInicio")])
            separado(o, outro)
        separado(xml, enfeite)
        separado(xml, busca)
        separado(enfeite, busca)
        usar(o)
        verify(naTela("TelaInicio"), "o clique atingiu outra função")
    }

    function test_cabecalho_rascunhos_data() { return tamanhos() }
    function test_cabecalho_rascunhos(d) {
        preparar(d)
        verify(w.trocarPara("TelaRascunhos"))
        passar(300)
        const tela = presente(w.contentItem, "telaRascunhos")
        const topo = presente(tela, "cabecalhoDaTela")
        const o = olhoDaTela(tela)
        verify(dentro(o, topo), "T121_OLHO_FORA_DO_CABECALHO")
        separado(o, presente(topo, "setaDeRetorno"))
        separado(o, presente(topo, "tituloDoTopo"))
        separado(o, presente(tela, "rolagemDosRascunhos"))
        Api.chamados = []
        usar(o)
        verify(naTela("TelaRascunhos"), "o clique atingiu a seta")
    }
}
"""


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else AQUI.parents[1]
    cena = CENA.replace("@FUNCOES@", json.dumps(inicio.funcoes(raiz), ensure_ascii=False))
    raise SystemExit(inicio.bancada.rodar(raiz, cena, api=inicio.loja.API,
                                         extras={"Sistema": inicio.loja.SISTEMA}, casos=sys.argv[2:]))
