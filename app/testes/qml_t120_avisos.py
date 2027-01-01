#!/usr/bin/env python3
"""T120. Uma resposta recebida depois da perda do cargo não pode reaparecer."""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_024_inicio_novo as inicio  # noqa: E402

API = inicio.loja.API.replace("function consultar() {}", """
    property var entrega: null
    function consultar(canal, comando, dados, depois) {
        if (comando === "avisos_do_dia")
            entrega = depois
    }
""")
CENA = inicio.CENA.partition("    // ---- busca ----")[0].replace('name: "InicioNovo024"', 'name: "AvisosT120"') + """
    function test_perdeu_permissao_antes_da_resposta() {
        w.estado = Object.assign({}, w.estado, {geracaoBusca:"mesma"})
        const direitos = {pessoa:"u1",gerente:true,financeiro:true,simultaneidade:true}
        let cargo = direitos
        Api.respostas.avisos_do_dia = p => p.somenteAcesso ? {ok:true,dados:cargo} : {ok:true,dados:[]}
        inicio()
        const a = findChild(t,"avisosDoInicio")
        verify(!!a)
        const informacao = {id:"gerencial",classe:"acao",titulo:"Gerência",marca:"antigo",botoes:[]}
        const r = {ok:true,dados:{acesso:direitos,avisos:[informacao],dispensados:[]}}
        a.reler()
        verify(typeof Api.entrega === "function")
        Api.entrega(r)
        compare(a.lista.length,1)
        a.reler()
        cargo = Object.assign({}, direitos, {gerente:false})
        Api.entrega(r)
        compare(a.lista.length,0,"T120_NAO_MOSTRAR_APOS_REVOGACAO")
    }
}
"""
if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    cena = CENA.replace("@FUNCOES@", json.dumps(inicio.funcoes(raiz), ensure_ascii=False))
    raise SystemExit(inicio.bancada.rodar(raiz, cena, api=API, extras={"Sistema": inicio.loja.SISTEMA}, casos=sys.argv[2:]))
