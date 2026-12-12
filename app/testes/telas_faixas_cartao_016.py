#!/usr/bin/env python3
"""016 T052 · T-47 (R4.6, R4.7; D44, Decisão 4b): as faixas das telas no cartão das notificações.

Cada faixa (o modo seguro, as pendências XML de Peças, o "Esperando para importar", as notas de outro CNPJ e a
conferência da autorização de Compras, e o alerta do ConflitoCnpj) tem de:
  - vir com as cores fixas do cartão (degradê #F6C2DC/#F8CDD7/#FCDAC5 e borda #B43C8A), lidas do próprio item (COR:);
  - ser anunciada como alerta (ACESSIVEL:<faixa>:<papel AlertMessage>|<título>: …);
  - continuar à vista depois de um toque no corpo (não minimiza, não some);
  - ter o botão no Tab (TESTE_FOCO chega no nome dele).
O modo seguro tem ainda o título "Atenção" e não sai em nenhuma tela.

Sai com 0 (tudo certo), 1 (algo errado) ou 2 (inconclusivo: não conta como verde).

    RUSTINHO_TELA=:87 python3 app/testes/telas_faixas_cartao_016.py [pasta para as fotos]
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
from telas_d09 import PROGRAMA, RAIZ, TELA, Rustinho, montar_loja, xdo  # noqa: E402
import telas_modo_seguro as seguro  # noqa: E402
import _aux_nucleo  # noqa: E402

PARADAS = "#f6c2dc,#f8cdd7,#fcdac5"
BORDA = "#b43c8a"
certos = 0
errados = 0
inconclusivo = False


def ok(nome, cond, detalhe="", foto=""):
    global certos, errados
    if cond:
        certos += 1
        print("✔ " + nome)
    else:
        errados += 1
        print("✘ " + nome + (f": {detalhe}" if detalhe else "") + (f" (foto: {foto})" if foto else ""))
    return cond


def linha(textos, prefixo):
    for _, _, t in textos:
        if t.startswith(prefixo):
            return t[len(prefixo):]
    return None


def papel_alerta(textos):
    v = linha(textos, "TESTE_PAPEL_ALERTA:")
    return v.strip() if v else None


def conferir_cartao(r, nome, faixa, titulo, botao, sufixo):
    """As cores, o papel acessível, o toque que não esconde e o botão no Tab."""
    t = r.textos()
    foto = r.foto(f"-{sufixo}")
    cor = linha(t, f"COR:{faixa}:")
    ok(f"{nome}: a faixa tem as cores do cartão", cor is not None and cor.lower().endswith(PARADAS)
       and cor.lower().split("|")[1] == BORDA, f"COR {cor}", foto)
    ac = linha(t, f"ACESSIVEL:{faixa}:")
    alerta = papel_alerta(t)
    ok(f"{nome}: o leitor de tela anuncia a faixa como alerta, com o título",
       ac is not None and alerta is not None and ac.split("|")[0] == alerta
       and ac.split("|", 1)[1].startswith(titulo), f"ACESSIVEL {ac}, alerta {alerta}", foto)
    # Um toque no título: a faixa continua (não minimiza nem some).
    alvo = [(x, y) for x, y, tx in t if tx == titulo]
    if alvo:
        xdo("mousemove", str(alvo[-1][0]), str(alvo[-1][1]), "click", "1")
        time.sleep(1.2)
        t2 = r.textos()
        ok(f"{nome}: depois do toque, a faixa continua inteira", linha(t2, f"COR:{faixa}:") == cor
           and any(tx == titulo for _, _, tx in t2), f"COR depois {linha(t2, f'COR:{faixa}:')}", r.foto(f"-{sufixo}-toque"))
    else:
        ok(f"{nome}: o título \"{titulo}\" está na tela", False, "título não achado", foto)
    if botao:
        achou = False
        for _ in range(40):
            xdo("key", "Tab")
            time.sleep(0.15)
            if linha(r.textos(), "TESTE_FOCO:") == botao:
                achou = True
                break
        ok(f"{nome}: o botão da faixa entra no Tab", achou, f"o foco não chegou em {botao}", r.foto(f"-{sufixo}-tab"))


def modo_seguro(fotos):
    pasta = tempfile.mkdtemp(prefix="rustinho-faixas-seguro-")
    try:
        montar_loja(pasta)
        seguro.estragar_lista_livre(os.path.join(pasta, "rustinho.db"))
        r = Rustinho(pasta, "TelaVender", {}, fotos, "faixa-modo-seguro")
        try:
            r.entrar("Ana")
            time.sleep(2)
            conferir_cartao(r, "modo seguro", "faixaModoSeguro", "Atenção", "botaoRestaurarBackupModoSeguro", "1")
            # Em outra tela, a faixa continua.
            xdo("key", "Escape")
            time.sleep(1.5)
            t = r.textos()
            ok("modo seguro: a faixa continua no Início", linha(t, "COR:faixaModoSeguro:") is not None
               and any("nada é gravado" in tx for _, _, tx in t), "", r.foto("-2"))
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def pendencias_xml(fotos):
    pasta = tempfile.mkdtemp(prefix="rustinho-faixas-pecas-")
    try:
        _aux_nucleo.executar("lojas_de_teste", "montar_pendencias_com_caixa", {"RUSTINHO_LOJA_TESTE": pasta}, raiz=RAIZ)
        r = Rustinho(pasta, "TelaPecas", {}, fotos, "faixa-pecas")
        try:
            r.entrar("Ana")
            time.sleep(3)
            conferir_cartao(r, "Peças", "faixaPendenciasXml", "Pendências de identificação XML",
                            "botaoPendenciasXml", "1")
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def notas(n):
    return [{
        "arquivo": f"nota-{i:03d}.xml", "lojaNome": "Loja", "lojaDocumento": "11.444.777/0001-61",
        "emitenteNome": f"FORNECEDOR {i:03d}", "emitenteDocumento": "12.345.678/0001-95",
        "destinatarioNome": "OUTRA", "destinatarioDocumento": "11.222.333/0001-81",
        "numero": str(1000 + i), "serie": "1", "emissao": "08/10/2026", "total": "1,00", "itens": [],
    } for i in range(1, n + 1)]


def compras(fotos):
    pasta = tempfile.mkdtemp(prefix="rustinho-faixas-compras-")
    try:
        montar_loja(pasta)
        r = Rustinho(pasta, "TelaCompras", {"naoImportadas": notas(2)}, fotos, "faixa-compras-cnpj")
        try:
            r.entrar("Ana")
            time.sleep(2.5)
            conferir_cartao(r, "Compras, outro CNPJ", "faixaNotasDeOutroCnpj",
                            "Não importadas: 2 notas de outro CNPJ", "", "1")
            # O ConflitoCnpj: o "Ver" da primeira nota abre a janelinha com o alerta no cartão.
            t = r.textos_para_clicar()
            ver = [(x, y) for x, y, tx in t if tx == "Ver"]
            if not ver:
                ok("ConflitoCnpj: o botão Ver está na lista", False, "sem Ver", r.foto("-sem-ver"))
            else:
                xdo("mousemove", str(ver[0][0]), str(ver[0][1]), "click", "1")
                time.sleep(1.5)
                t = r.textos()
                foto = r.foto("-conflito")
                cor = linha(t, "COR:faixaConflitoCnpj:")
                ok("ConflitoCnpj: o alerta tem as cores do cartão", cor is not None
                   and cor.lower().endswith(PARADAS) and cor.lower().split("|")[1] == BORDA, f"COR {cor}", foto)
        finally:
            r.fechar()
        r = Rustinho(pasta, "TelaCompras", {"pendentes": ["/tmp/nota-esperando.xml"]}, fotos, "faixa-compras-espera")
        try:
            r.entrar("Ana")
            time.sleep(2.5)
            conferir_cartao(r, "Compras, esperando", "faixaEsperandoImportar", "Esperando para importar",
                            "botaoImportarAgora", "1")
        finally:
            r.fechar()
        r = Rustinho(pasta, "TelaCompras", {"filtro": "aguardando_autorizacao"}, fotos, "faixa-compras-conferencia")
        try:
            r.entrar("Ana")
            time.sleep(2.5)
            conferir_cartao(r, "Compras, conferência", "faixaConferencia", "Conferência da autorização",
                            "botaoMostrarTodasConferencia", "1")
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def main():
    global inconclusivo
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            print(f"inconclusivo: falta o programa {p}")
            sys.exit(2)
    if not os.path.exists(PROGRAMA):
        print(f"inconclusivo: compile antes ({PROGRAMA})")
        sys.exit(2)
    base.exigir_isolamento(TELA)
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-faixas-")
    os.makedirs(fotos, exist_ok=True)
    xvfb = subprocess.Popen(["Xvfb", TELA, "-screen", "0", "1440x1000x24"], stderr=subprocess.DEVNULL)
    time.sleep(1)
    try:
        for caso in (modo_seguro, pendencias_xml, compras):
            try:
                caso(fotos)
            except RuntimeError as e:
                print(f"inconclusivo em {caso.__name__}: {e}")
                inconclusivo = True
    finally:
        xvfb.terminate()
    print(f"RESULTADO: {certos} certos, {errados} errados" + (" (com inconclusivo)" if inconclusivo else ""))
    print("fotos em", fotos)
    sys.exit(1 if errados else 2 if inconclusivo else 0)


if __name__ == "__main__":
    main()
