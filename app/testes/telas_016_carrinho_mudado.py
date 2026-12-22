#!/usr/bin/env python3
"""016: uma edição recebida de outro caixa não é sobrescrita pelo carrinho aberto.

    RUSTINHO_TELA=:88 python3 app/testes/telas_016_carrinho_mudado.py [pasta para as fotos]
"""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import traceback

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_t081_rascunhos as t81  # noqa: E402
import tela_virtual  # noqa: E402

base, RAIZ, TELA, xdo = t81.base, t81.RAIZ, t81.TELA, t81.xdo
OUTRO_CAIXA = "Cliente do outro caixa 016"


def trabalho(pasta, id_trabalho=None):
    c = t81.conexao_db(pasta)
    try:
        if id_trabalho is None:
            return c.execute(
                "SELECT id, estado_json, resumo_sha256 FROM trabalho "
                "WHERE tipo = 'venda' AND situacao = 'aberto' "
                "ORDER BY atualizado_ms DESC LIMIT 1"
            ).fetchone()
        return c.execute(
            "SELECT id, estado_json, resumo_sha256 FROM trabalho WHERE id = ?",
            (id_trabalho,)
        ).fetchone()
    finally:
        c.close()


def digitar_codigo(r, codigo):
    # O GEO é do campo de busca visível; o foco pode ter ficado no diálogo.
    campos = [(x, y) for x, y, texto in r.textos_para_clicar()
              if texto.startswith("GEO:campoDeBusca:") and x > 0 and y > 0]
    if not campos:
        return False
    x, y = min(campos, key=lambda pos: pos[1])
    xdo("mousemove", str(x), str(y), "click", "1")
    xdo("type", "--delay", "30", codigo)
    xdo("key", "Return")
    return True


def clicar_na_fileira(r, botao, vizinho):
    vistos = r.textos_para_clicar()
    linhas = [y for _, y, texto in vistos if texto == vizinho]
    if not linhas:
        return False
    candidatos = [(x, y) for x, y, texto in vistos
                  if texto == botao and abs(y - linhas[0]) <= 12]
    if not candidatos:
        return False
    x, y = candidatos[0]
    xdo("mousemove", str(x), str(y), "click", "1")
    return True


def main():
    faltam = [programa for programa in ("Xvfb", "xdotool", "import")
              if not shutil.which(programa)]
    if faltam or not os.path.exists(base.PROGRAMA):
        print("✘ faltam programas para o teste: "
              + ", ".join(faltam + ([] if os.path.exists(base.PROGRAMA)
                                    else [base.PROGRAMA])), flush=True)
        return 1

    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(
        prefix="rustinho-fotos-016m-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-016m-")
    xvfb = subprocess.Popen(
        tela_virtual.xvfb(TELA, "1440x1000x24"),
        stderr=subprocess.DEVNULL)
    time.sleep(1)
    certo = True
    r = None

    def ok(nome, condicao, sufixo=""):
        nonlocal certo
        detalhe = ""
        if not condicao and r is not None and sufixo:
            try:
                detalhe = " (foto: " + r.foto(sufixo) + ")"
            except Exception:
                pass
        print(("✔ " if condicao else "✘ ") + nome + detalhe, flush=True)
        certo &= bool(condicao)

    try:
        base._aux_nucleo.executar(
            "estavel", "montar_loja_de_teste",
            {"RUSTINHO_LOJA_TESTE": pasta}, raiz=RAIZ)
        c = t81.conexao_db(pasta)
        try:
            linha_codigo = c.execute(
                "SELECT codigo FROM produto WHERE ativo = 1 LIMIT 1"
            ).fetchone()
        finally:
            c.close()
        codigo = str(linha_codigo[0]) if linha_codigo and linha_codigo[0] else ""
        ok("há uma peça para montar o carrinho", bool(codigo))

        if codigo:
            r = t81.Rustinho(pasta, "TelaVender", {}, fotos, "carrinho-mudado")
            r.entrar("Ana")
            ok("abriu Vender", r.esperar(lambda: r.tem("Total a pagar")), "-abriu")
            ok("digitou a peça na busca", digitar_codigo(r, codigo), "-busca")
            guardado = r.esperar(
                lambda: r.tem("Guardado às") and trabalho(pasta) is not None, 8)
            ok("o carrinho ficou guardado", guardado, "-guardado")

            if guardado:
                id_trabalho, texto_inicial, resumo_inicial = trabalho(pasta)
                estado = json.loads(texto_inicial)
                retrato_valido = (
                    hashlib.sha256(texto_inicial.encode("utf-8")).hexdigest()
                    == resumo_inicial
                    and isinstance(estado.get("carrinho"), list)
                    and len(estado["carrinho"]) == 1
                )
                ok("o retrato inicial tem uma peça e SHA-256 válido", retrato_valido)

                if retrato_valido:
                    # Uma gravação de outro caixa, já recebida no banco local.
                    estado["campoClienteTexto"] = OUTRO_CAIXA
                    texto_outro = json.dumps(
                        estado, ensure_ascii=False, sort_keys=True,
                        separators=(",", ":"))
                    resumo_outro = hashlib.sha256(
                        texto_outro.encode("utf-8")).hexdigest()
                    c = t81.conexao_db(pasta)
                    try:
                        alteradas = c.execute(
                            "UPDATE trabalho SET estado_json = ?, resumo_sha256 = ? "
                            "WHERE id = ? AND situacao = 'aberto'",
                            (texto_outro, resumo_outro, id_trabalho)
                        ).rowcount
                        c.commit()
                    finally:
                        c.close()
                    ok("o outro caixa alterou o retrato e o SHA-256", alteradas == 1)

                    if alteradas == 1:
                        ok("a tela recebeu outra unidade da peça",
                           digitar_codigo(r, codigo), "-edicao-local")
                        apareceu = r.esperar(
                            lambda: r.tem_exato("Carrinho alterado")
                            and r.tem_exato("Abrir versão guardada")
                            and r.tem_exato("Ficar nesta tela"), 8)
                        ok("apareceu o diálogo Carrinho alterado",
                           apareceu, "-conflito")
                        linha = trabalho(pasta, id_trabalho)
                        ok("a edição do outro caixa continua intacta no banco",
                           linha is not None
                           and linha[1] == texto_outro
                           and linha[2] == resumo_outro, "-preservado")

                        if apareceu:
                            r.foto("-dialogo")
                            ficou = clicar_na_fileira(
                                r, "Ficar nesta tela", "Abrir versão guardada")
                            ok("ficou com o preenchimento na tela", ficou, "-ficou")
                            if ficou:
                                time.sleep(1)
                                for unidade in range(3, 6):
                                    ok(f"acrescentou a unidade {unidade} depois de ficar",
                                       digitar_codigo(r, codigo), f"-unidade-{unidade}")
                                    time.sleep(0.35)

                                # Sem gerenciador de janelas o Alt+F4 não chega: o F11 passa
                                # pela mesma conferência de "guardou tudo?" antes de sair da tela.
                                xdo("key", "F11")
                                ok("sair pelo atalho reabre a escolha sem afirmar que guardou",
                                   r.esperar(lambda: r.tem_exato("Carrinho alterado")
                                             and r.tem_exato("Abrir versão guardada")
                                             and not r.tem_exato("Guardar e sair")
                                             # Revisão 11, 3.2: a pergunta geral não cobre a do carrinho.
                                             and not r.tem_exato("Alterações não guardadas"), 8),
                                   "-fechar")
                            clicou = clicar_na_fileira(
                                r, "Abrir versão guardada", "Ficar nesta tela")
                            ok("clicou no botão da fileira do diálogo",
                               clicou, "-botao")
                            if clicou:
                                reabriu = r.esperar(
                                    lambda: r.tem_exato(OUTRO_CAIXA)
                                    and not r.tem_exato("Carrinho alterado"), 8)
                                ok("a tela mostra a versão guardada",
                                   reabriu, "-reaberto")
                                if reabriu:
                                    def c9_edicao_depois_de_ficar_fica_guardada():
                                        c = t81.conexao_db(pasta)
                                        try:
                                            linhas = c.execute(
                                                "SELECT id, estado_json, resumo_sha256 FROM trabalho "
                                                "WHERE tipo = 'venda' AND id <> ? "
                                                "AND situacao IN ('aberto', 'abandonado')",
                                                (id_trabalho,)
                                            ).fetchall()
                                        finally:
                                            c.close()

                                        for _, texto, sha in linhas:
                                            if hashlib.sha256(texto.encode("utf-8")).hexdigest() != sha:
                                                continue
                                            est = json.loads(texto)
                                            if est.get("origemTrabalhoId") != id_trabalho:
                                                continue
                                            itens = est.get("carrinho", [])
                                            if len(itens) == 1 and itens[0].get("quantidade") == "5":
                                                return True
                                        return False

                                    ok("a edição de cinco unidades ficou em outro rascunho",
                                       r.esperar(c9_edicao_depois_de_ficar_fica_guardada, 8),
                                       "-copia-cinco")

                                    original = trabalho(pasta, id_trabalho)
                                    ok("a abertura conservou a versão recebida",
                                       original is not None and original[1] == texto_outro
                                       and original[2] == resumo_outro, "-outra-intacta")

                                    ok("editou novamente o carrinho reaberto",
                                       digitar_codigo(r, codigo), "-nova-edicao")

                                    def guardou_nova_versao():
                                        atual = trabalho(pasta, id_trabalho)
                                        if atual is None or atual[2] == resumo_outro:
                                            return False
                                        if hashlib.sha256(
                                                atual[1].encode("utf-8")
                                        ).hexdigest() != atual[2]:
                                            return False
                                        novo = json.loads(atual[1])
                                        return (novo.get("campoClienteTexto") == OUTRO_CAIXA
                                                and novo["carrinho"][0]["quantidade"] == "2")

                                    ok("o próximo guardar funciona sem perder a edição recebida",
                                       r.esperar(guardou_nova_versao, 8),
                                       "-guardado-de-novo")
    except Exception:
        ok("roteiro terminou sem exceção inesperada", False, "-excecao")
        traceback.print_exc()
    finally:
        if r is not None:
            r.fechar()
        xvfb.terminate()
        try:
            xvfb.wait(timeout=20)
        except subprocess.TimeoutExpired:
            xvfb.kill()
            xvfb.wait()
        shutil.rmtree(pasta, ignore_errors=True)

    print("fotos:", fotos)
    return 0 if certo else 1


if __name__ == "__main__":
    sys.exit(main())
