#!/usr/bin/env python3
"""024. A guia fala no vão: a frase, a ordem das coisas, a luz e a seta, com o Main e a tela partida de verdade.

- a frase da guia e o aviso do modo seguro são pílulas presas: embaixo dos avisos, fora da parte que rola, à vista mesmo com
  três erros e em 480 de altura; nem o tempo nem o clique as tira;
- uma ordem só: a frase, o vão parado, a tela, a rolagem parada, a luz e, com ela toda acesa, o cursor;
- o vão não passa pelo meio da luz, também depois de a pessoa rolar com a mão, e ninguém a puxa de volta;
- no fim, a frase e a luz levam ao botão que falta tocar, e se apagam juntas, sem deixar nada na tela;
- a seta do vão, só com o que é fixo: desiste da guia e devolve a pessoa ao mesmo lugar; ou, no modo seguro, volta à tela de
  antes, com o vão aberto. Nenhum aviso sai por causa dela, e o vão só com avisos não a tem;
- sem o vão, a guia fala pelo cartão do alto, como antes.

Com RUSTINHO_FOTOS=<pasta>, grava as telas como a pessoa as vê.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_guia_no_vao.py [raiz] [caso...]
"""
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402
import partida_real  # noqa: E402
import qml_023_faixas as faixas  # noqa: E402
import qml_janelinha_no_vao as janelinha  # noqa: E402

SISTEMA = janelinha.SISTEMA.replace("function abrir_em_segundo_plano() {}", "function abrir_em_segundo_plano() {}\n    function movimento_reduzido_sistema() { return false }"
                                       "\n    function conferir_campo(tipo, texto) { return tipo === \"cnpj\" && texto.replace(/[^0-9]/g, \"\") === \"11222333000181\" }", 1)
API = janelinha.API

# As mesmas Compras de mentira das faixas, com os arquivos que esperam a loja ter CNPJ.
CENA = (faixas.CENA[:faixas.CENA.index("    // ---- O que está à vista ----")]
        .replace('name: "Faixas023"', 'name: "GuiaNoVao"')) + r"""
    // ---- A loja sem estado nem CNPJ ----
    readonly property string cnpjBom: "11222333000181"
    property var sumidos: []
    function semLoja(uf) {
        zerarCompras()
        sumidos = []
        n.config = Object.assign(n.config, {uf: uf || "", cnpj: ""})
        const r = Object.assign({}, Api.respostas)
        r.config_salvar = d => { Object.assign(n.config, d); return ok(n.config) }
        r.estado = () => ok(Object.assign({}, w.estado, {tema: "dely"}))
        r.arquivos_conferir = d => ok({existem: d.arquivos, faltam: []})
        r.requisito_conferir = d => ok({id: d.id, falta: "Falta escolher.", satisfeito: n.config.cnpj !== ""})
        r.compra_importar = d => {
            if (n.config.cnpj === "") {
                esperando = {arquivos: d.caminhos.map(c => arquivo(c.split("/").pop())), notas: [], recusados: []}
                return {ok: false, erro: "Falta o CNPJ da loja.", campo: uf ? "requisito:loja.cnpj" : "requisito:loja.uf_cnpj"}
            }
            esperando = {arquivos: [], notas: [], recusados: []}
            return ok(chegou)
        }
        r.compras_espera = () => ok(Object.assign({}, esperando, {arquivos: esperando.arquivos.map(a => Object.assign({}, a, {sumiu: sumidos.includes(a.nome)}))}))
        Api.respostas = r
    }
    // Nada anda, nem falta andar.
    function quieto() {
        tryVerify(() => partida.assentado && !partida.descartando && !dosAvisos().assentando && w.janelinhasFechando.length === 0, 6000, "o vão não parou")
        wait(30)
    }
    function abriu_() { tryVerify(() => partida.aberto, 2000, "o vão não abriu"); quieto() }
    function fechou_() { tryVerify(() => !partida.aberto, 3000, "o vão não fechou"); quieto() }
    readonly property var guia: w ? todos(w.contentItem, i => i.pedacosVeu !== undefined && i.parent === w.contentItem)[0] : null
    function presas() { return partida.presas() }
    function frase() { return presas().map(p => p.texto).join(" | ") }
    function naTela(qual) { return String(pilha().currentItem).includes(qual) && !pilha().busy }
    // A luz chegou, o cursor também, e nada mais se mexe.
    function chegou_() {
        tryVerify(() => guia.opacidadeDestaque === 1 && !guia.chegadaDiretaPendente && partida.assentado && !guia.aguardandoChegada, 6000, "a luz não chegou")
        wait(200)
        quieto()
    }
    function apagou() { return guia.opacidadeDestaque === 0 && guia.alvo === null && presas().length === 0 && !guia.temAviso }
    function comErros(quantos) {
        const e = ["O valor não confere.", "Não consegui imprimir. Veja se a impressora está ligada.", "O backup de hoje não foi feito."].slice(0, quantos)
        for (const t of e) w.avisar(t, "erro")
        if (quantos) abriu_()
        return e
    }
    // De Compras a Configurações: importar sem a loja preenchida.
    function guiaDoCnpj(uf) {
        importar()
        tryVerify(() => naTela("TelaConfiguracoes"), 6000, "não foi a Configurações")
        tela = pilha().currentItem
        chegou_()
    }
    function campoDaLoja(rotulo) { return todos(tela, i => i.rotulo === rotulo && i.erro !== undefined)[0] }
    function dentroDe(item, pai) { for (let i = item; i; i = i.parent) if (i === pai) return true; return false }
    function botaoDaTela(texto) { return todos(tela, i => i.text === texto && i.clicked !== undefined && i.down !== undefined && aVista(i))[0] || null }
    function seta() { return todos(dosAvisos(), i => i.objectName === "setaDeRetorno")[0] }
    function tocarNaSeta() {
        quieto()
        const p = visto(seta())
        mouseClick(raizDaJanela(), p.x, p.y)
    }
    function preencherALoja() {
        const uf = campoDaLoja("Estado")
        if (uf && uf.indice <= 0) { uf.indice = 2; uf.escolhido(2); wait(30) }
        const c = campoDaLoja("CNPJ da loja")
        verify(c, "sem o campo do CNPJ")
        c.focar()
        for (const d of cnpjBom) keyClick(d)
        wait(60)
        return c
    }
    // Todas as luzes, com o brilho em volta: inteiras dentro da parte que rola e do mesmo lado do vão.
    function luzInteira(quando, soACaixa) {
        const brilho = soACaixa ? 0 : Tema.buscaAlcance, r = guia.recorte
        verify(guia.luzes.length > 0, quando + " sem luz")
        for (const l of Array.from(guia.luzes)) {
            const de = guia.mapToItem(null, 0, l.y - brilho).y, ate = guia.mapToItem(null, 0, l.y + l.height + brilho).y
            verify(l.y - brilho >= r.y - 0.5 && l.y + l.height + brilho <= r.y + r.height + 0.5,
                   quando + " A_LUZ_SAIU_DA_LISTA: " + (l.y - brilho) + " a " + (l.y + l.height + brilho) + " em " + r)
            const topo = partida.visto(de + 0.5), pe = partida.visto(ate - 0.5)
            fuzzyCompare(pe - topo, ate - de - 1, 0.01, quando + " O_VAO_PARTIU_A_LUZ")
            verify(topo >= 0 && pe <= w.height, quando + " a luz saiu da janela: " + topo + " a " + pe)
        }
    }

    // ================================================================== 1. As pílulas presas
    function test_a_frase_fica_a_vista_com_tres_erros_data() { return [[1366, 768], [1366, 480], [340, 480]].map(t => ({tag: t.join("x"), l: t[0], a: t[1]})) }
    function test_a_frase_fica_a_vista_com_tres_erros(d) {
        semLoja("SP")
        tamanho(d.l, d.a)
        emCompras()
        guiaDoCnpj()
        const texto = "Falta o CNPJ da loja. Digite o CNPJ e toque em Salvar (F2)."
        compare(frase(), texto)
        const erros = comErros(3)
        const conferir = quando => {
            quieto()
            compare(frase(), texto, quando)
            const p = presas()[0], de = visto(p, 0, 0).y, ate = visto(p, 0, p.height - 1).y
            verify(p.opacity === 1 && de >= partida.corteAgora && ate <= partida.corteAgora + partida.vao && ate <= w.height, quando + " A_FRASE_SAIU_DA_VISTA " + de + " a " + ate)
            // Ela é a última: a parte que rola acaba em cima dela, e nenhum aviso passa por trás.
            const lista = todos(dosAvisos(), i => i.objectName === "listaDosAvisos")[0]
            verify(visto(lista.parent, 0, lista.parent.height).y <= de, quando + " A_LISTA_PASSOU_DA_FRASE")
            verify(lista.parent.clip)
            // Sem lugar ao lado, a seta fica em cima, e a beirada do vizinho não passa por trás dela.
            if (dosAvisos().setaEmCima)
                verify(seta().y + seta().height <= lista.parent.y, quando + " A_SETA_POR_CIMA_DE_UM_AVISO")
        }
        conferir("com três erros")
        compare(frases(), erros)
        foto("frase_com_erros_" + d.tag)
        // Um aviso de cada vez, inteiro, para a frase e a tela não ficarem espremidas.
        compare(dosAvisos().cabem, 1, "A_LISTA_TOMOU_O_LUGAR")
        compare(dosAvisos().aVista().length, 1)
        for (const i of [0, 2]) { dosAvisos().rolarAte(i); wait(300); conferir("com a lista no aviso " + i) }
        fila.andar(60000, fila.vivas())
        conferir("depois de 60 s")
        clicarOndeVe(presas()[0], 40)
        wait(400)
        conferir("depois do clique")
        for (let i = 0; i < 3; ++i) { clicarOndeVe(pilulas()[dosAvisos().primeira], 40); wait(500); conferir("sem um dos erros") }
        compare(frases(), [])
        verify(partida.aberto)
    }
    function test_sem_o_abismo_fala_no_cartao_do_alto() {
        semLoja("SP")
        emCompras()
        w.abismoLigado = false
        importar()
        tryVerify(() => naTela("TelaConfiguracoes"), 6000)
        tela = pilha().currentItem
        tryVerify(() => guia.opacidadeDestaque === 1, 4000)
        foto("sem_o_abismo")
        const letras = todos(raizDaJanela(), i => typeof i.text === "string" && aVista(i)).map(i => i.text)
        verify(letras.some(t => t.includes("Falta o CNPJ da loja")), "SEM_FRASE_NENHUMA " + letras)
        verify(guia.alturaNoAlto > 0)
        keyClick(Qt.Key_Escape)
        tryVerify(() => naTela("TelaCompras") && !guia.temAviso && guia.opacidadeDestaque === 0, 4000)
    }
    function test_modo_seguro_de_uma_pessoa_a_outra() {
        zerarCompras()
        const quem = w.estado.usuario
        ir("TelaVender")
        noModoSeguro(true)
        abriu_()
        const daqui = frase()
        verify(daqui.startsWith("O banco de dados deste caixa tem um problema."))
        const entrada = "O banco de dados deste caixa tem um problema. O Rustinho bloqueou a gravação. Chame o gerente para restaurar um backup bom."
        // Em nenhum instante o vão fecha: nem na troca de pessoa, nem na tela de entrada.
        let fechou = false
        const olhar = () => { if (!partida.aberto) fechou = true }
        partida.vaoChanged.connect(olhar)
        for (const pessoa of [Object.assign({}, quem, {id: "outra", nome: "Outra"}), null, quem]) {
            w.estado = Object.assign({}, w.estado, {usuario: pessoa})
            w.trocarPara(pessoa ? "TelaVender" : "TelaEntrar", {})
            tryVerify(() => !pilha().busy, 3000)
            quieto()
            wait(300)
            compare(frase(), pessoa ? daqui : entrada,
                    "SUMIU com " + (pessoa ? pessoa.nome : "ninguém"))
        }
        partida.vaoChanged.disconnect(olhar)
        verify(!fechou, "O_VAO_FECHOU")
    }

    // O banco com defeito continua só para consulta, inclusive depois de trocar a cópia.
    function noSeguro(gerente, copias, interrompida) {
        zerarCompras()
        w.estado = Object.assign({}, w.estado, {usuario: {id: "u1", nome: "Teste", gerente: gerente}})
        n.backup.lista = Array.from({length: copias}, (_, i) => ({
            quando: (20 - i) + "/12/2026 às 09:30", caixa: "caixa1", tamanho: 1024, temSenha: true,
            antes: i < copias - 1, caminho: "/copias/" + i
        }))
        if (interrompida) n.backup.interrompida = {tentar: n.backup.lista[0]}
        let pode = gerente
        Api.respostas = Object.assign({}, Api.respostas, {
            permissao: d => ok({pode: pode && (gerente || ["configuracoes", "backup", "simultaneidade"].includes(d.acao))}),
            gerente_liberar: d => {
                if (!d.acoes || d.senha !== "prova") return {ok: false, erro: "Confira a senha."}
                pode = true
                return ok({})
            },
            ajustes_livres_ler: () => ok(n.config), gerente_ler: () => ok(n.permissoes),
            backup_ler: () => ok(n.backup), usuarios_entrada: ok([{id: "u1", nome: "Teste", gerente: true}]),
            backup_restaurar: d => d.senha === "prova" ? ok({reabrir: true, conferido: true}) : {ok: false, campo: "senha", erro: "Confira a senha."},
            estado: () => ok(Object.assign({}, w.estado, {usuario: null, tema: "dely"}))
        })
        noModoSeguro(true)
    }
    function iniciarRestauracao() {
        abriu_()
        const b = todos(presas()[0], i => i.objectName === "botaoDoAviso" && aVista(i))[0]
        verify(b && b.text === "Restaurar um backup", "sem o botão de restaurar")
        clicarOndeVe(b)
    }
    function test_confirmacao_no_seguro() {
        noSeguro(true, 1)
        ir("TelaConfiguracoes", {secao: "backup"})
        abriu_()
        const backup = todos(tela, i => i.perguntarRestaurar !== undefined)[0]
        backup.perguntarRestaurar(n.backup.lista[0])
        tryVerify(() => w.janelinhaDoVao?.opened && partida.comFolha, 5000)
        const aviso = w.janelinhaDoVao.mensagem
        verify(aviso.includes("só para o suporte") && !aviso.includes("dá para desfazer"), aviso)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !w.temJanelinhaAberta)
        verify(!Api.chamados.some(c => c.cmd === "backup_restaurar"))
    }
    function test_lista_de_copias_na_menor_janela() {
        noSeguro(true, 2)
        tamanho(340, 480)
        ir("TelaConfiguracoes", {secao: "backup"})
        abriu_()
        const abrir = todos(tela, i => i.objectName === "abrirRestauracao" && i.visible)[0]
        verify(abrir, "sem o caminho para a lista de cópias")
        abrir.clicked()
        wait(60)
        const linhas = todos(tela, i => i.modelData?.caminho !== undefined && i.index !== undefined && i.visible)
        compare(linhas.length, 2)
        for (const linha of linhas) {
            const botao = todos(linha, i => i.text === "Restaurar" && i.clicked !== undefined)[0]
            verify(botao && botao.mapToItem(linha, botao.width, 0).x <= linha.width, "botão fora da linha")
            for (const t of [linha.modelData.quando, "Caixa 1", "Trancado"].concat(linha.modelData.antes ? ["antes de restaurar"] : [])) {
                const texto = todos(linha, i => i.text?.includes && i.text.includes(t) && i.truncated !== undefined)[0]
                verify(texto && !texto.truncated && texto.width > 0, "não dá para conferir " + t)
            }
        }
    }
    function noPeDoSeguro() {
        quieto()
        compare(presas().length, 1, frase())
        verify(seta().visible)
        fuzzyCompare(partida.corteAgora + partida.vao, w.height, 0.5)
    }
    function foiAoBackup() {
        tryVerify(() => naTela("TelaConfiguracoes") && pilha().currentItem.secao === "backup", 6000)
        tela = pilha().currentItem
        tryVerify(() => w.guiaAtiva?.id === "modo.seguro", 3000, "sem a guia do modo seguro")
        chegou_()
        if (pilulaDe("Não salvo")) {
            clicarOndeVe(pilulaDe("Não salvo"), 40)
            tryCompare(fila, "total", 0)
        }
        noPeDoSeguro()
        luzInteira("Backup", true)
    }
    function test_seguro_na_mesma_tela_data() { return ["gerente", "caixa", "caixa com recado"].map(tag => ({tag})) }
    function test_seguro_na_mesma_tela(d) {
        const gerente = d.tag === "gerente"
        noSeguro(gerente, 7)
        ir("TelaConfiguracoes")
        const antes = tela, parte = tela.secao, recado = campoDaLoja("Comprovante de venda")
        compare(parte, gerente ? "loja" : "impressao")
        if (d.tag === "caixa com recado") {
            recado.texto = "Ainda por salvar"
            tela.conferirAlteracao()
            verify(tela.alterado)
        }
        const escrito = recado.texto
        iniciarRestauracao()
        if (!gerente) {
            tryVerify(() => w.janelinhaDoVao?.opened && partida.comFolha, 5000)
            quieto()
            const j = w.janelinhaDoVao
            compare(j.titulo, "Senha do gerente")
            compare(j.acoes, ["configuracoes", "backup", "simultaneidade"])
            const senha = todos(j.contentItem, i => i.rotulo === "Senha do gerente")[0]
            senha.focarSempre()
            for (const l of "prova") keyClick(l)
            keyClick(Qt.Key_Return)
        }
        foiAoBackup()
        compare(Api.chamados.filter(c => c.cmd === "gerente_liberar").length, gerente ? 0 : 1)
        compare([tela, tela.semGerente, guia.alvo.text], [antes, false, "Restaurar"])
        verify(frase().includes("mais nova"))
        clicarOndeVe(guia.alvo)
        tryVerify(() => w.janelinhaDoVao?.opened && partida.comFolha, 4000)
        verify(w.janelinhaDoVao.titulo.includes(n.backup.lista[6].quando), "indicou a cópia errada")
        compare(w.janelinhaDoVao.mensagem.includes("Há mudanças por salvar"), d.tag === "caixa com recado")
        keyClick(Qt.Key_Escape)
        tryVerify(() => !w.temJanelinhaAberta)
        tocarNaSeta()
        tryVerify(() => !w.guiaAtiva && tela.secao === parte && !w.temJanelinhaAberta)
        noPeDoSeguro()
        compare(recado.texto, escrito)
        compare(tela.alterado, d.tag === "caixa com recado")
        tela.escolherSecao("loja")
        compare(tela.secao, "loja")
        tela.escolherSecao("impressao")
        compare(tela.secao, "impressao")
        compare(recado.texto, escrito)
    }
    // Quem já estava no Backup volta ao que via: o resumo, ou a lista de cópias que tinha aberto.
    function test_seguro_no_proprio_backup_data() { return [{tag: "resumo", lista: false}, {tag: "lista aberta", lista: true}] }
    function test_seguro_no_proprio_backup(d) {
        noSeguro(true, 2)
        ir("TelaConfiguracoes", {secao: "backup"})
        const lista = () => todos(tela, i => i.objectName === "listaRestaurar")[0].visible
        if (d.lista) todos(tela, i => i.objectName === "abrirRestauracao" && i.visible)[0].clicked()
        compare(lista(), d.lista)
        iniciarRestauracao()
        foiAoBackup()
        compare([lista(), guia.alvo.text], [true, "Restaurar"])
        tocarNaSeta()
        tryVerify(() => !w.guiaAtiva && naTela("TelaConfiguracoes") && tela.secao === "backup", 5000)
        tryVerify(() => lista() === d.lista, 5000, "não voltou ao que a pessoa via")
        noPeDoSeguro()
    }
    function test_seguro_senha_e_troca() {
        noSeguro(false, 1)
        ir("TelaCompras")
        const origem = tela
        for (const desistiu of [true, false]) {
            iniciarRestauracao()
            tryVerify(() => w.janelinhaDoVao?.opened && partida.comFolha, 5000)
            quieto()
            const senha = todos(w.janelinhaDoVao.contentItem, i => i.rotulo === "Senha do gerente")[0]
            senha.focarSempre()
            for (const l of "prova") keyClick(l)
            if (desistiu) {
                const voltar = todos(w.janelinhaDoVao.background, i => i.objectName === "setaDeRetorno" && aVista(i))[0]
                verify(voltar)
                mouseClick(voltar)
                tryVerify(() => !w.temJanelinhaAberta, 4000, "a seta não fechou o pedido")
                verify(senha.texto === "", "a senha ficou depois de desistir")
                verify(pilha().currentItem === origem && !w.guiaAtiva)
                noPeDoSeguro()
            } else keyClick(Qt.Key_Return)
        }
        foiAoBackup()
        compare(Api.chamados.filter(c => c.cmd === "gerente_liberar").length, 1)
        w.trocarUsuario()
        tryVerify(() => naTela("TelaEntrar") && !w.guiaAtiva)
        noPeDoSeguro()
        verify(frase().includes("Chame o gerente") && !presas()[0].botao)
        verify(!Api.chamados.some(c => c.cmd === "backup_restaurar"))
    }
    function test_seguro_alternativas_data() { return [{tag: "interrompida"}, {tag: "sem cópias"}] }
    function test_seguro_alternativas(d) {
        const tentar = d.tag === "interrompida"
        noSeguro(true, tentar ? 1 : 0, tentar)
        ir("TelaCompras")
        iniciarRestauracao()
        foiAoBackup()
        const alvo = tentar ? "Tentar de novo" : "Abrir outro arquivo"
        verify(guia.alvo.text.startsWith(alvo) && frase().includes(alvo), frase())
        keyClick(Qt.Key_F11)
        tryVerify(() => naTela("TelaPecas"))
        noPeDoSeguro()
        w.voltar()
        foiAoBackup()
        verify(guia.alvo.text.startsWith(alvo))
        tocarNaSeta()
        tryVerify(() => naTela("TelaCompras") && !w.guiaAtiva)
        noPeDoSeguro()
        iniciarRestauracao()
        foiAoBackup()
        w.inicio()
        tryVerify(() => naTela("TelaInicio") && !w.guiaAtiva)
        noPeDoSeguro()
    }
    function test_seguro_ate_reabrir_data() { return [[1366, 768], [340, 480]].map(t => ({tag: t.join("x"), t})) }
    function test_seguro_ate_reabrir(d) {
        noSeguro(true, 1)
        tamanho(d.t[0], d.t[1])
        ir("TelaCompras")
        abriu_()
        noPeDoSeguro()
        foto("seguro_sozinho_" + d.tag)
        const pessoa = w.estado.usuario
        let fechou = false
        const conferir = () => { if (partida.vao <= 0) fechou = true }
        partida.vaoChanged.connect(conferir)
        try {
            iniciarRestauracao()
            foiAoBackup()
            foto("seguro_guia_" + d.tag)
            for (let i = 0; i < 2; ++i) {
                compare(guia.alvo.text, "Restaurar")
                clicarOndeVe(guia.alvo)
                tryVerify(() => w.janelinhaDoVao?.opened && partida.comFolha, 5000)
                quieto()
                const continuar = todos(w.janelinhaDoVao.contentItem, b => b.text === "Continuar" && b.clicked !== undefined)[0]
                mouseClick(continuar)
                tryVerify(() => guia.alvo?.senha === true && !w.temJanelinhaAberta)
                chegou_()
                verify(frase().includes("senha") && dentroDe(w.activeFocusItem, guia.alvo))
                for (const l of "prova") keyClick(l)
                if (i === 0) {
                    const campo = guia.alvo
                    tocarNaSeta()
                    tryVerify(() => guia.alvo?.text === "Restaurar")
                    chegou_()
                    compare(campo.texto, "")
                    verify(!Api.chamados.some(c => c.cmd === "backup_restaurar"))
                } else keyClick(Qt.Key_Return)
            }
            tryVerify(() => naTela("TelaEntrar") && !w.guiaAtiva, 6000)
            noPeDoSeguro()
            verify(w.estado.modoSeguro && frase().includes("Feche e abra"))
            compare([presas()[0].botao, frases()], ["Fechar o Rustinho", []])
            foto("seguro_restaurado_" + d.tag)
            w.estado = Object.assign({}, w.estado, {usuario: pessoa})
            w.trocarPara("TelaInicio")
            noPeDoSeguro()
            verify(frase().includes("Feche e abra"))
            compare(Api.chamados.filter(c => c.cmd === "backup_restaurar").length, 1)
            verify(!fechou, "o vão fechou durante o reparo")
        } finally {
            partida.vaoChanged.disconnect(conferir)
            if (w.backupRestaurado) w.backupRestaurado = false
        }
    }
    function test_seguro_na_reserva() {
        noSeguro(true, 1)
        ir("TelaCompras")
        w.abismoLigado = false
        tryVerify(() => !partida, 4000)
        passar(400)
        const f = todos(w.contentItem, i => i.objectName === "faixaModoSeguro" && aVista(i))[0]
        verify(f.texto.includes("Configurações › Simultaneidade › Backup"), f.texto)
        mouseClick(todos(f, i => i.objectName === "botaoRestaurarBackupModoSeguro")[0])
        tryVerify(() => naTela("TelaConfiguracoes"), 6000, "não abriu as configurações")
        tryVerify(() => guia.alvo?.text === "Restaurar", 6000, "sem luz no botão")
        verify(guia.temAviso)
        w.abismoLigado = true
    }

    // ================================================================== 2. Uma ordem só
    // Cada fato na hora em que acontece, com o que estava parado nesse instante.
    property var fatos: []
    function fato(nome) {
        if (!partida || fatos.some(f => f.nome === nome)) return
        const a = guia.areaRolagem
        fatos = fatos.concat({nome: nome, em: Date.now(), parado: partida.assentado, vao: partida.vao, luz: guia.opacidadeDestaque, y: a ? a.contentY : 0,
                              rolando: ServicosDaTela.movimentoAtivo || guia.aguardandoChegada})
    }
    function doFato(nome) { const f = fatos.find(x => x.nome === nome); verify(f, "não aconteceu: " + nome + " em " + fatos.map(x => x.nome)); return f }
    Connections {
        target: teste.guia
        ignoreUnknownSignals: true
        function onFraseChanged() { if (teste.guia.frase !== "") teste.fato("frase") }
        function onOpacidadeDestaqueChanged() { if (teste.guia.opacidadeDestaque > 0) teste.fato("luz") }
    }
    Connections { target: teste.w ? teste.pilha() : null; function onCurrentItemChanged() { teste.fato("tela") } }
    Connections {
        target: teste.w
        function onActiveFocusItemChanged() {
            const alvo = teste.guia ? teste.guia.alvo : null
            if (alvo && teste.dentroDe(teste.w.activeFocusItem, alvo)) teste.fato("cursor")
        }
    }
    function test_a_ordem_data() {
        const l = []
        for (const m of ["desligado", "ligado"]) for (const e of [0, 3]) l.push({tag: (m === "ligado" ? "menos movimento" : "comum") + ", " + e + " erros", movimento: m, erros: e})
        return l
    }
    function test_a_ordem(d) {
        semLoja("SP")
        // Baixa: o campo fica fora da vista, e a tela rola até ele.
        tamanho(1366, 480)
        Tema.modoMovimento = d.movimento
        compare(Tema.movimentoReduzido, d.movimento === "ligado")
        emCompras()
        comErros(d.erros)
        fatos = []
        guiaDoCnpj()
        const f = ["frase", "tela", "luz", "cursor"].map(doFato)
        compare(fatos.map(x => x.nome), ["frase", "tela", "luz", "cursor"], "FORA_DE_ORDEM")
        verify(f[1].parado, "A_TELA_MUDOU_COM_O_VAO_ANDANDO")
        verify(f[2].parado, "ACENDEU_COM_O_VAO_ANDANDO")
        verify(!f[2].rolando, "ACENDEU_ANTES_DE_A_TELA_PARAR")
        compare(f[3].luz, 1, "O_CURSOR_CHEGOU_ANTES_DA_LUZ")
        // Depois da luz, nada mais anda.
        fuzzyCompare(f[2].y, guia.areaRolagem.contentY, 0.5, "ROLOU_DEPOIS_DA_LUZ")
        compare(f[2].vao, partida.vao, "O_VAO_MUDOU_DEPOIS_DA_LUZ")
        verify(partida.vao > 0)
        luzInteira("no fim")
    }
    // A pessoa saiu da tela antes de o vão parar: a guia não a leva para lugar nenhum.
    function test_saiu_antes_de_o_vao_parar() {
        semLoja("SP")
        emCompras()
        tela.importar(["/notas/a.xml"])
        verify(w.guiaAtiva !== null && naTela("TelaCompras"), "a tela mudou antes do vão")
        w.voltar()
        tryVerify(() => naTela("TelaInicio"), 3000)
        tryVerify(() => apagou() && !partida.aberto, 4000, "SOBROU_A_GUIA " + frase())
        compare(w.guiaAtiva, null)
        wait(600)
        verify(naTela("TelaInicio"), "A_GUIA_LEVOU_A_PESSOA")
    }
    // F11 nesse instante: a guia não anda por baixo da busca, e começa na volta.
    function test_busca_antes_de_o_vao_parar() {
        semLoja("SP")
        emCompras()
        tela.importar(["/notas/a.xml"])
        verify(w.guiaAtiva !== null && naTela("TelaCompras"), "a tela mudou antes do vão")
        keyClick(Qt.Key_F11)
        tryVerify(() => naTela("TelaPecas"), 3000)
        wait(600)
        verify(naTela("TelaPecas") && apagou(), "A_GUIA_ANDOU_POR_BAIXO")
        w.voltar()
        tryVerify(() => naTela("TelaConfiguracoes"), 4000, "A_GUIA_PAROU_NO_CAMINHO " + frase())
        tela = pilha().currentItem
        chegou_()
        verify(dentroDe(w.activeFocusItem, campoDaLoja("CNPJ da loja")))
    }
    // Com uma janelinha na frente, a guia espera ela sair.
    function test_nao_troca_de_tela_com_janelinha_aberta() {
        semLoja("SP")
        emCompras()
        w.confirmar("Apagar tudo?", "Isto não volta.", "Apagar", () => {})
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 1, 2000)
        w.guiar("requisito:loja.cnpj", "", () => {})
        wait(2600)
        verify(naTela("TelaCompras"), "TROCOU_POR_BAIXO_DA_JANELINHA")
        keyClick(Qt.Key_Escape)
        tryVerify(() => naTela("TelaConfiguracoes"), 4000, "NAO_SEGUIU")
        tela = pilha().currentItem
        chegou_()
    }

    // ================================================================== 3. A luz inteira
    function test_a_luz_inteira_data() {
        const l = []
        for (const t of [[1366, 480], [1366, 690], [1366, 974], [340, 480]])
            for (const onde of ["alto", "meio", "pé"]) l.push({tag: t.join("x") + ", no " + onde, l: t[0], a: t[1], onde: onde})
        return l
    }
    function test_a_luz_inteira(d) {
        semLoja("SP")
        tamanho(d.l, d.a)
        emCompras()
        guiaDoCnpj()
        comErros(3)
        const campos = todos(tela, i => i.rotulo && i.caixaDaLuz && dentroDe(i, guia.areaRolagem) && i.visible && i.width > 0 && i.height > 0)
        verify(campos.length >= 3, "poucos campos: " + campos.map(c => c.rotulo))
        const campo = campos[{"alto": 0, "meio": Math.floor(campos.length / 2), "pé": campos.length - 1}[d.onde]]
        let acesa = false
        w.guiaDestacar(campo, guia.areaRolagem, () => {}, [campo])
        tryVerify(() => {
            acesa = acesa || (partida.movendo && guia.opacidadeDestaque > 0)
            return !partida.movendo && !guia.aguardandoChegada && guia.opacidadeDestaque === 1
        }, 4000)
        verify(!acesa, "ACENDEU_COM_O_VAO_ANDANDO")
        chegou_()
        const estreita = d.l < 420
        foto("luz_" + d.l + "x" + d.a + "_" + d.onde.replace("é", "e"))
        luzInteira("ao chegar,", estreita)
        // A pessoa rola com a mão: a lista para onde ela deixou, e o vão sai da frente da luz.
        const a = guia.areaRolagem
        for (const passo of [-1, -1, 1]) {
            const y0 = a.contentY, p = a.mapToItem(null, a.width / 2, 30)
            mouseWheel(raizDaJanela(), p.x, partida.visto(p.y), 0, passo * 120)
            tryVerify(() => !a.moving && !ServicosDaTela.movimentoAtivo, 3000)
            wait(260)
            const y1 = a.contentY
            quieto()
            wait(400)
            fuzzyCompare(a.contentY, y1, 0.5, "PUXOU_A_PESSOA_DE_VOLTA de " + y0)
            for (const l of Array.from(guia.luzes)) {
                const brilho = estreita ? 0 : Tema.buscaAlcance, de = Math.max(guia.recorte.y, l.y - brilho), ate = Math.min(guia.recorte.y + guia.recorte.height, l.y + l.height + brilho)
                if (ate - de > 1)
                    fuzzyCompare(partida.visto(ate - 0.5) - partida.visto(de + 0.5), ate - de - 1, 0.01, "O_VAO_PARTIU_A_LUZ depois de rolar")
            }
        }
    }
    // Um aviso comum no meio da guia: entra em cima da frase, e a luz e a tela ficam onde estão.
    function test_aviso_no_meio_da_guia() {
        semLoja("SP")
        emCompras()
        guiaDoCnpj()
        const texto = frase(), campo = guia.alvo, y = partida.visto(campo.mapToItem(null, 0, 0).y), cursor = w.activeFocusItem
        w.avisar("O valor não confere.", "erro")
        abriu_()
        compare([frases(), frase()], [["O valor não confere."], texto])
        verify(visto(pilulas()[0], 0, pilulas()[0].height).y < visto(presas()[0], 0, 0).y, "o aviso não está em cima da frase")
        compare([guia.alvo, guia.opacidadeDestaque, w.activeFocusItem], [campo, 1, cursor])
        fuzzyCompare(partida.visto(campo.mapToItem(null, 0, 0).y), y, 0.5, "O_CAMPO_SAIU_DO_LUGAR")
        luzInteira("com o aviso")
        foto("aviso_no_meio")
        clicarOndeVe(pilulas()[0], 40)
        tryVerify(() => frases().length === 0, 2000)
        quieto()
        compare(frase(), texto, "A_FRASE_FOI_JUNTO")
        compare(guia.opacidadeDestaque, 1)
    }

    // ================================================================== 4. O fim
    function guardarALoja() {
        preencherALoja()
        keyClick(Qt.Key_F2)
        tryVerify(() => naTela("TelaCompras"), 5000, "não voltou a Compras")
        tela = pilha().currentItem
    }
    function test_o_fim_em_compras_data() { return ["tocou no botão", "seta", "outra tela", "o botão sumiu", "F11"].map(t => ({tag: t})) }
    function test_o_fim_em_compras(d) {
        semLoja("SP")
        emCompras()
        guiaDoCnpj()
        guardarALoja()
        const texto = "Pronto. Agora toque em Importar agora."
        tryVerify(() => frase() === texto, 4000, "disse: " + frase())
        chegou_()
        const b = botaoDaTela("Importar agora")
        compare(guia.alvo, b, "A_LUZ_NAO_ESTA_NO_BOTAO")
        luzInteira("no botão,")
        foto("fim_em_compras")
        // Quem importa é a pessoa, e a frase espera por ela.
        compare(Api.chamados.filter(c => c.cmd === "compra_importar").length, 1, "IMPORTOU_SOZINHO")
        fila.andar(60000, fila.vivas())
        wait(300)
        quieto()
        compare(frase(), texto)
        if (d.tag === "tocou no botão") {
            clicarOndeVe(b)
            compare(Api.chamados.filter(c => c.cmd === "compra_importar").length, 2)
        } else if (d.tag === "seta") {
            tocarNaSeta()
        } else if (d.tag === "outra tela") {
            w.abrir("TelaVender", {})
        } else if (d.tag === "o botão sumiu") {
            tela.pendentes = []
        } else {
            keyClick(Qt.Key_F11)
            tryVerify(() => naTela("TelaPecas"), 3000)
            tryVerify(() => presas().length === 0 && guia.opacidadeDestaque === 0, 2000, "FOI_JUNTO_PARA_A_BUSCA")
            w.voltar()
            tryVerify(() => naTela("TelaCompras"), 3000)
            tryVerify(() => frase() === texto, 3000, "NAO_VOLTOU_DA_BUSCA")
            chegou_()
            compare(guia.alvo, botaoDaTela("Importar agora"))
            tocarNaSeta()
        }
        tryVerify(() => apagou(), 3000, "SOBROU: " + frase() + ", luz " + guia.opacidadeDestaque)
        tryVerify(() => !partida.aberto || pilulas().length > 0, 3000)
        compare(w.fimDaGuia, null)
        if (d.tag === "seta") {
            verify(naTela("TelaCompras"), "A_SETA_SAIU_DA_TELA")
            compare(tela.pendentes.length, 2)
        }
    }
    function test_o_fim_na_menor_janela() {
        semLoja("SP")
        tamanho(340, 480)
        emCompras()
        guiaDoCnpj()
        guardarALoja()
        tryVerify(() => frase() === "Pronto. Agora toque em Ver os arquivos.", 4000, "disse: " + frase())
        chegou_()
        foto("fim_na_menor")
        compare(guia.alvo.text, "Ver os arquivos")
        luzInteira("no botão,", true)
    }
    function test_o_fim_sem_botao() {
        semLoja("SP")
        emCompras()
        guiaDoCnpj()
        sumidos = ["a.xml", "b.xml"]
        guardarALoja()
        tryVerify(() => frase() === "Pronto. Pode continuar.", 4000, "disse: " + frase())
        wait(500)
        compare([guia.opacidadeDestaque, guia.alvo], [0, null], "ACENDEU_SEM_BOTAO")
        const de = Date.now()
        tryVerify(() => presas().length === 0, 10000, "NAO_PASSOU_SOZINHA")
        verify(Date.now() - de > 6000, "PASSOU_CEDO " + (Date.now() - de))
        fechou_()
    }
    // A frase e a luz se apagam no mesmo passo, e o vão só encolhe depois.
    function test_frase_e_luz_saem_juntas() {
        // Com o computador cheio, um quadro só pode durar mais que a saída inteira: aí se olha outra saída. Quem some de uma vez some em todas.
        let vao = 0, passos = []
        const aosPoucos = () => passos.some((p, i) => i % 2 === 1 && p[0] > 0.02 && p[0] < 0.98)
        const olhar = () => { if (guia.saindo) passos.push([guia.opacidadeDaFrase, guia.opacidadeDestaque, partida.vao, presas().length ? presas()[0].parent.opacity : -1]) }
        for (let vez = 0; vez < 4 && !aosPoucos(); ++vez) {
            passos = []
            semLoja("SP")
            emCompras()
            guiaDoCnpj()
            vao = partida.vao
            guia.opacidadeDaFraseChanged.connect(olhar)
            guia.opacidadeDestaqueChanged.connect(olhar)
            tocarNaSeta()
            tryVerify(() => apagou(), 3000)
            guia.opacidadeDaFraseChanged.disconnect(olhar)
            guia.opacidadeDestaqueChanged.disconnect(olhar)
            tryVerify(() => naTela("TelaCompras"), 3000)
            fechou_()
            compare(frases(), [])
        }
        verify(aosPoucos(), "sumiram de uma vez: " + JSON.stringify(passos))
        // Em cada quadro, a primeira das duas muda um instante antes da outra: valem os pares já completos.
        for (let i = 1; i < passos.length; i += 2) {
            fuzzyCompare(passos[i][0], passos[i][1], 0.08, "SAIRAM_SEPARADAS " + JSON.stringify(passos))
            compare(passos[i][2], vao, "O_VAO_ENCOLHEU_COM_A_FRASE_A_VISTA")
        }
    }
    readonly property var fichaDaPessoa: ({id: "c1", codigo: "12", papel: "cliente", cliente: true, fornecedor: false, funcionario: false, tipo: "F", documento: "", nome: "Marina Alves", fantasia: "", ie: "",
        indicadorIe: 9, telefone: "", celular: "", email: "", cep: "", logradouro: "", numero: "", complemento: "", bairro: "", municipio: "", uf: "", limiteCredito: "", diaVencimento: "", observacoes: "",
        ativo: true, veiculos: [], historico: []})
    // Numa ficha, um campo de cada vez, com o total do começo, e no fim a luz no Salvar.
    function test_varios_campos_numa_ficha() {
        semLoja("SP")
        Api.respostas = Object.assign({}, Api.respostas, {pessoa_abrir: ok(fichaDaPessoa), ufs_listar: ok({ufs: ["SP"]})})
        ir("TelaPessoa", {pessoaId: "c1"})
        wait(300)
        const nomes = todos(tela, i => i.rotulo && i.erro !== undefined && i.caixaDaLuz && i.texto === "" && i.focar && aVista(i)).slice(0, 3)
        compare(nomes.length, 3)
        const falta = () => nomes.filter(c => c.texto.length < 3).map(c => ({campo: c.rotulo, item: c, titulo: "", texto: "Preencha " + c.rotulo + ".", rolagem: null}))
        verify(w.iniciarValidacaoProgressiva(tela, falta))
        const letras = []
        for (let i = 0; i < 3; ++i) {
            tryVerify(() => frase().startsWith("Passo " + (i + 1) + " de 3. "), 3000, "no " + (i + 1) + "º campo disse: " + frase())
            verify(frase().includes(nomes[i].rotulo))
            letras.push(frase())
            chegou_()
            if (i === 0) foto("ficha_passo_1")
            nomes[i].texto = "abcd"
            w.reavaliarValidacaoProgressiva(tela, true)
        }
        tryVerify(() => frase() === "Pronto. Agora toque em Salvar (F2).", 3000, "no fim disse: " + frase())
        chegou_()
        compare(guia.alvo, tela.botaoDeSalvar, "A_LUZ_NAO_ESTA_NO_SALVAR")
        luzInteira("no Salvar,", true)
        foto("ficha_salvar")
        tocarNaSeta()
        tryVerify(() => apagou(), 2000, "SOBROU " + frase())
        verify(naTela("TelaPessoa"), "A_SETA_SAIU_DA_FICHA")
        compare(nomes.map(c => c.texto.length > 0), [true, true, true])
    }
    // O F11 no meio: tudo sai junto, e na volta reaparece na mesma ordem.
    function test_busca_livre_no_meio() {
        semLoja("SP")
        emCompras()
        guiaDoCnpj()
        const texto = frase(), campo = guia.alvo
        keyClick("1"); keyClick("1")
        const escrito = w.activeFocusItem.text
        keyClick(Qt.Key_F11)
        tryVerify(() => naTela("TelaPecas"), 3000)
        tryVerify(() => presas().length === 0 && guia.opacidadeDestaque === 0, 2000, "FOI_JUNTO_PARA_A_BUSCA")
        fatos = []
        w.voltar()
        tryVerify(() => naTela("TelaConfiguracoes"), 3000)
        chegou_()
        compare([frase(), guia.alvo], [texto, campo])
        compare([w.activeFocusItem.text, dentroDe(w.activeFocusItem, campo)], [escrito, true])
        // (O cursor é da ficha, e volta com ela: a pessoa segue escrevendo sem esperar.)
        compare(fatos.map(x => x.nome).filter(x => ["frase", "luz"].includes(x)), ["frase", "luz"], "FORA_DE_ORDEM")
        verify(doFato("luz").parado, "ACENDEU_COM_O_VAO_ANDANDO")
    }
    // Estado e CNPJ: o total é sempre dois, e com os dois certos a luz vai ao Salvar.
    function test_estado_e_cnpj() {
        semLoja("")
        emCompras()
        guiaDoCnpj()
        compare(frase(), "Passo 1 de 2. Escolha o estado da loja.")
        compare(guia.luzes.length, 2)
        foto("estado_e_cnpj")
        const uf = campoDaLoja("Estado")
        uf.indice = 2; uf.escolhido(2)
        tryVerify(() => frase() === "Passo 2 de 2. Digite o CNPJ da loja.", 2000, "disse: " + frase())
        tryVerify(() => guia.luzes.length === 1, 2000)
        preencherALoja()
        tryVerify(() => frase() === "Pronto. Agora toque em Salvar (F2).", 2000, "disse: " + frase())
        chegou_()
        compare(guia.alvo, tela.botaoDeSalvar)
        // Apagou um número: a luz volta ao campo, sem perder a conta.
        const c = campoDaLoja("CNPJ da loja")
        c.focar()
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_Backspace)
        tryVerify(() => frase() === "Passo 2 de 2. Digite o CNPJ da loja.", 2000, "disse: " + frase())
        tryVerify(() => guia.alvo !== tela.botaoDeSalvar && guia.opacidadeDestaque === 1, 3000)
    }
    function test_palavras_que_ninguem_usa_no_balcao() {
        const proibidas = /requisito|pend[êe]ncia|valida[çc]|campo obrigat|etapa|opera[çc][ãa]o|destacad|duplicata/i
        for (const id of Object.keys(w.requisitos)) {
            const r = w.requisitos[id]
            for (const t of [r.titulo, r.texto])
                verify(!proibidas.test(t), id + ": " + t)
        }
    }

    // ================================================================== 5. A seta do vão
    // De volta, está tudo como a pessoa deixou, com o cursor no mesmo lugar do mesmo campo.
    function test_seta_desiste_e_volta() {
        semLoja("SP")
        emCompras()
        const campo = w.activeFocusItem
        verify(campo && campo.cursorPosition !== undefined, "Compras abre com o cursor na busca")
        for (const c of "freios") keyClick(c)
        wait(400)
        campo.cursorPosition = 3
        comErros(1)
        guiaDoCnpj()
        // O primeiro toque desiste da guia; os avisos ficam onde estão.
        tocarNaSeta()
        tryVerify(() => naTela("TelaCompras"), 3000, "A_SETA_NAO_VOLTOU")
        tela = pilha().currentItem
        tryVerify(() => presas().length === 0 && guia.opacidadeDestaque === 0, 2000)
        quieto()
        wait(300)
        compare([frase(), w.guiaAtiva, w.fimDaGuia], ["", null, null], "VEIO_FRASE_DEPOIS_DA_DESISTENCIA")
        compare(frases(), ["O valor não confere."], "UM_TOQUE_FEZ_DUAS_COISAS")
        compare(tela.pendentes.length, 2, "os arquivos continuam esperando")
        compare([w.activeFocusItem, campo.text, campo.cursorPosition], [campo, "freios", 3], "O_CURSOR_SE_PERDEU")
        compare(n.config.cnpj, "")
        // Sem a guia, não há mais nada fixo: a seta sai, e o erro espera o clique dele.
        verify(!aVista(seta()), "A_SETA_FICOU")
        compare(fila.total, 1)
        verify(naTela("TelaCompras"))
    }
    function test_seta_com_mudanca_por_salvar_pergunta() {
        semLoja("SP")
        emCompras()
        guiaDoCnpj()
        keyClick("1")
        wait(60)
        tocarNaSeta()
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 1, 3000, "SAIU_SEM_PERGUNTAR")
        verify(naTela("TelaConfiguracoes"))
        verify(w.guiaAtiva !== null)
        quieto()
        foto("pergunta_antes_de_sair")
        // A janelinha em cima, a frase embaixo dela, no mesmo vão; e a seta fecha só a janelinha.
        const j = ServicosDaTela.janelinhasAbertas[0], pe = j.background.mapToItem(null, 0, j.background.height).y
        verify(presas().length === 1 && presas()[0].mapToItem(null, 0, 0).y >= pe, "A_FRASE_NAO_FICOU_EMBAIXO")
        const s = todos(raizDaJanela(), i => i.objectName === "setaDeRetorno" && aVista(i) && Math.abs(i.mapToItem(null, 0, 0).y - partida.corteAgora - Tema.e4) < 9)
        compare(s.length, 1, "setas no vão")
        mouseClick(s[0])
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 0, 3000)
        quieto()
        verify(naTela("TelaConfiguracoes") && w.guiaAtiva !== null && frase() !== "", "A_SETA_DA_JANELINHA_TIROU_A_GUIA")
        compare(guia.opacidadeDestaque, 1)
    }
    // Antes de a tela mudar: a guia acaba ali mesmo.
    function test_seta_com_a_guia_ainda_na_origem() {
        semLoja("SP")
        emCompras()
        importar()
        verify(w.guiaAtiva !== null && naTela("TelaCompras"))
        w.setaDoVao()
        compare(w.guiaAtiva, null)
        tryVerify(() => apagou(), 2000)
        wait(700)
        verify(naTela("TelaCompras"), "FOI_MESMO_ASSIM")
        fechou_()
        compare(tela.pendentes.length, 2)
    }
    // A frase que só diz que deu certo passa sozinha: sem seta, e um clique em qualquer parte do vão a fecha.
    function test_a_frase_do_fim_sai_com_um_clique() {
        semLoja("SP")
        ir("TelaPecas")
        w.mostrarFimDaGuia({tela: pilha().currentItem, botao: null, texto: "Estado e CNPJ da loja salvos."})
        abriu_()
        verify(!aVista(seta()), "SETA_NO_QUE_PASSA")
        mouseClick(raizDaJanela(), 30, partida.corteAgora + partida.vao - 6)
        tryVerify(() => presas().length === 0, 1500, "NAO_FECHOU")
        compare(w.fimDaGuia, null)
        fechou_()
        verify(naTela("TelaPecas"))
    }
    // A frase que só diz que deu certo não tem seta: o Esc é o da tela, e ela sai junto.
    function test_esc_no_fim_sem_botao() {
        semLoja("SP")
        ir("TelaPecas")
        w.mostrarFimDaGuia({tela: pilha().currentItem, botao: null, texto: "Estado e CNPJ da loja salvos."})
        abriu_()
        keyClick(Qt.Key_Escape)
        tryVerify(() => !naTela("TelaPecas"), 2000, "A_FRASE_SEGUROU_O_ESC")
        fechou_()
        verify(!w.fimDaGuia)
    }
    function test_seta_da_guia_pelo_teclado() {
        semLoja("SP")
        emCompras()
        guiaDoCnpj()
        comErros(1)
        for (let i = 0; i < 80 && !seta().activeFocus; ++i) keyClick(Qt.Key_Tab)
        verify(seta().activeFocus, "TAB_NAO_CHEGOU_A_SETA")
        keyClick(Qt.Key_Escape)
        tryVerify(() => naTela("TelaCompras") && apagou(), 3000)
        compare(fila.total, 1, "A_SETA_DISPENSOU_O_ERRO")
    }
    function test_seta_no_modo_seguro() {
        zerarCompras()
        w.trocarPara("TelaInicio", {})
        tryVerify(() => naTela("TelaInicio"), 3000)
        noModoSeguro(true)
        abriu_()
        // No Início não há tela de antes: a seta fica no lugar, apagada.
        const s = seta()
        verify(s && !s.enabled && s.opacity < 0.6 && s.x === Tema.margem, "a seta não está apagada")
        foto("seta_apagada")
        tocarNaSeta()
        wait(300)
        verify(naTela("TelaInicio") && partida.aberto)
        w.abrir("TelaVender", {})
        tryVerify(() => naTela("TelaVender"), 3000)
        verify(s.enabled)
        w.avisar("O valor não confere.", "erro")
        tryVerify(() => frases().length === 1)
        quieto()
        // A seta volta à tela de antes, e o aviso fica. O vão do modo seguro não fecha em nenhum instante.
        let fechou = false
        const olhar = () => { if (!partida.aberto) fechou = true }
        partida.vaoChanged.connect(olhar)
        tocarNaSeta()
        tryVerify(() => naTela("TelaInicio"), 3000, "NAO_VOLTOU")
        quieto()
        verify(frases().includes("O valor não confere."), "A_SETA_DISPENSOU")
        // Sem o aviso, o modo seguro volta a ficar colado no pé.
        clicarOndeVe(pilulas().find(p => p.texto === "O valor não confere."), 60)
        tryVerify(() => !frases().includes("O valor não confere."), 2000)
        quieto()
        if (frases().length === 0)
            fuzzyCompare(partida.corteAgora + partida.vao, w.height, 0.5, "NAO_FOI_AO_PE")
        partida.vaoChanged.disconnect(olhar)
        verify(!fechou && presas().length === 1, "O_VAO_FECHOU")
    }
    // Os detalhes de um aviso: a seta é a da janelinha. Ela os fecha, os avisos ficam, e o vão fica sem seta.
    function test_seta_com_detalhes_abertos() {
        zerarCompras()
        chegou = {compras: [], conflitos: [], erros: ["a.xml: Este arquivo não é uma nota fiscal eletrônica."]}
        emCompras()
        importar()
        abriu_()
        const p = pilulas()[0]
        clicarOndeVe(todos(p, i => i.objectName === "botaoDoAviso")[0])
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 1 && ServicosDaTela.janelinhasAbertas[0].opened, 3000)
        w.avisar("O valor não confere.", "erro")
        quieto()
        const total = fila.total
        const setas = todos(raizDaJanela(), i => i.objectName === "setaDeRetorno" && aVista(i) && Math.abs(i.mapToItem(null, 0, 0).y - partida.corteAgora - Tema.e4) < 9)
        compare(setas.length, 1)
        mouseClick(setas[0])
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 0, 3000)
        abriu_()
        compare(fila.total, total, "A_SETA_DISPENSOU")
        verify(!aVista(seta()), "SETA_SO_COM_AVISOS")
    }
}
"""


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(AQUI.parents[1])
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    if fotos:
        os.makedirs(fotos, exist_ok=True)
    with TemporaryDirectory(prefix="rustinho-guia-") as pasta:
        try:
            os.environ["QML_IMPORT_PATH"] = partida_real.compilar(raiz, pasta)
        except partida_real.Inconclusivo as e:
            print(f"INCONCLUSIVO: {e}")
            return 2
        return bancada.rodar(raiz, CENA.replace("FOTOS", '"' + fotos + '"'), api=API, extras=dict(partida_real.TIPOS, Sistema=SISTEMA),
                             casos=[c if "::" in c else "GuiaNoVao::" + c for c in sys.argv[2:]], tempo=600)


if __name__ == "__main__":
    sys.exit(main())
