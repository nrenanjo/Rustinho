"""A seta no mesmo lugar em todas as telas, no canto do alto (D-V1, correção do dono de 07/11/2026).

Abre o programa de verdade na janela comum (1366 × 768), na larga (1920 × 1080) e nas baixas, e visita as telas uma a uma. A
ficha para no meio da janela larga; a seta, não. O Fiscal muda na versão dele e fica de fora.

    python3 app/testes/telas_seta_no_canto.py [pasta das fotos]
"""
import os
import sqlite3
import sys

import _abismo_piloto as piloto

TELAS = [
    ("TelaPecas", {}), ("TelaPeca", {"produtoId": "PECA"}), ("TelaVender", {}), ("TelaVenda", {"vendaId": "VENDA"}),
    ("TelaCaixa", {}), ("TelaReceber", {}), ("TelaDevolucao", {"vendaId": "VENDA"}), ("TelaTrocas", {}),
    ("TelaCompras", {}), ("TelaCompra", {"compraId": "COMPRA"}), ("TelaPessoas", {"papel": "cliente"}),
    ("TelaPessoa", {"pessoaId": "PESSOA"}), ("TelaOrdens", {}), ("TelaOrdem", {}), ("TelaOrcamentos", {}),
    ("TelaEstoque", {"secao": "comprar"}), ("TelaFinanceiro", {"secao": "pagar"}), ("TelaPainel", {"secao": "resumo"}),
    ("TelaEtiquetas", {}), ("TelaRascunhos", {}), ("TelaUsuarios", {}), ("TelaConfiguracoes", {"secao": "loja"}),
]
LUGAR = """(() => {
    const achados = []
    const busca = i => {
        if (!i || !i.visible) return
        if (i.objectName === "setaDeRetorno") {
            const p = i.mapToItem(null, 0, 0)
            achados.push([Math.round(p.x), Math.round(p.y), Math.round(i.width), Math.round(i.height)])
        }
        for (const f of i.children) busca(f)
    }
    busca(pilha.currentItem)
    return achados
})()"""


def ids(loja):
    c = sqlite3.connect(f"file:{os.path.join(loja, 'rustinho.db')}?mode=ro", uri=True)
    try:
        return {nome: c.execute(f"SELECT id FROM {tabela} ORDER BY rowid LIMIT 1").fetchone()[0]
                for nome, tabela in (("PECA", "produto"), ("PESSOA", "pessoa"), ("COMPRA", "compra"), ("VENDA", "venda"))}
    finally:
        c.close()


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else ""
    placar = piloto.Placar()
    with piloto.Bancada() as b:
        de = ids(b.loja)
        for largura, altura, x in ((1366, 768, 56), (1920, 1080, 56), (1024, 768, 32), (1024, 600, 32), (800, 600, 32), (800, 520, 14)):
            p = b.abrir(f"canto-{largura}", abismo="", largura=largura, altura=altura)
            p.entrar()
            janela = f"{largura}×{altura}"
            lugares = {}
            for tela, props in TELAS:
                p.abrir_tela(tela, {k: de.get(v, v) for k, v in props.items()})
                lugares[tela] = p.js(LUGAR)
                if fotos:
                    os.makedirs(fotos, exist_ok=True)
                    p.foto(os.path.join(fotos, f"{largura}-{tela}.png"))
                p.js("pilha.pop(null, 0)")
                p.ate(lambda: p.js("pilha.depth === 1 && !pilha.busy"))
            certo = lugares["TelaPecas"]
            placar.ok(f"{janela}: a seta de Peças está no canto", len(certo) == 1 and certo[0][0] == x and certo[0][1] <= 40
                      and certo[0][2:] == [48, 48], str(certo))
            fora = {t: v for t, v in lugares.items() if v != certo}
            placar.ok(f"{janela}: a seta está no mesmo lugar nas {len(TELAS)} telas", not fora, f"{certo} em Peças, e {fora}")
            p.fechar()
    return placar.fim()


if __name__ == "__main__":
    sys.exit(main())
