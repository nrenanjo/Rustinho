import QtQuick

QtObject {
    id: politica

    property var copias: ({})
    property var executar: null
    property var lembrar: null

    function canonico(v) {
        if (Array.isArray(v))
            return "[" + v.map(x => canonico(x === undefined ? null : x)).join(",") + "]"
        if (v !== null && typeof v === "object")
            return "{" + Object.keys(v)
                .filter(k => v[k] !== undefined && typeof v[k] !== "function")
                .sort()
                .map(k => JSON.stringify(k) + ":" + canonico(v[k]))
                .join(",") + "}"
        return JSON.stringify(v === undefined ? null : v)
    }

    function limpar() {
        copias = ({})
    }

    // Só as cópias que ficam, num objeto novo: o mesmo objeto não aguenta muitas chaves saindo com `delete` (no Qt 6.8.3,
    // o programa cai).
    function soAsQue(fica) {
        const novas = {}
        for (const chave of Object.keys(copias))
            if (fica(chave))
                novas[chave] = copias[chave]
        copias = novas
    }

    function esquecer(id) {
        soAsQue(chave => copias[chave] !== id)
    }

    function preservar(d) {
        if (!d || !d.id || !d.estado || d.tipo === "pendencias_xml"
                || typeof executar !== "function")
            return false

        try {
            const estado = Object.assign({}, d.estado, {
                origemTrabalhoId: d.estado.origemTrabalhoId || d.id
            })
            delete estado._linhagem16
            const chave = canonico([d.id, d.tipo, d.alvoId || "", estado])
            const idDaCopia = copias[chave]

            if (idDaCopia) {
                const aberta = executar("trabalho_abrir", { id: idDaCopia })
                if (!aberta || !aberta.ok) {
                    return false
                }

                if (aberta.dados !== null) {
                    const dados = aberta.dados
                    if (!dados || !dados.resumo || dados.resumo.id !== idDaCopia
                            || !dados.estado || dados.resumo.formatoIncompativel
                            || dados.resumo.situacao === "sem_conserto")
                        return false

                    const raiz = dados.estado.origemTrabalhoId
                    const esperado = raiz && idDaCopia.startsWith("versao:" + raiz + ":")
                        ? Object.assign({}, estado, { origemTrabalhoId: raiz }) : estado
                    const lido = Object.assign({}, dados.estado)
                    delete lido._linhagem16
                    if (canonico(lido) === canonico(esperado))
                        return true
                }

                // A leitura comprovou que a cópia saiu ou foi modificada.
                soAsQue(k => k !== chave)
            }

            const copia = Object.assign({}, d, {
                id: "",
                estado: estado,
                anotar: true,
                titulo: "Outra versão · " + (d.titulo || "Rascunho")
            })
            delete copia.resumoEsperado

            const salva = executar("trabalho_guardar", copia)
            if (!salva || !salva.ok || !salva.dados || !salva.dados.id)
                return false

            copias[chave] = salva.dados.id
            if (typeof lembrar === "function")
                lembrar(salva.dados)
            return true
        } catch (e) {
            return false
        }
    }

    function tratarResposta(comando, d, r) {
        if (r.ok && comando === "sair") {
            limpar()
            return ""
        }

        if (r.ok && (comando === "trabalho_concluir"
                     || comando === "trabalho_descartar"
                     || comando === "trabalho_gerente_concluir"
                     || comando === "trabalho_gerente_descartar")) {
            esquecer(d.id)
            return ""
        }

        if (!r.ok && r.campo === "resumoEsperado"
                && comando === "trabalho_guardar"
                && d.id && d.estado && d.tipo !== "pendencias_xml") {
            if (preservar(d))
                return "Este trabalho mudou. Sua edição foi guardada como outro rascunho. Abra Rascunhos e continue em Outra versão."
            return "Não consegui conferir ou guardar sua cópia. O preenchimento continua nesta tela. Anote as alterações antes de sair. Abra Rascunhos e confira se o trabalho já foi concluído."
        }
        return ""
    }
}
