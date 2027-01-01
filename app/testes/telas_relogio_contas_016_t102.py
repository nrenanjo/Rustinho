#!/usr/bin/env python3
"""016 T102. Aviso no Início com o Qt real e respostas sintéticas do serviço.

Na 0.9.20 o aviso é uma pílula no vão, com a frase curta e o botão "Conferir data e hora". A data, a hora e o efeito da
confirmação ficam na janelinha que o botão abre, no mesmo vão, e só ali se confirma."""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_024_inicio_novo as inicio  # noqa: E402

PROVAS = """
    function avisoData() {
        return umAviso("relogio_contas", {titulo: "Confira a data e a hora", grave: true,
            tituloLongo: "Confira o relógio deste computador", funcao: "usuarios",
            descricao: "Este computador mostra 03/02/2031 às 14:23. Confirmar não reativa contas.",
            botoes: [umBotao("Conferir data e hora", "detalhes")],
            resolver: "Confirmar", acao: "Ver usuários", alvo: "evento/2031-02-03 14:23"})
    }
    function janelinha() { return Array.from(ServicosDaTela.janelinhasAbertas)[0] || null }
    // O botão da pílula abre a janelinha com a explicação, dentro do vão e sem sair dele.
    function conferirHora(a) {
        clicar(notificacao(a.id), "Conferir data e hora")
        tryVerify(() => janelinha() !== null, 2000, "o botão não abriu a explicação")
        assentado()
        const j = janelinha()
        compare(j.titulo, a.tituloLongo)
        verify(todos(j.contentItem.parent, i => i.text === a.descricao && aVista(i) && !i.truncated).length > 0,
               "a data, a hora e o efeito da confirmação precisam ficar visíveis")
        verify(pilulas().every(p => p.texto !== "Aviso " + a.id + "."), "a pílula ficou atrás da janelinha dela")
        return j
    }
    function test_relogio_data() {
        return [{tag:"confirmado", ok:true}, {tag:"rever", ok:false}]
    }
    function test_relogio(d) {
        const a = avisoData()
        avisos = [a]
        Api.respostas.aviso_resolver = () => {
            if (d.ok) avisos = []
            return d.ok ? {ok:true, dados:true} : {ok:false, erro:"Confira novamente a data e a hora no aviso."}
        }
        inicio()
        const j = conferirHora(a)
        compare(pedidos("aviso_resolver").length, 0)
        clicar(j.contentItem.parent, "Confirmar")
        compare(JSON.stringify(pedidos("aviso_resolver")), JSON.stringify([{id:a.id, alvo:a.alvo}]))
        tryVerify(() => janelinha() === null, 2000, "a janelinha ficou depois de confirmar")
        // Confirmado, a pílula não volta. Se a hora mudou no meio, ela volta com o botão, e nada foi dispensado.
        passar(1200)
        compare(pilulas().filter(p => p.texto === "Aviso " + a.id + ".").length, d.ok ? 0 : 1)
        if (!d.ok) compare(botoes(notificacao(a.id)).map(b => b.text).join(), "Conferir data e hora")
        compare(pedidos("aviso_dispensar").length, 0)
    }
    function test_registrar_antes_de_mostrar() {
        const a = avisoData()
        avisos = [Object.assign({}, a, {alvo:"", resolver:""})]
        let registros = 0
        Api.respostas.aviso_relogio_observado = () => {
            ++registros
            avisos = [a]
            return {ok:true, dados:true}
        }
        inicio()
        compare(registros, 1, "Registrar o recuo antes de oferecer a confirmação")
        verify(notificacao(a.id))
        compare(pedidos("aviso_resolver").length, 0)
        t.carregar()
        compare(registros, 1, "reler não registra duas vezes")
        clicar(conferirHora(a).contentItem.parent, "Confirmar")
        compare(JSON.stringify(pedidos("aviso_resolver")), JSON.stringify([{id:a.id, alvo:a.alvo}]))
    }
    // Fechar a explicação, ou dispensar a pílula com o clique, não confirma a hora.
    function test_fechar_sem_confirmar() {
        const a = avisoData()
        avisos = [a]
        inicio()
        conferirHora(a).close()
        tryVerify(() => pilulas().some(p => p.texto === "Aviso " + a.id + "."), 4000, "fechar a explicação perdeu o aviso")
        compare(pedidos("aviso_dispensar").length, 0)
        assentado()
        mouseClick(notificacao(a.id), 30, notificacao(a.id).height / 2)
        compare(JSON.stringify(pedidos("aviso_dispensar")), JSON.stringify([{id: a.id, marca: ""}]))
        compare(pedidos("aviso_resolver").length, 0)
    }
"""

if __name__ == "__main__":
    # Quem roda todos os telas_* passa a pasta das fotos, que este não usa (nada aqui abre janela). Só vale como raiz a
    # pasta que tem o programa.
    raiz = Path(__file__).resolve().parents[2]
    if len(sys.argv) > 1 and (Path(sys.argv[1]) / "nucleo").is_dir():
        raiz = Path(sys.argv[1])
    cena = inicio.CENA.rstrip().removesuffix("}") + PROVAS + "}"
    cena = cena.replace("@FUNCOES@", json.dumps(inicio.funcoes(raiz), ensure_ascii=False))
    raise SystemExit(inicio.bancada.rodar(
        raiz, cena, api=inicio.loja.API, extras={"Sistema": inicio.loja.SISTEMA},
        casos=["InicioNovo024::test_relogio", "InicioNovo024::test_registrar_antes_de_mostrar",
               "InicioNovo024::test_fechar_sem_confirmar"]))
