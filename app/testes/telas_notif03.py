#!/usr/bin/env python3
"""NOTIF-01 e NOTIF-03 (0.9.18), pela tela.

NOTIF-01: o botão do aviso que leva às Duplicatas diz só "Resolver" (0.9.20:
a frase já conta o que é; antes, "Ver duplicatas" e "Resolver no Gerente").
Elas ficam no assistente de XML, que um caixa consulta sem a senha: ela é
pedida ao gravar.

NOTIF-03: um caixa (Bia, sem ser gerente) clica no botão de um aviso que
abre uma parte do gerente em Configurações e desiste da senha (Voltar ou
Esc): continua no Início, em vez de ficar preso em Configurações › Loja. Com
a senha do gerente, entra na parte certa. Controle: dentro de Configurações,
que para um caixa abre só com as abas livres, desistir do botão "Senha do
gerente" deixa a pessoa em Configurações (ela escolheu estar ali).

Desde a 0.9.20 (decisões do dono de 29 e 30/12/2026), o aviso é uma pílula no
abismo, e a senha é pedida no mesmo vão: a seta do canto dele e o Esc desistem.

Abre o Rustinho numa tela virtual (Xvfb), com o ambiente neutro de
telas_d09.py (só X11, sem Wayland, sem o tema do desktop). Nada abre na área
de trabalho.

    python3 app/testes/telas_notif03.py [pasta para as fotos]
"""

import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
from telas_d09 import PROGRAMA, RAIZ, janelinha_no_vao, pilula_com, simples  # noqa: E402
import tela_virtual  # noqa: E402

base.TELA = os.environ.get("RUSTINHO_TELA", ":95")
TELA = base.TELA


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), check=True)


def montar_loja(pasta):
    base._aux_nucleo.executar("estavel", "montar_loja_de_teste", {"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_LOJA_AVISOS": "1"}, raiz=RAIZ)


def conferir_ambiente(pid, programa=None):
    """O Rustinho do teste tem de estar na tela virtual, sem Wayland. O ambiente é
    lido só depois de o processo já ser o programa (base.ambiente_do_programa:
    antes do `exec`, o /proc mostra o ambiente de quem o criou; BUG JNAP)."""
    amb = base.ambiente_do_programa(pid, programa)
    if amb is None:
        return False
    return amb.get(b"DISPLAY") == TELA.encode() and b"WAYLAND_DISPLAY" not in amb


# O pedido da senha do gerente (PedirGerente, modo consulta). "Senha do
# gerente" sozinho não serve: é também um botão do cabeçalho para o caixa.
PEDIDO = "autorize a consulta"
CODIGOS = "Este caixa está sem poder dar códigos às peças"
AVISO = "Caixa da outra loja é de outra loja"
ABAS_LIVRES = {"Impressão", "Aparência", "Corretor", "Laya", "Sobre"}


class Rustinho(base.Rustinho):
    def pilha(self):
        for _, _, t in self.textos():
            if t.startswith("TESTE_PILHA:"):
                return int(t.split(":")[1])
        return None

    def tem(self, pedaco):
        return any(simples(pedaco) in simples(t) for _, _, t in self.textos())

    def abrir_notificacao(self):
        """O botão do aviso que leva a Simultaneidade › Caixas."""
        return self.clicar_na_pilula(AVISO)

    def senha_no_vao(self):
        """O que está errado no pedido da senha, ou ""."""
        return janelinha_no_vao(self.esperar_vao(lambda t: janelinha_no_vao(t) == ""))

    def esperar(self, condicao, segundos=8):
        fim = time.time() + segundos
        while time.time() < fim:
            if condicao():
                return True
            time.sleep(0.5)
        return condicao()


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-notif03-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-notif03-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    certo = True
    logs = []

    def ok(nome, condicao, foto=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" (foto: {foto})"), flush=True)
        certo &= bool(condicao)

    try:
        montar_loja(pasta)

        # 1. Notificação → senha → Voltar (botão).
        r = Rustinho(pasta, "TelaInicio", {}, fotos, "1-voltar")
        logs.append(r.saida)
        try:
            ok("ambiente: tela virtual, sem Wayland", conferir_ambiente(r.p.pid))
            r.entrar("Bia")
            f = r.foto("-0")
            p = pilula_com(r.esperar_vao(lambda t: pilula_com(t, CODIGOS) is not None), CODIGOS)
            ok("NOTIF-01: um botão só no aviso: 'Resolver'",
               p and p["botao"] and p["botao"][2] == "Resolver" and p["outro"] is None, f"{f} {p}")
            ok("NOTIF-01: nenhum 'Resolver no Gerente'", not r.tem("Resolver no Gerente"), f)
            inicio = r.pilha()
            ok("Início aberto", inicio is not None, f)
            r.clicar_na_pilula(CODIGOS)
            ok("NOTIF-01: ele abre as Duplicatas por cima do Início, sem pedir a senha",
               r.esperar(lambda: r.pilha() == inicio + 1 and r.tem("Códigos das peças")) and not r.tem(PEDIDO), r.foto("-0b"))
            xdo("key", "Escape")
            ok("NOTIF-01: e o Esc volta ao Início", r.esperar(lambda: r.pilha() == inicio), r.foto("-0c"))
            clicou = r.abrir_notificacao()
            ok("NOTIF-03: o aviso do caixa de outra loja oferece Ver", clicou == "Ver", f"{f} {clicou}")
            ok("pede a senha do gerente", r.esperar(lambda: r.tem(PEDIDO)), r.foto("-1"))
            errado = r.senha_no_vao()
            ok("a senha é pedida no vão, com a seta no canto dele", not errado, f"{r.foto('-1v')} {errado}")
            ok("nada de Configurações abre antes da senha", r.pilha() == inicio)
            r.clicar_seta_de_cima()
            f = r.foto("-2")
            ok("NOTIF-03: desistir (Voltar) deixa no Início", r.esperar(lambda: r.pilha() == inicio), f)
            ok("NOTIF-03: sem a senha aberta", r.esperar(lambda: not r.tem(PEDIDO)), f)
            ok("NOTIF-03: o aviso continua lá",
               pilula_com(r.esperar_vao(lambda t: pilula_com(t, AVISO) is not None), AVISO) is not None, r.foto("-3"))
        finally:
            r.fechar()

        # 2. O mesmo, desistindo com Esc.
        r = Rustinho(pasta, "TelaInicio", {}, fotos, "2-esc")
        logs.append(r.saida)
        try:
            ok("ambiente: tela virtual, sem Wayland (2)", conferir_ambiente(r.p.pid))
            r.entrar("Bia")
            inicio = r.pilha()
            r.abrir_notificacao()
            ok("pede a senha do gerente (2)", r.esperar(lambda: r.tem(PEDIDO)), r.foto("-1"))
            xdo("key", "Escape")
            f = r.foto("-2")
            ok("NOTIF-03: desistir (Esc) deixa no Início, sem a senha aberta",
               r.esperar(lambda: not r.tem(PEDIDO)) and r.pilha() == inicio, f)
        finally:
            r.fechar()

        # 3. Com a senha do gerente: entra em Simultaneidade › Caixas.
        r = Rustinho(pasta, "TelaInicio", {}, fotos, "3-senha")
        logs.append(r.saida)
        try:
            ok("ambiente: tela virtual, sem Wayland (3)", conferir_ambiente(r.p.pid))
            r.entrar("Bia")
            inicio = r.pilha()
            r.abrir_notificacao()
            def pronta(t):
                return (any(PEDIDO in s for _, _, s in t)
                        and any(s == "Senha do gerente" and (x, y, "TESTE_ROTULO_COM_FOCO") in t for x, y, s in t))
            if not pronta(r.esperar_vao(pronta)):
                raise RuntimeError("O campo de senha do gerente não recebeu o foco")
            xdo("type", "--delay", "80", base.SENHA["Ana"])
            xdo("key", "Return")
            # Uma senha só, a primeira: ela já abre a consulta de Configurações, do Backup e da Simultaneidade.
            ok("com uma senha só, abre Configurações",
               r.esperar(lambda: r.pilha() == inicio + 1 and not r.tem(PEDIDO)), r.foto("-1"))
            ok("e mostra a segurança e as pendências dos caixas",
               r.esperar(lambda: r.tem("Segurança dos caixas") and r.tem("Pendências da troca de dados")), r.foto("-2"))
        finally:
            r.fechar()

        # 4. Controle: Configurações aberta pela pessoa; o botão "Senha do
        # gerente" pede a senha; desistir deixa em Configurações.
        r = Rustinho(pasta, "TelaConfiguracoes", {}, fotos, "4-pilula")
        logs.append(r.saida)
        try:
            ok("ambiente: tela virtual, sem Wayland (4)", conferir_ambiente(r.p.pid))
            r.entrar("Bia")
            f = r.foto("-0")
            ok("Configurações abre sem a senha, só com as abas livres",
               ABAS_LIVRES <= {t for _, _, t in r.textos()} and not r.tem("Simultaneidade") and not r.tem(PEDIDO), f)
            antes = r.pilha()
            r.clicar("Senha do gerente")
            ok("o botão pede a senha", r.esperar(lambda: r.tem(PEDIDO)), r.foto("-1"))
            r.clicar_seta_de_cima()
            f = r.foto("-2")
            ok("controle: desistir da senha continua em Configurações",
               r.esperar(lambda: not r.tem(PEDIDO)) and r.pilha() == antes and r.tem("Aparência"), f)
        finally:
            r.fechar()

        erros = []
        for log in logs:
            with open(log, errors="replace") as fh:
                erros += [ln.strip() for ln in fh if "TypeError" in ln or "ReferenceError" in ln]
        ok("nenhum TypeError/ReferenceError nos registros", not erros, "; ".join(erros[:3]))
    finally:
        xvfb.terminate()
        shutil.rmtree(pasta, ignore_errors=True)
    print("TUDO CERTO" if certo else "HOUVE FALHAS")
    sys.exit(0 if certo else 1)


if __name__ == "__main__":
    main()
