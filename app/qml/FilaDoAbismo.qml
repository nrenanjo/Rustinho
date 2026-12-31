import QtQuick

// A fila do abismo de notificações (0.9.20, 023): só as regras de cada aviso — a ordem, o tempo e quem fica. Não desenha
// nada nem conhece telas, cores ou o núcleo; quem mostra é o Abismo.qml, e quem liga os dois é o Main.qml.
//
// - "ok" e "info" sem botão passam sozinhos: `prazo` contado só com a pílula inteira à vista (5 s no Início, 10 s fora).
// - O erro e o aviso com botão ficam até o clique, em qualquer tela.
// - Do mais antigo para o mais novo, sem limite de quantidade: nenhum aviso é jogado fora.
// - O mesmo aviso de novo não empilha: renova o tempo do que já está lá.
// - O que dura enquanto durar o motivo (o modo seguro, a frase da guia) não é aviso e não entra aqui: veja o Abismo.
QtObject {
    id: fila

    readonly property ListModel itens: ListModel {}
    // Quantos estão valendo (o que está se despedindo não conta) e quantos deles passam sozinhos.
    property int total: 0
    property int passageiros: 0
    property int prazo: 10000

    // Quem está usando o Rustinho e a tela de agora: cada aviso guarda os dele no fim do gesto que o criou.
    property string pessoa: ""
    property string lugar: ""
    property var telaAtual: null
    onLugarChanged: Qt.callLater(_marcar)

    // O aviso mais novo que está valendo, para os testes e para quem espera um aviso passar.
    readonly property bool ativo: total > 0
    property string texto: ""
    property string tipo: "info"
    // Como o último saiu: "toque", "botao", "tempo", "retirado", "pessoa" ou "cartao".
    property string fechadoPor: ""

    signal chegou(int chave)
    // Um aviso com assunto saiu: quem o pôs decide o que fazer com isso (o do Início conta ao núcleo que foi dispensado).
    signal saiu(string assunto, string por)
    // O botão pediu uma tela ({funcao: "TelaCompras", ...}), ou o que ele chamou não existe mais.
    signal pediuDestino(var destino)
    signal falhouAoAgir()
    // Um botão vai levar a outra tela: a janela fecha antes a janelinha aberta. Falso: ela não pode sair, e o aviso fica.
    property var darLugar: null

    // O que não cabe na lista: as funções e os destinos dos botões, de quem ele é e o tempo já contado.
    property var _dados: ({})
    property int _proxima: 1

    function _indice(chave) {
        for (let i = 0; i < itens.count; ++i)
            if (itens.get(i).chave === chave)
                return i
        return -1
    }
    function vivas() {
        const lista = []
        for (let i = 0; i < itens.count; ++i) {
            const a = itens.get(i)
            if (!a.saindo)
                lista.push(a.chave)
        }
        return lista
    }
    function dizer(chave) {
        const i = _indice(chave)
        return i < 0 ? null : itens.get(i)
    }
    function _passa(a) {
        return a.tipo !== "erro" && a.tipo !== "acao" && a.botao === ""
    }
    // Vai sair sozinho e abrir uma vaga.
    function passaSozinho(chave) {
        const a = dizer(chave)
        return a !== null && _passa(a)
    }
    function _contar() {
        let n = 0, p = 0, novo = null
        for (let i = 0; i < itens.count; ++i) {
            const a = itens.get(i)
            if (a.saindo)
                continue
            n++
            novo = a
            if (_passa(a))
                p++
        }
        if (novo) {
            texto = novo.texto
            tipo = novo.tipo
        }
        passageiros = p
        total = n
    }

    // `opcoes`: botao (o nome curto), acao (função da tela) ou destino ({funcao: "TelaX", ...}); o segundo botão, igual, em
    // outro, outraAcao ou outroDestino; e assunto (o mesmo assunto troca no lugar; menos um erro ainda não lido, que só
    // outro erro troca).
    // `autor`: a dona da função do botão (a tela, ou um pedaço dela), quando avisa antes de ser a de cima da
    // pilha. `lugar: ""`: ele não é da tela em que nasceu, e a frase nunca leva o nome dela na frente.
    function mostrar(textoDoAviso, tipoDoAviso, opcoes) {
        const o = opcoes || {}
        const tp = ["ok", "erro", "acao"].includes(tipoDoAviso) ? tipoDoAviso : "info"
        let t = String(textoDoAviso === undefined || textoDoAviso === null ? "" : textoDoAviso)
        if (t.trim() === "") {
            if (tp !== "erro")
                return
            t = "Não deu para terminar. Tente de novo."
        }
        const assunto = typeof o.assunto === "string" ? o.assunto : ""
        let onde = -1
        for (let i = 0; i < itens.count && onde < 0; ++i) {
            const a = itens.get(i)
            if (!a.saindo && a.tipo === tp && a.texto === t && _dados[a.chave].assunto === assunto)
                onde = i
        }
        for (let i = 0; assunto !== "" && i < itens.count && onde < 0; ++i) {
            const a = itens.get(i)
            if (!a.saindo && _dados[a.chave].assunto === assunto && (a.tipo !== "erro" || tp === "erro"))
                onde = i
        }
        _anotar(onde, t, tp, o, assunto)
    }
    // O aviso de uma situação que dura, relido de tempo em tempo: na primeira vez chega como outro qualquer; dali em
    // diante só acompanha a situação, sem piscar, sem rolar a lista e sem recomeçar o tempo. Quem o tira é `retirar`.
    function manter(assunto, textoDoAviso, tipoDoAviso, opcoes) {
        const onde = _doAssunto(assunto), o = opcoes || {}
        if (onde < 0) {
            _anotar(-1, textoDoAviso, tipoDoAviso, o, assunto)
            return
        }
        Object.assign(_dados[itens.get(onde).chave], _botoes(o).funcoes)
        itens.set(onde, Object.assign({ texto: textoDoAviso, tipo: tipoDoAviso }, _botoes(o).nomes))
        _contar()
    }
    // O assunto acabou, ou a tela dele saiu: não é a pessoa dispensando.
    function retirar(assunto) {
        const i = _doAssunto(assunto)
        if (i >= 0)
            sair(itens.get(i).chave, "retirado")
    }
    function _doAssunto(assunto) {
        for (let i = 0; i < itens.count; ++i)
            if (!itens.get(i).saindo && _dados[itens.get(i).chave].assunto === assunto)
                return i
        return -1
    }
    function _botoes(o) {
        const funcoes = { acao: typeof o.acao === "function" ? o.acao : null, destino: o.destino || null,
                          outraAcao: typeof o.outraAcao === "function" ? o.outraAcao : null, outroDestino: o.outroDestino || null }
        const botao = typeof o.botao === "string" && (funcoes.acao || funcoes.destino) ? o.botao : ""
        return { funcoes: funcoes,
                 nomes: { botao: botao, outro: botao !== "" && typeof o.outro === "string"
                                               && (funcoes.outraAcao || funcoes.outroDestino) ? o.outro : "" } }
    }
    function _anotar(onde, t, tp, o, assunto) {
        const b = _botoes(o)
        const chave = onde >= 0 ? itens.get(onde).chave : _proxima++
        _dados[chave] = Object.assign({ assunto: assunto, autor: o.autor || telaAtual, pessoa: null, tela: null,
                                        semLugar: o.lugar === "", passado: 0 }, b.funcoes)
        if (onde >= 0) {
            itens.set(onde, Object.assign({ texto: t, tipo: tp, lugar: "" }, b.nomes))
            itens.setProperty(onde, "vezes", itens.get(onde).vezes + 1)
        } else {
            itens.append(Object.assign({ chave: chave, texto: t, tipo: tp, lugar: "", vezes: 0, saindo: false }, b.nomes))
        }
        _contar()
        Qt.callLater(_marcar)
        chegou(chave)
    }
    // O aviso é da pessoa e da tela do fim do gesto que o criou: o erro avisado junto com um voltar() é da tela de chegada.
    // Quando essa tela muda de nome (a peça nova que foi salva), o aviso dela muda junto.
    function _marcar() {
        for (let i = 0; i < itens.count; ++i) {
            const d = _dados[itens.get(i).chave]
            if (d.pessoa === null) {
                d.pessoa = pessoa
                d.tela = telaAtual
            }
            if (d.tela === telaAtual && !d.semLugar)
                itens.setProperty(i, "lugar", lugar)
        }
    }

    // A despedida: a pílula se apaga e então sai da lista (`tirar`). Ela já não conta, e o clique nela não vale mais.
    function sair(chave, por) {
        const i = _indice(chave)
        if (i < 0 || itens.get(i).saindo)
            return
        itens.setProperty(i, "saindo", true)
        fechadoPor = por
        _contar()
        _faxina.restart()
        if (_dados[chave].assunto !== "")
            saiu(_dados[chave].assunto, por)
    }
    function tirar(chave) {
        const i = _indice(chave)
        if (i < 0)
            return
        itens.remove(i)
        const ficam = {}
        for (let j = 0; j < itens.count; ++j)
            ficam[itens.get(j).chave] = _dados[itens.get(j).chave]
        _dados = ficam
    }
    // Quem se despediu sem ninguém para o apagar (a pílula não existia) sai assim mesmo.
    readonly property Timer _faxina: Timer {
        interval: 600
        onTriggered: {
            for (let i = fila.itens.count - 1; i >= 0; --i)
                if (fila.itens.get(i).saindo)
                    fila.tirar(fila.itens.get(i).chave)
        }
    }

    // O botão: o aviso sai primeiro, porque a ação pode criar outro do mesmo assunto.
    function agir(chave, segundo) {
        const d = _dados[chave]
        const i = _indice(chave)
        if (!d || i < 0 || itens.get(i).saindo)
            return
        const destino = segundo ? d.outroDestino : d.destino, acao = segundo ? d.outraAcao : d.acao
        if (destino && darLugar && !darLugar())
            return
        sair(chave, "botao")
        if (destino) {
            pediuDestino(destino)
            return
        }
        try {
            acao()
        } catch (e) {
            console.warn("Rustinho: o botão do aviso não funcionou: " + e)
            falhouAoAgir()
        }
    }
    // A tela que ofereceu o botão saiu: a frase continua, e o botão que chamava uma função dela, não.
    function conferirAutores(existe) {
        for (let i = 0; i < itens.count; ++i) {
            const a = itens.get(i)
            const d = _dados[a.chave]
            if (a.saindo || a.botao === "" || existe(d.autor))
                continue
            if (d.destino) {
                if (!d.outroDestino)
                    itens.setProperty(i, "outro", "")
                continue
            }
            // Sem o botão, ele continua até o clique: ninguém o viu passar.
            itens.set(i, { tipo: a.tipo === "erro" ? "erro" : "acao", botao: "", outro: "" })
        }
        _contar()
    }

    // `ms` com estas pílulas inteiras à vista.
    function andar(ms, aVista) {
        for (const chave of aVista) {
            const a = dizer(chave)
            if (!a || a.saindo || !_passa(a))
                continue
            const d = _dados[chave]
            d.passado += ms
            if (d.passado >= prazo)
                sair(chave, "tempo")
        }
    }

    // Trocou a pessoa, ou ela saiu: os avisos dela podem ter nome e valor. Fica o que nasceu nesta mesma troca (o motivo
    // da saída, os recados da entrada).
    function limparDeOutraPessoa() {
        for (const chave of vivas()) {
            const de = _dados[chave].pessoa
            if (de !== null && de !== pessoa)
                sair(chave, "pessoa")
        }
    }
    // Como se a pessoa clicasse em cada um.
    function esvaziar() {
        for (const chave of vivas())
            sair(chave, "toque")
    }
}
