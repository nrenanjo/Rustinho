#!/usr/bin/env python3
"""023/024 (dono, 28/12/2026, item 17). "Não salvo" e "Guardado às HH:MM" no abismo, com o Main, a tela partida e as fichas
de verdade.

- "Não salvo" sai na primeira mudança de verdade; "Guardado às", só depois de o núcleo confirmar, no mesmo lugar e sem o vão
  abrir de novo; o alto da tela não diz mais nenhum dos dois;
- a calma: guardando a cada pausa por muito tempo, o vão abre uma vez; a hora nova só troca o texto da pílula ainda à vista,
  sem esticar o tempo; quem apaga uma letra e escreve outra não vê o vão fechar e abrir;
- nada ao montar a tela, ao voltar dos Rascunhos nem ao abrir uma janelinha sem mexer;
- desfazer, salvar, sair, trocar de cliente e trocar de pessoa levam o aviso embora;
- a falha de guardar é erro, uma vez, e fica até o clique; nunca "Guardado às" sem a resposta;
- sem o abismo, o alto da tela diz os dois, como antes.

Com RUSTINHO_FOTOS=<pasta>, grava as telas como a pessoa as vê.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_023_guardado.py [raiz] [Guardado023::caso...]
"""
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402
import partida_real  # noqa: E402
import qml_023_abismo as abismo  # noqa: E402
import qml_025_laya as laya  # noqa: E402
import qml_t019_alteracoes as t019  # noqa: E402


def trocar(texto, de, para):
    assert texto.count(de) == 1, f"mudou na origem: {de}"
    return texto.replace(de, para)


# As fichas do núcleo de mentira da t019 respondem o que a cena não diz. A hora do guardado é a que a prova marcar.
FICHAS = trocar(t019.API, "pragma Singleton\n", "")
FICHAS = trocar(FICHAS, 'guardadoHora: "18:26"', "guardadoHora: hora")
FICHAS = trocar(FICHAS, "    property var guardas: []\n", '    property var guardas: []\n    property string hora: "14:32"\n')
API = trocar(laya.API, "        return r !== undefined ? r : {ok: false, erro: \"Prova\"}",
             "        return r !== undefined ? r : fichas.chamar(cmd, dados)")
API = trocar(API, "    property var respostas: ({})\n", "    property var respostas: ({})\n    readonly property Fichas fichas: Fichas {}\n"
             "    signal conferirConsultas()\n    function comandoAtivo() { return \"\" }\n")
SISTEMA = trocar(bancada.SISTEMA, "    function anotar_desenho(api) {}\n", """    function anotar_desenho(api) {}
    function movimento_reduzido_sistema() { return false }
    function conferir_campo(tipo, texto) { return true }
    function ocupado() { return false }
""")

FIM = "    // ================================================================== Tempo"
CENA = (trocar(abismo.CENA[:abismo.CENA.index(FIM)], 'name: "Abismo023"', 'name: "Guardado023"')) + r"""
    // ---- O trabalho que se guarda sozinho ----
    readonly property var nucleo: Api.fichas
    SignalSpy { id: vaos; signalName: "abertoChanged" }
    // Quantas vezes o vão abriu ou fechou desde o começo do caso.
    function mexeu() { return vaos.count }
    function comecar() {
        limpo()
        comBusca(tres)
        const r = Object.assign({}, Api.respostas)
        for (const cmd of ["produto_abrir", "trabalho_guardar", "trabalho_concluir", "trabalho_descartar", "numero_formatar", "pessoa_abrir",
                           "config_ler", "sync_ler"])
            delete r[cmd]
        r.permissao = () => ok({pode: true})
        r.receber_painel = () => ok({clientes: [], total: "0,00", vencido: "0,00", venceHoje: "0,00", vence7Dias: "0,00"})
        Api.respostas = r
        nucleo.guardas = []
        nucleo.concluidos = []
        nucleo.recusarGuarda = false
        nucleo.tipo = "produto"
        nucleo.hora = "14:32"
        nucleo.caixaVenda = true
        nucleo.calcularCarrinho = true
        nucleo.guardadoTeste = null
        nucleo.parcelasTeste = []
        fila.prazo = Qt.binding(() => 10000)
        vaos.target = partida
        vaos.clear()
    }
    function abrirFicha(qual, props) {
        ir(qual, props)
        parado()
        vaos.clear()
    }
    function campo(rotulo) {
        const c = todos(tela, i => i.rotulo === rotulo && i.texto !== undefined && typeof i.focar === "function")[0]
        verify(!!c, "não achei o campo " + rotulo)
        return c
    }
    function botao(texto) { return todos(tela, i => i.text === texto && i.tipo !== undefined && typeof i.clicked === "function" && aVista(i))[0] }
    function escrever(c, t) {
        c.focar()
        tryVerify(() => w.activeFocusItem && w.activeFocusItem.text !== undefined, 1000)
        keyClick(Qt.Key_End)
        for (const l of t) keyClick(l)
    }
    // A pausa de 600 ms do guardado, no relógio da janela.
    function pausar() { passar(700); wait(30) }
    // O que o alto da tela diz do trabalho, à vista.
    function noAlto() {
        return todos(tela, i => i.estadoDoTopo === true && typeof i.text === "string" && i.text !== "" && aVista(i)).map(i => i.text)
    }
    function resumo_(id, tipo, alvo) {
        return {id: id, tipo: tipo, alvoId: alvo || "", atualizadoTexto: "14:10 de hoje", resumoSha256: "s"}
    }

    // ================================================================== Os dois avisos
    function test_nao_salvo_e_depois_guardado() {
        comecar()
        abrirFicha("TelaPessoa", {pessoaId: "cliente", papel: "cliente"})
        compare(frases(), [])
        const nome = campo("Nome")
        escrever(nome, " ")
        wait(50)
        compare(frases(), [], "um espaço no fim não é mudança")
        escrever(nome, "B")
        tryCompare(teste, "agora", "Não salvo", 1000, "NAO_DISSE_QUE_MUDOU")
        const chave = fila.vivas()[0], vezes = fila.dizer(chave).vezes
        compare(noAlto(), [], "O_ALTO_REPETE")
        // A cada tecla, nada: nem outra pílula, nem o clarão, nem o tempo de volta ao começo.
        const passado = fila._dados[chave].passado
        for (const l of "ruce") { keyClick(l); wait(20) }
        compare(fila.dizer(chave).vezes, vezes, "PISCOU_A_CADA_TECLA")
        verify(fila._dados[chave].passado >= passado, "ESTICOU_O_TEMPO")
        compare([nucleo.guardas.length, frases()], [0, ["Não salvo"]], "disse que guardou antes de guardar")
        pausar()
        compare(nucleo.guardas.length, 1)
        compare(frases(), ["Guardado às 14:32"])
        compare(fila.vivas(), [chave], "o segundo não entrou no lugar do primeiro")
        compare(mexeu(), 1, "O_VAO_ABRIU_DE_NOVO")
        compare(noAlto(), [], "O_ALTO_REPETE")
        verify(w.activeFocusItem && nome.texto.endsWith("Bruce"), "a pessoa perdeu o lugar em que digitava")
        foto("guardado")
        // Só informa: passa sozinho, em 10 s.
        fila.prazo = 400
        fechado()
        compare(noAlto(), [], "O_ALTO_REPETE")
        compare(mexeu(), 2)
    }
    readonly property string agora: w && w.telaPartida ? (fila.total > 0 ? fila.texto : "") : ""

    // Muitos minutos de edição, guardando a cada pausa.
    function test_a_calma_de_quem_edita_por_muito_tempo() {
        comecar()
        abrirFicha("TelaPeca", {produtoId: "p"})
        const nome = campo("Nome da peça")
        escrever(nome, "A")
        pausar()
        compare(frases(), ["Guardado às 14:32"])
        const chave = fila.vivas()[0], vezes = fila.dizer(chave).vezes
        // O mesmo minuto: a pílula fica como está. Outro minuto, com ela à vista: só o texto muda.
        escrever(nome, "B")
        pausar()
        compare([nucleo.guardas.length, fila.dizer(chave).vezes], [2, vezes], "PISCOU_SEM_MUDAR")
        nucleo.hora = "14:33"
        const passado = fila._dados[chave].passado
        escrever(nome, "C")
        pausar()
        compare(frases(), ["Guardado às 14:33"], "A_HORA_FICOU_VELHA")
        compare(fila.dizer(chave).vezes, vezes)
        verify(fila._dados[chave].passado >= passado, "ESTICOU_O_TEMPO")
        fila.prazo = 400
        fechado()
        compare(mexeu(), 2)
        fila.prazo = 10000
        for (let i = 0; i < 6; ++i) {
            nucleo.hora = "14:" + (34 + i)
            escrever(nome, "D")
            pausar()
            compare(frases(), [], "VOLTOU_A_CADA_PAUSA")
        }
        compare(nucleo.guardas.length, 9, "guardou a cada pausa")
        compare(mexeu(), 2, "O_VAO_NAO_PARA")
        compare(noAlto(), [])
    }
    // Apaga uma letra e escreve outra, algumas vezes: cada uma é uma mudança, mas o vão não fica fechando e abrindo.
    function test_corrigir_uma_letra_nao_faz_o_vao_piscar() {
        comecar()
        abrirFicha("TelaPessoa", {pessoaId: "cliente", papel: "cliente"})
        const nome = campo("Nome")
        escrever(nome, "x")
        aberto()
        for (let i = 0; i < 4; ++i) {
            keyClick(Qt.Key_Backspace)
            verify(!tela.alterado)
            wait(120)
            keyClick("y")
            verify(tela.alterado)
            wait(120)
        }
        compare(frases(), ["Não salvo"])
        compare(mexeu(), 1, "O_VAO_PISCOU")
        pausar()
        compare(frases(), ["Guardado às 14:32"])
        // Desfez e guardou de novo: outro trabalho começa.
        keyClick(Qt.Key_Backspace)
        verify(!tela.alterado)
        verify(nucleo.concluidos.length > 0, "o rascunho desfeito sai")
        tryVerify(() => frases().length === 0, 3000, "FICOU_DEPOIS_DE_DESFAZER")
        fechado()
        escrever(nome, "z")
        tryCompare(teste, "agora", "Não salvo", 1000, "outra mudança depois de desfazer")
    }
    function test_salvar_leva_o_aviso() {
        comecar()
        Api.respostas.pessoa_salvar = d => ok(Object.assign(nucleo.chamar("pessoa_abrir", {id: "cliente"}).dados, {nome: d.nome}))
        abrirFicha("TelaPessoa", {pessoaId: "cliente", papel: "cliente"})
        escrever(campo("Nome"), "B")
        pausar()
        compare(frases(), ["Guardado às 14:32"])
        parado()
        let maior = 0
        const medir = () => maior = Math.max(maior, partida.vao)
        partida.vaoChanged.connect(medir)
        keyClick(Qt.Key_F2)
        tryVerify(() => frases().length === 1 && frases()[0] !== "Guardado às 14:32", 3000, "FICOU_DEPOIS_DE_SALVAR: " + frases())
        wait(400)
        partida.vaoChanged.disconnect(medir)
        verify(maior <= 97, "o vão cresceu para caber os dois: " + maior)
        compare(frases().length, 1)
    }
    function test_configuracoes_diz_nao_salvo() {
        comecar()
        abrirFicha("TelaConfiguracoes", {secao: "loja"})
        compare(frases(), [])
        const c = campo("Nome da loja")
        escrever(c, "9")
        tryCompare(teste, "agora", "Não salvo", 1000, "NAO_DISSE_QUE_MUDOU")
        compare(noAlto(), [], "O_ALTO_REPETE")
        const chave = fila.vivas()[0], vezes = fila.dizer(chave).vezes
        escrever(c, "8765")
        compare(fila.dizer(chave).vezes, vezes)
        aberto()
        foto("configuracoes")
        for (let i = 0; i < 5; ++i) keyClick(Qt.Key_Backspace)
        verify(!tela.alterado)
        tryVerify(() => frases().length === 0, 3000, "FICOU_DEPOIS_DE_DESFAZER")
    }

    // ================================================================== Cada tela que guarda sozinha
    function mexer(qual) {
        if (qual === "TelaPeca") escrever(campo("Nome da peça"), "A")
        else if (qual === "TelaPessoa") escrever(campo("Nome"), "A")
        else if (qual === "TelaOrdem") {
            // Um orçamento abre no resumo. O rascunho retomado já está em edição.
            if (tela.resumo) botao("Alterar").clicked()
            tryVerify(() => !!campo("Carro"))
            escrever(campo("Carro"), "A")
        }
        else if (qual === "TelaCompra") escrever(campo("Frete pago à parte"), "1")
        else if (qual === "TelaVender") tela.adicionar(resumo("a", "Lona"), "1")
        else if (qual === "TelaReceber") tela.marcar("p1", true)
        else if (qual === "TelaDevolucao") tela.destino = "dinheiro"
        else if (qual === "TelaEtiquetas") tela.adicionar("a", "2")
        else if (qual === "TelaCaixa") { botao("Fechar caixa").clicked(); wait(400); keyClick("5") }
    }
    readonly property var telasQueGuardam: ({
        TelaPeca: {props: {produtoId: "p"}, tipo: "peca"},
        TelaPessoa: {props: {pessoaId: "cliente", papel: "cliente"}, tipo: "pessoa"},
        TelaOrdem: {props: {osId: "o"}, tipo: "os"},
        TelaCompra: {props: {compraId: "c"}, tipo: "compra"},
        TelaVender: {props: {}, tipo: "venda"},
        TelaReceber: {props: {clienteInicial: "c"}, tipo: "receber"},
        TelaDevolucao: {props: {vendaId: "v"}, tipo: "devolucao"},
        TelaEtiquetas: {props: {}, tipo: "etiquetas"},
        TelaCaixa: {props: {}, tipo: "caixa"}
    })
    function test_cada_tela_data() { return Object.keys(telasQueGuardam).map(t => ({tag: t})) }
    function test_cada_tela(d) {
        comecar()
        // O Caixa agora informa uma falha na leitura da lista, inclusive ao retomar a contagem.
        if (d.tag === "TelaCaixa") Api.respostas.vendas_listar = {ok:true, dados:[]}
        nucleo.parcelasTeste = [nucleo.parcela("p1"), nucleo.parcela("p2")]
        const como = telasQueGuardam[d.tag]
        abrirFicha(d.tag, como.props)
        passar(900)
        compare(frases(), [], "FALOU_AO_MONTAR")
        mexer(d.tag)
        tryVerify(() => nucleo.guardas.length > 0, 4000, "a tela não guardou")
        tryVerify(() => frases().includes("Guardado às 14:32"), 1000, "NAO_FOI_PARA_O_ABISMO: " + frases())
        compare(frases().length, 1, String(frases()))
        compare(nucleo.guardas[0].tipo, como.tipo)
        verify(!noAlto().includes("Guardado às 14:32") && !noAlto().includes("Não salvo"), "O_ALTO_REPETE: " + noAlto())
        parado()
        foto("cada_" + d.tag)
        // Volta dos Rascunhos: quem acabou de abrir não mudou nada, e nada é anunciado; o alto diz que é um rascunho.
        const estado = nucleo.guardas[nucleo.guardas.length - 1].estado
        for (const j of Array.from(ServicosDaTela.janelinhasAbertas)) j.close()
        tryVerify(() => !ServicosDaTela.temJanelinhaAberta, 2000)
        const alvo = nucleo.guardas[0].alvoId
        abrirFicha(d.tag, Object.assign({}, como.props, {rascunhoRecuperado: {estado: estado, resumo: resumo_("auto", como.tipo, alvo)}}))
        passar(1500)
        compare(frases(), [], "FALOU_AO_MONTAR")
        // Continuou, e guardou: aí sim.
        nucleo.hora = "15:07"
        const antes = nucleo.guardas.length
        if (d.tag === "TelaVender") tela.adicionar(resumo("b", "Outra lona"), "1")
        else if (d.tag === "TelaReceber") tela.marcar("p2", true)
        else if (d.tag === "TelaDevolucao") tela.resto = "dinheiro"
        else if (d.tag === "TelaEtiquetas") tela.adicionar("b", "1")
        else if (d.tag === "TelaCaixa") keyClick("6")
        else mexer(d.tag)
        tryVerify(() => nucleo.guardas.length > antes, 4000)
        tryVerify(() => frases().includes("Guardado às 15:07"), 1500, "NAO_DISSE_DEPOIS_DE_CONTINUAR: " + frases())
    }
    function test_abrir_janelinha_sem_mexer() {
        comecar()
        abrirFicha("TelaReceber", {clienteInicial: "c"})
        botao("Lançar dívida").clicked()
        tryVerify(() => ServicosDaTela.temJanelinhaAberta, 2000)
        passar(1200)
        compare(frases(), [], "FALOU_SEM_MUDANCA")
        keyClick(Qt.Key_Escape)
        tryVerify(() => !ServicosDaTela.temJanelinhaAberta, 2000)
        passar(900)
        compare(frases(), [], "FALOU_SEM_MUDANCA")
    }

    // ================================================================== De quem é o aviso
    function test_nao_vai_para_a_ficha_de_outra_pessoa() {
        comecar()
        abrirFicha("TelaPessoa", {pessoaId: "cliente", papel: "cliente"})
        escrever(campo("Nome"), "B")
        pausar()
        compare(frases(), ["Guardado às 14:32"])
        // Outra ficha por cima, e a volta: nem lá, nem aqui de novo.
        w.abrir("TelaPessoa", {pessoaId: "fornecedor", papel: "fornecedor"})
        compare(frases(), [], "FOI_JUNTO_PARA_OUTRA_FICHA")
        passar(900)
        compare(frases(), [])
        w.voltar()
        tryVerify(() => pilha().currentItem === tela && !pilha().busy, 3000)
        passar(900)
        compare(frases(), [], "REPETIU_NA_VOLTA")
    }
    // O F11 e a troca de usuário mandam todas as telas guardarem, também as que não estão à frente.
    function test_a_tela_de_tras_guarda_calada() {
        comecar()
        abrirFicha("TelaPessoa", {pessoaId: "cliente", papel: "cliente"})
        const deTras = tela
        escrever(campo("Nome"), "B")
        w.abrir("TelaPecas", {})
        tryVerify(() => !pilha().busy, 3000)
        const antes = nucleo.guardas.length
        w.guardarRascunhosDaPilha()
        verify(nucleo.guardas.length > antes)
        passar(300)
        compare(frases(), [], "FALOU_DE_TRAS")
        w.voltar()
        tryVerify(() => pilha().currentItem === deTras && !pilha().busy, 3000)
    }
    function test_trocar_de_cliente_no_receber() {
        comecar()
        nucleo.parcelasTeste = [nucleo.parcela("p1")]
        abrirFicha("TelaReceber", {clienteInicial: "c"})
        tela.marcar("p1", true)
        pausar()
        compare(frases(), ["Guardado às 14:32"])
        tela.abrirCliente("d")
        compare(frases(), [], "FICOU_NO_OUTRO_CLIENTE")
        passar(900)
        compare(frases(), [])
    }
    function test_trocar_de_usuario() {
        comecar()
        Api.respostas.sair = () => { w.estado = {usuario: null, loja: "Loja", caixa: "Caixa 1"}; return ok({}) }
        Api.respostas.estado = () => ok(w.estado)
        abrirFicha("TelaPessoa", {pessoaId: "cliente", papel: "cliente"})
        escrever(campo("Nome"), "B")
        w.trocarUsuario()
        wait(50)
        verify(nucleo.guardas.length > 0, "a troca guarda")
        passar(300)
        compare(frases(), [], "FICOU_PARA_QUEM_ENTRA")
    }

    // ================================================================== A falha
    function test_a_falha_fica_ate_o_clique() {
        comecar()
        nucleo.recusarGuarda = true
        abrirFicha("TelaPeca", {produtoId: "p"})
        const nome = campo("Nome da peça")
        escrever(nome, "A")
        tryCompare(teste, "agora", "Não salvo", 1000)
        pausar()
        const frase = "Não foi possível guardar o rascunho. Guarda recusada"
        compare(frases(), [frase], "A_FALHA_NAO_FOI_DITA")
        compare(pilulas()[0].tipo, "erro")
        compare(mexeu(), 1, "o vão fechou e abriu para trocar o aviso")
        compare(noAlto(), ["Não foi possível guardar"], "enquanto não guarda, o alto continua dizendo")
        parado()
        foto("falha")
        const vezes = fila.dizer(fila.vivas()[0]).vezes
        escrever(nome, "B")
        pausar()
        compare([frases().length, fila.dizer(fila.vivas()[0]).vezes], [1, vezes], "REPETIU_A_CADA_PAUSA")
        // Passou a guardar: a pessoa fica sabendo, e o erro espera o clique dela.
        nucleo.recusarGuarda = false
        escrever(nome, "C")
        pausar()
        compare(frases(), [frase, "Guardado às 14:32"])
        compare(noAlto(), [])
        fila.prazo = 400
        tryVerify(() => frases().length === 1, 3000)
        wait(700)
        compare(frases(), [frase], "O_ERRO_SUMIU_SOZINHO")
        parado()
        wait(320)
        clicarOndeVe(pilulas()[0], 60)
        fechado()
    }
    function test_a_falha_em_cada_guardador_data() { return ["TelaPessoa", "TelaCompra", "TelaVender", "TelaDevolucao"].map(t => ({tag: t})) }
    function test_a_falha_em_cada_guardador(d) {
        comecar()
        nucleo.recusarGuarda = true
        abrirFicha(d.tag, telasQueGuardam[d.tag].props)
        mexer(d.tag)
        tryVerify(() => frases().includes("Não foi possível guardar o rascunho. Guarda recusada"), 3000, "A_FALHA_NAO_FOI_DITA: " + frases())
        compare(frases().length, 1, "DOIS_AVISOS_DA_MESMA_FALHA: " + frases())
        verify(!frases().some(f => f.startsWith("Guardado")))
        compare(nucleo.guardas.length, 0)
    }
    function test_acesso_encerrado_fica_ate_o_clique() {
        comecar()
        const c = Qt.createQmlObject('import QtQuick; import rustinho; RascunhoDaTela { property int fechou: 0; '
                                     + 'janelinhaVinculada: QtObject { property bool visible: true; property string erro: ""; function close() { visible = false } } }', teste)
        c.autorDosCampos = ServicosDaTela.idDaPessoa()
        c.permissaoDaArea = "financeiro"
        Api.respostas.permissao = () => ok({pode: false})
        w.estado = Object.assign({}, w.estado, {usuario: {id: "u1", nome: "Ana", papel: "caixa", gerente: false}})
        c.conferirPainel()
        compare(frases(), ["O acesso a esta área terminou."])
        compare(pilulas()[0].tipo, "erro", "SUMIA_SOZINHO")
        c.destroy()
    }

    // ================================================================== Sem o abismo
    function test_sem_o_abismo_o_alto_diz() {
        comecar()
        w.abismoLigado = false
        ir("TelaPessoa", {pessoaId: "cliente", papel: "cliente"})
        const nome = campo("Nome")
        escrever(nome, "B")
        compare(noAlto(), ["Não salvo"])
        pausar()
        compare(noAlto(), ["Guardado às 14:32", "Não salvo"])
        compare(fila.total, 0)
        verify(!cartao().ativo, "a reserva não ganha cartão")
        nucleo.recusarGuarda = true
        escrever(nome, "C")
        pausar()
        compare(noAlto(), ["Não foi possível guardar", "Não salvo"])
        verify(!cartao().ativo)
        w.abismoLigado = true
    }
    // A janela ficou baixa demais no meio do trabalho, e voltou: um dos dois sempre diz, e nunca os dois.
    function test_o_abismo_deixa_de_servir() {
        comecar()
        abrirFicha("TelaPessoa", {pessoaId: "cliente", papel: "cliente"})
        escrever(campo("Nome"), "B")
        pausar()
        compare(frases(), ["Guardado às 14:32"])
        w.height = 420
        tryVerify(() => !w.abismoServe, 2000)
        wait(100)
        compare(noAlto(), ["Guardado às 14:32", "Não salvo"], "NINGUEM_DIZ")
        compare(fila.total, 0)
        verify(!cartao().ativo, "e o cartão não repete o que o alto diz")
        w.height = 768
        tryVerify(() => w.abismoServe, 2000)
        wait(100)
        compare(noAlto(), [])
    }
}
"""


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(AQUI.parents[1])
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    if fotos:
        os.makedirs(fotos, exist_ok=True)
    with TemporaryDirectory(prefix="rustinho-023-") as pasta:
        try:
            os.environ["QML_IMPORT_PATH"] = partida_real.compilar(raiz, pasta)
        except partida_real.Inconclusivo as e:
            print(f"INCONCLUSIVO: {e}")
            return 2
        return bancada.rodar(raiz, CENA.replace("FOTOS", '"' + fotos + '"'), api=API, extras={**partida_real.TIPOS, "Fichas": FICHAS, "Sistema": SISTEMA},
                             casos=[c if "::" in c else "Guardado023::" + c for c in sys.argv[2:]], tempo=300)


if __name__ == "__main__":
    sys.exit(main())
