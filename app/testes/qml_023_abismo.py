#!/usr/bin/env python3
"""023. O abismo de notificações: os avisos em pílulas dentro do vão que parte a tela, com o Main e a tela partida de verdade.

- o aviso que só informa some sozinho: 5 s no Início e 10 s nas outras telas; o erro e o aviso com botão ficam até o clique;
- quatro avisos (e mais): três à vista, a beirada da vizinha, a roda rola, e nenhum se perde;
- o botão da pílula faz o que promete, e o clique no resto só dispensa;
- o temporário não tem seta: um clique em qualquer parte do vão o fecha; o que espera a pessoa só sai no clique dele;
- quem está digitando continua digitando enquanto o vão abre e fecha; o cursor não sai do campo, e o corte não o parte;
- com o botão do mouse apertado, nada abre nem fecha; nenhum clique cai no botão vizinho;
- com uma janelinha aberta no vão, o aviso continua legível, embaixo dela, e a janelinha, inteira;
- na outra pessoa, os avisos de quem saiu não ficam; o motivo da saída, sim;
- a reserva desligada devolve o cartão do alto; o abismo que deixa de servir passa os avisos a ele, sem perder nenhum;
- a pílula é só a frase e o botão, sem ícone, e a curva dela não tem pontos escuros; a borda não cobre linha nenhuma da tela;
- a lista que uma tela mantém (a entrada dos avisos do Início): no lugar, com dois botões, só com a tela dela na frente;
- os quatro temas, com o vão preto e as bordas na cor de cada um.

Com RUSTINHO_FOTOS=<pasta>, grava as telas como a pessoa as vê. test_fotos usa a janela que cabe em RUSTINHO_MONITOR
(1366x768) na escala de QT_SCALE_FACTOR.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_023_abismo.py [raiz] [Abismo023::caso...]
"""
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402
import partida_real  # noqa: E402
import qml_025_laya as laya  # noqa: E402

CENA = (laya.CENA[:laya.CENA.index("    function test_pecas_arruma_e_espera_a_pessoa_ver()")]
        .replace('name: "Laya025"', 'name: "Abismo023"')
        .replace("grabImage(w.contentItem)", "grabImage(raizDaJanela())")) + r"""
    // ---- O que a pessoa vê ----
    function raizDaJanela() { let r = w.contentItem; while (r.parent) r = r.parent; return r }
    readonly property var fila: w ? w.avisosDoAbismo : null
    readonly property var partida: w ? w.telaPartida : null
    function pilulas() { return partida.pilulas() }
    function pilulaDe(t) { return pilulas().find(p => p.texto === t) || null }
    function frases() { return pilulas().map(p => p.texto) }
    function dosAvisos() { return todos(raizDaJanela(), i => i.objectName === "abismoDosAvisos")[0] }
    // Nada anda, nem falta andar (com uma espera na frente ou o botão do mouse apertado, ele só anda depois).
    function parado() {
        tryVerify(() => !partida.movendo && !partida.descartando && !(dosAvisos() && dosAvisos().assentando)
                        && (partida.assentado !== false || partida.esperar || partida.gesto), 4000, "o abismo não parou")
        wait(30)
    }
    function aberto() { tryVerify(() => partida.aberto, 2000, "o abismo não abriu"); parado() }
    function fechado() { tryVerify(() => !partida.aberto, 3000, "o abismo não fechou"); parado() }
    // O lugar em que a pessoa vê um ponto do item, e o clique dela ali.
    function visto(item, x, y) {
        const p = item.mapToItem(null, x === undefined ? item.width / 2 : x, y === undefined ? item.height / 2 : y)
        return Qt.point(p.x, partida.visto(p.y))
    }
    function clicarOndeVe(item, x, y) { const p = visto(item, x, y); mouseClick(raizDaJanela(), p.x, p.y) }
    function cartao() { return todos(w.contentItem, i => i.objectName === "cartaoDoAviso")[0] }
    function telaFechando() { return todos(w.contentItem, i => i.text === "Guardando o backup antes de fechar…")[0].parent }
    function limpo() {
        w.abismoLigado = true
        Api.esperaTerminou()
        telaFechando().visible = false
        if (w.height < 480) tamanho(1366, 768)
        fila.esvaziar()
        cartao().fila = []
        cartao().ativo = false
        fechado()
        tryCompare(fila.itens, "count", 0, 3000)
        Tema.modoMovimento = "sistema"
        tamanho(1366, 768)
        comBusca(tres)
        Api.repetidaAgora = false
    }
    // Quem encurta o prazo numa prova devolve a conta do Main, e não um número parado.
    function prazoDeSempre() {
        fila.prazo = Qt.binding(() => w.fecharQuandoOAvisoPassar || (pilha().currentItem && pilha().currentItem.objectName === "telaInicio") ? 5000 : 10000)
    }
    function fora() { limpo(); ir("TelaPecas"); wait(60) }
    // Uma tela com um botão em cada altura, e a conta de qual recebeu o clique.
    property var apertados: []
    Component {
        id: telaDeBotoes
        Item {
            property string nomeNaNavegacao: "Prova"
            property alias campo: escrita
            Column {
                Repeater {
                    model: 24
                    Rectangle {
                        required property int index
                        width: 400; height: 30
                        color: index % 2 ? "#ddd" : "#fff"
                        MouseArea { anchors.fill: parent; onClicked: teste.apertados = teste.apertados.concat(index) }
                    }
                }
            }
            TextInput { id: escrita; x: 600; y: 100; width: 300; height: 30 }
        }
    }
    function nosBotoes() {
        limpo()
        apertados = []
        pilha().replace(null, telaDeBotoes, {}, 0)
        tryVerify(() => pilha().currentItem && pilha().currentItem.nomeNaNavegacao === "Prova" && !pilha().busy, 2000)
        tela = pilha().currentItem
        wait(60)
    }

    // ================================================================== Tempo
    function test_informa_some_em_10s_fora_do_inicio() {
        fora()
        w.avisar("Peça cadastrada.", "ok")
        aberto()
        compare(frases(), ["Peça cadastrada."])
        compare(partida.vao, 96)
        const de = Date.now()
        wait(8000)
        compare(frases(), ["Peça cadastrada."], "SUMIU_CEDO")
        tryVerify(() => pilulas().length === 0, 6000, "NAO_SUMIU")
        verify(Date.now() - de >= 8800, "sumiu antes dos 10 s: " + (Date.now() - de))
        compare(fila.fechadoPor, "tempo")
        fechado()
        compare(partida.vao, 0)
    }
    function test_informa_some_em_5s_no_inicio() {
        limpo()
        w.trocarPara("TelaInicio", {})
        tryVerify(() => pilha().currentItem !== null && !pilha().busy, 2000)
        w.avisar("Alterações salvas.", "ok")
        aberto()
        const de = Date.now()
        tryVerify(() => pilulaDe("Alterações salvas.") === null, 9000, "NAO_SUMIU")
        const levou = Date.now() - de
        verify(levou >= 4400 && levou <= 7000, "FORA_DOS_5_S " + levou)
    }
    // Só o "ok" e o "info" sem botão passam sozinhos.
    function test_quem_espera_o_clique() {
        fora()
        fila.prazo = 700
        w.avisar("Nota descartada.", "ok", {botao: "Abrir Compras", destino: {funcao: "TelaCompras"}})
        w.avisar("Confira a impressora.", "acao")
        aberto()
        wait(2200)
        compare(frases(), ["Nota descartada.", "Confira a impressora."], "SAIU_SEM_O_CLIQUE")
        prazoDeSempre()
    }
    // O mesmo aviso outra vez recomeça o tempo dele.
    function test_o_repetido_renova_o_tempo() {
        fora()
        fila.prazo = 2000
        w.avisar("Copiado.", "info")
        aberto()
        wait(1300)
        w.avisar("Copiado.", "info")
        wait(1300)
        compare(frases(), ["Copiado."], "NAO_RENOVOU_O_TEMPO")
        tryVerify(() => fila.total === 0, 4000)
        prazoDeSempre()
    }
    function test_erro_fica_ate_o_clique() {
        fora()
        w.avisar("Não consegui imprimir. Veja se a impressora está ligada.", "erro")
        aberto()
        wait(12000)
        compare(pilulas().length, 1, "O_ERRO_SUMIU_SOZINHO")
        // Trocar de tela, abrir e fechar uma janelinha e fazer dar certo não o tiram; fora da tela dele, diz de onde veio.
        ir("TelaVender")
        compare(pilulas().length, 1, "O_ERRO_SAIU_COM_A_TELA")
        compare(pilulas()[0].frase, "Peças · Não consegui imprimir. Veja se a impressora está ligada.")
        w.avisar("Copiado.", "ok")
        parado()
        compare(pilulas().length, 2)
        foto("erro_e_outro_aviso")
        clicarOndeVe(pilulaDe("Não consegui imprimir. Veja se a impressora está ligada."), 60)
        tryVerify(() => pilulas().length === 1, 1000, "O_CLIQUE_NAO_DISPENSOU")
        compare(frases(), ["Copiado."])
        // Errou de novo, aparece de novo; e o mesmo erro duas vezes não empilha.
        w.avisar("Não consegui imprimir. Veja se a impressora está ligada.", "erro")
        w.avisar("Não consegui imprimir. Veja se a impressora está ligada.", "erro")
        compare(fila.total, 2, "EMPILHOU_O_MESMO_ERRO")
    }
    function test_o_mouse_em_cima_segura_o_tempo_so_se_ele_mexer() {
        fora()
        const y = partida.corte + 40
        mouseMove(raizDaJanela(), 683, y)
        w.avisar("Copiado.", "info")
        aberto()
        // Parado onde já estava: não conta como leitura.
        verify(!pilulas()[0].lendo, "O_MOUSE_PARADO_SEGUROU")
        mouseMove(raizDaJanela(), 690, y)
        mouseMove(raizDaJanela(), 700, y + 4)
        tryVerify(() => pilulas()[0].lendo, 1000, "O_MOUSE_EM_CIMA_NAO_SEGUROU")
        fila.prazo = 700
        wait(1500)
        compare(pilulas().length, 1, "SUMIU_COM_O_MOUSE_EM_CIMA")
        mouseMove(raizDaJanela(), 100, 100)
        tryVerify(() => pilulas().length === 0, 3000)
        prazoDeSempre()
    }

    // ================================================================== Fila
    function test_quatro_avisos_nenhum_se_perde() {
        fora()
        const quatro = ["Primeiro.", "Segundo.", "Terceiro.", "Quarto."]
        for (const t of quatro) w.avisar(t, "info")
        aberto()
        compare(frases(), quatro)
        compare(partida.vao, 236, "três à vista, e não quatro")
        const abismo = dosAvisos()
        const nomes = () => abismo.aVista().map(c => fila.dizer(c).texto)
        const lista = todos(raizDaJanela(), i => i.objectName === "listaDosAvisos")[0]
        tryVerify(() => nomes().join() === "Segundo.,Terceiro.,Quarto.", 1500, "A_LISTA_NAO_FOI_AO_ULTIMO " + nomes() + " em " + lista.contentY)
        // A beirada da anterior: 8 px dela no alto do vão.
        tryCompare(lista, "contentY", 70 - 18, 1000)
        foto("tres_com_beirada")
        const meio = visto(pilulaDe("Terceiro."))
        mouseWheel(raizDaJanela(), meio.x, meio.y, 0, 120)
        tryVerify(() => nomes().join() === "Primeiro.,Segundo.,Terceiro.", 2000, "A_RODA_NAO_ROLOU " + nomes())
        // Clique na beirada: traz a vizinha, sem dispensar o que ninguém leu.
        parado()
        const p = pilulaDe("Quarto."), beira = visto(p, p.width / 2, 3)
        mouseClick(raizDaJanela(), beira.x, beira.y)
        tryVerify(() => nomes().includes("Quarto."), 2000)
        compare(fila.total, 4, "DISPENSOU_PELA_BEIRADA")
        // Os quatro passam pela vista pelo tempo deles, e só então saem.
        fila.prazo = 1200
        tryVerify(() => frases().length < 4, 5000)
        verify(frases().includes("Primeiro."), "SAIU_O_QUE_NINGUEM_VIU")
        tryVerify(() => frases().join() === "Primeiro.", 1000, "sobrou outro: " + frases())
        tryVerify(() => nomes().includes("Primeiro."), 2000, "O_PRIMEIRO_NAO_VOLTOU")
        wait(300)
        compare(frases(), ["Primeiro."], "o que ficou escondido tem o tempo inteiro dele")
        tryVerify(() => fila.total === 0, 5000)
        prazoDeSempre()
        fechado()
    }
    function test_muitos_erros_e_arrastar_nao_dispensa() {
        fora()
        for (let i = 1; i <= 9; ++i) w.avisar("Erro " + i + ".", "erro")
        aberto()
        compare(fila.total, 9)
        compare(partida.vao, 236)
        const p = visto(pilulaDe("Erro 8."))
        const raiz = raizDaJanela(), lista = todos(raiz, i => i.objectName === "listaDosAvisos")[0], antes = lista.contentY
        foto("beirada_em_cima")
        mousePress(raiz, p.x, p.y)
        for (let i = 1; i <= 12; ++i) mouseMove(raiz, p.x, p.y + i * 8, 10)
        verify(lista.contentY < antes - 40, "O_ARRASTO_NAO_ANDOU " + antes + " " + lista.contentY)
        mouseRelease(raiz, p.x, p.y + 96)
        wait(600)
        compare(fila.total, 9, "ARRASTAR_DISPENSOU")
        // Um a um, do que está à vista, todos saem com um clique.
        for (let n = 9; n > 0; --n) {
            parado()
            const abismo = dosAvisos()
            tryVerify(() => abismo.aVista().length === Math.min(3, n), 2000)
            clicarOndeVe(pilulas().find(x => x.chave === abismo.aVista()[0]), 60)
            tryCompare(fila, "total", n - 1, 2000)
        }
        fechado()
    }
    // ---- Um clique em qualquer parte do vão (dono, 30/12/2026) ----
    function setasNoVao() { return todos(dosAvisos(), i => i.objectName === "setaDeRetorno" && aVista(i)) }
    // Um ponto do preto, longe das pílulas: no canto da esquerda, onde a seta ficava, e embaixo, à direita.
    function clicarNoPreto(canto) {
        parado()
        const y = canto === "esquerda" ? partida.corteAgora + 26 : partida.corteAgora + partida.vao - 6
        mouseClick(raizDaJanela(), canto === "esquerda" ? 30 : raizDaJanela().width - 40, y)
    }
    function test_clique_no_preto_fecha_o_temporario_data() { return [{tag: "esquerda"}, {tag: "direita"}] }
    function test_clique_no_preto_fecha_o_temporario(d) {
        fora()
        w.avisar("Peça cadastrada.", "ok")
        aberto()
        compare(setasNoVao().length, 0, "SETA_NO_TEMPORARIO")
        foto("temporario_sem_seta")
        const aqui = pilha().currentItem
        clicarNoPreto(d.tag)
        fechado()
        compare(fila.total, 0, "NAO_FECHOU")
        compare(pilha().currentItem, aqui, "O_CLIQUE_CAIU_NA_TELA")
    }
    // Vários juntos: saem os temporários à vista, de uma vez; o erro, o que tem botão e o que volta em 45 minutos ficam, e cada
    // um sai sozinho no clique dele.
    function test_clique_so_leva_os_temporarios_data() { return [{tag: "no preto"}, {tag: "na pílula"}] }
    function test_clique_so_leva_os_temporarios(d) {
        fora()
        fila.manter("inicio.boleto", "1 conta vence hoje.", "acao", {})
        w.avisar("Peça cadastrada.", "ok")
        w.avisar("O valor não confere.", "erro")
        aberto()
        compare(setasNoVao().length, 0, "SETA_NOS_AVISOS")
        if (d.tag === "no preto") clicarNoPreto("direita")
        else clicarOndeVe(pilulaDe("Peça cadastrada."), 60)
        tryCompare(fila, "total", 2, 2000)
        compare(frases(), ["1 conta vence hoje.", "O valor não confere."], "LEVOU_O_QUE_ESPERA")
        // Só restam os que esperam a pessoa: o preto não os fecha.
        clicarNoPreto("direita")
        wait(400)
        compare(fila.total, 2, "O_PRETO_FECHOU_O_QUE_ESPERA")
        parado()
        clicarOndeVe(pilulaDe("1 conta vence hoje."), 60)
        tryCompare(fila, "total", 1, 2000)
        compare(frases(), ["O valor não confere."], "FECHOU_OUTRO_JUNTO")
        parado()
        clicarOndeVe(pilulaDe("O valor não confere."), 60)
        fechado()
    }
    // O Esc faz o que a seta à vista faz. O aviso não tem seta: fora do Início, quem aperta Esc sai da tela, e nem o aviso de
    // erro nem o vão ainda em movimento seguram a pessoa.
    function test_esc_sai_da_tela_com_aviso_data() {
        return [{tag: "temporário", tipo: "info"}, {tag: "de erro", tipo: "erro"}, {tag: "com o vão subindo", tipo: "erro", jaDescendo: true}]
    }
    function test_esc_sai_da_tela_com_aviso(d) {
        fora()
        const aqui = pilha().currentItem, fundo = pilha().depth
        w.avisar("Confira a impressora.", d.tipo)
        if (d.jaDescendo) tryVerify(() => partida.movendo, 1000)
        else aberto()
        keyClick(Qt.Key_Escape)
        tryVerify(() => pilha().depth === fundo - 1 && pilha().currentItem !== aqui, 2000, "O_AVISO_SEGUROU_O_ESC")
        compare(fila.total, 1, "O_ESC_DISPENSOU_O_AVISO")
    }
    // No Início não há para onde voltar: ali o Esc cuida dos avisos.
    function noInicio() { limpo(); w.trocarPara("TelaInicio", {}); tryVerify(() => pilha().depth === 1 && !pilha().busy && pilha().currentItem.objectName === "telaInicio", 3000); wait(60) }
    function test_esc_no_temporario() {
        noInicio()
        const aqui = pilha().currentItem
        w.avisar("Copiado.", "info")
        w.avisar("Confira a impressora.", "erro")
        aberto()
        keyClick(Qt.Key_Escape)
        tryCompare(fila, "total", 1, 1000, "O_ESC_NAO_FECHOU_O_TEMPORARIO")
        parado()
        compare(frases(), ["Confira a impressora."])
        compare(pilha().currentItem, aqui)
    }
    function test_escolhe_uma_pilula_pelo_teclado_data() {
        return [[1366, 768], [340, 480]].map(t => ({tag: t.join("x"), t: t}))
    }
    function test_escolhe_uma_pilula_pelo_teclado(d) {
        noInicio()
        tamanho(...d.t)
        const aqui = pilha().currentItem
        let fez = 0
        fila.manter("inicio.boleto", "1 conta vence hoje.", "acao", {})
        w.avisar("Confira a impressora.", "erro", {botao: "Repetir", acao: () => ++fez})
        aberto()
        keyClick(Qt.Key_Escape)
        wait(100)
        compare(fila.total, 2, "O_ESC_DISPENSOU_SEM_ESCOLHER")
        compare(pilha().currentItem, aqui, "O_ESC_CHEGOU_A_TELA")
        verify(pilulas().some(p => p.activeFocus), "NENHUMA_PILULA_COM_FOCO")
        if (dosAvisos().aVista().length > 1) keyClick(Qt.Key_Tab)
        verify(pilulaDe("Confira a impressora.").activeFocus)
        foto("pilula_com_foco_" + d.tag)
        keyClick(Qt.Key_Return)
        tryCompare(fila, "total", 1, 1500)
        parado()
        compare([frases(), fez], [["1 conta vence hoje."], 0])
        verify(!pilulas().some(p => p.activeFocus), "O_FOCO_NAO_VOLTOU_A_TELA")
        keyClick(Qt.Key_Escape)
        keyClick(Qt.Key_Space)
        fechado()
        compare([fila.total, pilha().currentItem], [0, aqui])
    }
    // Quatro temporários: o clique fecha os três que se leem, e o que ainda não apareceu vem à vista.
    function test_clique_nao_leva_o_que_ninguem_viu() {
        fora()
        for (const t of ["Primeiro.", "Segundo.", "Terceiro.", "Quarto."]) w.avisar(t, "info")
        aberto()
        tryVerify(() => dosAvisos().aVista().length === 3 && frases().length === 4, 2000)
        clicarNoPreto("direita")
        tryCompare(fila, "total", 1, 2000)
        compare(frases(), ["Primeiro."], "SAIU_O_QUE_NINGUEM_VIU")
        clicarNoPreto("esquerda")
        fechado()
    }
    function test_clique_duplo_dispensa_uma_so() {
        fora()
        for (let i = 1; i <= 5; ++i) w.avisar("Erro " + i + ".", "erro")
        aberto()
        const p = visto(pilulaDe("Erro 4."), 60)
        for (let i = 0; i < 6; ++i) { mouseClick(raizDaJanela(), p.x, p.y); wait(35) }
        parado()
        compare(fila.total, 4, "O_CLIQUE_DUPLO_DISPENSOU_OUTRO")
        verify(!frases().includes("Erro 4."))
    }
    function test_o_ok_nao_esconde_o_erro() {
        fora()
        w.avisar("O valor não confere.", "erro")
        for (const t of ["Um.", "Dois.", "Três."]) w.avisar(t, "ok")
        aberto()
        const abismo = dosAvisos()
        verify(abismo.aVista().map(c => fila.dizer(c).texto).includes("O valor não confere."), "O_ERRO_SAIU_DA_VISTA")
        compare(fila.total, 4)
    }
    // Com um erro no alto e outros dois que esperam o clique, o aviso que passa aparece, conta o tempo dele e sai.
    function test_o_passageiro_nao_fica_preso_data() { return [{tag: "tres erros", outros: "erro"}, {tag: "erro e dois com ação", outros: "acao"}] }
    function test_o_passageiro_nao_fica_preso(d) {
        fora()
        fila.prazo = 1500
        // O mouse parado no lugar do vão: a lista anda embaixo dele, e isso não é leitura.
        mouseMove(raizDaJanela(), 683, partida.corte + 190)
        w.avisar("O valor não confere.", "erro")
        w.avisar("Falta o preço do pivô.", d.outros)
        w.avisar("Confira a impressora.", d.outros)
        aberto()
        w.avisar("Copiado.", "ok")
        parado()
        const nomes = () => dosAvisos().aVista().map(c => fila.dizer(c).texto)
        tryVerify(() => nomes().includes("Copiado."), 1000, "O_PASSAGEIRO_FICOU_ESCONDIDO " + nomes())
        tryVerify(() => fila.total === 3, 5000, "O_PASSAGEIRO_NAO_SAIU")
        tryVerify(() => nomes().includes("O valor não confere."), 1500, "O_ERRO_NAO_VOLTOU")
        prazoDeSempre()
    }
    // Um, dois e três avisos: o vão cresce e a tela se parte sempre no mesmo lugar.
    function test_o_mesmo_corte_com_um_dois_e_tres() {
        fora()
        for (const [frase, vao] of [["Primeiro.", 96], ["Segundo.", 166], ["Terceiro.", 236]]) {
            w.avisar(frase, "erro")
            aberto()
            tryCompare(partida, "vao", vao, 1000)
            compare(partida.corteAgora, 460, "O_CORTE_ANDOU com " + vao)
        }
    }
    // Um deles com duas linhas: continuam três à vista, e ainda há tela embaixo.
    function test_tres_com_um_de_duas_linhas() {
        fora()
        const comprida = "Não consegui imprimir a etiqueta do pivô da suspensão dianteira. Veja se a impressora da oficina está ligada, com papel e sem aviso."
        w.avisar("O valor não confere.", "erro")
        w.avisar(comprida, "erro")
        w.avisar("Falta o preço do pivô.", "erro")
        aberto()
        compare(todos(pilulaDe(comprida), i => i.objectName === "fraseDoAviso")[0].lineCount, 2)
        const abismo = dosAvisos()
        compare([abismo.cabem, abismo.aVista().length], [3, 3], "SO_CABEM_DOIS")
        verify(partida.corteAgora + partida.vao <= 768 - 16)
        compare(partida.corteAgora, 460)
        foto("tres_uma_de_duas_linhas")
    }
    // Quem fica não é cortado nem empurrado enquanto o de cima se apaga.
    function test_o_de_baixo_nao_pisca_data() {
        return [{tag: "do mesmo tamanho", cima: "O valor não confere."},
                {tag: "o de cima mais largo", cima: "Não consegui imprimir o recibo. Veja se a impressora está ligada e com papel."}]
    }
    function test_o_de_baixo_nao_pisca(d) {
        fora()
        w.avisar(d.cima, "erro")
        w.avisar("Copiado.", "erro")
        aberto()
        const baixo = pilulaDe("Copiado."), casa = dosAvisos()
        let pior = -1000
        const passos = [], subiu = () => passos.push(Math.round(baixo.y))
        baixo.yChanged.connect(subiu)
        const olhar = () => pior = Math.max(pior, baixo.mapToItem(casa, 0, baixo.height).y - partida.vao)
        baixo.yChanged.connect(olhar)
        partida.vaoChanged.connect(olhar)
        clicarOndeVe(pilulaDe(d.cima), 60)
        for (let i = 0; i < 60; ++i) { olhar(); wait(8) }
        partida.vaoChanged.disconnect(olhar)
        verify(pior <= 0, "O_DE_BAIXO_FOI_CORTADO " + pior.toFixed(1))
        verify(passos.length >= 3, "O_DE_BAIXO_SALTOU " + passos)
        parado()
        compare(partida.vao, 96)
    }
    // A que é mais alta que o vão: a roda anda por dentro dela, e um aviso novo não leva a pessoa de volta ao começo.
    function test_a_roda_le_o_resto() {
        fora()
        tamanho(400, 700)
        const longa = "A copa do cabeçote não entrou porque a nota traz o mesmo código em três peças diferentes. ".repeat(8).trim()
        w.avisar(longa, "erro")
        aberto()
        const p = pilulaDe(longa), lista = todos(raizDaJanela(), i => i.objectName === "listaDosAvisos")[0], m = visto(p, 100, 60)
        verify(p.height + 36 > lista.height + 100, "a frase cabe: " + p.height)
        foto("roda_no_comeco")
        let antes = lista.contentY
        mouseWheel(raizDaJanela(), m.x, m.y, 0, -120)
        tryVerify(() => lista.contentY > antes + 30, 1500, "A_RODA_NAO_ANDOU_NA_PILULA")
        for (let i = 0; i < 20; ++i) { mouseWheel(raizDaJanela(), m.x, m.y, 0, -120); wait(20) }
        parado()
        tryVerify(() => lista.contentY + lista.height >= p.y + p.height, 1500, "O_FIM_DA_FRASE_NAO_APARECE")
        foto("roda_no_fim")
        antes = lista.contentY
        fila.prazo = 700
        w.avisar("Copiado.", "info")
        tryVerify(() => fila.total === 2, 1000)
        tryVerify(() => fila.total === 1, 5000)
        parado()
        tryVerify(() => Math.abs(lista.contentY - antes) < 2, 2000, "VOLTOU_AO_COMECO " + lista.contentY + " " + antes)
        for (let i = 0; i < 20; ++i) { mouseWheel(raizDaJanela(), m.x, m.y, 0, 120); wait(20) }
        tryCompare(lista, "contentY", -18, 1500)
        prazoDeSempre()
    }
    function test_frase_comprida_aparece_inteira() {
        fora()
        const longa = "A copa do cabeçote não entrou porque a nota traz o mesmo código em três peças diferentes. ".repeat(4).trim()
        w.avisar(longa, "erro")
        aberto()
        const p = pilulas()[0], letra = todos(p, i => i.objectName === "fraseDoAviso")[0]
        verify(!letra.truncated && letra.lineCount > 1)
        verify(letra.height <= p.height, "a frase passa da pílula")
        verify(partida.vao >= p.height + 30, "a pílula não cabe no vão")
        foto("frase_comprida")
        tamanho(400, 700)
        parado()
        verify(p.width <= 400 - 28 + 0.5 && letra.lineCount > 4)
        foto("frase_comprida_estreita")
    }

    // ================================================================== Botão
    function test_botao_da_pilula() {
        fora()
        let vezes = 0
        w.avisar("Essa pendência mudou em outro caixa.", "acao", {botao: "Conferir de novo", acao: () => ++vezes, assunto: "prova"})
        aberto()
        wait(11000)
        compare(pilulas().length, 1, "O_AVISO_COM_BOTAO_SUMIU_SOZINHO")
        foto("com_botao")
        const b = todos(pilulas()[0], i => i.objectName === "botaoDoAviso")[0]
        const antes = w.activeFocusItem
        clicarOndeVe(b)
        compare(vezes, 1, "O_BOTAO_NAO_AGIU")
        compare(w.activeFocusItem, antes, "O_BOTAO_TOMOU_O_FOCO")
        tryCompare(fila, "total", 0)
        // O clique no resto só dispensa.
        w.avisar("Essa pendência mudou em outro caixa.", "acao", {botao: "Conferir de novo", acao: () => ++vezes})
        aberto()
        clicarOndeVe(pilulas()[0], 60)
        tryCompare(fila, "total", 0)
        compare(vezes, 1, "DISPENSAR_AGIU")
        // O destino é uma tela, e continua valendo depois que a tela que avisou sai.
        w.avisar("Nota descartada.", "ok", {botao: "Abrir Compras", destino: {funcao: "TelaCompras"}})
        aberto()
        ir("TelaVender")
        compare(todos(pilulas()[0], i => i.objectName === "botaoDoAviso")[0].visible, true)
        clicarOndeVe(todos(pilulas()[0], i => i.objectName === "botaoDoAviso")[0])
        tryVerify(() => String(pilha().currentItem).includes("TelaCompras"), 3000, "O_DESTINO_NAO_ABRIU")
        tryCompare(fila, "total", 0)
        // A função é da tela que saiu: a frase fica, sem o botão.
        w.avisar("Não deu para abrir as funções.", "erro", {botao: "Tentar de novo", acao: () => ++vezes})
        aberto()
        ir("TelaVender")
        tryVerify(() => !todos(pilulaDe("Não deu para abrir as funções."), i => i.objectName === "botaoDoAviso")[0].visible, 2000, "O_BOTAO_DE_TELA_MORTA_FICOU")
        verify(pilulaDe("Não deu para abrir as funções."), "A_FRASE_SAIU_COM_A_TELA")
        // Um botão que quebra não derruba nada: vira outro aviso.
        w.avisar("Outra coisa.", "acao", {botao: "Ir", acao: () => { throw new Error("prova") }})
        parado()
        clicarOndeVe(todos(pilulaDe("Outra coisa."), i => i.objectName === "botaoDoAviso")[0])
        tryVerify(() => frases().includes("Não deu para continuar daqui. Abra a tela de novo."), 1000)
    }

    // O botão que leva a outra tela, com uma janelinha aberta: a que se guarda fecha antes, e a tela não abre atrás dela. A que
    // pergunta algo, ou não conseguiu guardar, fica, e o aviso também.
    Component {
        id: janelinhaDeProva
        Painel { titulo: "Prova"; soInforma: true; contentItem: Item { implicitWidth: 300; implicitHeight: 120 } }
    }
    function test_o_destino_nao_abre_atras_da_janelinha() {
        fora()
        const abertas = () => Array.from(ServicosDaTela.janelinhasAbertas).length
        // Com a janelinha no vão, aparece um aviso de cada vez: a pessoa rola até ele.
        const noBotao = () => {
            parado()
            dosAvisos().rolarAte(frases().indexOf("Nota descartada."))
            wait(400)
            parado()
            clicarOndeVe(todos(pilulaDe("Nota descartada."), i => i.objectName === "botaoDoAviso")[0])
        }
        const emCompras = () => String(pilha().currentItem).includes("TelaCompras")
        const j = janelinhaDeProva.createObject(tela)
        let deixa = false, guardou = 0
        if (j.darLugar !== undefined)
            j.darLugar = () => { ++guardou; return deixa }
        j.open()
        tryCompare(j, "opened", true)
        w.avisar("Nota descartada.", "ok", {botao: "Abrir Compras", destino: {funcao: "TelaCompras"}})
        aberto()
        noBotao()
        wait(300)
        compare([emCompras(), j.opened, frases().includes("Nota descartada.")], [false, true, true], "SAIU_SEM_GUARDAR")
        // Uma pergunta por cima, sem resposta: idem, e a janelinha de baixo nem é consultada.
        deixa = true
        w.confirmar("Apagar a peça?", "Ela sai do cadastro.", "Apagar", () => {}, "perigo")
        tryVerify(() => abertas() === 2, 2000)
        noBotao()
        wait(300)
        compare([emCompras(), abertas(), frases().includes("Nota descartada."), guardou], [false, 2, true, 1], "PASSOU_POR_CIMA_DA_PERGUNTA")
        verify(frases().includes("Primeiro feche a janelinha que está aberta."), "NAO_DISSE_POR_QUE")
        parado()
        keyClick(Qt.Key_Escape)
        tryVerify(() => abertas() === 1, 2000)
        noBotao()
        tryVerify(emCompras, 3000, "O_DESTINO_NAO_ABRIU")
        tryCompare(j, "visible", false, 2000)
        compare([abertas(), frases().includes("Nota descartada.")], [0, false], "ABRIU_ATRAS_DA_JANELINHA")
        j.destroy()
    }

    // ================================================================== Digitação, foco e corte
    function test_digitar_enquanto_abre_e_fecha() {
        nosBotoes()
        tela.campo.forceActiveFocus()
        const escrito = "abcdefghijklmnopqrstuvwxyz"
        w.avisar("Copiado.", "info")
        for (let i = 0; i < 13; ++i) { keyClick(escrito[i]); wait(25) }
        aberto()
        verify(tela.campo.activeFocus, "O_ABISMO_TOMOU_O_FOCO")
        fila.esvaziar()
        for (let i = 13; i < 26; ++i) { keyClick(escrito[i]); wait(25) }
        fechado()
        compare(tela.campo.text, escrito, "PERDEU_LETRAS")
        verify(tela.campo.activeFocus)
        // O Esc continua sendo da tela, e não do aviso.
        w.avisar("O valor não confere.", "erro")
        aberto()
        keyClick(Qt.Key_Escape)
        wait(100)
        compare(fila.total, 1, "O_ESC_DISPENSOU")
    }
    function test_o_corte_nao_parte_o_campo_em_uso() {
        nosBotoes()
        const normal = partida.corte
        compare(normal, 768 - 308)
        tela.campo.y = normal - 12
        tela.campo.forceActiveFocus()
        w.avisar("O valor não confere.", "erro")
        aberto()
        const de = tela.campo.mapToItem(null, 0, 0).y
        verify(partida.corteAgora >= de + tela.campo.height, "O_CORTE_PASSA_PELO_CAMPO " + partida.corteAgora)
        compare(partida.visto(de), de, "o campo saiu do lugar")
        verify(partida.corteAgora + partida.vao <= 768 - 40)
        // Sem o campo, o lugar é sempre o mesmo.
        tela.campo.focus = false
        pilha().forceActiveFocus()
        tryCompare(partida, "corteAgora", normal, 2000)
    }
    function test_o_que_esta_acima_nao_se_mexe() {
        nosBotoes()
        const ys = () => { const l = []; for (let i = 0; i < 15; ++i) l.push(visto(tela.children[0].children[i], 0, 0).y); return l.join() }
        const antes = ys()
        w.avisar("O valor não confere.", "erro")
        for (let i = 0; i < 10; ++i) { wait(20); compare(ys(), antes, "O_QUE_ESTA_ACIMA_ANDOU") }
        aberto()
        compare(ys(), antes)
        // E, embaixo do corte, desceu exatamente a altura do vão.
        const l = tela.children[0].children[20]
        compare(visto(l, 0, 0).y, l.mapToItem(null, 0, 0).y + partida.vao)
    }

    // ================================================================== Cliques
    function test_espera_soltar_o_botao() {
        nosBotoes()
        const raiz = raizDaJanela()
        mousePress(raiz, 100, 100)
        w.avisar("O valor não confere.", "erro")
        wait(600)
        compare(partida.vao, 0, "ABRIU_COM_O_BOTAO_APERTADO")
        mouseRelease(raiz, 100, 100)
        compare(apertados, [Math.floor((100 - tela.mapToItem(null, 0, 0).y) / 30)], "o clique foi para outro lugar")
        aberto()
        compare(partida.vao, 96)
        mousePress(raiz, 100, 160)
        fila.esvaziar()
        wait(600)
        compare(partida.vao, 96, "FECHOU_COM_O_BOTAO_APERTADO")
        mouseRelease(raiz, 100, 160)
        fechado()
    }
    function test_cada_clique_cai_no_que_se_ve() {
        nosBotoes()
        w.avisar("O valor não confere.", "erro")
        w.avisar("Outro.", "erro")
        aberto()
        const raiz = raizDaJanela(), topo = tela.mapToItem(null, 0, 0).y
        for (let y = 5; y < 768; y += 17) {
            apertados = []
            mouseClick(raiz, 60, y)
            const noVao = y >= partida.corteAgora && y < partida.corteAgora + partida.vao
            const dentro = y < partida.corteAgora ? y : y - partida.vao
            const i = Math.floor((dentro - topo) / 30)
            compare(apertados, noVao || i < 0 || i > 23 ? [] : [i], "CLIQUE_ERRADO em " + y)
        }
        compare(fila.total, 2, "um clique no preto dispensou")
        // No meio do movimento, o clique não vai para lugar nenhum.
        apertados = []
        fila.esvaziar()
        tryVerify(() => partida.movendo, 1000)
        mouseClick(raiz, 60, 700)
        fechado()
        compare(apertados, [], "O_CLIQUE_NO_MOVIMENTO_VALEU")
    }

    // ================================================================== Janelinha e espera
    function test_janelinha_aberta() {
        fora()
        let confirmou = 0
        w.confirmar("Apagar a peça?", "Ela sai do cadastro, e as vendas continuam.", "Apagar", () => ++confirmou, "perigo")
        tryVerify(() => Array.from(ServicosDaTela.janelinhasAbertas).length === 1, 2000)
        w.avisar("Enviado para a impressora.", "ok")
        w.avisar("O valor não confere.", "erro")
        aberto()
        // Desde 30/12/2026 (dono), ela abre dentro do vão, com os avisos embaixo (qml_janelinha_no_vao.py).
        const j = Array.from(ServicosDaTela.janelinhasAbertas)[0]
        const fundo = j.background.mapToItem(null, 0, 0).y, pilula = pilulaDe("O valor não confere.").mapToItem(null, 0, 0).y
        verify(fundo >= partida.corteAgora && fundo + j.height <= pilula && pilula < partida.corteAgora + partida.vao, "A_JANELINHA_NAO_ESTA_INTEIRA")
        foto("com_janelinha")
        // O clique chega à pílula mesmo com a janelinha por cima da tela, e não fecha a janelinha.
        clicarOndeVe(pilulaDe("O valor não confere."), 60)
        tryCompare(fila, "total", 1)
        verify(j.opened, "O_CLIQUE_NA_PILULA_FECHOU_A_JANELINHA")
        parado()
        const apagar = todos(j.contentItem.parent, i => i.text === "Apagar" && i.clicked && i.visible)[0]
        clicarOndeVe(apagar)
        compare(confirmou, 1, "O_BOTAO_DA_JANELINHA_FALHOU")
        // Fechou: o vão volta ao lugar de sempre.
        tryVerify(() => Array.from(ServicosDaTela.janelinhasAbertas).length === 0)
        tryCompare(partida, "corteAgora", partida.corte, 3000)
        compare(fila.total, 1)
    }
    // Os avisos já estavam no vão quando a janelinha abriu: eles vão com o vão para o pé, e nada fica cortado.
    function test_a_janelinha_abre_depois_do_aviso() {
        fora()
        for (const t of ["O valor não confere.", "Falta o preço do pivô.", "Confira a impressora."]) w.avisar(t, "erro")
        aberto()
        compare(partida.corteAgora, 460)
        w.confirmar("Apagar a peça?", "Ela sai do cadastro, e as vendas continuam.", "Apagar", () => {}, "perigo")
        tryVerify(() => Array.from(ServicosDaTela.janelinhasAbertas).length === 1, 2000)
        // Dono, 30/12/2026: ela abre no próprio vão, em cima dos avisos, que passam a um de cada vez. Nenhum se perde.
        const j = Array.from(ServicosDaTela.janelinhasAbertas)[0]
        tryVerify(() => j.opened, 2000)
        parado()
        const fundo = j.background.mapToItem(null, 0, 0).y, pe = fundo + j.background.height
        verify(fundo >= partida.corteAgora && pe <= partida.corteAgora + partida.vao, "A_JANELINHA_NAO_ESTA_INTEIRA")
        compare([fila.total, dosAvisos().aVista().length], [3, 1])
        const p = pilulas().find(p => p.chave === dosAvisos().aVista()[0]), y = p.mapToItem(null, 0, 0).y
        verify(y >= pe && y + p.height <= partida.corteAgora + partida.vao && partida.corteAgora + partida.vao <= 768, "A_PILULA_NAO_ESTA_INTEIRA " + p.texto)
        foto("janelinha_com_tres")
        clicarOndeVe(p, 60)
        tryCompare(fila, "total", 2)
        verify(j.opened, "O_AVISO_LEVOU_A_JANELINHA")
    }
    // Com a barra de espera ou o "Guardando o backup" na tela, nenhum clique vale no abismo, como na tela.
    function test_nada_se_clica_na_espera_data() { return [{tag: "espera"}, {tag: "fechando"}] }
    function test_nada_se_clica_na_espera(d) {
        fora()
        let agiu = 0
        w.avisar("Não deu para ler o XML.", "erro", {botao: "Tentar de novo", acao: () => ++agiu})
        aberto()
        const por = sim => { if (d.tag === "fechando") telaFechando().visible = sim; else if (sim) Api.esperaComecou("Importando…"); else Api.esperaTerminou() }
        const p = pilulas()[0], botao = todos(p, i => i.objectName === "botaoDoAviso")[0]
        por(true)
        wait(400)
        clicarOndeVe(p, 60)
        wait(350)
        compare(fila.total, 1, "O_CLIQUE_DISPENSOU_NA_ESPERA")
        clicarOndeVe(botao)
        wait(50)
        compare([agiu, fila.total], [0, 1], "O_BOTAO_AGIU_NA_ESPERA")
        por(false)
        parado()
        clicarOndeVe(botao)
        compare(agiu, 1, "O_BOTAO_NAO_VOLTOU")
    }
    function test_espera_na_frente() {
        fora()
        Api.esperaComecou("Importando 12 arquivos…")
        w.avisar("Importei 12 arquivos.", "ok")
        wait(500)
        compare(partida.vao, 0, "ABRIU_POR_BAIXO_DA_ESPERA")
        Api.esperaTerminou()
        aberto()
        compare(frases(), ["Importei 12 arquivos."])
    }

    // ================================================================== De que tela é o aviso
    function test_de_que_tela_e() {
        // Avisado junto com a volta, é da tela de chegada.
        fora()
        w.abrir("TelaVender", {})
        tryVerify(() => String(pilha().currentItem).includes("TelaVender") && !pilha().busy, 3000)
        w.avisar("Essa peça não existe mais.", "erro")
        w.voltar()
        aberto()
        tryVerify(() => String(pilha().currentItem).includes("TelaPecas") && !pilha().busy, 3000)
        compare(pilulas()[0].frase, "Essa peça não existe mais.", "FICOU_COM_O_NOME_DA_QUE_SAIU")
        // Salvou, e a mesma tela mudou de nome: o aviso dela acompanha.
        nosBotoes()
        w.avisar("O núcleo recusou.", "erro")
        w.avisar("1 arquivo não entrou.", "erro", {lugar: ""})
        aberto()
        const p = pilulaDe("O núcleo recusou."), q = pilulaDe("1 arquivo não entrou.")
        tela.nomeNaNavegacao = "Peça 12"
        wait(60)
        compare(p.frase, "O núcleo recusou.", "GANHOU_O_NOME_ANTIGO_NA_PROPRIA_TELA")
        ir("TelaVender")
        compare(p.frase, "Peça 12 · O núcleo recusou.")
        // O que não é da tela em que nasceu nunca leva o nome dela.
        compare(q.frase, "1 arquivo não entrou.", "LEVOU_O_NOME_DE_OUTRA_TELA")
    }

    // ================================================================== Pessoas e privacidade
    function test_troca_de_pessoa() {
        fora()
        w.avisar("Marina deve R$ 50,00.", "erro")
        aberto()
        Tema.oculto = true
        compare(pilulas()[0].frase, "Marina deve R$ •••.")
        Tema.oculto = false
        w.estado = Object.assign({}, w.estado, {usuario: null})
        w.avisar("Sua sessão foi encerrada.", "erro")
        tryVerify(() => frases().join() === "Sua sessão foi encerrada.", 2000, "FICOU_O_AVISO_DA_OUTRA_PESSOA " + frases())
        wait(100)
        w.estado = Object.assign({}, w.estado, {usuario: {id: "u9", nome: "Bia", gerente: true}})
        tryCompare(fila, "total", 0)
    }
    function test_repetida_diz_que_ja_estava_feito() {
        fora()
        Api.repetidaAgora = true
        w.avisar("Compra lançada.", "ok")
        aberto()
        compare(frases(), ["Já estava feito. Compra lançada."])
    }

    function test_rascunho_que_nao_abre_data() { return [{tag: "sem_conserto", r: {situacao: "sem_conserto"}}, {tag: "formato", r: {formatoIncompativel: true}}] }
    function test_rascunho_que_nao_abre(d) {
        fora()
        const antes = Api.respostas
        Api.respostas = Object.assign({}, antes, {trabalho_abrir: () => ({ok: true, dados: {resumo: d.r}})})
        w.retomarTrabalho({id: "r1"})
        aberto()
        Api.respostas = antes
        compare(frases(), ["Não deu para abrir este rascunho. Ele continua guardado. Avise o suporte."])
        compare(pilulas()[0].tipo, "erro")
    }

    // ================================================================== Reserva
    function test_reserva_desligada() {
        fora()
        w.abismoLigado = false
        const c = cartao()
        w.avisar("Copiado.", "info")
        tryVerify(() => c.ativo && c.texto === "Copiado.")
        compare(fila.total, 0)
        verify(w.telaPartida === null, "sem o abismo, a tela partida não existe")
        compare(c.y, 10)
        foto("reserva")
        tryVerify(() => !c.ativo, 6000)
        // O que pede um gesto também não passa sozinho no cartão.
        w.avisar("Feche e abra o Rustinho.", "acao")
        tryVerify(() => c.ativo)
        wait(4600)
        verify(c.ativo, "O_CARTAO_PASSOU_SOZINHO")
        verify(!w.avisoPassando, "quem mandou fechar esperaria para sempre")
        c.sair("toque")
        tryVerify(() => !c.ativo)
    }
    function test_passa_os_avisos_ao_cartao() {
        fora()
        for (let i = 1; i <= 6; ++i) w.avisar("Erro " + i + ".", "erro")
        aberto()
        w.abismoLigado = false
        const c = cartao(), lidos = []
        for (let i = 1; i <= 6; ++i) {
            tryVerify(() => c.ativo && !lidos.includes(c.texto), 2000, "FALTOU_UM " + lidos)
            lidos.push(c.texto)
            wait(220)
            mouseClick(c, 40, 20)
        }
        compare(lidos, [1, 2, 3, 4, 5, 6].map(i => "Erro " + i + "."))
        w.abismoLigado = true
        tryVerify(() => w.telaPartida !== null)
        w.avisar("De volta.", "erro")
        aberto()
    }
    function test_janela_baixa_demais() {
        fora()
        w.minimumHeight = 0
        w.avisar("Antes.", "erro")
        aberto()
        tamanho(700, 400)
        const c = cartao()
        tryVerify(() => c.ativo && c.texto === "Antes.", 2000, "FICOU_SEM_AVISO")
        c.sair("toque")
        w.avisar("Agora.", "erro")
        tryVerify(() => c.ativo && c.texto === "Agora.", 2000)
        fechado()
        c.sair("toque")
        tamanho(1366, 768)
        w.minimumHeight = 480
    }

    // ================================================================== Movimento e temas
    function test_movimento_reduzido() {
        fora()
        Tema.modoMovimento = "ligado"
        w.avisar("Copiado.", "info")
        tryCompare(partida, "vao", 96, 200)
        const meios = []
        partida.vaoChanged.connect(() => meios.push(partida.vao))
        fila.esvaziar()
        tryCompare(partida, "vao", 0, 1000)
        compare(meios, [0], "DESLIZOU_COM_MOVIMENTO_REDUZIDO")
        // A lista e as pílulas também vão direto.
        fechado()
        for (let i = 1; i <= 4; ++i) w.avisar("Erro " + i + ".", "erro")
        aberto()
        const lista = todos(raizDaJanela(), i => i.objectName === "listaDosAvisos")[0], passos = []
        const andou = () => passos.push(lista.contentY)
        lista.contentYChanged.connect(andou)
        const m = visto(pilulaDe("Erro 3."))
        mouseWheel(raizDaJanela(), m.x, m.y, 0, 120)
        wait(400)
        lista.contentYChanged.disconnect(andou)
        compare(passos, [-18], "A_LISTA_DESLIZOU")
        const p = pilulaDe("Erro 2."), ys = []
        const subiu = () => ys.push(p.y)
        p.yChanged.connect(subiu)
        clicarOndeVe(pilulaDe("Erro 1."), 60)
        tryVerify(() => p.y === 0, 2000)
        wait(300)
        compare(ys, [0], "A_PILULA_DESLIZOU")
    }
    function test_temas_data() { return ["dely", "dely_noite", "cerejeira", "cerejeira_noite"].map(t => ({tag: t})) }
    function test_temas(d) {
        limpo()
        Tema.tema = d.tag
        w.trocarPara("TelaInicio", {})
        tryVerify(() => pilha().currentItem !== null && !pilha().busy, 2000)
        w.avisar("2 parcelas para receber hoje.", "acao", {botao: "Ver as parcelas", acao: () => {}})
        aberto()
        wait(250)
        const tudo = grabImage(raizDaJanela())
        const c = Math.round(partida.corteAgora)
        // Preto no canto do vão, acima e abaixo a tela, e o fio na cor do tema.
        compare(String(tudo.pixel(20, c + 48)), "#000000", "o vão não é preto")
        verify(String(tudo.pixel(20, c - 14)) !== "#000000" && String(tudo.pixel(20, c + 96 + 14)) !== "#000000")
        for (const y of [c, c + 1, c + 94, c + 95]) {
            const p = tudo.pixel(Math.round(1366 * 0.22), y), t = Tema.acaoViva
            verify(Math.abs(p.r - t.r) + Math.abs(p.g - t.g) + Math.abs(p.b - t.b) < 0.08, "o fio não tem a cor do tema em " + (y - c) + ": " + p)
        }
        // Nenhuma linha sem pintura no meio da pílula (o Qt não redesenha o que está atrás do que é opaco).
        const x = Math.round(visto(pilulas()[0], 20).x)
        for (let y = c + 24; y < c + 72; ++y)
            verify(String(tudo.pixel(x, y)) !== "#000000", "LINHA_PRETA_NA_PILULA em " + (y - c))
        foto("uma_pilula_" + d.tag)
        w.avisar("Não consegui imprimir. Veja se a impressora está ligada.", "erro")
        w.avisar("Alterações salvas.", "ok")
        parado()
        foto("tres_" + d.tag)
        Tema.tema = "dely"
    }

    readonly property var temas: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"].map(t => ({tag: t}))
    // Só a frase (e o botão): nenhum ícone, e ela começa na folga da esquerda, longe da curva do canto.
    function test_pilula_sem_icone() {
        fora()
        w.avisar("Copiado.", "info")
        w.avisar("Nota descartada.", "ok", {botao: "Abrir Compras", destino: {funcao: "TelaCompras"}})
        w.avisar("Não consegui imprimir.", "erro")
        aberto()
        for (const p of pilulas()) {
            compare(todos(p, i => i.nome !== undefined && i.tamanho !== undefined && aVista(i)).length, 0, "A_PILULA_TEM_ICONE")
            const f = todos(p, i => i.objectName === "fraseDoAviso")[0]
            compare(f.mapToItem(p, 0, 0).x, p.folga, "a frase não começa na folga")
            verify(p.folga >= 22 && p.folga <= 30)
            // A curva recua, na altura do alto da letra, menos que a metade da folga.
            const dy = f.implicitHeight / 2
            verify(p.radius - Math.sqrt(p.radius * p.radius - dy * dy) < p.folga / 2, "a frase encosta na curva")
        }
        compare(pilulaDe("Não consegui imprimir.").Accessible.name, "Atenção: Não consegui imprimir.")
        const b = todos(pilulaDe("Nota descartada."), i => i.objectName === "botaoDoAviso")[0], p = pilulaDe("Nota descartada.")
        const q = b.mapToItem(p, b.leftInset, b.topInset)
        fuzzyCompare(p.width - q.x - b.larguraDesenho, q.y, 1, "o respiro do botão não é igual dos lados")
    }
    // Os pontos da curva, por dentro do anel: nenhum mais escuro que o anel e o miolo que se encontram ali.
    function test_curva_sem_pontinhos_data() { return temas }
    function test_curva_sem_pontinhos(d) {
        fora()
        Tema.tema = d.tag
        w.avisar("Copiado.", "ok")
        aberto()
        wait(250)
        const p = pilulas()[0], o = visto(p, 0, 0), foto = grabImage(raizDaJanela()), r = p.radius
        const miolo = x => foto.pixel(Math.round(o.x + x), Math.round(o.y) + 8)
        const meios = [miolo(r), miolo(p.width - 1 - r)], anel = foto.pixel(Math.round(o.x + r), Math.round(o.y) + 1)
        let ruins = []
        for (let y = 0; y < 60; ++y)
            for (let x = 0; x < 30; ++x) {
                const dist = Math.hypot(x + 0.5 - r, y + 0.5 - r)
                if (dist > r - 1.4 || dist < r - 7)
                    continue
                for (const lado of [x, p.width - 1 - x]) {
                    const c = foto.pixel(Math.round(o.x + lado), Math.round(o.y + y)), meio = meios[lado === x ? 0 : 1]
                    // Entre a cor do anel e a do miolo, longe da curva: nenhuma outra.
                    if (["r", "g", "b"].some(k => c[k] < Math.min(meio[k], anel[k]) - 0.03)
                            || (dist < r - 4 && ["r", "g", "b"].some(k => Math.abs(c[k] - meio[k]) > 0.08)))
                        ruins.push([lado, y, String(c)].join(" "))
                }
            }
        Tema.tema = "dely"
        compare(ruins.length, 0, "PONTINHOS_NA_CURVA " + ruins.slice(0, 4).join(" | "))
    }
    // "Nada é coberto": as linhas da tela encostadas no abismo são as mesmas da tela fechada, só com o reflexo leve.
    function test_borda_nao_cobre_a_tela_data() { return temas }
    function test_borda_nao_cobre_a_tela(d) {
        limpo()
        Tema.tema = d.tag
        const muitas = Array.from({length: 40}, (_, i) => resumo("p" + i, "Lona de freio traseira " + (i + 1)))
        comBusca(muitas)
        ir("TelaVender")
        digitar("lona")
        wait(400)
        const antes = grabImage(raizDaJanela())
        w.avisar("O valor não confere.", "erro")
        aberto()
        wait(250)
        const depois = grabImage(raizDaJanela()), c = Math.round(partida.corteAgora), v = partida.vao
        const longe = (a, b) => Math.max(Math.abs(a.r - b.r), Math.abs(a.g - b.g), Math.abs(a.b - b.b))
        let pior = 0
        for (const [de, para] of [[c - 1, c - 1], [c - 2, c - 2], [c, c + v], [c + 1, c + v + 1]])
            for (let x = 2; x < 960; x += 3) // só a lista: na coluna do total, o que o corte partiria muda de lugar (qml_023_com_avisos)
                pior = Math.max(pior, longe(antes.pixel(x, de), depois.pixel(x, para)))
        Tema.tema = "dely"
        verify(pior < 0.25, "A_BORDA_COBRE_A_TELA " + pior.toFixed(2))
    }

    // ================================================================== Os avisos que duram
    // O contrato com quem mantém um aviso (o Início, "Guardado às"): `manter` acompanha a situação sem piscar nem recomeçar o
    // tempo; `retirar` não é a pessoa dispensando; e quem o pôs sabe como ele saiu. O que não é aviso (o modo seguro) é uma pílula presa,
    // embaixo de todos: nem o clique, nem o botão, nem a troca de pessoa a tira.
    function test_o_aviso_que_dura() {
        fora()
        const saidas = []
        const anotar = (assunto, por) => saidas.push(assunto + ":" + por)
        fila.saiu.connect(anotar)
        let ver = 0, depois = 0
        fila.manter("parcelas", "2 parcelas para receber hoje.", "acao", {botao: "Ver crediário", acao: () => ++ver, outro: "Agora não", outraAcao: () => ++depois})
        const presa = () => partida.presas().map(p => p.texto).join()
        w.estado = Object.assign({}, w.estado, {modoSeguro: true})
        fila.manter("backup", "O backup de hoje não foi feito.", "acao")
        aberto()
        foto("dois_botoes")
        const p = pilulaDe("2 parcelas para receber hoje.")
        fila.manter("parcelas", "3 parcelas para receber hoje.", "acao", {botao: "Ver crediário", acao: () => ++ver, outro: "Agora não", outraAcao: () => ++depois})
        w.avisar("Copiado.", "info")
        parado()
        compare(frases(), ["3 parcelas para receber hoje.", "O backup de hoje não foi feito.", "Copiado."])
        verify(visto(partida.presas()[0], 0, 0).y >= visto(dosAvisos(), 0, dosAvisos().alturaDosAvisos).y, "a presa não ficou embaixo de todos")
        compare([pilulaDe("3 parcelas para receber hoje.") === p, p.vezes], [true, 0], "TROCOU_A_PILULA")
        const doSeguro = presa()
        clicarOndeVe(partida.presas()[0], 60)
        wait(300)
        // O clique leva só o temporário ("Copiado."): a presa fica, e os que esperam uma resposta também.
        compare([frases(), presa()], [["3 parcelas para receber hoje.", "O backup de hoje não foi feito."], doSeguro], "A_PRESA_SAIU_COM_O_CLIQUE")
        dosAvisos().rolarAte(0)
        wait(400)
        parado()
        clicarOndeVe(todos(p, i => i.objectName === "segundoBotaoDoAviso")[0])
        compare([ver, depois], [0, 1])
        ServicosDaTela.retirarAviso("backup")
        compare(saidas, ["parcelas:botao", "backup:retirado"])
        const antes = w.estado
        w.estado = Object.assign({}, antes, {usuario: Object.assign({}, antes.usuario, {id: "outra"})})
        wait(60)
        w.estado = antes
        wait(60)
        compare([presa(), saidas.length], [doSeguro, 2], "A_PRESA_SAIU")
        w.estado = Object.assign({}, w.estado, {modoSeguro: false})
        tryCompare(fila, "total", 0, 12000)
        fila.saiu.disconnect(anotar)
    }

    // ================================================================== Vender com a lista cheia
    function test_vender_cheia() {
        limpo()
        const muitas = Array.from({length: 40}, (_, i) => resumo("p" + i, "Lona de freio traseira " + (i + 1)))
        comBusca(muitas)
        ir("TelaVender")
        digitar("lona")
        wait(400)
        foto("vender_fechado")
        w.avisar("Não consegui imprimir. Veja se a impressora está ligada.", "erro")
        aberto()
        verify(w.activeFocusItem && w.activeFocusItem.text === "lona", "a busca perdeu o cursor")
        foto("vender_cheia")
        keyClick("s")
        compare(w.activeFocusItem.text, "lonas")
    }

    // ================================================================== Só para olhar
    function test_fotos() {
        if (fotos === "")
            return
        limpo()
        const [largo, alto, nome] = MONITOR
        const noTamanho = () => { tamanho(largo, alto); parado() }
        noTamanho()
        const muitas = Array.from({length: 40}, (_, i) => resumo("p" + i, "Lona de freio traseira " + (i + 1)))
        comBusca(muitas)
        ir("TelaVender")
        noTamanho()
        digitar("lona")
        wait(400)
        foto(nome + "vender_fechado")
        w.avisar("Não consegui imprimir. Veja se a impressora está ligada.", "erro", {botao: "Tentar de novo", acao: () => {}})
        aberto()
        foto(nome + "vender_erro_com_botao")
        w.avisar("Marina tem 2 parcelas para hoje.", "acao", {botao: "Ver crediário", acao: () => {}, outro: "Agora não", outraAcao: () => {}})
        w.avisar("Alterações salvas.", "ok")
        parado()
        foto(nome + "vender_tres")
        w.avisar("Copiado.", "info")
        w.avisar("O valor não confere.", "erro")
        parado()
        dosAvisos().rolarAte(1)
        parado()
        foto(nome + "beirada_dos_dois_lados")
        w.confirmar("Apagar a peça?", "Ela sai do cadastro, e as vendas continuam.", "Apagar", () => {}, "perigo")
        parado()
        foto(nome + "janelinha")
        keyClick(Qt.Key_Escape)
        parado()
        Tema.tema = "cerejeira_noite"
        wait(200)
        foto(nome + "beirada_no_escuro")
        // O carrinho cheio: quanto do Receber e do Salvar como orçamento fica à vista com um, dois e três avisos.
        Tema.tema = "dely"
        fila.esvaziar()
        fechado()
        const itens = Array.from({length: 12}, (_, i) => ({produtoId: "p" + i, codigo: "P" + i, descricao: "Lona de freio traseira " + (i + 1), marca: "MARCA",
                                 unidade: "UN", preco: "10,00", quantidade: "1", desconto: "", total: "10,00", tabela: "10,00", erro: ""}))
        const antes = Api.respostas
        Api.respostas = Object.assign({}, antes, {venda_calcular: () => ok({itens: itens, quantidadeItens: "12", subtotal: "120,00", total: "120,00",
                                      descontoItens: "0,00", desconto: "0,00", erroDesconto: "", erroEncomenda: ""})})
        w.activeFocusItem.clear()
        tela.carrinho = itens.map(i => ({produtoId: i.produtoId, preco: i.preco, quantidade: "1", desconto: ""}))
        tela.recalcular()
        noTamanho()
        wait(300)
        for (let i = 0; i <= 3; ++i) {
            fila.retirar("edicao")
            if (i > 0)
                w.avisar("Aviso " + i + " para a pessoa ler.", "erro")
            parado()
            for (const t of ["Receber", "Salvar como orçamento"]) {
                const b = todos(tela, x => x.text === t && x.atalho !== undefined && x.visible)[0]
                if (!b)
                    continue // na janela estreita, ele fica na página do total
                const y = b.mapToItem(null, 0, 0).y
                const de = y, ate = y + b.height, fim = tela.mapToItem(null, 0, tela.height).y
                console.log("CARRINHO " + nome + i + " avisos, " + t + ": " + Math.round(100 * Math.max(0, Math.min(ate, fim) - de) / b.height) + "% à vista")
            }
            foto(nome + "carrinho_" + i)
        }
        Api.respostas = antes
        tela.carrinho = []
        tela.recalcular()
        Tema.tema = "cerejeira_noite"
        fila.esvaziar()
        fechado()
        w.avisar("Não consegui imprimir. Veja se a impressora está ligada.", "erro")
        aberto()
        foto(nome + "erro_no_escuro")
        // No meio do caminho: a que sai se apaga, as outras sobem e o vão encolhe.
        w.avisar("Copiado.", "erro")
        w.avisar("Falta o preço do pivô.", "erro")
        aberto()
        clicarOndeVe(pilulaDe("Copiado."), 60)
        for (let i = 1; i <= 8; ++i) { grabImage(raizDaJanela()).save(fotos + "/" + nome + "saindo_" + i + ".png"); wait(12) }
        Tema.tema = "dely"
        tamanho(400, 700)
        w.avisar("Marina tem 2 parcelas para hoje.", "acao", {botao: "Ver crediário", acao: () => {}, outro: "Agora não", outraAcao: () => {}})
        parado()
        foto(nome + "estreita_dois_botoes")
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
        escala = float(os.environ.get("QT_SCALE_FACTOR", "1"))
        monitor = os.environ.get("RUSTINHO_MONITOR", "1366x768")
        largo, alto = (int(int(n) / escala) for n in monitor.split("x"))
        nome = "" if (monitor, escala) == ("1366x768", 1) else f"{monitor}_{round(escala * 100)}_"
        cena = CENA.replace("FOTOS", '"' + fotos + '"').replace("MONITOR", f'[{largo}, {alto}, "{nome}"]')
        return bancada.rodar(raiz, cena, api=laya.API, extras=partida_real.TIPOS,
                             casos=[c if "::" in c else "Abismo023::" + c for c in sys.argv[2:]], tempo=480)


if __name__ == "__main__":
    sys.exit(main())
