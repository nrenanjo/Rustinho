#!/usr/bin/env python3
"""016, R2.8 da T025: a janelinha do código de recuperação e o "Print", com as telas de verdade e sem abrir o Rustinho.

Roda no `qmltestrunner` do Qt 6 (offscreen), com o `PrintDoCodigo` e o `Painel` de app/qml e a janelinha do código
tirada do próprio `Main.qml`. O `Sistema` é simulado: responde o que o caso pede e guarda o que a tela pediu.
  0. A janela não para enquanto grava (achado 10 da revisão 32), da 1ª gravação do programa em diante e desde o toque
     no "Print": nenhuma parada dela chega a 250 ms. O computador ocupado não conta: sai o tempo em que a janela esperou
     a vez no processador e o tempo em que o programa inteiro parou (o vigia, noutra linha do mesmo programa, parou
     junto, sem trabalhar nem esperar a vez). E ela também não fica 250 ms seguidos sem bater trabalhando ou esperando
     a vez: aí a medida não separa uma parada dela de um computador cheio demais, e o que não se mede não passa.
     Com a espera à vista, a janela também bate em ritmo, no tempo dela (com os mesmos descontos): a média entre duas
     batidas fica abaixo de 40 ms. O relógio dela pede 16 ms, mas no Qt 6.12 a batida às vezes só sai a cada 2 quadros
     da tela (33 ms), sem defeito nenhum; antes se pediam mais de 8 batidas em 400 ms, no relógio comum (média até 44).
     E ela trabalha, em média, menos de 8 ms por batida (a metade dos 16; o programa certo trabalha de 1 a 3): aqui só
     entra o tempo em que ela trabalhou de fato, então a travada que gira no relógio aparece mesmo com o computador
     cheio, quando a espera pela vez sai da média acima. Assim, travadas curtas e seguidas, cada uma abaixo de 250 ms,
     também não passam.
     Quando o caso 0 reprova só porque não deu para medir (os 250 ms seguidos sem bater, e nada mais errado), ele é
     medido de novo num programa novo, em que a 1ª gravação volta a ser a 1ª: no máximo 3 vezes ao todo. As outras
     falhas dele (a parada, o ritmo e o trabalho) reprovam na hora, sem medir de novo.
  1. A gravação lenta (achado 10 da revisão 32): "Salvando a imagem…" fica à vista e
     segura os cliques no "Print", no "Anotei" e o Esc; a resposta de outro pedido não conta; a certa fecha a espera,
     avisa e apaga os dados do cartão. A janelinha do código continua aberta.
  2. A gravação lenta que falha: avisa em palavras simples e o diálogo abre de novo, com os dados ainda guardados.
  3. A pergunta da nuvem que chega depois (um disco parado): "Salvar aqui mesmo assim" pede a gravação no mesmo endereço.
  3b. O arquivo já existe: só se pede a substituição depois de confirmar e no mesmo endereço.
  4. A recusa que sai na hora (a pasta das cópias) não mostra a espera.
  5. A janelinha do código que fecha durante a gravação (o "Fechar mesmo assim"): os dados saem da memória e a resposta
     ainda é avisada; a pergunta da nuvem, sem o que gravar, não aparece.
  6. O cartão sem QR (o núcleo devolveu a matriz vazia): só o código aparece, sem o QR, sem a legenda dele e sem o
     "Print"; o "Anotei" fecha e limpa. Com a matriz, os três aparecem (a prova de que o caso confere).

    python3 app/testes/qml_print_do_codigo.py [raiz do projeto]
"""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

RAIZ = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", ".."))

SISTEMA = """pragma Singleton
import QtQuick
QtObject {
    property var respostas: []
    property var pedidos: []
    property int dialogos: 0
    property int cancelamento: 0
    function desistir_cartao(n) { cancelamento = n; return true }
    signal salvou(int pedido, string resposta)
    function nome_do_print(geradoEm) { return "Rustinho-2026-12-22.png" }
    // O diálogo de salvar dos testes: o 1º responde um lugar; os outros, "cancelar".
    function destino_de_teste_do_print() { dialogos += 1; return dialogos === 1 ? "file:///casa/a.png" : "cancelar" }
    function salvar_cartao_do_codigo(endereco, dados, mesmoAssim) {
        pedidos.push({ endereco: endereco, dados: dados, mesmoAssim: mesmoAssim })
        return JSON.stringify(respostas.shift())
    }
    function excluir_da_captura(ligar) { return false }
}
"""

TESTE = """import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQml.WorkerScript
import QtTest
import rustinho

Item {
    width: 900
    height: 700
    // No Main.qml esta marca é da janela, que é a raiz do arquivo; aqui a raiz é este Item.
    property bool fechandoParaGuia: false

    ApplicationWindow {
        id: janela
        Component.onCompleted: ServicosDaTela.registrar(janela)
        Component.onDestruction: ServicosDaTela.desregistrar(janela)
        width: 900
        height: 700
        visible: true
        property var avisos: []
        property var pergunta: null
        property var estado: ({usuario:{id:"g1",gerente:true}})
        property var abertas: []
        function registrarJanelinha(p, aberta) {
            abertas = abertas.filter(x => x !== p)
            if (aberta) abertas = abertas.concat([p])
        }
        readonly property int linhasDoQr: codigoDeRecuperacao.matriz.length
        property int batidas: 0
        // Enquanto se mede, cada batida anota a hora de verdade (o relógio da janela não conta o tempo em que ela parou)
        // e quanto, até ali, a linha da janela trabalhou e esperou a vez no processador, em ms.
        property var batidasEm: null
        function bater() {
            batidas += 1
            if (batidasEm)
                batidasEm.push(marca())
        }
        function marca() {
            const em = Date.now()
            const x = new XMLHttpRequest()
            x.open("GET", "file:///proc/thread-self/schedstat", false)
            x.send()
            const [trabalho, espera] = x.responseText.split(" ").map(Number)
            return { em: em, trabalho: trabalho / 1e6, espera: espera / 1e6 }
        }
        function avisar(texto, tipo) { avisos.push(tipo + ": " + texto) }
        function confirmarComOutro(titulo, mensagem, botao, funcao, outro, aoOutro, aoDesistir) {
            pergunta = { titulo: titulo, botao: botao, funcao: funcao, outro: outro, aoOutro: aoOutro }
        }
        Timer { interval: 16; repeat: true; running: true; onTriggered: janela.bater() }
        Binding { target: Tema; property: "largura"; value: janela.width }
        Binding { target: Tema; property: "altura"; value: janela.height }
%JANELINHA%
        PrintDoCodigo { id: printDoCodigo }

        function mostrar(comQr) {
            codigoDeRecuperacao.codigo = "ABCD-EFGH-JKMN-PQRS-TVWX"
            codigoDeRecuperacao.matriz = comQr ? Array(29).fill("10".repeat(14) + "1") : []
            codigoDeRecuperacao.geradoEm = "2026-12-22 10:00"
            codigoDeRecuperacao.open()
        }
        function parte(nome) { return prova.findChild(codigoDeRecuperacao.contentItem, nome) }
        function botao(texto) { return janela.procurar(codigoDeRecuperacao.contentItem, texto) }
        function procurar(item, texto) {
            for (const filho of item.children) {
                const achado = filho instanceof Button && filho.text === texto ? filho : janela.procurar(filho, texto)
                if (achado)
                    return achado
            }
            return null
        }
        readonly property bool codigoAberto: codigoDeRecuperacao.opened
        readonly property string codigo: codigoDeRecuperacao.codigo
        function fechar() { codigoDeRecuperacao.close() }
        property alias oPrint: printDoCodigo
    }

    // O vigia: outra linha do mesmo programa, que só anota os trechos em que ela mesma não andou. Quando o computador
    // para o programa inteiro, o vigia para junto; quando só a janela para, ele continua andando.
    WorkerScript {
        id: vigia
        source: "vigia.js"
        property var resposta: null
        onMessage: (m) => resposta = m
    }

    TestCase {
        id: prova
        name: "PrintDoCodigo"
        when: windowShown

        readonly property string erroGravar: "Não deu para salvar a imagem aí. Escolha outro lugar."
        property var espera: null

        function init() {
            Sistema.pedidos = []
            Sistema.respostas = []
            Sistema.dialogos = 0
            Sistema.cancelamento = 0
            janela.estado = {usuario:{id:"g1",gerente:true}}
            janela.avisos = []
            janela.pergunta = null
            janela.requestActivate()
        }
        function cleanup() {
            if (janela.oPrint.pedido)
                Sistema.salvou(janela.oPrint.pedido, '{"situacao": "erro", "erro": "fim do caso"}')
            janela.fechar()
            tryVerify(() => !janela.codigoAberto)
        }
        // Abre a janelinha do código e toca em "Print"; o destino de teste responde no lugar do diálogo. Com `medir`, a
        // medida da janela começa logo antes do toque.
        function tocarEmPrint(resposta, medir) {
            Sistema.respostas = [resposta]
            janela.mostrar(true)
            tryVerify(() => janela.codigoAberto)
            wait(50)
            verify(waitForPolish(janela, 20000), "a janelinha não terminou de se arrumar")
            if (medir)
                comecarMedida()
            mouseClick(janela.parte("botaoPrintDoCodigo"))
            compare(Sistema.pedidos.length, 1, "o Print não pediu a gravação")
            espera = findChild(janela.oPrint, "salvandoImagem")
        }
        function comecarLenta(pedido, medir) {
            tocarEmPrint({ situacao: "salvando", pedido: pedido }, medir)
            verify(espera !== null, "não há estado de gravação na tela")
            tryVerify(() => espera.opened, 2000, "a tela não mostra que está salvando")
            compare(janela.avisos.length, 0, "avisou antes da resposta: " + janela.avisos)
        }

        // Daqui em diante cada batida anota a hora e o tempo da janela; o vigia anda 2 s noutra linha.
        function comecarMedida() {
            const inicio = janela.marca()
            verify(inicio.trabalho > 0 && inicio.espera >= 0, "não deu para ler o tempo da janela: " + JSON.stringify(inicio))
            janela.batidasEm = [inicio]
            vigia.resposta = null
            vigia.sendMessage({ ms: 2000 })
        }

        // Quanto o vigia ficou parado (sem trabalhar nem esperar a vez) em cada intervalo entre duas batidas, dados o
        // começo e o fim de cada um e o tempo em que a janela não trabalhou nem esperou a vez. O programa inteiro parado
        // não passa por cima de uma batida (ali a janela andou): cai todo num intervalo só, e a janela fica parada junto.
        // A mudança anotada toda dentro de um intervalo conta ali, para mais ou para menos. A que pega mais de um vai
        // para o único em que ela cabe inteira (no tempo e no que a janela ficou parada); se não houver um só, cada
        // intervalo leva apenas o que com certeza caiu nele.
        function vigiaParadoPorIntervalo(de, ate, semAndar) {
            const parado = de.map(() => 0)
            for (const [antes, agora, quanto] of vigia.resposta.parado) {
                const tocados = []
                for (let i = 0; i < de.length; i++) {
                    const junto = Math.min(ate[i], agora) - Math.max(de[i], antes)
                    if (junto > 0)
                        tocados.push({ i: i, junto: junto })
                }
                const dentro = tocados.length === 1 && antes >= de[tocados[0].i] && agora <= ate[tocados[0].i]
                const fora = antes < de[0] || agora > ate[ate.length - 1]
                const cabe = tocados.filter((t) => t.junto >= quanto - 5 && semAndar[t.i] >= quanto - 5)
                if (dentro || (quanto > 0 && !fora && cabe.length === 1))
                    parado[(dentro ? tocados[0] : cabe[0]).i] += quanto
                else
                    for (const t of tocados)
                        parado[t.i] += quanto > 0 ? Math.max(0, t.junto - (agora - antes - quanto)) : quanto
            }
            return parado.map((p) => Math.max(0, p))
        }

        // A maior parada da janela, do começo da medida (antes do toque) até a primeira batida depois de 400 ms com a
        // espera à vista. De cada intervalo entre duas batidas sai o tempo em que ela esperou a vez no processador; e,
        // do tempo em que ela não trabalhou nem esperou a vez (dormia ou o programa inteiro estava parado), sai o que o
        // vigia também ficou parado sem trabalhar nem esperar a vez. O trabalho da janela conta sempre inteiro.
        // `pronta`: o maior trecho em que ela trabalhou ou esperou a vez sem bater (uma parada que gira no relógio, com
        // o processador disputado, aparece aqui inteira). `bruta`: a maior sem descontar nada; `partes`: a da maior
        // parada, em parede, trabalho, espera pela vez e programa parado. Essas duas, só para o registro.
        // `media`: com a espera já à vista, o tempo dela (o mesmo da parada, com os mesmos descontos) dividido pelas
        // batidas; `vezes`: quantas batidas entraram nessa conta; `trabalho`: quanto ela trabalhou, em média, por
        // batida nessa mesma conta (sem a espera pela vez nem o programa parado: só o trabalho dela).
        function paradaDaJanela() {
            // A última batida antes de esperar: daqui em diante a espera está à vista.
            const desde = janela.batidasEm.length - 1
            wait(400)
            // A parada que ainda não acabou só aparece na batida seguinte.
            const antes = janela.batidasEm.length
            tryVerify(() => janela.batidasEm.length > antes, 20000, "a janela parou de vez enquanto gravava")
            const marcas = janela.batidasEm
            janela.batidasEm = null
            tryVerify(() => vigia.resposta !== null, 20000, "o vigia não respondeu")
            const de = marcas.slice(0, -1).map((m) => m.em), ate = marcas.slice(1).map((m) => m.em)
            const semAndar = ate.map((em, i) => em - de[i] - (marcas[i + 1].trabalho - marcas[i].trabalho) -
                                                (marcas[i + 1].espera - marcas[i].espera))
            const vigiaParado = vigiaParadoPorIntervalo(de, ate, semAndar)
            let maior = 0, pronta = 0, bruta = 0, partes = [], aberta = 0, vezes = 0, trabalho = 0
            for (let i = 1; i < marcas.length; i++) {
                const a = marcas[i - 1], b = marcas[i]
                const parede = b.em - a.em, trabalhou = b.trabalho - a.trabalho, esperou = b.espera - a.espera
                const parado = Math.min(vigiaParado[i - 1], Math.max(0, semAndar[i - 1]))
                if (i > desde) {
                    aberta += parede - esperou - parado
                    trabalho += trabalhou
                    vezes += 1
                }
                if (parede - esperou - parado > maior) {
                    maior = parede - esperou - parado
                    partes = [parede, trabalhou, esperou, parado].map(Math.round)
                }
                pronta = Math.max(pronta, trabalhou + esperou)
                bruta = Math.max(bruta, parede)
            }
            return { maior: Math.round(maior), pronta: Math.round(pronta), bruta: bruta, partes: partes,
                     media: Math.round(aberta / vezes), vezes: vezes, trabalho: Math.round(trabalho / vezes) }
        }

        // A janela continua batendo, a cada 16 ms, enquanto grava. Este caso roda primeiro: a 1ª gravação dele é a 1ª do
        // programa, em que o que só se prepara uma vez também conta.
        function test_0_a_janela_nao_para_enquanto_grava() {
            const paradas = [], prontas = [], brutas = [], partes = [], medias = [], vezes = [], trabalhos = []
            for (const pedido of [21, 22, 23]) {
                init()
                comecarLenta(pedido, true)
                const medida = paradaDaJanela()
                paradas.push(medida.maior)
                prontas.push(medida.pronta)
                brutas.push(medida.bruta)
                partes.push(medida.partes.join("/"))
                medias.push(medida.media)
                vezes.push(medida.vezes)
                trabalhos.push(medida.trabalho)
                verify(espera.opened, "a espera fechou antes da resposta")
                cleanup()
            }
            console.info("PARADAS_DA_GRAVACAO " + JSON.stringify(paradas) + " (prontas sem bater: " + prontas +
                         "; sem descontar nada: " + brutas + "; partes da maior: " + partes.join(" ") + ")")
            console.info("MEDIA_ENTRE_BATIDAS " + JSON.stringify(medias) + " (batidas na conta: " + vezes +
                         "; trabalho por batida: " + trabalhos + ")")
            verify(Math.max(...paradas) < 250, "a janela parou enquanto gravava: " + paradas + " ms")
            verify(Math.max(...medias) < 40, "a janela bateu devagar enquanto gravava: em média " + medias +
                   " ms entre batidas, no tempo dela (o relógio pede 16)")
            verify(Math.max(...trabalhos) < 8, "a janela trabalhou demais enquanto gravava: em média " + trabalhos +
                   " ms por batida (cabe a metade dos 16)")
            // Por último: aqui a medida não separa uma parada dela de um computador cheio demais (MEDIDA_INCONCLUSIVA).
            verify(Math.max(...prontas) < 250, "a janela ficou sem bater, trabalhando ou esperando a vez no processador: " +
                   prontas + " ms (parada dela ou computador cheio demais para medir: não passa)")
        }

        function test_1_gravacao_lenta() {
            comecarLenta(7)
            compare(espera.titulo, "Salvando a imagem…")
            for (const nome of ["Print", "Anotei"])
                mouseClick(janela.botao(nome))
            keyClick(Qt.Key_Escape)
            keyClick(Qt.Key_Return)
            wait(50)
            compare(Sistema.pedidos.length, 1, "o segundo toque pediu outra gravação")
            verify(janela.codigoAberto, "o código fechou no meio da gravação")
            verify(espera.opened, "a espera fechou antes da resposta")
            Sistema.salvou(6, '{"situacao": "salvo", "erro": ""}')
            verify(espera.opened && janela.avisos.length === 0, "a resposta de outro pedido contou")
            verify(janela.oPrint.dados !== "")
            Sistema.salvou(7, '{"situacao": "salvo", "erro": ""}')
            tryVerify(() => !espera.visible)
            compare(janela.avisos, ["ok: Imagem salva. Leve este arquivo para fora deste computador."])
            compare(janela.oPrint.dados, "", "os dados do cartão ficaram guardados")
            verify(janela.codigoAberto, "o código fechou")
        }

        function test_2_gravacao_lenta_que_falha() {
            comecarLenta(8)
            Sistema.salvou(8, JSON.stringify({ situacao: "outro_lugar", erro: erroGravar }))
            tryVerify(() => !espera.visible)
            compare(janela.avisos, ["erro: " + erroGravar])
            compare(Sistema.dialogos, 2, "o diálogo não abriu de novo")
            compare(janela.oPrint.dados, "", "o \\"cancelar\\" do segundo diálogo limpa os dados")
            verify(janela.codigoAberto, "o código fechou")
        }

        function test_3_a_pergunta_da_nuvem_que_chega_depois() {
            comecarLenta(9)
            Sistema.salvou(9, '{"situacao": "nuvem", "erro": ""}')
            verify(janela.pergunta !== null, "não perguntou")
            compare(janela.pergunta.botao, "Salvar aqui mesmo assim")
            Sistema.respostas = [{ situacao: "salvando", pedido: 10 }]
            janela.pergunta.funcao()
            compare(Sistema.pedidos.length, 2)
            compare(Sistema.pedidos[1].endereco, "file:///casa/a.png")
            compare(Sistema.pedidos[1].mesmoAssim, true)
            tryVerify(() => espera.opened)
        }

        function test_3b_substituicao() {
            comecarLenta(11)
            Sistema.salvou(11, JSON.stringify({situacao:"substituir",erro:""}))
            verify(janela.pergunta !== null, "não pediu autorização para substituir")
            compare(janela.pergunta.botao, "Substituir")
            compare(janela.pergunta.outro, "Escolher outro lugar")
            compare(Sistema.pedidos.length, 1)
            Sistema.respostas = [{ situacao: "salvando", pedido: 12 }]
            janela.pergunta.funcao()
            compare(Sistema.pedidos.length, 2)
            compare(Sistema.pedidos[1].mesmoAssim, true)
            compare(Sistema.pedidos[1].endereco, "file:///casa/a.png")
            Sistema.salvou(12, JSON.stringify({situacao:"salvo",erro:""}))
            tryVerify(() => !espera.visible)
            compare(janela.oPrint.dados, "")
        }

        function test_4_a_recusa_na_hora_nao_mostra_a_espera() {
            tocarEmPrint({ situacao: "copias", erro: "" })
            compare(janela.avisos.length, 1)
            verify(janela.avisos[0].startsWith("erro: Esta é a pasta das cópias de segurança."))
            compare(Sistema.dialogos, 2, "o diálogo não abriu de novo")
            verify(!espera || !espera.visible, "mostrou a espera sem gravar")
        }

        function test_4b_fim_da_autorizacao_data() {
            return [{tag:"sessao"}, {tag:"cargo"}, {tag:"outro gerente"}]
        }
        function test_4b_fim_da_autorizacao(d) {
            comecarLenta(31)
            verify(janela.abertas.length>=2, "faltou registrar uma das janelinhas")
            if(d.tag==="sessao") Api.sessaoEncerrada("Entre de novo.")
            else janela.estado = {usuario:{id:d.tag==="cargo"?"g1":"g2",gerente:d.tag!=="cargo"}}
            compare(janela.codigo,"","não deixe o código à vista enquanto fecha a janela")
            compare(janela.linhasDoQr,0)
            compare(janela.oPrint.dados,"")
            compare(janela.oPrint.enderecoDoPedido,"")
            compare(Sistema.cancelamento,31)
            tryVerify(()=>!janela.codigoAberto && !espera.visible)
            Sistema.salvou(31, JSON.stringify({situacao:"erro",erro:"A imagem não foi salva."}))
            compare(janela.avisos.length,1)
            verify(janela.avisos[0].includes("não foi salva"))
            compare(janela.pergunta,null)
            tryVerify(()=>janela.abertas.length===0)
        }
        function test_5_o_codigo_fecha_durante_a_gravacao() {
            comecarLenta(11)
            janela.fechar()
            tryVerify(() => !janela.codigoAberto)
            compare(janela.oPrint.dados, "")
            compare(janela.codigo, "")
            Sistema.salvou(11, '{"situacao": "salvo", "erro": ""}')
            compare(janela.avisos.length, 1)
            tryVerify(() => !espera.visible)
        }

        // Sem os dados do cartão, não pergunta onde guardar: "Salvar aqui mesmo assim" não gravaria nada.
        function test_5b_a_pergunta_da_nuvem_depois_de_fechar() {
            comecarLenta(12)
            janela.fechar()
            tryVerify(() => !janela.codigoAberto)
            Sistema.salvou(12, '{"situacao": "nuvem", "erro": ""}')
            tryVerify(() => !espera.visible)
            compare(janela.pergunta, null, "perguntou sem ter o que gravar")
        }

        function test_6_o_cartao_sem_qr() {
            Api.registros = 0
            for (const comQr of [true, false]) {
                janela.mostrar(comQr)
                tryVerify(() => janela.codigoAberto)
                wait(300)
                for (const nome of ["qrDoCodigoDeRecuperacao", "legendaDoQr", "botaoPrintDoCodigo"])
                    compare(janela.parte(nome).visible, comQr, nome + (comQr ? " sumiu com o QR" : " à vista sem o QR"))
                const texto = janela.parte("codigoDeRecuperacaoMostrado")
                verify(texto.visible && texto.width > 200 && !texto.truncated, "o código não está inteiro à vista")
                const anotei = janela.botao("Anotei")
                tryVerify(() => anotei.enabled)
                const antes = Api.registros
                Api.falhar = true
                mouseClick(anotei)
                compare(Api.registros, antes + 1)
                verify(janela.codigoAberto && janela.codigo.length > 0)
                verify(janela.avisos.some(a => a.includes("Tente de novo")))
                Api.falhar = false
                mouseClick(anotei)
                tryVerify(() => !janela.codigoAberto)
                compare(Api.registros, antes + 2)
                compare(janela.codigo, "")
                compare(Sistema.pedidos.length, 0)
            }
        }

        function test_7_sair_sem_confirmar_nao_diz_que_anotou() {
            Api.registros = 0
            janela.mostrar(true)
            tryVerify(() => janela.codigoAberto)
            janela.fechar()
            tryVerify(() => !janela.codigoAberto)
            compare(Api.registros, 0)
        }

        QtObject {
            id: tela
            property var loja: ({texto:"Loja de teste"})
            property var caixa: ({texto:"Caixa de teste"})
            property var nome: ({texto:"Pessoa de teste"})
            property var senha: ({texto:""})
            property var senha2: ({texto:""})
            function depoisDeComecar() {}
%COMECO%
        }
        function test_8_criacao_informa_que_a_tela_confirma_o_codigo() {
            tela.comecar()
            compare(Api.confirma, true)
        }
    }
}
"""

# A linha do vigia, por `ms`: anota quanto ela ficou parada sem trabalhar nem esperar a vez no processador (o programa
# inteiro parado). A conta do sistema chega com alguns ms de atraso, para mais ou para menos; por isso o vigia soma
# desde o começo e anota cada mudança de 1 ms ou mais: [antes, agora, quanto], com `antes` e `agora` as duas leituras
# entre as quais ela apareceu.
VIGIA = """WorkerScript.onMessage = function (pedido) {
    function marca() {
        const em = Date.now()
        const x = new XMLHttpRequest()
        x.open("GET", "file:///proc/thread-self/schedstat", false)
        x.send()
        const [trabalho, espera] = x.responseText.split(" ").map(Number)
        return { em: em, andou: (trabalho + espera) / 1e6 }
    }
    const inicio = marca()
    const parado = []
    let antes = inicio, anotado = 0
    while (antes.em < inicio.em + pedido.ms) {
        const agora = marca()
        const ate = agora.em - inicio.em - (agora.andou - inicio.andou)
        if (Math.abs(ate - anotado) >= 1) {
            parado.push([antes.em, agora.em, ate - anotado])
            anotado = ate
        }
        antes = agora
    }
    WorkerScript.sendMessage({ parado: parado, ate: antes.em })
}
"""


def runner():
    candidatos = [os.environ.get("RUSTINHO_QMLTESTRUNNER", "")]
    if os.environ.get("QT_ROOT_DIR"):
        candidatos.append(os.path.join(os.environ["QT_ROOT_DIR"], "bin", "qmltestrunner"))
    candidatos += ["/usr/lib/qt6/bin/qmltestrunner", "/usr/lib64/qt6/bin/qmltestrunner",
                   shutil.which("qmltestrunner6") or "", shutil.which("qmltestrunner") or ""]
    for c in candidatos:
        if c and os.access(c, os.X_OK):
            return c
    sys.exit("falta o qmltestrunner do Qt 6")


CASO_0 = "PrintDoCodigo::test_0_a_janela_nao_para_enquanto_grava"


def rodar(pasta, teste, *casos):
    """Roda os casos (todos, sem `casos`) e diz se passou e se a única falha foi a medida que não deu para fazer."""
    # A leitura do tempo da janela (/proc/thread-self/schedstat) é de um arquivo local.
    r = subprocess.run([runner(), "-import", pasta, "-input", teste, *casos],
                       env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QML_XHR_ALLOW_FILE_READ="1"),
                       capture_output=True, text=True, errors="replace", timeout=300)
    saida = r.stdout + r.stderr
    print(saida)
    # Um erro de script na tela também reprova, mesmo com os casos passando.
    erros = [ln for ln in saida.splitlines() if "TypeError" in ln or "ReferenceError" in ln]
    ok = r.returncode == 0 and "Totals:" in r.stdout and not erros
    falhas = [ln for ln in saida.splitlines() if ln.startswith("FAIL!")]
    inconclusiva = (not ok and not erros and "Totals:" in r.stdout and len(falhas) == 1 and
                    CASO_0 + "()" in falhas[0] and "computador cheio demais para medir" in falhas[0])
    return ok, inconclusiva


def janelinha_do_codigo(main_qml):
    """O bloco `Painel { id: codigoDeRecuperacao ... }` do Main.qml."""
    inicio = main_qml.index("    Painel {\n        id: codigoDeRecuperacao\n")
    fim = main_qml.index("\n    }\n", inicio) + len("\n    }\n")
    return main_qml[inicio:fim]


def main():
    with open(os.path.join(RAIZ, "app", "qml", "Main.qml"), encoding="utf-8") as f:
        janelinha = janelinha_do_codigo(f.read())
    with open(os.path.join(RAIZ, "app", "qml", "TelaBoasVindas.qml"), encoding="utf-8") as f:
        boas_vindas = f.read()
    inicio = boas_vindas.index("    function comecar() {")
    comeco = boas_vindas[inicio:boas_vindas.index("    function depoisDeComecar(", inicio)]
    pasta = tempfile.mkdtemp(prefix="rustinho-qml-print-")
    try:
        mod = os.path.join(pasta, "rustinho")
        os.makedirs(mod)
        singletons = {"Sistema": SISTEMA,
                      "Api": """pragma Singleton
import QtQuick
QtObject {
    property int registros: 0
    signal sessaoEncerrada(string motivo)
    property bool confirma: false
    function chamarDemorado(cmd, dados, texto, fim) {
        confirma = cmd === "configurar_inicio" && dados.mostraCodigo === true
    }
    property bool falhar: false
    function cancelarAperto(n) {}
    function chamar(cmd, dados) {
        if (cmd !== "codigo_de_recuperacao_anotado" || Object.keys(dados || {}).length)
            throw Error("Confirmação inesperada")
        ++registros
        return falhar ? {ok:false, erro:"Tente de novo"} : {ok:true}
    }
}
"""}
        for nome, texto in singletons.items():
            with open(os.path.join(mod, nome + ".qml"), "w", encoding="utf-8") as f:
                f.write(texto)
        linhas = ["module rustinho", "singleton Tema 1.0 Tema.qml", "Paleta019 1.0 Paleta019.qml",
                  "singleton ServicosDaTela 1.0 ServicosDaTela.qml"]
        linhas += [f"singleton {nome} 1.0 {nome}.qml" for nome in singletons]
        def copiar_qml(origem):
            texto = origem.read_text(encoding="utf-8")
            # Os recursos do executável precisam de caminho local no qmltestrunner.
            for pasta_local in ("icone", "fontes"):
                local = (Path(RAIZ) / "app" / pasta_local).as_uri() + "/"
                texto = texto.replace(f"qrc:/qt/qml/rustinho/{pasta_local}/", local)
            (Path(mod) / origem.name).write_text(texto, encoding="utf-8")

        for nome in ("Tema", "Paleta019", "ServicosDaTela"):
            copiar_qml(Path(RAIZ) / "app/base" / (nome + ".qml"))
        for arquivo in sorted(os.listdir(os.path.join(RAIZ, "app", "qml"))):
            if arquivo.endswith(".qml") and arquivo != "Main.qml":
                copiar_qml(Path(RAIZ) / "app/qml" / arquivo)
                linhas.append(f"{arquivo[:-4]} 1.0 {arquivo}")
        with open(os.path.join(mod, "qmldir"), "w", encoding="utf-8") as f:
            f.write("\n".join(linhas) + "\n")
        teste = os.path.join(pasta, "tst_print_do_codigo.qml")
        with open(teste, "w", encoding="utf-8") as f:
            f.write(TESTE.replace("%JANELINHA%", janelinha).replace("%COMECO%", comeco))
        with open(os.path.join(pasta, "vigia.js"), "w", encoding="utf-8") as f:
            f.write(VIGIA)
        ok, inconclusiva = rodar(pasta, teste)
        for vez in (2, 3):
            if ok or not inconclusiva:
                break
            print(f"MEDIDA_INCONCLUSIVA: o computador estava cheio demais para medir a janela; o caso 0 mede de novo, "
                  f"num programa novo ({vez} de 3)")
            ok, inconclusiva = rodar(pasta, teste, CASO_0)
        if inconclusiva:
            print("MEDIDA_INCONCLUSIVA nas 3 vezes: não passa")
        print("RESULTADO: " + ("PASSOU" if ok else "REPROVOU"))
        return 0 if ok else 1
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
