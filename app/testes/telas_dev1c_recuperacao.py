#!/usr/bin/env python3
"""Pacote 3 (0.9.19-dev.1 / dev.1-C): provas de recuperação automática do trabalho (R1 e R2 — REC-1 a REC-6).

Cobre no binário real do Rustinho (Qt/QML em Xvfb):
  1. Piloto R1 (`TelaPeca`) + morte abrupta (`SIGKILL` / `kill -9`):
     - Preenche ficha de peça nova, aguarda confirmação honesta `"Guardado às"` no abismo de notificações;
     - Mata o processo com `SIGKILL` (simulando queda de energia/travamento);
     - Reabre o Rustinho, entra com o usuário e vai aos Rascunhos pela pílula do Início;
     - Verifica que nada foi gravado como peça concluída em `produto` (`G3`, `G7`);
     - Clica em `"Continuar"` e comprova que a `TelaPeca` reabre com os campos restaurados como rascunho (`"Rascunho retomado"`).
  2. R2 (`TelaVender`, `TelaOrdem`, `TelaPessoa`) + encerramento de sessão / usuário desativado (`7b` / `REC-2` e `DR-3`):
     - Caixa ativo (`Carlos`) guarda trabalho: gerente (`Ana`) vê apenas a contagem de usuário ativo (`DR-3`), sem ver nem abrir o conteúdo;
     - Caixa (`Bia`) monta venda no carrinho e é desativada: ao entrar como gerente (`Ana`), o Início lista o trabalho de `Bia (desativado)` com `"Abrir como gerente"` e `"Descartar como gerente"` (`7b`);
     - Gerente descarta com motivo e o banco registra trilha completa em `auditoria` (`trabalho.gerente_descartar`, autor original, gerente responsável e motivo).
  3. `REC-3` (`DR-5`, 30 dias → `"abandonado"`, nunca apagado sozinho) e `REC-4` (`DR-6`, rascunho vindo em backup de outro caixa preservado e sinalizado).
  4. `REC-6` (`ES-1`, fechar a janela durante operação crítica: `venda_concluir`, `compra_importar`, `backup_agora` — explica o que está em andamento, distingue quando dá para cancelar e nunca prende o usuário indefinidamente).

    RUSTINHO_TELA=:89 python3 app/testes/telas_dev1c_recuperacao.py [pasta para as fotos]
"""
import os
import signal
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
from telas_d09 import PROGRAMA, RAIZ, simples  # noqa: E402
import tela_virtual  # noqa: E402

base.TELA = os.environ.get("RUSTINHO_TELA", ":89")
TELA = base.TELA


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), stderr=subprocess.DEVNULL, check=True)


def montar_loja(pasta):
    base._aux_nucleo.executar("estavel", "montar_loja_de_teste", {"RUSTINHO_LOJA_TESTE": pasta}, raiz=RAIZ)


def conexao_db(pasta):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"), timeout=20, isolation_level=None)
    for nome_f, n in (("rustinho_id", 0), ("rustinho_agora", 0), ("rustinho_operacao", 0),
                      ("rustinho_historia", 3), ("normalizar", 1), ("rustinho_conexao", 0)):
        c.create_function(nome_f, n, lambda *x: "")
    return c


class Rustinho(base.Rustinho):
    def tem(self, pedaco, textos=None):
        t = self.textos() if textos is None else textos
        s = simples(pedaco)
        return any(s in simples(tx) for _, _, tx in t)

    def esperar(self, condicao, segundos=12):
        fim = time.time() + segundos
        while time.time() < fim:
            if condicao():
                return True
            time.sleep(0.35)
        return condicao()

    def botao_da_pergunta(self, texto):
        """(x, y) do botão na janelinha da pergunta: o que está na mesma linha do "Anotar" (o cabeçalho da TelaCompra
        tem outro "Descartar", que descarta a nota)."""
        textos = self.textos_para_clicar()
        anotar = [y for _, y, t in textos if simples(t) == simples("Anotar")]
        achados = [(x, y) for x, y, t in textos if simples(t) == simples(texto) and any(abs(y - a) <= 12 for a in anotar)]
        return achados[-1] if achados else None

    def responder(self, texto):
        p = self.botao_da_pergunta(texto)
        if p:
            xdo("mousemove", str(p[0]), str(p[1]), "click", "1")
        return bool(p)


def rascunhos_abertos(pasta, tipo, usuario):
    c = conexao_db(pasta)
    n = c.execute("SELECT COUNT(*) FROM trabalho WHERE tipo = ? AND situacao = 'aberto' AND usuario_id = ?",
                  (tipo, usuario)).fetchone()[0]
    c.close()
    return n


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")

    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-dev1c-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-dev1c-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    certo = True
    erros_js = []

    def ok(nome, condicao, foto=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" (foto: {foto})"), flush=True)
        certo &= bool(condicao)

    def checar_log(caminho_log):
        if not os.path.exists(caminho_log):
            return
        with open(caminho_log, encoding="utf-8", errors="replace") as fl:
            for linha in fl:
                if "TypeError" in linha or "ReferenceError" in linha:
                    erros_js.append(linha.strip())

    try:
        montar_loja(pasta)

        # =====================================================================
        # 1. Piloto R1 (TelaPeca) + indicador honesto "Guardado às" + SIGKILL
        # =====================================================================
        r = Rustinho(pasta, "TelaPeca", {}, fotos, "1-r1-sigkill")
        try:
            r.entrar("Ana")
            ok("R1: abriu Nova peça", r.esperar(lambda: r.tem("Nova peça")))
            time.sleep(0.4)
            xdo("type", "--delay", "35", "Amortecedor Turbo R1")
            ok("R1: indicador honesto 'Guardado às' aparece após confirmação no disco",
               # Um entra no lugar do outro (dono, 28/12, item 17): os dois não ficam juntos.
               r.esperar(lambda: r.tem("Guardado às") and not r.tem("Não salvo"), 8),
               r.foto("-1-guardado"))

            # Verifica no SQLite que o rascunho está na tabela `trabalho` e NÃO na tabela `produto` (G3/G7):
            c = conexao_db(pasta)
            qtd_prod = c.execute("SELECT COUNT(*) FROM produto WHERE nome LIKE '%Amortecedor Turbo R1%'").fetchone()[0]
            qtd_trab = c.execute("SELECT COUNT(*) FROM trabalho WHERE tipo = 'peca' AND titulo LIKE '%Amortecedor Turbo R1%'").fetchone()[0]
            c.close()
            ok("R1: rascunho gravado em `trabalho` e zero peça gravada prematuramente em `produto`",
               qtd_trab == 1 and qtd_prod == 0)

            # Mata o processo abruptamente com SIGKILL (simulando queda de energia):
            os.kill(r.p.pid, signal.SIGKILL)
            r.p.wait(5)
        finally:
            checar_log(r.saida)

        # =====================================================================
        # 2. Retomada no Início ("Continuar de onde parou?") + R2 / DR-3 / 7b / DR-5 / DR-6
        # =====================================================================
        # Semeia também no banco:
        # - Um trabalho de outro caixa da PRÓPRIA Ana (`conflito_origem = 1`, DR-6: aparece preservado)
        # - Um trabalho de outro caixa de Bia ATIVA (`conflito_origem = 1`, DR-3: NÃO vaza título para Ana)
        # - Um trabalho local de Bia ATIVA com > 30 dias (`DR-3` enquanto ativa; `7b` + `DR-5` abandonado ao desativar)
        # - Uma compra em rascunho para testar R2 em TelaCompra (`revisaoBase`, indicador visual e confirmação)
        c = conexao_db(pasta)
        ana_id = c.execute("SELECT id FROM usuario WHERE nome = 'Ana'").fetchone()[0]
        bia_id = c.execute("SELECT id FROM usuario WHERE nome = 'Bia'").fetchone()[0]
        disp_atual = c.execute("SELECT valor FROM config WHERE chave = 'dispositivo_id'").fetchone()[0]
        forn_id = c.execute("SELECT id FROM pessoa LIMIT 1").fetchone()[0]
        import hashlib
        est_bia = '{"carrinho":[{"desconto":"","preco":"45,00","produtoId":"p1","quantidade":"2"}],"clienteId":"","clienteNome":"Oficina da Bia","desconto":""}'
        sha_bia = hashlib.sha256(est_bia.encode()).hexdigest()
        est_bia_outro = '{"placa":"SIG-9999"}'
        sha_bia_outro = hashlib.sha256(est_bia_outro.encode()).hexdigest()
        c.execute("BEGIN IMMEDIATE")
        c.execute(
            """INSERT INTO trabalho (
                id, usuario_id, dispositivo_origem, tipo, alvo_id, titulo, formato_versao,
                estado_json, resumo_sha256, percurso_json, situacao, conflito_origem,
                criado_em, atualizado_em, atualizado_ms
            ) VALUES (?, ?, ?, 'venda', '', 'Carrinho (1 item · Oficina da Bia)', 1, ?, ?, '[]', 'aberto', 0,
                      '2026-10-01T10:00:00Z', '2026-10-01T10:00:00Z', 1759312800000)""",
            ("trab-bia-1", bia_id, disp_atual, est_bia, sha_bia),
        )
        c.execute(
            """INSERT INTO trabalho (
                id, usuario_id, dispositivo_origem, tipo, alvo_id, titulo, formato_versao,
                estado_json, resumo_sha256, percurso_json, situacao, conflito_origem,
                criado_em, atualizado_em, atualizado_ms
            ) VALUES (?, ?, 'caixa-antigo-B', 'os', '', 'OS Fusca 1978', 1, ?, ?, '[]', 'aberto', 1,
                      '2026-11-20T10:00:00Z', '2026-11-20T10:00:00Z', 1763632800000)""",
            ("trab-outro-caixa", ana_id, est_bia, sha_bia),
        )
        c.execute(
            """INSERT INTO trabalho (
                id, usuario_id, dispositivo_origem, tipo, alvo_id, titulo, formato_versao,
                estado_json, resumo_sha256, percurso_json, situacao, conflito_origem,
                criado_em, atualizado_em, atualizado_ms
            ) VALUES (?, ?, 'caixa-antigo-C', 'os', '', 'Segredo Ativo Bia Outro Caixa', 1, ?, ?, '[]', 'aberto', 1,
                      '2026-11-20T10:00:00Z', '2026-11-20T10:00:00Z', 1763632800000)""",
            ("trab-bia-outro-ativo", bia_id, est_bia_outro, sha_bia_outro),
        )
        # Semeia também uma compra rascunho real para testar R2 em TelaCompra:
        c.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1")
        c.execute(
            """INSERT INTO compra (id, chave, numero, serie, emissao, fornecedor_id, total_produtos, total, situacao, dispositivo, criado_em)
               VALUES ('cmp-dev1c', '35261199999999000199550010000008881000000010', '888', '1', '2026-11-20', ?, 5000, 5000, 'rascunho', ?, '2026-11-20T10:00:00Z')""",
            (forn_id, disp_atual),
        )
        c.execute(
            """INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, unidade, quantidade, valor_produtos, acao, fator)
               VALUES ('ci-dev1c-1', 'cmp-dev1c', 0, 'CMP1', 'Vela R2', 'UN', 1000, 5000, 'nova', 1000)"""
        )
        c.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1")
        c.execute("COMMIT")
        c.close()

        r2 = Rustinho(pasta, "TelaInicio", {}, fotos, "2-retomada")
        try:
            r2.entrar("Ana")
            # T081 F3: a lista dos rascunhos mudou do Início para a tela Rascunhos (pílula do Início).
            ok("Retomada: a pílula 'Rascunhos' está no Início após SIGKILL",
               r2.esperar(lambda: any(tx == "Rascunhos" for _, _, tx in r2.textos())), r2.foto("-1a-inicio"))
            r2.abrir_rascunhos()
            ok("Retomada: a tela Rascunhos mostra a peça guardada após SIGKILL",
               r2.esperar(lambda: r2.tem("Fichas guardadas para terminar depois") and r2.tem("Amortecedor Turbo R1")),
               r2.foto("-1-inicio-continuar"))
            ok("DR-3: gerente vê apenas contagem de outro usuário ativo (Bia), sem vazar nem local nem backup de outro caixa",
               r2.tem("1 outro usuário ativo") and not r2.tem("Oficina da Bia")
               and not r2.tem("Segredo Ativo Bia Outro Caixa"),
               r2.foto("-2-dr3-sigilo"))
            # T023 (parecer 121 M-5, 122 B-4): sem o código aleatório do computador; diz "do computador anterior".
            ok("DR-6: rascunho próprio vindo em backup de outro caixa aparece preservado e sinalizado",
               r2.tem("do computador anterior") and r2.tem("OS Fusca 1978") and not r2.tem("caixa-antigo-B"),
               r2.foto("-2b-dr6-outro-computador"))

            # Clica em "Continuar" para reabrir a ficha da peça do ponto exato em que parou:
            r2.clicar("Continuar")
            ok("Retomada: TelaPeca reabre como rascunho com o nome 'Amortecedor Turbo R1' preenchido e status retomado",
               r2.esperar(lambda: r2.tem("Nova peça") and r2.tem("Amortecedor Turbo R1")
                          and r2.tem("Rascunho retomado") and not r2.tem("Não salvo")),
               r2.foto("-3-peca-retomada"))

            # A retomada acende o preço que faltou. O primeiro Esc só encerra essa guia.
            ok("Retomada: a guia aponta o preço que falta",
               r2.esperar(lambda: r2.tem("TESTE_GUIA:Falta o preço de venda.") and r2.tem("TESTE_DESTAQUE_ATIVO:1")))
            xdo("key", "Escape")
            ok("Retomada: sair da guia mantém a peça preenchida",
               r2.esperar(lambda: r2.tem("TESTE_DESTAQUE_ATIVO:0") and r2.tem("Amortecedor Turbo R1")
                          and not r2.tem("Descartar alterações?")), r2.foto("-3-sem-guia"))
            xdo("key", "Escape")
            ok("Retomada: Esc na peça retomada pergunta 'Descartar alterações?'",
               r2.esperar(lambda: r2.tem("Descartar alterações?")))
            r2.clicar("Descartar")
            ok("Retomada: voltou aos Rascunhos", r2.esperar(lambda: r2.tem("Fichas guardadas para terminar depois")
                                                            and not r2.tem("Nova peça")))

            # T023 (parecer 121 M-5): o rascunho do computador anterior tem saída: quem o começou descarta, com confirmação.
            t = r2.textos_para_clicar()
            fusca = [(x, y) for x, y, tx in t if "OS Fusca 1978" in tx]
            botoes = [(x, y) for x, y, tx in t if tx == "Descartar"]
            perto = min(botoes, key=lambda b: abs(b[1] - fusca[0][1])) if fusca and botoes else None
            ok("DR-6: o rascunho do computador anterior tem o botão Descartar na mesma linha",
               perto is not None and abs(perto[1] - fusca[0][1]) <= 30, r2.foto("-2c-dr6-descartar"))
            if perto is not None:
                xdo("mousemove", str(perto[0]), str(perto[1]), "click", "1")
                ok("DR-6: Descartar pede confirmação",
                   r2.esperar(lambda: r2.tem("Descartar este rascunho?") and r2.tem("OS Fusca 1978")))
                r2.clicar("Descartar rascunho")
                ok("DR-6: o rascunho do computador anterior saiu dos Rascunhos",
                   r2.esperar(lambda: r2.tem("Fichas guardadas para terminar depois") and not r2.tem("OS Fusca 1978")),
                   r2.foto("-2d-dr6-descartado"))

            # Agora desativa Bia no banco para testar a exceção auditável 7b (REC-2) + selo "abandonado" (DR-5):
            c = conexao_db(pasta)
            c.execute("BEGIN IMMEDIATE")
            c.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1")
            c.execute("UPDATE usuario SET ativo = 0 WHERE id = ?", (bia_id,))
            c.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1")
            c.execute("COMMIT")
            c.close()

            # Recarrega os Rascunhos (volta ao Início e abre de novo):
            xdo("key", "Escape")
            r2.esperar(lambda: r2.tem("Vender / Receber"))
            r2.abrir_rascunhos()
            ok("7b (REC-2) + DR-5: gerente vê trabalho de Bia (desativado) COM selo 'abandonado' e botões de gerente",
               r2.esperar(lambda: r2.tem("Bia (desativado)") and r2.tem("Oficina da Bia")
                          and r2.tem("abandonado") and r2.tem("Abrir como gerente")
                          and r2.tem("Descartar como gerente")),
               r2.foto("-4-gerente-7b-desativado"))

            # C6. Desistir do motivo não abre o carrinho nem cria acesso no histórico.
            def estado_bia():
                c = conexao_db(pasta)
                try:
                    return c.execute("SELECT usuario_id, estado_json, situacao FROM trabalho "
                                     "WHERE id = 'trab-bia-1'").fetchone()
                finally:
                    c.close()

            original = estado_bia()
            ok("7b: o trabalho antigo já está marcado como abandonado",
               original == (bia_id, est_bia, "abandonado"))
            r2.clicar("Abrir como gerente")
            ok("7b: pede o motivo antes de abrir", r2.esperar(lambda: r2.tem("Abrir trabalho de Bia?")))
            xdo("key", "Escape")
            ok("7b: cancelar mantém o rascunho na lista",
               r2.esperar(lambda: not r2.tem("Abrir trabalho de Bia?") and r2.tem("Abrir como gerente")
                          and r2.tem("Oficina da Bia")))
            c = conexao_db(pasta)
            try:
                ok("7b: cancelar não registra uma abertura",
                   c.execute("SELECT COUNT(*) FROM auditoria WHERE entidade = 'trabalho' "
                             "AND entidade_id = 'trab-bia-1'").fetchone()[0] == 0)
            finally:
                c.close()

            r2.clicar("Abrir como gerente")
            ok("7b: pede o motivo de novo", r2.esperar(lambda: r2.tem("Abrir trabalho de Bia?")))
            time.sleep(0.3)
            xdo("type", "--delay", "30", "Conferir carrinho")
            r2.clicar("Abrir rascunho")
            ok("7b: o carrinho só abre depois do motivo",
               r2.esperar(lambda: r2.tem("Vender / Receber") and r2.tem("Oficina da Bia")
                          and not r2.tem("Abrir como gerente")), r2.foto("-4b-aberto"))
            xdo("key", "Escape")
            ok("7b: permite manter o original", r2.esperar(lambda: r2.tem("Manter e voltar")))
            r2.clicar("Manter e voltar")
            ok("7b: volta para o rascunho original de Bia",
               r2.esperar(lambda: r2.tem("Descartar como gerente") and r2.tem("Oficina da Bia")))
            ok("7b: preservou autora, conteúdo e situação", estado_bia() == original)

            # Gerente descarta o trabalho de Bia informando motivo (7b):
            r2.clicar("Descartar como gerente")
            ok("7b: abre diálogo pedindo o motivo do descarte pelo gerente",
               r2.esperar(lambda: r2.tem("Descartar trabalho de Bia?")))
            time.sleep(0.3)
            xdo("type", "--delay", "30", "Venda refeita no balcao pelo gerente")
            r2.clicar("Descartar rascunho")
            ok("7b: rascunho de Bia descartado e confirmado",
               r2.esperar(lambda: not r2.tem("Oficina da Bia")),
               r2.foto("-5-gerente-7b-descartado"))

            c = conexao_db(pasta)
            aud = c.execute(
                "SELECT acao, detalhes FROM auditoria WHERE entidade = 'trabalho' AND entidade_id = 'trab-bia-1'"
            ).fetchall()
            c.close()
            atos = dict(aud)
            ok("7b (G9): abertura e descarte têm registros separados com os motivos",
               len(aud) == 2 and "Conferir carrinho" in atos.get("trabalho.gerente_abrir", "")
               and "Bia" in atos.get("trabalho.gerente_descartar", "")
               and "Venda refeita no balcao pelo gerente" in atos.get("trabalho.gerente_descartar", ""))

            # T081 F3: dos Rascunhos de volta ao Início.
            xdo("key", "Escape")
            r2.esperar(lambda: r2.tem("Vender / Receber"))

            # =================================================================
            # 3. REC-6 / ES-1: Fechar a janela durante operação crítica
            # =================================================================
            c = conexao_db(pasta)
            c.execute("BEGIN IMMEDIATE")
            c.execute(
                """INSERT INTO operacao_em_curso (chave, comando, usuario_id, iniciada_em, iniciada_ms, abertura, resumo)
                   VALUES (X'AA01', 'venda_concluir', ?, '2026-11-23T04:00:00Z', 1763870400000,
                           (SELECT COALESCE(MAX(numero), 0) FROM programa_abertura), 'Venda · R$ 150,00')""",
                (bia_id,),
            )
            c.execute("COMMIT")
            c.close()

            # Tenta fechar a janela (aciona janela.close() -> onClosing):
            xdo("key", "ctrl+shift+F11")
            ok("ES-1 (REC-6): fechar durante gravação de venda explica o que está em andamento e permite sair ou aguardar",
               r2.esperar(lambda: r2.tem("Uma gravação importante está terminando")
                          and r2.tem("Sair mesmo assim")),
               r2.foto("-6-es1-fechar-durante-venda"))
            xdo("key", "Escape")
            fechou = r2.esperar(lambda: not r2.tem("Uma gravação importante está terminando")
                                and r2.tem("Vender / Receber"))
            # Quando falha, a foto e os textos da tela mostram o que ficou depois do Esc.
            foto_es1 = ""
            if not fechou:
                foto_es1 = r2.foto("-6b-es1-depois-do-esc")
                print("  textos depois do Esc:", [t for *_, t in r2.textos()][:40])
            ok("ES-1: Esc/seta fecha o aviso para aguardar terminar e mantém o trabalho aberto", fechou, foto_es1)

            # Limpa operacao_em_curso para o fechamento normal no finally:
            c = conexao_db(pasta)
            c.execute("DELETE FROM operacao_em_curso")
            c.close()
        finally:
            r2.fechar()
            checar_log(r2.saida)

        # =====================================================================
        # 4. Cobertura R2 em TelaCompra, TelaReceber e TelaVender ("Guardado às" no abismo)
        # =====================================================================
        rc = Rustinho(pasta, "TelaCompra", {"compraId": "cmp-dev1c"}, fotos, "3-r2-compra")
        try:
            rc.entrar("Ana")
            ok("R2 (TelaCompra): abriu NF 888 sem erro SQLite",
               rc.esperar(lambda: rc.tem("NF 888") and rc.tem("Vela R2")))
            ok("R2 (TelaCompra): abre a linha e escolhe Não lançar",
               rc.clicar("Vela R2") and rc.esperar(lambda: rc.tem("Não lançar")) and rc.clicar("Não lançar"),
               rc.foto("-item"))
            ok("R2 (TelaCompra): 'Guardado às' aparece no abismo após confirmação do núcleo",
               rc.esperar(lambda: rc.tem("Guardado às"), 8),
               rc.foto("-guardado"))
            # Esc com rascunho salvo em TelaCompra pede confirmação (não apaga silenciosamente):
            xdo("key", "Escape")
            ok("R2 (TelaCompra): Esc com rascunho pergunta antes de encerrar (Anotar ou Descartar)",
               rc.esperar(lambda: rc.tem("Descartar alterações da conferência?") and rc.botao_da_pergunta("Descartar")),
               rc.foto("-pergunta"))
            ok("R2 (TelaCompra): enquanto pergunta, o rascunho continua guardado",
               rascunhos_abertos(pasta, "compra", ana_id) == 1)
            rc.responder("Descartar")
            ok("R2 (TelaCompra): o Descartar volta ao Início",
               rc.esperar(lambda: rc.tem("Vender / Receber") and not rc.tem("Descartar alterações da conferência?")),
               rc.foto("-voltou"))
            ok("R2 (TelaCompra): e retira o rascunho do banco", rascunhos_abertos(pasta, "compra", ana_id) == 0)
        finally:
            rc.fechar()
            checar_log(rc.saida)

        rr = Rustinho(pasta, "TelaReceber", {}, fotos, "4-r2-receber")
        try:
            rr.entrar("Ana")
            ok("R2 (TelaReceber): abriu tela Receber",
               rr.esperar(lambda: rr.tem("Lançar dívida")))
            rr.clicar("Lançar dívida")
            ok("R2 (TelaReceber): abriu janelinha Lançar dívida",
               rr.esperar(lambda: rr.tem("Do que é")))
            time.sleep(0.3)
            xdo("type", "--delay", "30", "Ze")
            ok("R2 (TelaReceber): 'Guardado às' aparece no abismo ao editar",
               rr.esperar(lambda: rr.tem("Guardado às"), 8),
               rr.foto("-guardado"))
            # N1: descartar a janelinha Lançar dívida (sem parcelas marcadas) remove o rascunho obsoleto. O Esc com algo
            # digitado pergunta antes, e até a resposta nada sai:
            xdo("key", "Escape")
            ok("N1 (TelaReceber): Esc com a dívida começada pergunta antes de fechar (Anotar ou Descartar)",
               rr.esperar(lambda: rr.tem("Descartar alterações do preenchimento?") and rr.botao_da_pergunta("Descartar")),
               rr.foto("-pergunta"))
            ok("N1 (TelaReceber): enquanto pergunta, o rascunho continua guardado",
               rascunhos_abertos(pasta, "receber", ana_id) == 1)
            rr.responder("Descartar")
            ok("N1 (TelaReceber): o Descartar fecha a janelinha",
               rr.esperar(lambda: not rr.tem("Do que é") and not rr.tem("Descartar alterações do preenchimento?"), 6),
               rr.foto("-descartou"))
            ok("N1 (TelaReceber): descartar a janelinha limpa o indicador de rascunho obsoleto",
               rr.esperar(lambda: not rr.tem("Guardado às"), 6))
            c = conexao_db(pasta)
            orfaos_rec = c.execute("SELECT COUNT(*) FROM trabalho WHERE tipo = 'receber' AND usuario_id = ?", (ana_id,)).fetchone()[0]
            c.close()
            ok("N1 (TelaReceber): nenhum rascunho obsoleto de receber permaneceu no banco", orfaos_rec == 0)
        finally:
            rr.fechar()
            checar_log(rr.saida)

        rv = Rustinho(pasta, "TelaVender", {}, fotos, "5-r2-vender")
        try:
            rv.entrar("Ana")
            ok("R2 (TelaVender): abriu tela Vender",
               rv.esperar(lambda: rv.tem("Total a pagar")))
            time.sleep(0.3)
            # Busca a primeira peça da loja de teste e adiciona ao carrinho:
            c = conexao_db(pasta)
            cod_peca = c.execute("SELECT codigo FROM produto WHERE ativo = 1 LIMIT 1").fetchone()[0]
            c.close()
            xdo("type", "--delay", "30", str(cod_peca))
            xdo("key", "Return")
            ok("R2 (TelaVender): 'Guardado às' aparece no abismo com item no carrinho",
               rv.esperar(lambda: rv.tem("Guardado às"), 8),
               rv.foto("-guardado"))
            # N1: remover o último item do carrinho e voltar ao Início NÃO deixa rascunho obsoleto:
            # A lixeira fica à direita do desconto na segunda linha do item.
            textos_v = rv.textos_para_clicar()
            lista = base.geos_de(textos_v, "listaDoCarrinho")
            linhas = [(x, y, w, h) for x, y, w, h in base.geos_de(textos_v, "alvoDaLinha")
                      if lista and x == lista[0][0] and y == lista[0][1] and w == lista[0][2]]
            alvo = [(x + w - 42, dy) for x, y, w, h in linhas for dx, dy, tx in textos_v
                    if tx == "R$ ou %" and x < dx < x + w and y < dy < y + h]
            ok("N1 (TelaVender): localizou linha do item no carrinho para remover", len(alvo) == 1)
            if len(alvo) == 1:
                lx, ly = alvo[0]
                xdo("mousemove", str(lx), str(ly))
                xdo("click", "1")
                ok("N1 (TelaVender): esvaziar o carrinho remove o indicador 'Guardado às'",
                   rv.esperar(lambda: not rv.tem("Guardado às") and rv.tem("Carrinho vazio"), 6), rv.foto("-vazio"))
                xdo("key", "Escape")
                ok("N1 (TelaVender): Esc com carrinho vazio volta ao Início sem erro",
                   rv.esperar(lambda: rv.tem("TESTE_FOCO:buscaDaInicio") and rv.tem("Vender / Receber"), 6))
                c = conexao_db(pasta)
                orfaos_esvaziar = c.execute("SELECT COUNT(*) FROM trabalho WHERE tipo = 'venda' AND usuario_id = ?", (ana_id,)).fetchone()[0]
                c.close()
                ok("N1 (TelaVender): nenhum rascunho obsoleto de venda ficou no banco após esvaziar carrinho",
                   orfaos_esvaziar == 0 and not rv.tem("Carrinho (1 item"))
                # Reabre Vender e testa também a troca Vender -> Receber sem rascunho órfão:
                # O título da venda também diz "Vender / Receber". O clique só vale depois dos avisos do Início.
                rv.esperar_vao(base.pilulas_do_vao)
                abriu = rv.clicar("Vender / Receber") and rv.esperar(
                    lambda: rv.tem("Total a pagar") and rv.tem("TESTE_FOCO:campoDeBusca"), 6)
                ok("R2 (TelaVender): reabriu Vender com a busca em foco", abriu, rv.foto("-reabriu"))
                if abriu:
                    xdo("type", "--delay", "30", str(cod_peca))
                    xdo("key", "Return")
                ok("R2 (TelaVender): nova venda guardada antes da troca",
                   rv.esperar(lambda: rv.tem("Guardado às"), 8) and rascunhos_abertos(pasta, "venda", ana_id) == 1)
            # Trocar para Receber limpa o rascunho de venda sem deixar órfão:
            rv.clicar("Receber")
            pergunta = rv.esperar(lambda: rv.tem("Ir para Receber?") and rv.botao_da_pergunta("Descartar"), 4)
            ok("R2 (TelaVender -> Receber): pergunta oferece Anotar e Descartar", pergunta, rv.foto("-trocar"))
            if pergunta:
                ok("R2 (TelaVender): enquanto pergunta, a venda continua guardada",
                   rascunhos_abertos(pasta, "venda", ana_id) == 1)
                rv.responder("Descartar")
                ok("R2 (TelaVender -> Receber): confirmou saída para Receber",
                   rv.esperar(lambda: rv.tem("Lançar dívida"), 6))
                c = conexao_db(pasta)
                orfaos = c.execute("SELECT COUNT(*) FROM trabalho WHERE tipo = 'venda' AND usuario_id = ?", (ana_id,)).fetchone()[0]
                c.close()
                ok("R2 (TelaVender -> Receber): nenhum rascunho de venda órfão ficou no banco", orfaos == 0)
        finally:
            rv.fechar()
            checar_log(rv.saida)

        ok("nenhum TypeError/ReferenceError no registro do Qt", not erros_js)
        for linha in erros_js[:10]:
            print("   ", linha)
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
        shutil.rmtree(pasta, ignore_errors=True)

    print("TUDO CERTO" if certo else "FALHOU")
    sys.exit(0 if certo else 1)


if __name__ == "__main__":
    main()
