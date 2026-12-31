pragma Singleton
import QtQuick
import rustinho

// Fala com o núcleo em Rust. Resposta: {ok, dados} ou {ok: false, erro, campo}.
QtObject {
    // D-07: a sessão acabou (usuário desativado, ou ninguém conectado): a
    // janela volta para a tela de entrada.
    signal sessaoEncerrada(string motivo)
    signal saidaConfirmada()

    // Uma função demorada começou ou terminou (a janela mostra a espera e
    // não deixa clicar em nada enquanto isso: também evita o clique repetido).
    signal esperaComecou(string texto)
    signal esperaTerminou()
    // Revalidar os dados protegidos antes de voltar a mostrá-los e devolver o foco.
    property bool consultasSuspensas: false
    signal conferirConsultas()
    // Decisão 2c do proprietário (18/11/2026, bug YVZ4): uma operação gravou
    // (a lista da tela pode mudar no lugar). O Main descarta o clique nas
    // telas por 0,4 s.
    signal gravou()
    signal gravouRegistro(string comando, string documento)
    signal assuntoMudou(string assunto)

    // Uma tarefa secundária não interfere no resultado, na entrega ou na sessão.
    function chamarEmSeguida(comando, dados) {
        try {
            const r = JSON.parse(Sistema.chamar(comando, JSON.stringify(dados || {})))
            if (r && r.ok === true)
                return r
        } catch (e) {}
        return {ok: false}
    }
    // No Qt 6.8.3 (o dos pacotes), a mesma chave que sai com `delete` e volta muitas vezes ao mesmo objeto derruba o
    // programa. Nos objetos que duram a sessão, a chave sai numa cópia.
    function semChave(objeto, chave) {
        if (objeto[chave] === undefined)
            return objeto
        const novo = Object.assign({}, objeto)
        delete novo[chave]
        return novo
    }
    property var _fontes: ({})
    property var confirmados: ({})
    function _capturar(comando, json) {
        const d = JSON.parse(json)
        const itens = {}
        for (const chave of Object.keys(_fontes)) {
            try {
                const item = _fontes[chave](comando, d)
                if (item)
                    itens[chave] = item
            } catch (e) {}
        }
        return {id: d.id, chaveOperacao: d.chaveOperacao, itens: itens}
    }
    // 016 (2.2): a versão guardada de um trabalho mudou em outro caixa.
    signal trabalhoMudou(string mensagem)
    property var _resumosTrabalho: ({})
    property var tratarRespostaTrabalho: null

    function executarDireto(comando, dados) {
        return interpretar(comando, Sistema.chamar(comando, JSON.stringify(dados)))
    }

    function lembrarResumo(item, substituir) {
        if (item && item.id && item.resumoSha256 !== undefined
                && (substituir || _resumosTrabalho[item.id] === undefined))
            _resumosTrabalho[item.id] = item.resumoSha256
    }

    // Pedidos demorados em andamento: número → { comando, depois, texto, naJanelinha }. Aqui e nos apertos, o `delete` é
    // seguro: a chave é um número que nunca volta (qml_chaves_que_saem.py).
    property var _pendentes: ({})
    property var _apertos: ({})

    // SER-05. A impressora pode demorar mesmo depois de a pessoa sair.
    // Não abrir a espera que impede navegar e trocar de usuário.
    readonly property var _impressoes: new Map()
    function imprimir(tipo, id, depois) {
        const n = Sistema.imprimir(tipo, id)
        if (!n) {
            depois({ok:false, erro:"Aguarde o fim da operação anterior para imprimir.", campo:"ocupado"})
            return
        }
        _impressoes.set(n, depois)
    }
    property var painelDoAperto: null
    function atualizarEspera() {
        const restantes = Object.keys(_pendentes).filter(n => !_pendentes[n].naJanelinha)
        if (restantes.length)
            esperaComecou(_pendentes[restantes[restantes.length - 1]].texto)
        else if (painelDoAperto)
            esperaComecou("Conferindo a senha… pode levar alguns segundos.")
        else {
            if (consultasSuspensas && !comandoAtivo()) {
                conferirConsultas()
                if (comandoAtivo()) return
                consultasSuspensas = false
            }
            esperaTerminou()
        }
    }
    function comandoAtivo() {
        const chaves = Object.keys(_pendentes)
        if (chaves.length === 0) {
            const a = Object.keys(_apertos)
            return a.length ? _apertos[a[a.length - 1]].comando : ""
        }
        const u = _pendentes[chaves[chaves.length - 1]]
        return u && u.comando ? String(u.comando) : ""
    }
    // Consultas fora da linha da janela (7.6): o último pedido de cada canal
    // → { pedido, comando, depois }.
    property var _consultas: ({})
    property Connections _respostas: Connections {
        target: Sistema
        function onTerminou(pedido, resposta) {
            const impressao = _impressoes.get(pedido)
            if (impressao) {
                _impressoes.delete(pedido)
                // Resposta vazia descarta apenas a espera local da sessão anterior.
                impressao(resposta === "" ? null : interpretar("impressao", resposta))
                return
            }
            const a = _apertos[pedido]
            if (a) {
                delete _apertos[pedido]
                painelDoAperto = null
                atualizarEspera()
                if (!a.painel || a.painel.pedidoAperto !== pedido || !a.painel.opened)
                    return
                const respostaDoAperto = interpretar(a.comando, resposta)
                if (a.painel && a.painel.pedidoAperto === pedido && a.painel.opened) {
                    a.painel.pedidoAperto = 0
                    a.depois(respostaDoAperto)
                }
                return
            }
            const p = _pendentes[pedido]
            if (!p)
                return
            delete _pendentes[pedido]
            // Restaurar com sucesso já encerrou a sessão. Deixe a seção ainda oculta
            // entregar o resultado e voltar à entrada antes de conferir a nova tela.
            const copia = p.comando === "backup_restaurar" && p.depois ? interpretar(p.comando, resposta) : null
            if (!copia?.ok)
                atualizarEspera()
            try {
                if (!p.depois && !p.comChave)
                    return
                const r = copia || interpretar(p.comando, resposta)
                // T-01/T-05 da 2ª re-revisão: a gravação com a chave da operação, venha de onde vier.
                if (p.comChave)
                    _depoisDeGravar(r, p.comando, p.ids)
                if (p.depois)
                    p.depois(r)
            } finally {
                if (copia?.ok)
                    atualizarEspera()
            }
        }
        function onConsultado(canal, pedido, resposta) {
            const p = _consultas[canal]
            // A última vence: a resposta de um pedido que já não é o último
            // do canal (ou de um canal esquecido) não chega à tela.
            if (!p || p.pedido !== pedido)
                return
            _consultas = semChave(_consultas, canal)
            if (p.depois)
                p.depois(interpretar(p.comando, resposta))
        }
    }

    // H09 (7.6): uma leitura fora da linha da janela. Devolve na hora; a
    // resposta chega depois em depois(r), sem a espera com a barra e sem
    // parar a janela. Um canal por tela: no mesmo canal, a última vence (a
    // resposta de um pedido mais velho nunca chega ao depois). Só as leituras
    // da lista do núcleo (CONSULTAS_FORA_DA_JANELA); o resto é recusado. Gravar
    // continua em chamar e gravar.
    function consultar(canal, comando, dados, depois) {
        const n = Sistema.consultar(canal, comando, JSON.stringify(dados === undefined ? {} : dados))
        _consultas[canal] = { pedido: n, comando: comando, depois: depois }
    }

    // A tela não quer mais a resposta do canal (fechou, ou leu de novo pelo
    // caminho de sempre).
    function esquecer(canal) {
        _consultas = semChave(_consultas, canal)
    }

    // 024 T118: a janelinha que mostrava a própria espera fechou com o pedido ainda rodando. O Rustinho continua ocupado:
    // a espera passa a ser a da janela, com este texto.
    function esperarNaJanela(comando, texto) {
        for (const n of Object.keys(_pendentes)) {
            const p = _pendentes[n]
            if (p.naJanelinha && p.comando === comando) {
                p.naJanelinha = false
                p.texto = texto
            }
        }
        atualizarEspera()
    }

    // Roda um comando demorado (restaurar backup, importar planilhas e XML)
    // numa tarefa à parte; depois(r) recebe a resposta. Enquanto roda, a
    // janela mostra "texto" com a barra andando.
    // `naJanelinha` (024 T118): quem pediu mostra a espera na própria janelinha. A da janela ficaria atrás dela e tomaria o
    // cursor: nem a seta nem o Esc responderiam durante a leitura.
    function chamarDemorado(comando, dados, texto, depois, naJanelinha) {
        const json = JSON.stringify(dados === undefined ? {} : dados)
        const ids = dados && dados.chaveOperacao ? _capturar(comando, json) : null
        const n = Sistema.chamar_demorado(comando, json)
        if (n === 0) {
            if (depois)
                depois({ ok: false, erro: "Aguarde: o Rustinho ainda está terminando a operação anterior.", campo: "ocupado" })
            return
        }
        _pendentes[n] = { comando: comando, depois: depois, texto: texto || "Espere um pouco…", comChave: !!(dados && dados.chaveOperacao),
                          ids: ids, naJanelinha: naJanelinha === true }
        consultasSuspensas = true
        if (naJanelinha !== true) {
            esperaComecou(texto || "Espere um pouco…")
        }
    }

    // A comparação pertence à abertura deste painel. O resultado já cancelado não chega à tela.
    function chamarAperto(painel, comando, dados, depois) {
        if (!painel.opened || painel.pedidoAperto !== 0)
            return
        const n = Sistema.chamar_demorado(comando, JSON.stringify(dados))
        if (!n) {
            // Parecer 73 (B-2): quem apertou Voltar durante a conferência e tentou de novo sabe o que ainda está rodando.
            depois({ ok: false, campo: "ocupado", erro: Sistema.ocupado()
                     ? "Aguarde: o Rustinho ainda está terminando a operação anterior."
                     : "Aguarde: a senha anterior ainda está sendo conferida. Tente de novo em alguns segundos." })
            return
        }
        painelDoAperto = painel
        painel.pedidoAperto = n
        _apertos[n] = { painel: painel, comando: comando, depois: depois }
        consultasSuspensas = true
        atualizarEspera()
    }

    function cancelarAperto(n) {
        if (n && _apertos[n]) {
            delete _apertos[n]
            painelDoAperto = null
            atualizarEspera()
            Sistema.cancelar_aperto(n)
        }
    }

    // T023 (parecer 116, M-3): acima de 8 gerentes ativos, o núcleo pede o nome de quem digita a senha (campo
    // "gerente"). Toda janelinha com a senha do gerente (PedirGerente, Compra, Fiscal, Notas fiscais e a senha das ações
    // da loja nas Configurações) mostra então a lista, e manda o escolhido em `gerente`.
    function gerentesParaEscolher() {
        const l = chamar("gerentes_para_escolher")
        return l.ok && Array.isArray(l.dados) ? l.dados : []
    }
    function comGerenteEscolhido(dados, gerentes, indice) {
        if (gerentes && indice >= 0 && indice < gerentes.length)
            dados.gerente = gerentes[indice].id
        return dados
    }

    // T023 (parecer 116, M-1): a seta, o Esc e o voltar do aparelho durante "Conferindo a senha…". A janelinha (Painel)
    // fecha, e o fechar desiste do pedido. A tela de entrada não é janelinha: o pedido é desistido aqui, e ela devolve o
    // foco à senha (desistiuDoAperto). Antes, o Main chamava close() na tela de entrada, que não tem: TypeError, e a
    // pessoa não conseguia desistir.
    function desistirDoAperto() {
        const p = painelDoAperto
        if (!p)
            return
        if (typeof p.close === "function") {
            p.close()
            return
        }
        const n = p.pedidoAperto
        p.pedidoAperto = 0
        cancelarAperto(n)
        if (typeof p.desistiuDoAperto === "function")
            p.desistiuDoAperto()
    }

    // Gravação com a chave da operação (FALHA-04). A chave identifica UMA
    // tentativa lógica: `chave` é a da operação que a tela está montando (a
    // mesma em cada nova tentativa dela, como o duplo clique ou o Enter
    // repetido; a tela troca por uma nova quando começa outra operação). Assim
    // a repetição não grava duas vezes, e duas operações iguais legítimas
    // (duas vendas com os mesmos itens) são gravadas as duas. Sem `chave`: uma
    // chave só para esta chamada (ações sobre um registro que já existe, como
    // estornar ou cancelar, que o núcleo não deixa fazer duas vezes).
    function gravar(comando, dados, chave) {
        return chamar(comando, comChave(dados, chave))
    }

    // O mesmo, para um comando demorado.
    function gravarDemorado(comando, dados, texto, depois, chave, naJanelinha) {
        chamarDemorado(comando, comChave(dados, chave), texto, depois, naJanelinha)
    }

    // T-01 e T-05 da 2ª re-revisão do QT-1 (16/11/2026): a confirmação de entrega (S1) e a marca da repetição (I6)
    // num lugar só, por onde passa toda chamada com a chave da operação: o gravar, o gravarDemorado, o
    // chamarGerente e a repetição com a senha do gerente (antes, só o gravar e o gravarDemorado; 27 comandos do
    // gerente ficavam sem confirmação e viravam "Gravada" no aviso depois de uma queda).
    function _depoisDeGravar(r, comando, ids) {
        if (r.ok)
            _entregaPendente = true
        _marcarRepetida(r)
        if (r.ok) {
            gravou()
            if (ids && comando !== "trabalho_guardar" && !r.repetida) {
                const id = ids.id || (r.dados && r.dados.id) || ids.chaveOperacao
                const anteriores = confirmados
                try {
                    confirmados = ids.itens
                    gravouRegistro(comando, comando + ":" + id)
                } catch (e) {} finally { confirmados = anteriores }
            }
        }
    }

    // I6 (decisão de 15/11/2026): a mesma operação repetida (duplo clique, Enter repetido) volta "ok" com a marca
    // `repetida`, sem gravar de novo. O aviso verde que a tela mostra em seguida, no mesmo tratamento, começa com
    // "Já estava feito" (Main.qml, avisar). A marca vale só até o fim desse tratamento, para não ir parar no aviso
    // de outra ação.
    property bool repetidaAgora: false
    function _marcarRepetida(r) {
        if (!r.ok || r.repetida !== true)
            return
        repetidaAgora = true
        Qt.callLater(() => { repetidaAgora = false })
    }


    // QT-1b, N-01 da re-revisão (parte 2): a gravação só conta como "a pessoa viu" depois que a janela desenhou um
    // quadro com o resultado. A janela (Main.qml) chama confirmarEntrega() a cada quadro desenhado; aqui, só quando
    // houve gravação. Se o núcleo estiver ocupado (comando demorado), tenta de novo no próximo quadro.
    property bool _entregaPendente: false
    function confirmarEntrega() {
        if (!_entregaPendente)
            return
        const r = interpretar("entrega_confirmar", Sistema.chamar("entrega_confirmar", "{}"))
        if (r.ok)
            _entregaPendente = false
    }

    // Os dados com a chave da operação (a que já vier neles fica).
    function comChave(dados, chave) {
        const d = Object.assign({}, dados === undefined ? {} : dados)
        if (!d.chaveOperacao)
            d.chaveOperacao = chave || novaChave()
        return d
    }


    // Revisão 11, 3.4: os dados com a versão vista do trabalho. O pedido que o gerente autoriza precisa ser o mesmo
    // que se repete depois da senha, então quem pede autorização já o monta completo.
    function comResumo(comando, dados) {
        const d = Object.assign({}, dados === undefined ? {} : dados)
        const id = d.trabalhoId || (comando.startsWith("trabalho_") ? d.id : "")
        if (id && d.resumoEsperado === undefined && _resumosTrabalho[id] !== undefined)
            d.resumoEsperado = _resumosTrabalho[id]
        return d
    }

    function chamar(comando, dados) {
        let d = dados === undefined ? {} : dados
        if (d && typeof d === "object" && !Array.isArray(d))
            d = comResumo(comando, d)
        const json = JSON.stringify(d)
        const ids = d && d.chaveOperacao ? _capturar(comando, json) : null
        const texto = Sistema.chamar(comando, json)
        const r = interpretar(comando, texto)
        // Só desarmar as buscas depois que o núcleo recebeu a saída.
        // Se a ponte estava ocupada, a pessoa ainda pode continuar trabalhando.
        if (r.ok && (comando === "sair" || comando === "backup_ao_fechar"))
            saidaConfirmada()
        if (typeof tratarRespostaTrabalho === "function"
                && (comando.startsWith("trabalho_") || comando === "sair")) {
            try {
                const mensagem = tratarRespostaTrabalho(comando, d, r)
                if (!r.ok && mensagem)
                    r.erro = mensagem
            } catch (e) {
                if (!r.ok && r.campo === "resumoEsperado")
                    r.erro = "Não foi possível conferir o trabalho agora. O preenchimento continua nesta tela."
            }
        }
        if (!r.ok && r.campo === "resumoEsperado")
            trabalhoMudou(r.erro)
        if (r.ok && r.dados) {
            if (comando === "trabalho_listar") {
                for (const grupo of ["meus", "deOutroCaixa", "deUsuariosDesativados"])
                    for (const item of (r.dados[grupo] || []))
                        lembrarResumo(item, false)
            } else if (comando === "trabalho_abrir" || comando === "trabalho_gerente_abrir") {
                lembrarResumo(r.dados.resumo, true)
            } else if (comando === "trabalho_guardar") {
                lembrarResumo(r.dados, true)
            }
        }
        if (r.ok && (comando === "trabalho_concluir" || comando === "trabalho_descartar"
                     || comando === "trabalho_gerente_concluir" || comando === "trabalho_gerente_descartar")) {
            _resumosTrabalho = semChave(_resumosTrabalho, d.id)
        }
        if (r.ok && comando === "sair")
            _resumosTrabalho = ({})
        if (dados && dados.chaveOperacao && comando !== "trabalho_guardar")
            _depoisDeGravar(r, comando, ids)
        return r
    }

    // T023 (parecer 116, B-3; doc 26): nada de texto técnico na tela. A resposta que não se lê pode ser de uma gravação
    // que aconteceu: a pessoa confere antes de repetir (a mesma frase do núcleo, TEXTO_PELA_METADE). O erro sem texto
    // usa a frase segura (TEXTO_FRASE_SEGURA). O detalhe vai só para o registro.
    readonly property string textoRespostaIlegivel: "Não deu certo agora. Confira se a operação foi gravada antes de repetir e reabra o Rustinho; se o problema voltar, avise o suporte."
    readonly property string textoFraseSegura: "Não deu certo agora. Tente de novo; se continuar, avise o suporte."
    function interpretar(comando, texto) {
        let r
        try {
            r = JSON.parse(texto)
        } catch (e) {
            console.error("Rustinho: resposta que não se lê para " + comando)
            return { ok: false, erro: textoRespostaIlegivel, campo: null }
        }
        // Só "ok: true" de verdade conta como sucesso (C-14).
        if (r === null || typeof r !== "object" || typeof r.ok !== "boolean") {
            console.error("Rustinho: resposta sem o campo ok para " + comando)
            return { ok: false, erro: textoRespostaIlegivel, campo: null }
        }
        if (!r.ok && typeof r.erro !== "string")
            r.erro = textoFraseSegura
        if (r.ok && (["entrar", "sair", "configurar_inicio"].includes(comando)
                     || (comando === "entrar_com_codigo" && r.dados?.entrou)))
            assuntoMudou(comando)
        if (r.ok && r.dados === undefined)
            r.dados = null
        if (!r.ok && r.campo === "sessao" && comando !== "entrar")
            sessaoEncerrada(r.erro)
        return r
    }

    // Chave de uma operação (venda, recebimento, OS...): vai junto da
    // gravação; o núcleo recusa a mesma chave chegando de novo (duplo clique).
    function novaChave() {
        return Date.now().toString(36) + "-" + Math.random().toString(36).slice(2, 12) + "-" + Math.random().toString(36).slice(2, 12)
    }

    // Caminho do computador → endereço "file://" (também "C:\\..." do Windows).
    function url(caminho) {
        const c = String(caminho || "").replace(/\\/g, "/")
        return /^[A-Za-z]:/.test(c) ? "file:///" + c : "file://" + c
    }

    // Endereço "file://" → caminho do computador.
    function caminho(endereco) {
        // Android: o arquivo vem como "content://..."; vira uma cópia local.
        if (String(endereco).startsWith("content:"))
            return Sistema.arquivo_local(String(endereco))
        const doSeletor = /^file:\/\//.test(String(endereco || ""))
        let c = decodeURIComponent(String(endereco || "").replace(/^file:\/\//, ""))
        if (/^\/[A-Za-z]:/.test(c))
            c = c.substring(1)
        // "file://servidor/pasta": a pasta de rede do Windows (\\servidor\pasta). Sem as duas barras viraria outro lugar.
        else if (doSeletor && c !== "" && !c.startsWith("/"))
            c = "//" + c
        return c
    }

    // Pasta onde fica um arquivo ("/a/b/c.db" → "/a/b").
    function pastaDe(caminho) {
        const c = String(caminho || "")
        return c.substring(0, Math.max(c.lastIndexOf("/"), c.lastIndexOf("\\")))
    }
}
