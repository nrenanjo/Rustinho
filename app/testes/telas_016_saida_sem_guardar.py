#!/usr/bin/env python3
"""016, revisão 11 (2.2.B e 3.2): o gerente conferindo o trabalho de um usuário desativado.

No binário real, numa tela virtual:
  S1. Ana (gerente) abre pelos Rascunhos a lista de etiquetas deixada por Bia (desativada), com o motivo.
  S2. Sem mexer em nada, o F11 abre a busca direto: nada a guardar, nenhuma pergunta.
  S3. Mudando a quantidade, a tela diz que as alterações não podem ser guardadas (o trabalho é de outra pessoa).
  S4. O F11 não sai calado: pergunta "Alterações não guardadas" com "Abrir sem guardar".
  S5. "Abrir sem guardar" abre a busca; o retrato de Bia no banco continua o mesmo e nenhum rascunho novo apareceu.
  S6. Nenhum TypeError/ReferenceError no registro.
  S7. Fechar a janela (Ctrl+Shift+F11 chama janela.close(), como o X) pergunta "Fechar sem guardar"; ao aceitar, o
      programa termina de verdade, sem a mesma pergunta de novo, e o banco continua igual.

    RUSTINHO_TELA=:88 python3 app/testes/telas_016_saida_sem_guardar.py [pasta para as fotos]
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
TRABALHO = "trab-016-etiquetas-bia"
TITULO = "Etiquetas de Filtro de óleo"


def linha_do_trabalho(pasta):
    c = t81.conexao_db(pasta)
    try:
        return c.execute("SELECT estado_json, resumo_sha256, situacao FROM trabalho WHERE id = ?",
                         (TRABALHO,)).fetchone()
    finally:
        c.close()


def quantos_de_etiquetas(pasta):
    c = t81.conexao_db(pasta)
    try:
        return c.execute("SELECT COUNT(*) FROM trabalho WHERE tipo = 'etiquetas'").fetchone()[0]
    finally:
        c.close()


def campo_quantidade(r):
    for x, y, texto in r.textos_para_clicar():
        if texto.startswith("GEO:campoQuantidadeEtiquetaCaixa:") and x > 0 and y > 0:
            return x, y
    return None


def main():
    faltam = [p for p in ("Xvfb", "xdotool", "import") if not shutil.which(p)]
    if faltam or not os.path.exists(base.PROGRAMA):
        print("✘ faltam programas para o teste: "
              + ", ".join(faltam + ([] if os.path.exists(base.PROGRAMA) else [base.PROGRAMA])), flush=True)
        return 1

    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-016s-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-016s-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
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
        base._aux_nucleo.executar("estavel", "montar_loja_de_teste", {"RUSTINHO_LOJA_TESTE": pasta}, raiz=RAIZ)
        c = t81.conexao_db(pasta)
        try:
            bia_id = c.execute("SELECT id FROM usuario WHERE nome = 'Bia'").fetchone()[0]
            disp = c.execute("SELECT valor FROM config WHERE chave = 'dispositivo_id'").fetchone()[0]
            filtro = c.execute("SELECT id FROM produto WHERE nome = 'Filtro de óleo'").fetchone()[0]
            estado = json.dumps({"itens": [{"produtoId": filtro, "quantidade": 3}]},
                                ensure_ascii=False, sort_keys=True, separators=(",", ":"))
            resumo = hashlib.sha256(estado.encode("utf-8")).hexdigest()
            agora_ms = int(time.time() * 1000)
            agora = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
            c.execute("BEGIN IMMEDIATE")
            c.execute(
                """INSERT INTO trabalho (
                    id, usuario_id, dispositivo_origem, tipo, alvo_id, titulo, formato_versao,
                    estado_json, resumo_sha256, percurso_json, situacao, conflito_origem,
                    criado_em, atualizado_em, atualizado_ms
                ) VALUES (?, ?, ?, 'etiquetas', '', ?, 1, ?, ?, '[]', 'aberto', 0, ?, ?, ?)""",
                (TRABALHO, bia_id, disp, TITULO, estado, resumo, agora, agora, agora_ms))
            c.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1")
            c.execute("UPDATE usuario SET ativo = 0 WHERE id = ?", (bia_id,))
            c.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1")
            c.execute("COMMIT")
        finally:
            c.close()
        inicial = linha_do_trabalho(pasta)
        ok("o trabalho de Bia (desativada) está no banco", inicial is not None and inicial[1] == resumo)

        r = t81.Rustinho(pasta, "TelaInicio", {}, fotos, "saida-sem-guardar")
        r.entrar("Ana")
        r.esperar(lambda: r.tem("Rascunhos"))
        t81.abrir_rascunhos(r)
        viu = r.esperar(lambda: r.tem("Bia (desativado)") and r.tem(TITULO) and r.tem_exato("Abrir como gerente"))
        ok("S1 os Rascunhos mostram as etiquetas de Bia (desativado) com Abrir como gerente", viu, "-rascunhos")
        if not viu:
            return 1
        r.clicar("Abrir como gerente")
        pediu = r.esperar(lambda: r.tem("Abrir trabalho de Bia?") and r.tem_exato("Abrir rascunho"))
        ok("S1 pede o motivo da abertura pelo gerente", pediu, "-motivo")
        if not pediu:
            return 1
        time.sleep(0.4)
        xdo("type", "--delay", "30", "Conferencia da lista 016")
        r.clicar("Abrir rascunho")
        abriu = r.esperar(lambda: campo_quantidade(r) is not None and r.tem("Filtro de óleo")
                          and not r.tem("Abrir trabalho de Bia?"))
        ok("S1 a lista de etiquetas de Bia abriu com a peça", abriu, "-etiquetas")
        if not abriu:
            return 1
        time.sleep(2.5)

        # S2: nada mudou; o F11 abre a busca sem perguntar.
        xdo("key", "F11")
        direto = r.esperar(lambda: r.tem_exato("Nova peça"), 8)
        ok("S2 sem mudança, o F11 abre a busca direto",
           direto and not r.tem_exato("Alterações não guardadas"), "-f11-sem-mudanca")
        linha = linha_do_trabalho(pasta)
        ok("S2 o retrato de Bia continua o mesmo no banco",
           linha is not None and linha[0] == inicial[0] and linha[1] == inicial[1])
        if not direto:
            return 1
        xdo("key", "Escape")
        voltou = r.esperar(lambda: campo_quantidade(r) is not None and not r.tem_exato("Nova peça"), 8)
        ok("S2 o Esc volta à lista de etiquetas", voltou, "-volta")
        if not voltou:
            return 1
        time.sleep(1)

        # S3: muda a quantidade.
        pos = campo_quantidade(r)
        xdo("mousemove", str(pos[0]), str(pos[1]), "click", "1")
        xdo("key", "ctrl+a")
        xdo("type", "--delay", "120", "7")
        avisou = r.esperar(lambda: r.tem("não podem ser guardadas"), 8)
        ok("S3 a tela diz que as alterações não podem ser guardadas", avisou, "-status")

        # S4: o F11 pergunta.
        xdo("key", "F11")
        perguntou = r.esperar(lambda: r.tem_exato("Alterações não guardadas") and r.tem_exato("Abrir sem guardar"), 8)
        ok("S4 o F11 pergunta antes de sair sem guardar", perguntou and not r.tem_exato("Nova peça"), "-pergunta")
        linha = linha_do_trabalho(pasta)
        ok("S4 o retrato de Bia continua o mesmo no banco",
           linha is not None and linha[0] == inicial[0] and linha[1] == inicial[1] and linha[2] == "aberto")

        # S5: segue sem guardar.
        if perguntou:
            r.foto("-pergunta")
            r.clicar("Abrir sem guardar")
            seguiu = r.esperar(lambda: r.tem_exato("Nova peça") and not r.tem_exato("Alterações não guardadas"), 8)
            ok("S5 Abrir sem guardar abre a busca", seguiu, "-busca")
        linha = linha_do_trabalho(pasta)
        ok("S5 o retrato de Bia continua o mesmo e nenhum rascunho novo apareceu",
           linha is not None and linha[0] == inicial[0] and linha[1] == inicial[1]
           and quantos_de_etiquetas(pasta) == 1)

        # S7: fechar a janela (o atalho de teste chama janela.close(), como o X da janela) com a lista mudada embaixo.
        time.sleep(1)
        xdo("key", "ctrl+shift+F11")
        pediu = r.esperar(lambda: r.tem_exato("Alterações não guardadas") and r.tem_exato("Fechar sem guardar"), 8)
        ok("S7 fechar a janela pergunta antes de perder o que não foi guardado", pediu, "-fechar")
        if pediu:
            r.foto("-fechar")
            r.clicar("Fechar sem guardar")
            time.sleep(1.2)
            fechou = repetiu = False
            fim = time.time() + 40
            while time.time() < fim:
                if r.p.poll() is not None:
                    fechou = True
                    break
                try:
                    vistos = {base.simples(tx) for _, _, tx in r.textos()}
                except Exception:
                    continue
                if base.simples("Fechar sem guardar") in vistos:
                    repetiu = True
                for botao in ("Sair sem salvar", "Sair mesmo assim"):
                    if base.simples(botao) in vistos:
                        r.clicar(botao)
                        break
                time.sleep(0.6)
            ok("S7 'Fechar sem guardar' fecha a janela de verdade, sem repetir a pergunta", fechou and not repetiu)
            linha = linha_do_trabalho(pasta)
            ok("S7 depois de fechar, o retrato de Bia continua o mesmo e nenhum rascunho novo apareceu",
               linha is not None and linha[0] == inicial[0] and linha[1] == inicial[1]
               and quantos_de_etiquetas(pasta) == 1)
    except Exception:
        ok("roteiro terminou sem exceção inesperada", False, "-excecao")
        traceback.print_exc()
    finally:
        if r is not None:
            r.fechar()
            erros = []
            if os.path.exists(r.saida):
                with open(r.saida, encoding="utf-8", errors="replace") as fl:
                    erros = [ln.strip() for ln in fl if "TypeError" in ln or "ReferenceError" in ln]
            print(("✔ " if not erros else "✘ ") + "S6 nenhum TypeError/ReferenceError no registro"
                  + ("" if not erros else ": " + " | ".join(erros[:3])), flush=True)
            certo &= not erros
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
